use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, Result};
use tokio::io::AsyncWriteExt;

use crate::db::Database;
use crate::models::DownloadEntry;
use crate::streaming::resolver::{
    apply_client_headers, build_media_http_client, extract_clen_from_url, with_range_query,
};
use crate::streaming::ResolvedStream;

const CHUNK_SIZE: u64 = 512 * 1024;
const MAX_CHUNK_RETRIES: u32 = 3;

pub struct DownloadManager {
    dir: PathBuf,
    http: reqwest::Client,
}

impl DownloadManager {
    pub fn new(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        Self {
            dir,
            http: build_media_http_client(),
        }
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

    pub async fn download_stream(
        &self,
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

        let clen = extract_clen_from_url(&stream.stream_url);
        let res = self
            .download_chunked_query(stream, &part_path, clen)
            .await;

        let total_written = match res {
            Ok(n) => n,
            Err(chunk_err) => {
                // Fallback: single plain GET without range query or Range header.
                match self.download_plain(stream, &part_path).await {
                    Ok(n) => n,
                    Err(plain_err) => {
                        let _ = tokio::fs::remove_file(&part_path).await;
                        return Err(anyhow!(
                            "{} | plain: {}",
                            chunk_err,
                            plain_err
                        ));
                    }
                }
            }
        };

        if total_written < 1024 {
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(anyhow!("Downloaded file too small ({total_written} bytes)"));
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
            file_size: total_written,
            itag: stream.itag,
            bitrate: stream.bitrate,
            created_at,
        };
        db.save_download(&entry)?;
        Ok(entry)
    }

    async fn download_chunked_query(
        &self,
        stream: &ResolvedStream,
        part_path: &Path,
        total_hint: Option<u64>,
    ) -> Result<u64> {
        let mut file = tokio::fs::File::create(part_path).await?;
        let mut offset: u64 = 0;

        loop {
            let end = match total_hint {
                Some(t) if t > 0 => (offset + CHUNK_SIZE - 1).min(t - 1),
                _ => offset + CHUNK_SIZE - 1,
            };
            let ranged_url = with_range_query(&stream.stream_url, offset, Some(end));
            let expected_len = end.saturating_sub(offset).saturating_add(1);

            let mut chunk_bytes: Option<Vec<u8>> = None;
            let mut last_err = String::new();

            for attempt in 0..MAX_CHUNK_RETRIES {
                let req = apply_client_headers(
                    self.http
                        .get(&ranged_url)
                        .timeout(Duration::from_secs(20)),
                    &stream.user_agent,
                    &stream.client_name,
                );

                match req.send().await {
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        let ct = resp
                            .headers()
                            .get("content-type")
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or("")
                            .to_lowercase();

                        if status == 416 && offset > 0 {
                            chunk_bytes = Some(Vec::new());
                            break;
                        }
                        if status == 403 {
                            return Err(anyhow!(
                                "HTTP 403 ({} itag={})",
                                stream.client_name,
                                stream.itag
                            ));
                        }
                        if !(200..=299).contains(&status) {
                            last_err = format!("HTTP {status}");
                        } else if ct.starts_with("text/") {
                            return Err(anyhow!("non-media content-type: {ct}"));
                        } else {
                            match resp.bytes().await {
                                Ok(b) => {
                                    chunk_bytes = Some(b.to_vec());
                                    break;
                                }
                                Err(e) => {
                                    last_err = format!("chunk body error ({} bytes exp): {e}", expected_len);
                                }
                            }
                        }
                    }
                    Err(e) => {
                        last_err = format!("request error: {e}");
                    }
                }

                if attempt + 1 < MAX_CHUNK_RETRIES {
                    tokio::time::sleep(Duration::from_millis(250 * (attempt as u64 + 1))).await;
                }
            }

            let Some(bytes) = chunk_bytes else {
                return Err(anyhow!(
                    "chunk failed at byte {offset} ({} itag={}): {last_err}",
                    stream.client_name,
                    stream.itag
                ));
            };

            if bytes.is_empty() {
                break;
            }
            let n = bytes.len() as u64;
            file.write_all(&bytes).await?;
            offset += n;

            if let Some(t) = total_hint {
                if offset >= t {
                    break;
                }
            } else if n < expected_len {
                break;
            }
        }

        file.flush().await?;
        Ok(offset)
    }

    async fn download_plain(&self, stream: &ResolvedStream, part_path: &Path) -> Result<u64> {
        let req = apply_client_headers(
            self.http
                .get(&stream.stream_url)
                .timeout(Duration::from_secs(60)),
            &stream.user_agent,
            &stream.client_name,
        );
        let mut resp = req.send().await?;
        let status = resp.status().as_u16();
        let ct = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_lowercase();
        if !(200..=299).contains(&status) {
            return Err(anyhow!("HTTP {status} ({} itag={})", stream.client_name, stream.itag));
        }
        if ct.starts_with("text/") {
            return Err(anyhow!("non-media content-type: {ct}"));
        }

        let mut file = tokio::fs::File::create(part_path).await?;
        let mut total: u64 = 0;
        while let Some(chunk) = resp.chunk().await? {
            file.write_all(&chunk).await?;
            total += chunk.len() as u64;
        }
        file.flush().await?;
        Ok(total)
    }

    pub fn remove_file(path: &str) {
        let p = Path::new(path);
        if p.exists() {
            let _ = std::fs::remove_file(p);
        }
    }
}
