use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, Result};
use futures_util::StreamExt;
use tokio::io::AsyncWriteExt;

use crate::db::Database;
use crate::models::DownloadEntry;
use crate::streaming::ResolvedStream;

pub struct DownloadManager {
    dir: PathBuf,
}

impl DownloadManager {
    pub fn new(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        Self { dir }
    }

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

        let resp = http
            .get(&stream.stream_url)
            .header("User-Agent", &stream.user_agent)
            .send()
            .await?;

        if !resp.status().is_success() {
            return Err(anyhow!("Download HTTP {}", resp.status()));
        }

        let mut file = tokio::fs::File::create(&part_path).await?;
        let mut body = resp.bytes_stream();
        let mut total_bytes = 0u64;

        while let Some(chunk) = body.next().await {
            let bytes = chunk?;
            file.write_all(&bytes).await?;
            total_bytes += bytes.len() as u64;
        }
        file.flush().await?;
        drop(file);

        if total_bytes < 1024 {
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(anyhow!("Downloaded file too small ({total_bytes} bytes)"));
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
            file_size: total_bytes,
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
