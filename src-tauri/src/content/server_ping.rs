use crate::models::ServerLiveStatus;
use futures_util::future::join_all;
use serde_json::Value;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// Pings multiple Minecraft servers in parallel using the native Minecraft SLP TCP protocol!
pub async fn ping_servers_batch(
    http: &reqwest::Client,
    addresses: &[String],
) -> Vec<ServerLiveStatus> {
    let futs = addresses.iter().map(|addr| ping_minecraft_server(http, addr));
    join_all(futs).await
}

/// Performs a native Minecraft Server List Ping (SLP 1.7 - 26.x+) over TCP with DNS SRV fallback.
pub async fn ping_minecraft_server(
    http: &reqwest::Client,
    raw_address: &str,
) -> ServerLiveStatus {
    let clean = raw_address.trim().to_string();
    if clean.is_empty() {
        return offline_status(clean, "Empty address");
    }

    let (mut host, mut port, explicit_port) = split_host_port(&clean);

    // If user didn't specify a custom port, check Minecraft DNS SRV record (`_minecraft._tcp.<host>`)
    // quickly via DoH if direct connection is not an IP address.
    if !explicit_port && !looks_like_ip(&host) {
        if let Some((srv_host, srv_port)) = resolve_minecraft_srv(http, &host).await {
            host = srv_host;
            port = srv_port;
        }
    }

    match tokio::time::timeout(
        Duration::from_millis(4500),
        slp_tcp_handshake(&host, port, &clean),
    )
    .await
    {
        Ok(Ok(status)) => status,
        Ok(Err(e)) => offline_status(clean, &e.to_string()),
        Err(_) => offline_status(clean, "Connection timed out"),
    }
}

async fn slp_tcp_handshake(
    host: &str,
    port: u16,
    original_address: &str,
) -> anyhow::Result<ServerLiveStatus> {
    let connect_start = Instant::now();
    let mut stream = TcpStream::connect((host, port)).await?;
    let _ = stream.set_nodelay(true);
    let tcp_rtt_ms = connect_start.elapsed().as_millis() as u64;

    // 1. Handshake Packet (Packet ID = 0x00, Protocol = 767, Host, Port, Next State = 1 [Status])
    let mut handshake_body = Vec::new();
    write_varint(&mut handshake_body, 0x00);
    write_varint(&mut handshake_body, 767);
    write_mc_string(&mut handshake_body, host);
    handshake_body.extend_from_slice(&port.to_be_bytes());
    write_varint(&mut handshake_body, 1);

    let mut packet = Vec::new();
    write_varint(&mut packet, handshake_body.len() as i32);
    packet.extend_from_slice(&handshake_body);

    // 2. Status Request Packet (Length = 1, Packet ID = 0x00)
    packet.push(0x01);
    packet.push(0x00);

    stream.write_all(&packet).await?;
    stream.flush().await?;

    // 3. Read Status Response Packet
    let _packet_len = read_varint(&mut stream).await?;
    let packet_id = read_varint(&mut stream).await?;
    if packet_id != 0x00 {
        anyhow::bail!("Unexpected status packet id: {packet_id}");
    }
    let json_len = read_varint(&mut stream).await?;
    if json_len <= 0 || json_len > 2 * 1024 * 1024 {
        anyhow::bail!("Invalid status JSON length: {json_len}");
    }
    let mut json_buf = vec![0u8; json_len as usize];
    stream.read_exact(&mut json_buf).await?;
    let status_json: Value = serde_json::from_slice(&json_buf)?;

    // 4. Measure true Minecraft Ping RTT (Packet ID = 0x01 + 8-byte payload)
    let ping_start = Instant::now();
    let payload: i64 = chrono::Utc::now().timestamp_millis();
    let mut ping_pkt = Vec::with_capacity(10);
    ping_pkt.push(0x09); // length: 1 + 8
    ping_pkt.push(0x01); // packet id: Ping
    ping_pkt.extend_from_slice(&payload.to_be_bytes());

    let latency_ms = if stream.write_all(&ping_pkt).await.is_ok() {
        let _ = stream.flush().await;
        match tokio::time::timeout(Duration::from_millis(1500), async {
            let _len = read_varint(&mut stream).await?;
            let _id = read_varint(&mut stream).await?;
            let mut pong = [0u8; 8];
            stream.read_exact(&mut pong).await?;
            Ok::<u64, anyhow::Error>(ping_start.elapsed().as_millis() as u64)
        })
        .await
        {
            Ok(Ok(ms)) => ms.max(1),
            _ => tcp_rtt_ms.max(1),
        }
    } else {
        tcp_rtt_ms.max(1)
    };

    let version_name = status_json
        .pointer("/version/name")
        .and_then(|v| v.as_str())
        .map(strip_mc_formatting);
    let players_online = status_json
        .pointer("/players/online")
        .and_then(|v| v.as_u64())
        .map(|n| n as u32);
    let players_max = status_json
        .pointer("/players/max")
        .and_then(|v| v.as_u64())
        .map(|n| n as u32);
    let motd_clean = status_json
        .get("description")
        .map(extract_motd_text)
        .map(|s| strip_mc_formatting(&s))
        .unwrap_or_default();
    let favicon_data_url = status_json
        .get("favicon")
        .and_then(|v| v.as_str())
        .filter(|s| s.starts_with("data:image/"))
        .map(|s| s.replace(['\r', '\n'], ""));

    Ok(ServerLiveStatus {
        address: original_address.to_string(),
        online: true,
        latency_ms: Some(latency_ms),
        players_online,
        players_max,
        version_name,
        motd_clean,
        favicon_data_url,
        error: None,
    })
}

