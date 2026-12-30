use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncSeekExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::RwLock;

use crate::streaming::resolver::{
    build_media_http_client, extract_clen_from_url, fetch_range_with_fallback,
};

#[derive(Clone)]
pub enum ProxyTarget {
    Remote {
        url: String,
        user_agent: String,
        client_name: String,
        mime_type: String,
    },
    Local {
        path: PathBuf,
        mime_type: String,
    },
}

const PROXY_CHUNK_SIZE: u64 = 1024 * 1024; // 1 MiB upstream chunks piped seamlessly into one HTTP response.
const MAX_CHUNK_RETRIES: u32 = 3;

pub struct StreamProxy {
    port: u16,
    token: String,
    targets: Arc<RwLock<HashMap<String, ProxyTarget>>>,
    http: reqwest::Client,
    last_status: Arc<RwLock<Option<String>>>,
}

impl StreamProxy {
    pub async fn start() -> anyhow::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let port = listener.local_addr()?.port();
        let token = uuid::Uuid::new_v4().simple().to_string();
        let targets: Arc<RwLock<HashMap<String, ProxyTarget>>> =
            Arc::new(RwLock::new(HashMap::new()));
        let last_status: Arc<RwLock<Option<String>>> = Arc::new(RwLock::new(None));
        let http = build_media_http_client();

        let targets_bg = Arc::clone(&targets);
        let http_bg = http.clone();
        let token_bg = token.clone();
        let status_bg = Arc::clone(&last_status);

        tokio::spawn(async move {
            loop {
                match listener.accept().await {
                    Ok((socket, _)) => {
                        let t = Arc::clone(&targets_bg);
                        let h = http_bg.clone();
                        let tok = token_bg.clone();
                        let st = Arc::clone(&status_bg);
                        tokio::spawn(async move {
                            if let Err(e) = handle_conn(socket, t, h, tok, st.clone()).await {
                                let msg = e.to_string().to_lowercase();
                                // Ignore normal client disconnects (background suspend, seek abort, skip).
                                if !msg.contains("broken pipe")
                                    && !msg.contains("connection reset")
                                    && !msg.contains("aborted")
                                {
                                    *st.write().await = Some(format!("proxy error: {e}"));
                                }
                            }
                        });
                    }
                    Err(e) => {
                        log::error!("StreamProxy accept error: {e}");
                        break;
                    }
                }
            }
        });

        Ok(Self {
            port,
            token,
            targets,
            http,
            last_status,
        })
    }

    pub async fn register(&self, id: &str, target: ProxyTarget) -> String {
        self.targets.write().await.insert(id.to_string(), target);
        format!("http://127.0.0.1:{}/stream/{}?t={}", self.port, id, self.token)
    }

    pub async fn last_status(&self) -> Option<String> {
        self.last_status.read().await.clone()
    }

    #[allow(dead_code)]
    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }
}

fn clean_media_mime(raw: &str) -> String {
    let base = raw.split(';').next().unwrap_or(raw).trim().to_lowercase();
    match base.as_str() {
        "audio/mp4" | "audio/x-m4a" | "audio/m4a" => "audio/mp4".to_string(),
        "audio/webm" => "audio/webm".to_string(),
        "audio/mpeg" | "audio/mp3" => "audio/mpeg".to_string(),
        "video/mp4" => "video/mp4".to_string(),
        _ if !base.is_empty() => base,
        _ => "audio/mp4".to_string(),
    }
}

