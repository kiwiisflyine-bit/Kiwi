use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioFormat {
    pub itag: i64,
    pub url: Option<String>,
    pub signature_cipher: Option<String>,
    pub mime_type: String,
    pub bitrate: i64,
    pub audio_quality: String,
    pub audio_channels: i64,
    pub content_length: Option<u64>,
    pub width: Option<i64>,
}

impl AudioFormat {
    pub fn is_audio_only(&self) -> bool {
        self.mime_type.to_lowercase().starts_with("audio/") && self.width.is_none()
    }

    pub fn is_aac(&self) -> bool {
        let m = self.mime_type.to_lowercase();
        m.contains("audio/mp4") || m.contains("mp4a") || m.contains("aac")
    }

    pub fn is_opus(&self) -> bool {
        self.mime_type.to_lowercase().contains("opus")
    }

    pub fn has_direct_url(&self) -> bool {
        self.url.as_ref().is_some_and(|u| !u.is_empty())
    }

    pub fn quality_rank(&self) -> i64 {
        match self.audio_quality.as_str() {
            "AUDIO_QUALITY_HIGH" => 3,
            "AUDIO_QUALITY_MEDIUM" => 2,
            "AUDIO_QUALITY_LOW" => 1,
            _ => 0,
        }
    }

    pub fn score(&self) -> i64 {
        let q = self.quality_rank() * 10_000;
        let ch = self.audio_channels.max(2) * 1_000;
        let codec = if self.is_opus() {
            200
        } else if self.is_aac() {
            100
        } else {
            0
        };
        let br = self.bitrate / 1000;
        q + ch + codec + br
    }
}

pub fn parse_formats(streaming_data: &Value) -> Vec<AudioFormat> {
    let mut out = Vec::new();
    for key in ["formats", "adaptiveFormats"] {
        if let Some(arr) = streaming_data.get(key).and_then(|v| v.as_array()) {
            for f in arr {
                let itag = f.get("itag").and_then(|v| v.as_i64()).unwrap_or(0);
                let url = f.get("url").and_then(|v| v.as_str()).map(String::from);
                let signature_cipher = f
                    .get("signatureCipher")
                    .or_else(|| f.get("cipher"))
                    .and_then(|v| v.as_str())
                    .map(String::from);
                let mime_type = f
                    .get("mimeType")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let bitrate = f.get("bitrate").and_then(|v| v.as_i64()).unwrap_or(0);
                let audio_quality = f
                    .get("audioQuality")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let audio_channels = f
                    .get("audioChannels")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                let content_length = f
                    .get("contentLength")
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.parse::<u64>().ok());
                let width = f.get("width").and_then(|v| v.as_i64());

                out.push(AudioFormat {
                    itag,
                    url,
                    signature_cipher,
                    mime_type,
                    bitrate,
                    audio_quality,
                    audio_channels,
                    content_length,
                    width,
                });
            }
        }
    }
    out
}

/// Orders candidate playback formats mirroring Nugget's `FormatSelector.swift`.
/// Prioritizes direct URLs (since they avoid cipher failures) and respects quality preference.
pub fn select_audio_candidates(formats: &[AudioFormat], preference: &str) -> Vec<AudioFormat> {
    let mut audio_only: Vec<AudioFormat> = formats
        .iter()
        .filter(|f| f.is_audio_only() && f.has_direct_url())
        .cloned()
        .collect();

    // Always append muxed MP4/H.264+AAC (e.g. itag 18) as a fallback — Android/iOS `<audio>`
    // handles progressive MP4 reliably even when adaptive audio formats are restricted.
    let mut muxed_mp4: Vec<AudioFormat> = formats
        .iter()
        .filter(|f| {
            !f.is_audio_only()
                && f.audio_channels > 0
                && f.has_direct_url()
                && f.mime_type.to_lowercase().contains("mp4")
        })
        .cloned()
        .collect();
    muxed_mp4.sort_by_key(|f| f.bitrate);

    if audio_only.is_empty() {
        audio_only = formats
            .iter()
            .filter(|f| f.audio_channels > 0 && f.has_direct_url())
            .cloned()
            .collect();
    }

    match preference {
        "aac256" => {
            audio_only.sort_by(|a, b| {
                let a141 = (a.itag == 141) as i64;
                let b141 = (b.itag == 141) as i64;
                b141.cmp(&a141)
                    .then_with(|| (b.is_aac() as i64).cmp(&(a.is_aac() as i64)))
                    .then_with(|| b.bitrate.cmp(&a.bitrate))
            });
        }
        "low" => {
            audio_only.sort_by(|a, b| {
                let a_low = (a.quality_rank() == 1) as i64;
                let b_low = (b.quality_rank() == 1) as i64;
                b_low.cmp(&a_low).then_with(|| a.bitrate.cmp(&b.bitrate))
            });
        }
        "medium" => {
            audio_only.sort_by(|a, b| {
                let a_med = (a.quality_rank() == 2) as i64;
                let b_med = (b.quality_rank() == 2) as i64;
                b_med.cmp(&a_med).then_with(|| b.score().cmp(&a.score()))
            });
        }
        _ => {
            // Strongly prefer AAC/M4A (itag 140/141) for universal Android WebView & iOS WKWebView playback.
            audio_only.sort_by(|a, b| {
                let a_score = a.score() + if a.is_aac() { 50_000 } else { 0 };
                let b_score = b.score() + if b.is_aac() { 50_000 } else { 0 };
                b_score.cmp(&a_score)
            });
        }
    }

    for m in muxed_mp4 {
        if !audio_only.iter().any(|x| x.itag == m.itag) {
            audio_only.push(m);
        }
    }
    audio_only
}

/// Picks the best format for offline downloads (prefers AAC/M4A for iOS/Android compatibility).
pub fn select_download_format(formats: &[AudioFormat], quality: &str) -> Option<AudioFormat> {
    let mut candidates: Vec<AudioFormat> = formats
        .iter()
        .filter(|f| f.is_audio_only() && f.has_direct_url())
        .cloned()
        .collect();
    if candidates.is_empty() {
        candidates = formats
            .iter()
            .filter(|f| f.audio_channels > 0 && f.has_direct_url())
            .cloned()
            .collect();
    }
    if candidates.is_empty() {
        return None;
    }

    let aac: Vec<AudioFormat> = candidates.iter().filter(|f| f.is_aac()).cloned().collect();
    let pool = if !aac.is_empty() { aac } else { candidates };

    match quality {
        "aac256" => {
            if let Some(f141) = pool.iter().find(|f| f.itag == 141) {
                return Some(f141.clone());
            }
            pool.into_iter().max_by_key(|f| f.bitrate)
        }
        "standard" => {
            let capped: Vec<AudioFormat> = pool
                .iter()
                .filter(|f| f.bitrate <= 128_000)
                .cloned()
                .collect();
            let chosen = if capped.is_empty() { pool } else { capped };
            chosen.into_iter().min_by_key(|f| f.bitrate)
        }
        _ => pool.into_iter().max_by_key(|f| f.score()),
    }
}
