use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=icons/icon.png");
    println!("cargo:rerun-if-changed=tauri.conf.json");
    println!("cargo:rerun-if-changed=nsis/hooks.nsh");

    if let Ok(manifest_dir) = env::var("CARGO_MANIFEST_DIR") {
        let res_dir = PathBuf::from(&manifest_dir).join("resources");
        let _ = fs::create_dir_all(&res_dir);

        if let Ok(out_dir) = env::var("OUT_DIR") {
            let out_path = PathBuf::from(&out_dir);
            if let Some(build_dir) = out_path.ancestors().nth(2) {
                if let Some(profile_dir) = out_path.ancestors().nth(3) {
                    if let Ok(entries) = fs::read_dir(build_dir) {
                        for entry in entries.flatten() {
                            let name = entry.file_name().to_string_lossy().to_string();
                            if name.starts_with("webview2-com-sys-") {
                                let dll_candidate =
                                    entry.path().join("out").join("x64").join("WebView2Loader.dll");
                                if dll_candidate.exists() {
                                    let _ = fs::copy(
                                        &dll_candidate,
                                        profile_dir.join("WebView2Loader.dll"),
                                    );
                                    let _ =
                                        fs::copy(&dll_candidate, res_dir.join("WebView2Loader.dll"));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    tauri_build::build();
}