async fn resolve_minecraft_srv(http: &reqwest::Client, host: &str) -> Option<(String, u16)> {
    let url = format!(
        "https://cloudflare-dns.com/dns-query?name=_minecraft._tcp.{}&type=SRV",
        urlencoding::encode(host)
    );
    let resp = http
        .get(&url)
        .header("Accept", "application/dns-json")
        .timeout(Duration::from_millis(1200))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let val: Value = resp.json().await.ok()?;
    let data = val
        .pointer("/Answer/0/data")
        .and_then(|v| v.as_str())?;
    // SRV data format: "priority weight port target."
    let parts: Vec<&str> = data.split_whitespace().collect();
    if parts.len() >= 4 {
        let port = parts[2].parse::<u16>().ok()?;
        let target = parts[3].trim_end_matches('.').to_string();
        if !target.is_empty() {
            return Some((target, port));
        }
    }
    None
}

fn split_host_port(raw: &str) -> (String, u16, bool) {
    if let Some((h, p_str)) = raw.rsplit_once(':') {
        if let Ok(p) = p_str.trim().parse::<u16>() {
            return (h.trim().trim_matches(['[', ']']).to_string(), p, true);
        }
    }
    (raw.trim().to_string(), 25565, false)
}

fn looks_like_ip(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || host.parse::<std::net::IpAddr>().is_ok()
}

fn offline_status(address: String, err: &str) -> ServerLiveStatus {
    ServerLiveStatus {
        address,
        online: false,
        latency_ms: None,
        players_online: None,
        players_max: None,
        version_name: None,
        motd_clean: String::new(),
        favicon_data_url: None,
        error: Some(err.to_string()),
    }
}

fn write_varint(buf: &mut Vec<u8>, mut val: i32) {
    let mut u = val as u32;
    loop {
        if (u & !0x7F) == 0 {
            buf.push(u as u8);
            return;
        }
        buf.push(((u & 0x7F) | 0x80) as u8);
        u >>= 7;
        val = u as i32;
        let _ = val;
    }
}

fn write_mc_string(buf: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    write_varint(buf, bytes.len() as i32);
    buf.extend_from_slice(bytes);
}

async fn read_varint(stream: &mut TcpStream) -> anyhow::Result<i32> {
    let mut num_read = 0u32;
    let mut result = 0i32;
    loop {
        let mut b = [0u8; 1];
        stream.read_exact(&mut b).await?;
        let val = (b[0] & 0x7F) as i32;
        result |= val << (7 * num_read);
        num_read += 1;
        if num_read > 5 {
            anyhow::bail!("VarInt too big");
        }
        if (b[0] & 0x80) == 0 {
            break;
        }
    }
    Ok(result)
}

pub fn extract_motd_text(val: &Value) -> String {
    if let Some(s) = val.as_str() {
        return s.to_string();
    }
    let mut out = String::new();
    if let Some(t) = val.get("text").and_then(|v| v.as_str()) {
        out.push_str(t);
    }
    if let Some(extra) = val.get("extra").and_then(|v| v.as_array()) {
        for item in extra {
            out.push_str(&extract_motd_text(item));
        }
    }
    out
}

pub fn strip_mc_formatting(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '§' {
            let _ = chars.next();
            continue;
        }
        out.push(c);
    }
    out.lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_varint_and_motd_formatting() {
        let mut buf = Vec::new();
        write_varint(&mut buf, 767);
        assert_eq!(buf, vec![0xFF, 0x05]);

        let motd = serde_json::json!({
            "text": "§a§lHypixel ",
            "extra": [{"text": "§eNetwork §7[1.8-1.21]"}]
        });
        assert_eq!(
            strip_mc_formatting(&extract_motd_text(&motd)),
            "Hypixel Network [1.8-1.21]"
        );
    }
}
