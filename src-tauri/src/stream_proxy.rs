use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncSeekExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::RwLock;

#[derive(Clone)]
pub enum ProxyTarget {
    Remote {
        url: String,
        user_agent: String,
        mime_type: String,
    },
    Local {
        path: PathBuf,
        mime_type: String,
    },
}

/// Tiny loopback HTTP Range proxy (`127.0.0.1:0`) so Android WebView and iOS WKWebView
/// `<audio>` elements can stream:
///   1) Remote YouTube `googlevideo.com` URLs with the exact resolving client `User-Agent` (no CORS/403!)
///   2) Local downloaded files with full HTTP `Range` seeking support.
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
        let http = reqwest::Client::builder().build()?;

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
                                *st.write().await = Some(format!("proxy error: {e}"));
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
    // Strip `; codecs="..."` so Android WebView MediaPlayer accepts the stream cleanly.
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
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == "t" && v == expected_token {
                token_ok = true;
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
            mime_type,
        } => {
            // If Android/iOS asks for a huge unbounded range like `bytes=0-3868497`,
            // some googlevideo CDN edges return HTTP 403. Try exact range first, and if
            // rejected with 403, automatically retry capped to a 1 MiB chunk so playback flows!
            let requested_range = range_header
                .clone()
                .unwrap_or_else(|| "bytes=0-".to_string());

            let first_resp = http
                .get(&url)
                .header("User-Agent", &user_agent)
                .header("Accept-Encoding", "identity")
                .header("Range", &requested_range)
                .send()
                .await;

            let mut resp = match first_resp {
                Ok(r) => {
                    if r.status().as_u16() == 403 {
                        let start = parse_range_start(&requested_range);
                        let chunk_range = format!("bytes={start}-{}", start + 1_048_575);
                        match http
                            .get(&url)
                            .header("User-Agent", &user_agent)
                            .header("Accept-Encoding", "identity")
                            .header("Range", &chunk_range)
                            .send()
                            .await
                        {
                            Ok(retry_r) => retry_r,
                            Err(_) => r,
                        }
                    } else {
                        r
                    }
                }
                Err(e) => {
                    *last_status.write().await = Some(format!("upstream error: {e}"));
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
            let status = resp.status();
            let reason = status.canonical_reason().unwrap_or("OK");
            let ct_raw = resp
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .unwrap_or(&mime_type)
                .to_string();
            let ct = clean_media_mime(&ct_raw);
            let cl = resp
                .headers()
                .get("content-length")
                .and_then(|v| v.to_str().ok())
                .map(String::from);
            let cr = resp
                .headers()
                .get("content-range")
                .and_then(|v| v.to_str().ok())
                .map(String::from);

            *last_status.write().await = Some(format!(
                "HTTP {} ct={} raw_ct={} range={} cl={}",
                status.as_u16(),
                ct,
                ct_raw,
                range_header.as_deref().unwrap_or("none"),
                cl.as_deref().unwrap_or("?")
            ));

            let mut head = format!(
                "HTTP/1.1 {} {reason}\r\nContent-Type: {ct}\r\nAccept-Ranges: bytes\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n",
                status.as_u16()
            );
            if let Some(len) = cl {
                head.push_str(&format!("Content-Length: {len}\r\n"));
            }
            if let Some(range) = cr {
                head.push_str(&format!("Content-Range: {range}\r\n"));
            }
            head.push_str("\r\n");
            writer.write_all(head.as_bytes()).await?;

            if method != "HEAD" {
                while let Some(chunk) = resp.chunk().await? {
                    if writer.write_all(&chunk).await.is_err() {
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

fn parse_range_start(header: &str) -> u64 {
    header
        .strip_prefix("bytes=")
        .and_then(|s| s.split_once('-'))
        .and_then(|(s, _)| s.trim().parse::<u64>().ok())
        .unwrap_or(0)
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
