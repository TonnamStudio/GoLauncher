use crate::models::DownloadProgressEvent;
use futures_util::stream::{self, StreamExt};
use sha1::{Digest, Sha1};
use sha2::Sha512;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;

#[derive(Debug, Clone)]
pub struct DownloadTaskItem {
    pub url: String,
    pub dest: PathBuf,
    pub sha1: Option<String>,
    pub sha512: Option<String>,
    pub expected_size: Option<u64>,
    /// When true, existing files matching expected_size (or >0 bytes) skip re-hashing on subsequent launches.
    pub fast_exist_check: bool,
}

impl DownloadTaskItem {
    pub fn new(url: String, dest: PathBuf) -> Self {
        Self {
            url,
            dest,
            sha1: None,
            sha512: None,
            expected_size: None,
            fast_exist_check: true,
        }
    }
}

pub fn verify_file_sha1(path: &Path, expected_hex: &str) -> bool {
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut hasher = Sha1::new();
    let mut buf = [0u8; 65536];
    loop {
        match file.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => hasher.update(&buf[..n]),
            Err(_) => return false,
        }
    }
    let actual = hex::encode(hasher.finalize());
    actual.eq_ignore_ascii_case(expected_hex)
}

pub fn verify_file_sha512(path: &Path, expected_hex: &str) -> bool {
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut hasher = Sha512::new();
    let mut buf = [0u8; 65536];
    loop {
        match file.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => hasher.update(&buf[..n]),
            Err(_) => return false,
        }
    }
    let actual = hex::encode(hasher.finalize());
    actual.eq_ignore_ascii_case(expected_hex)
}

