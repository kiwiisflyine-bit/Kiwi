use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, Result};
use tokio::io::AsyncWriteExt;

use crate::db::Database;
use crate::models::DownloadEntry;
use crate::streaming::ResolvedStream;

const CHUNK_SIZE: u64 = 1024 * 1024; // 1 MiB chunks avoid throttling & body decode drops.
const MAX_CHUNK_RETRIES: u32 = 3;

pub struct DownloadManager {
    dir: PathBuf,
}

impl DownloadManager {
    pub fn new(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        Self { dir }
    }

    #[allow(dead_code)]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn extension_for_mime(mime: &str) -> &'static str {
        let m = mime.to_lowercase();
        if m.contains("webm") || m.contains("opus") {
            "webm"
        } else if m.contains("mp4") || m.contains("m4a") || m.contains("aac") {
            "m4a"
        } else if m.contains("mpeg") || m.contains("mp3") {
            "mp3"
        } else {
            "m4a"
        }
    }

    fn sanitize_filename(name: &str) -> String {
        let cleaned: String = name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        cleaned.chars().take(64).collect()
    }

    fn parse_total_from_content_range(header: &str) -> Option<u64> {
        let (_, total_part) = header.split_once('/')?;
        total_part.trim().parse::<u64>().ok()
    }

    pub async fn download_stream(
        &self,
        http: &reqwest::Client,
        stream: &ResolvedStream,
        title: &str,
        artist: &str,
        album: Option<String>,
        thumbnail_url: Option<String>,
        db: &Database,
    ) -> Result<DownloadEntry> {
        std::fs::create_dir_all(&self.dir)?;
        let ext = Self::extension_for_mime(&stream.mime_type);
        let safe_id = Self::sanitize_filename(&stream.video_id);
        let final_path = self.dir.join(format!("{safe_id}.{ext}"));
        let part_path = self.dir.join(format!("{safe_id}.{ext}.part"));

        let mut file = tokio::fs::File::create(&part_path).await?;
        let mut offset: u64 = 0;
        let mut total_size: Option<u64> = None;

        loop {
            let end = match total_size {
                Some(t) => (offset + CHUNK_SIZE - 1).min(t.saturating_sub(1)),
                None => offset + CHUNK_SIZE - 1,
            };
            let range_hdr = format!("bytes={offset}-{end}");

            let mut chunk_bytes: Option<Vec<u8>> = None;
            let mut last_err: Option<String> = None;

            for attempt in 0..MAX_CHUNK_RETRIES {
                let res = http
                    .get(&stream.stream_url)
                    .timeout(Duration::from_secs(25))
                    .header("User-Agent", &stream.user_agent)
                    .header("Accept-Encoding", "identity")
                    .header("Range", &range_hdr)
                    .send()
                    .await;

                match res {
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        let ct = resp
                            .headers()
                            .get("content-type")
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or("")
                            .to_lowercase();

                        if status == 416 && offset > 0 {
                            // Reached exact end of file.
                            total_size = Some(offset);
                            chunk_bytes = Some(Vec::new());
                            break;
                        }
                        if !(200..=299).contains(&status) {
                            last_err = Some(format!("HTTP {status}"));
                            if status == 403 {
                                // Don't retry 403 on the same URL — caller should try next client.
                                let _ = tokio::fs::remove_file(&part_path).await;
                                return Err(anyhow!(
                                    "Download HTTP 403 ({} itag={})",
                                    stream.client_name,
                                    stream.itag
                                ));
                            }
                        } else if ct.starts_with("text/") {
                            let _ = tokio::fs::remove_file(&part_path).await;
                            return Err(anyhow!("Upstream returned non-media content-type: {ct}"));
                        } else {
                            if total_size.is_none() {
                                if let Some(cr) = resp
                                    .headers()
                                    .get("content-range")
                                    .and_then(|v| v.to_str().ok())
                                {
                                    total_size = Self::parse_total_from_content_range(cr);
                                } else if status == 200 {
                                    total_size = resp.content_length();
                                }
                            }

                            match resp.bytes().await {
                                Ok(b) => {
                                    // If server ignored Range and returned 200 with full body, mark complete.
                                    if status == 200 && offset == 0 {
                                        total_size = Some(b.len() as u64);
                                    }
                                    chunk_bytes = Some(b.to_vec());
                                    break;
                                }
                                Err(e) => {
                                    last_err = Some(format!("read chunk failed: {e}"));
                                }
                            }
                        }
                    }
                    Err(e) => {
                        last_err = Some(format!("request failed: {e}"));
                    }
                }

                if attempt + 1 < MAX_CHUNK_RETRIES {
                    tokio::time::sleep(Duration::from_millis(300 * (attempt as u64 + 1))).await;
                }
            }

            let Some(bytes) = chunk_bytes else {
                let _ = tokio::fs::remove_file(&part_path).await;
                return Err(anyhow!(
                    "Download failed at byte {offset}: {}",
                    last_err.unwrap_or_else(|| "unknown error".into())
                ));
            };

            if bytes.is_empty() {
                break;
            }
            file.write_all(&bytes).await?;
            offset += bytes.len() as u64;

            if let Some(t) = total_size {
                if offset >= t {
                    break;
                }
            }
        }

        file.flush().await?;
        drop(file);

        if offset < 1024 {
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(anyhow!("Downloaded file too small ({offset} bytes)"));
        }

        tokio::fs::rename(&part_path, &final_path).await?;

        let created_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);

        let entry = DownloadEntry {
            video_id: stream.video_id.clone(),
            title: title.to_string(),
            artist: artist.to_string(),
            album,
            thumbnail_url,
            duration_seconds: stream.duration_seconds,
            file_path: final_path.to_string_lossy().to_string(),
            mime_type: stream.mime_type.clone(),
            file_size: offset,
            itag: stream.itag,
            bitrate: stream.bitrate,
            created_at,
        };
        db.save_download(&entry)?;
        Ok(entry)
    }

    pub fn remove_file(path: &str) {
        let p = Path::new(path);
        if p.exists() {
            let _ = std::fs::remove_file(p);
        }
    }
}