async fn handle_conn(
    mut socket: TcpStream,
    targets: Arc<RwLock<HashMap<String, ProxyTarget>>>,
    http: reqwest::Client,
    expected_token: String,
    last_status: Arc<RwLock<Option<String>>>,
) -> anyhow::Result<()> {
    let (reader, mut writer) = socket.split();
    let mut buf = BufReader::new(reader);

    let mut request_line = String::new();
    if buf.read_line(&mut request_line).await? == 0 {
        return Ok(());
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let full_path = parts.next().unwrap_or("");

    let mut range_header: Option<String> = None;
    loop {
        let mut line = String::new();
        let n = buf.read_line(&mut line).await?;
        if n == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("range") {
                range_header = Some(v.trim().to_string());
            }
        }
    }

    if method == "OPTIONS" {
        writer
            .write_all(
                b"HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: Range\r\n\r\n",
            )
            .await?;
        return Ok(());
    }

    let (path, query) = full_path.split_once('?').unwrap_or((full_path, ""));
    let mut token_ok = false;
    let mut is_bg = false;
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == "t" && v == expected_token {
                token_ok = true;
            } else if k == "bg" && v == "1" {
                is_bg = true;
            }
        }
    }
    if !token_ok {
        writer
            .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n")
            .await?;
        return Ok(());
    }

    let Some(id) = path.strip_prefix("/stream/") else {
        writer
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n")
            .await?;
        return Ok(());
    };

    let target = targets.read().await.get(id).cloned();
    let Some(target) = target else {
        writer
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n")
            .await?;
        return Ok(());
    };

    match target {
        ProxyTarget::Remote {
            url,
            user_agent,
            client_name,
            mime_type,
        } => {
            let total_opt = extract_clen_from_url(&url);
            let (req_start, req_end_opt) = parse_requested_range(range_header.as_deref());
            let start = match total_opt {
                Some(t) if t > 0 => req_start.min(t - 1),
                _ => req_start,
            };
            let end_opt = match (req_end_opt, total_opt) {
                (Some(e), Some(t)) if t > 0 => Some(e.min(t - 1)),
                (Some(e), _) => Some(e),
                (None, Some(t)) if t > 0 => Some(t - 1),
                (None, _) => None,
            };
            let ct_clean = clean_media_mime(&mime_type);

            // Fast path for HEAD requests (instant metadata without downloading audio bytes).
            if method == "HEAD" {
                let head = if let Some(total) = total_opt {
                    if range_header.is_some() {
                        let e = end_opt.unwrap_or(total.saturating_sub(1));
                        let len = e.saturating_sub(start).saturating_add(1);
                        format!(
                            "HTTP/1.1 206 Partial Content\r\nContent-Type: {ct_clean}\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {start}-{e}/{total}\r\nContent-Length: {len}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n"
                        )
                    } else {
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: {ct_clean}\r\nAccept-Ranges: bytes\r\nContent-Length: {total}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n"
                        )
                    }
                } else {
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: {ct_clean}\r\nAccept-Ranges: bytes\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n"
                    )
                };
                writer.write_all(head.as_bytes()).await?;
                let _ = writer.flush().await;
                return Ok(());
            }

            // First chunk validates upstream availability before writing HTTP response headers.
            let first_chunk_end = match end_opt {
                Some(e) => (start + PROXY_CHUNK_SIZE - 1).min(e),
                None => start + PROXY_CHUNK_SIZE - 1,
            };

            let first_resp = fetch_range_with_fallback(
                &http,
                &url,
                &user_agent,
                &client_name,
                start,
                Some(first_chunk_end),
                Duration::from_secs(15),
            )
            .await;

            let resp = match first_resp {
                Ok(r) => r,
                Err(e) => {
                    if !is_bg {
                        *last_status.write().await = Some(format!("upstream error: {e}"));
                    }
                    let body = format!("upstream error: {e}");
                    let head = format!(
                        "HTTP/1.1 502 Bad Gateway\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = writer.write_all(head.as_bytes()).await;
                    let _ = writer.write_all(body.as_bytes()).await;
                    return Ok(());
                }
            };

            let status = resp.status().as_u16();
            let ct_raw = resp
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .unwrap_or(&ct_clean)
                .to_string();
            let ct = clean_media_mime(&ct_raw);
            let upstream_cl = resp
                .headers()
                .get("content-length")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok());

            if !(200..=299).contains(&status) || ct.starts_with("text/") {
                if !is_bg {
                    *last_status.write().await = Some(format!(
                        "HTTP {status} ct={ct} raw_ct={ct_raw} range={} cl={}",
                        range_header.as_deref().unwrap_or("none"),
                        upstream_cl.map(|n| n.to_string()).unwrap_or_else(|| "?".into())
                    ));
                }
                let err_body = resp.bytes().await.unwrap_or_default();
                let out_status = if (200..=299).contains(&status) { 502 } else { status };
                let head = format!(
                    "HTTP/1.1 {out_status} Error\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n",
                    err_body.len()
                );
                let _ = writer.write_all(head.as_bytes()).await;
                let _ = writer.write_all(&err_body).await;
                return Ok(());
            }

            // Determine whether the upstream already returned the full file (plain GET fallback).
            let full_from_plain = total_opt.is_some_and(|t| upstream_cl.is_some_and(|cl| cl >= t))
                && start == 0;

            let (out_status, out_reason, cr_line, len_line) = if let Some(total) = total_opt {
                if range_header.is_some() {
                    let e = end_opt.unwrap_or(total.saturating_sub(1));
                    let len = e.saturating_sub(start).saturating_add(1);
                    (
                        206u16,
                        "Partial Content",
                        format!("Content-Range: bytes {start}-{e}/{total}\r\n"),
                        format!("Content-Length: {len}\r\n"),
                    )
                } else {
                    (
                        200u16,
                        "OK",
                        String::new(),
                        format!("Content-Length: {total}\r\n"),
                    )
                }
            } else if full_from_plain {
                (
                    200u16,
                    "OK",
                    String::new(),
                    upstream_cl
                        .map(|n| format!("Content-Length: {n}\r\n"))
                        .unwrap_or_default(),
                )
            } else if let Some(e) = req_end_opt {
                let len = e.saturating_sub(start).saturating_add(1);
                (
                    206u16,
                    "Partial Content",
                    format!("Content-Range: bytes {start}-{e}/*\r\n"),
                    format!("Content-Length: {len}\r\n"),
                )
            } else {
                (200u16, "OK", String::new(), String::new())
            };

            if !is_bg {
                *last_status.write().await = Some(format!(
                    "HTTP {out_status} ct={ct} range={}",
                    range_header.as_deref().unwrap_or("none")
                ));
            }

            let head = format!(
                "HTTP/1.1 {out_status} {out_reason}\r\nContent-Type: {ct}\r\nAccept-Ranges: bytes\r\n{cr_line}{len_line}Access-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n"
            );
            if writer.write_all(head.as_bytes()).await.is_err() {
                return Ok(());
            }

            // Stream the first chunk directly to the player.
            let mut resp = resp;
            let mut cursor = start;
            let target_end_opt = end_opt;
            while let Ok(Some(chunk)) = resp.chunk().await {
                if chunk.is_empty() {
                    continue;
                }
                let to_write = if let Some(e) = target_end_opt {
                    let rem = e.saturating_add(1).saturating_sub(cursor) as usize;
                    if rem == 0 {
                        break;
                    }
                    &chunk[..chunk.len().min(rem)]
                } else {
                    &chunk[..]
                };
                if writer.write_all(to_write).await.is_err() {
                    // Client disconnected (seeked or skipped) — stop cleanly!
                    return Ok(());
                }
                cursor += to_write.len() as u64;
                if target_end_opt.is_some_and(|e| cursor > e) {
                    let _ = writer.flush().await;
                    return Ok(());
                }
            }

            // Seamlessly keep piping subsequent 1 MiB chunks over this SAME HTTP response
            // until the entire requested range (or EOF) is delivered.
            if !full_from_plain {
                while target_end_opt.is_none_or(|e| cursor <= e) {
                    let next_end = match target_end_opt {
                        Some(e) => (cursor + PROXY_CHUNK_SIZE - 1).min(e),
                        None => cursor + PROXY_CHUNK_SIZE - 1,
                    };
                    let mut fetched: Option<reqwest::Response> = None;
                    for attempt in 0..MAX_CHUNK_RETRIES {
                        match fetch_range_with_fallback(
                            &http,
                            &url,
                            &user_agent,
                            &client_name,
                            cursor,
                            Some(next_end),
                            Duration::from_secs(20),
                        )
                        .await
                        {
                            Ok(r) if (200..=299).contains(&r.status().as_u16()) => {
                                let c = r
                                    .headers()
                                    .get("content-type")
                                    .and_then(|v| v.to_str().ok())
                                    .unwrap_or("")
                                    .to_lowercase();
                                if !c.starts_with("text/") {
                                    fetched = Some(r);
                                    break;
                                }
                                if !is_bg {
                                    *last_status.write().await = Some(format!("mid-stream ct={c} at {cursor}"));
                                }
                                break;
                            }
                            Ok(r) => {
                                let s = r.status().as_u16();
                                if s == 416 {
                                    let _ = writer.flush().await;
                                    return Ok(());
                                }
                                if !is_bg {
                                    *last_status.write().await = Some(format!("HTTP {s} mid-stream at {cursor}"));
                                }
                                if s == 403 {
                                    break;
                                }
                            }
                            Err(e) => {
                                if !is_bg {
                                    *last_status.write().await = Some(format!("mid-stream err at {cursor}: {e}"));
                                }
                            }
                        }
                        if attempt + 1 < MAX_CHUNK_RETRIES {
                            tokio::time::sleep(Duration::from_millis(200 * (attempt as u64 + 1))).await;
                        }
                    }

                    let Some(mut next_resp) = fetched else {
                        break;
                    };
                    let before = cursor;
                    while let Ok(Some(chunk)) = next_resp.chunk().await {
                        if chunk.is_empty() {
                            continue;
                        }
                        let to_write = if let Some(e) = target_end_opt {
                            let rem = e.saturating_add(1).saturating_sub(cursor) as usize;
                            if rem == 0 {
                                break;
                            }
                            &chunk[..chunk.len().min(rem)]
                        } else {
                            &chunk[..]
                        };
                        if writer.write_all(to_write).await.is_err() {
                            return Ok(());
                        }
                        cursor += to_write.len() as u64;
                        if target_end_opt.is_some_and(|e| cursor > e) {
                            break;
                        }
                    }
                    // Stop if upstream returned 0 new bytes (EOF).
                    if cursor == before {
                        break;
                    }
                }
            }
        }
        ProxyTarget::Local { path, mime_type } => {
            let ct = clean_media_mime(&mime_type);
            let mut file = tokio::fs::File::open(&path).await?;
            let total = file.metadata().await?.len();
            let (start, end, is_partial) = parse_range(range_header.as_deref(), total);
            let length = end.saturating_sub(start).saturating_add(1);

            let head = if is_partial {
                format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Type: {ct}\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {start}-{end}/{total}\r\nContent-Length: {length}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n"
                )
            } else {
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {ct}\r\nAccept-Ranges: bytes\r\nContent-Length: {total}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n"
                )
            };
            writer.write_all(head.as_bytes()).await?;

            if method != "HEAD" {
                file.seek(std::io::SeekFrom::Start(start)).await?;
                let mut remaining = length;
                let mut chunk = vec![0u8; 64 * 1024];
                while remaining > 0 {
                    let to_read = remaining.min(chunk.len() as u64) as usize;
                    let n = file.read(&mut chunk[..to_read]).await?;
                    if n == 0 {
                        break;
                    }
                    if writer.write_all(&chunk[..n]).await.is_err() {
                        break;
                    }
                    remaining -= n as u64;
                }
            }
        }
    }

    let _ = writer.flush().await;
    Ok(())
}

fn parse_requested_range(header: Option<&str>) -> (u64, Option<u64>) {
    let Some(spec) = header.and_then(|h| h.strip_prefix("bytes=")) else {
        return (0, None);
    };
    let (s, e) = spec.split_once('-').unwrap_or((spec, ""));
    let start = s.trim().parse::<u64>().unwrap_or(0);
    let end = e.trim().parse::<u64>().ok();
    (start, end)
}

fn parse_range(header: Option<&str>, total: u64) -> (u64, u64, bool) {
    if total == 0 {
        return (0, 0, false);
    }
    let Some(h) = header else {
        return (0, total - 1, false);
    };
    let Some(spec) = h.strip_prefix("bytes=") else {
        return (0, total - 1, false);
    };
    let (s, e) = spec.split_once('-').unwrap_or((spec, ""));
    let start = s.trim().parse::<u64>().unwrap_or(0).min(total - 1);
    let end = if e.trim().is_empty() {
        total - 1
    } else {
        e.trim().parse::<u64>().unwrap_or(total - 1).min(total - 1)
    };
    if end < start {
        (0, total - 1, false)
    } else {
        (start, end, true)
    }
}