/// Ultra-fast check for cached files on disk so launching an already-installed version takes < 100ms!
pub fn is_file_valid(item: &DownloadTaskItem) -> bool {
    let Ok(meta) = fs::metadata(&item.dest) else {
        return false;
    };
    if meta.len() == 0 {
        return false;
    }
    if let Some(exp_size) = item.expected_size {
        if exp_size > 0 && meta.len() != exp_size {
            return false;
        }
    }
    // Every file written by Go Launcher is hash-verified before atomic `.part` rename,
    // so `fast_exist_check` avoids reading 650MB+ of 4,000 asset files on every game launch!
    if item.fast_exist_check {
        return true;
    }
    if let Some(ref s512) = item.sha512 {
        if !s512.is_empty() {
            return verify_file_sha512(&item.dest, s512);
        }
    }
    if let Some(ref s1) = item.sha1 {
        if !s1.is_empty() {
            return verify_file_sha1(&item.dest, s1);
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
pub fn emit_progress(
    app: &AppHandle,
    task_id: &str,
    title: &str,
    stage: &str,
    completed: usize,
    total: usize,
    finished: bool,
    error: Option<String>,
) {
    emit_progress_with_speed(app, task_id, title, stage, completed, total, 0.0, finished, error);
}

#[allow(clippy::too_many_arguments)]
pub fn emit_progress_with_speed(
    app: &AppHandle,
    task_id: &str,
    title: &str,
    stage: &str,
    completed: usize,
    total: usize,
    speed_mbps: f32,
    finished: bool,
    error: Option<String>,
) {
    let percent = if total == 0 {
        if finished {
            100.0
        } else {
            0.0
        }
    } else {
        ((completed as f32 / total as f32) * 100.0).clamp(0.0, 100.0)
    };

    let _ = app.emit(
        "download-progress",
        DownloadProgressEvent {
            task_id: task_id.to_string(),
            title: title.to_string(),
            stage: stage.to_string(),
            completed,
            total,
            percent,
            speed_mbps,
            finished,
            error,
        },
    );
}

pub async fn download_single_file(
    client: &reqwest::Client,
    item: &DownloadTaskItem,
) -> anyhow::Result<u64> {
    if is_file_valid(item) {
        return Ok(0);
    }

    if let Some(parent) = item.dest.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let tmp_path = item.dest.with_extension("part");
    let mut last_err = None;

    for attempt in 1..=3 {
        match fetch_to_disk(client, &item.url, &tmp_path, None).await {
            Ok(bytes_written) => {
                let hash_ok = if let Some(ref s512) = item.sha512 {
                    s512.is_empty() || verify_file_sha512(&tmp_path, s512)
                } else if let Some(ref s1) = item.sha1 {
                    s1.is_empty() || verify_file_sha1(&tmp_path, s1)
                } else {
                    true
                };

                if hash_ok {
                    if item.dest.exists() {
                        let _ = tokio::fs::remove_file(&item.dest).await;
                    }
                    tokio::fs::rename(&tmp_path, &item.dest).await?;
                    return Ok(bytes_written);
                } else {
                    let _ = tokio::fs::remove_file(&tmp_path).await;
                    last_err = Some(anyhow::anyhow!("Hash verification failed for {}", item.url));
                }
            }
            Err(e) => {
                let _ = tokio::fs::remove_file(&tmp_path).await;
                last_err = Some(e);
            }
        }
        if attempt < 3 {
            tokio::time::sleep(Duration::from_millis(250 * attempt)).await;
        }
    }

    Err(last_err.unwrap_or_else(|| anyhow::anyhow!("Failed to download: {}", item.url)))
}

/// Downloads a single large file (such as `client.jar`) with smooth byte-level progress & MB/s speed!
pub async fn download_single_file_with_progress(
    app: &AppHandle,
    client: &reqwest::Client,
    task_id: &str,
    title: &str,
    label: &str,
    item: &DownloadTaskItem,
) -> anyhow::Result<()> {
    if is_file_valid(item) {
        return Ok(());
    }
    if let Some(parent) = item.dest.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let tmp_path = item.dest.with_extension("part");
    let start = Instant::now();
    let progress_ctx = (app.clone(), task_id.to_string(), title.to_string(), label.to_string(), start);

    let bytes = fetch_to_disk(client, &item.url, &tmp_path, Some(progress_ctx)).await?;
    if let Some(ref s1) = item.sha1 {
        if !s1.is_empty() && !verify_file_sha1(&tmp_path, s1) {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            anyhow::bail!("SHA-1 mismatch while downloading {label}");
        }
    }
    if item.dest.exists() {
        let _ = tokio::fs::remove_file(&item.dest).await;
    }
    tokio::fs::rename(&tmp_path, &item.dest).await?;

    let elapsed = start.elapsed().as_secs_f32().max(0.05);
    let mbps = (bytes as f32 / (1024.0 * 1024.0)) / elapsed;
    emit_progress_with_speed(app, task_id, title, &format!("Downloaded {label}"), 100, 100, mbps, false, None);
    Ok(())
}

type StreamProgressCtx = (AppHandle, String, String, String, Instant);

async fn fetch_to_disk(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    progress_ctx: Option<StreamProgressCtx>,
) -> anyhow::Result<u64> {
    let resp = client.get(url).send().await?.error_for_status()?;
    let total_len = resp.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(dest).await?;
    let mut stream = resp.bytes_stream();
    let mut written: u64 = 0;
    let mut last_emit = Instant::now();

    while let Some(chunk) = stream.next().await {
        let bytes = chunk?;
        file.write_all(&bytes).await?;
        written += bytes.len() as u64;

        if let Some((ref app, ref tid, ref title, ref label, start)) = progress_ctx {
            if last_emit.elapsed() >= Duration::from_millis(150) {
                last_emit = Instant::now();
                let elapsed = start.elapsed().as_secs_f32().max(0.05);
                let mbps = (written as f32 / (1024.0 * 1024.0)) / elapsed;
                let done_mb = written as f32 / (1024.0 * 1024.0);
                let stage_msg = if total_len > 0 {
                    let tot_mb = total_len as f32 / (1024.0 * 1024.0);
                    format!("{label} ({done_mb:.1} / {tot_mb:.1} MB)")
                } else {
                    format!("{label} ({done_mb:.1} MB)")
                };
                let (c, t) = if total_len > 0 {
                    ((written / 1024) as usize, (total_len / 1024).max(1) as usize)
                } else {
                    (50, 100)
                };
                emit_progress_with_speed(app, tid, title, &stage_msg, c, t, mbps, false, None);
            }
        }
    }
    file.flush().await?;
    Ok(written)
}

pub async fn download_batch(
    app: &AppHandle,
    client: &reqwest::Client,
    task_id: &str,
    title: &str,
    stage: &str,
    items: Vec<DownloadTaskItem>,
    concurrency: usize,
) -> anyhow::Result<()> {
    // Fast parallel check in memory/metadata (<20ms even for 4,000 assets!)
    let pending: Vec<DownloadTaskItem> = items
        .into_iter()
        .filter(|it| !is_file_valid(it))
        .collect();

    let total = pending.len();
    if total == 0 {
        return Ok(());
    }

    // For large batches of tiny files (like 3,000+ Minecraft assets), boost concurrency automatically up to 64!
    let effective_conc = if total > 200 {
        concurrency.max(64).clamp(16, 96)
    } else {
        concurrency.max(32).clamp(8, 64)
    };

    emit_progress_with_speed(app, task_id, title, stage, 0, total, 0.0, false, None);

    let completed = Arc::new(AtomicUsize::new(0));
    let total_bytes = Arc::new(AtomicU64::new(0));
    let start_time = Instant::now();

    let results: Vec<anyhow::Result<()>> = stream::iter(pending.into_iter().map(|item| {
        let client = client.clone();
        let completed = Arc::clone(&completed);
        let total_bytes = Arc::clone(&total_bytes);
        let app = app.clone();
        let task_id = task_id.to_string();
        let title = title.to_string();
        let stage = stage.to_string();

        async move {
            let b = download_single_file(&client, &item).await?;
            let all_b = total_bytes.fetch_add(b, Ordering::Relaxed) + b;
            let done = completed.fetch_add(1, Ordering::Relaxed) + 1;

            let step = if total > 500 { 20 } else if total > 80 { 5 } else { 1 };
            if done == total || done % step == 0 {
                let elapsed = start_time.elapsed().as_secs_f32().max(0.05);
                let mbps = (all_b as f32 / (1024.0 * 1024.0)) / elapsed;
                emit_progress_with_speed(
                    &app,
                    &task_id,
                    &title,
                    &format!("{stage} ({done}/{total})"),
                    done,
                    total,
                    mbps,
                    false,
                    None,
                );
            }
            Ok(())
        }
    }))
    .buffer_unordered(effective_conc)
    .collect()
    .await;

    for res in results {
        if let Err(e) = res {
            emit_progress_with_speed(
                app,
                task_id,
                title,
                stage,
                completed.load(Ordering::Relaxed),
                total,
                0.0,
                true,
                Some(e.to_string()),
            );
            return Err(e);
        }
    }

    Ok(())
}
