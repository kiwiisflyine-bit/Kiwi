use std::time::{Duration, Instant};

use regex::Regex;
use tokio::sync::RwLock;

/// Fetches and caches YouTube's `signatureTimestamp` from `player.js`
/// so web clients (`WEB_REMIX`, `WEB`, `TVHTML5`) receive valid playback responses.
pub struct PlayerJsHelper {
    cached_sts: RwLock<Option<(i64, Instant)>>,
    ttl: Duration,
}

impl PlayerJsHelper {
    pub fn new() -> Self {
        Self {
            cached_sts: RwLock::new(None),
            ttl: Duration::from_secs(6 * 3600),
        }
    }

    pub async fn signature_timestamp(&self, http: &reqwest::Client) -> Option<i64> {
        if let Some((sts, exp)) = *self.cached_sts.read().await {
            if Instant::now() < exp {
                return Some(sts);
            }
        }
        let sts = fetch_signature_timestamp(http).await?;
        *self.cached_sts.write().await = Some((sts, Instant::now() + self.ttl));
        Some(sts)
    }
}

impl Default for PlayerJsHelper {
    fn default() -> Self {
        Self::new()
    }
}

async fn fetch_signature_timestamp(http: &reqwest::Client) -> Option<i64> {
    let iframe_html = http
        .get("https://www.youtube.com/iframe_api")
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
        )
        .timeout(Duration::from_secs(12))
        .send()
        .await
        .ok()?
        .text()
        .await
        .ok()?;

    let hash_re = Regex::new(r"player\\/([0-9a-fA-F]{8})\\/").ok()?;
    let player_hash = hash_re
        .captures(&iframe_html)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())?;

    let js_url = format!(
        "https://www.youtube.com/s/player/{player_hash}/player_ias.vflset/en_US/base.js"
    );
    let player_js = http
        .get(&js_url)
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
        )
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .ok()?
        .text()
        .await
        .ok()?;

    let sts_re = Regex::new(r#"signatureTimestamp["']?\s*[:=]\s*(\d+)"#).ok()?;
    sts_re
        .captures(&player_js)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<i64>().ok())
}
