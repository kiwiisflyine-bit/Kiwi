use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::RwLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PoTokenResult {
    pub player_request_po_token: String,
    pub streaming_data_po_token: String,
}

struct CachedToken {
    result: PoTokenResult,
    expires_at: Instant,
}

/// Caches minted PoTokens per videoId (plus a fallback session token)
/// and clears them whenever YouTube rejects a stream with HTTP 403.
pub struct PoTokenCache {
    tokens: RwLock<HashMap<String, CachedToken>>,
    default_ttl: Duration,
    last_player_token: RwLock<Option<(String, Instant)>>,
}

impl PoTokenCache {
    pub fn new() -> Self {
        Self {
            tokens: RwLock::new(HashMap::new()),
            default_ttl: Duration::from_secs(45 * 60),
            last_player_token: RwLock::new(None),
        }
    }

    pub async fn store(&self, video_id: &str, result: PoTokenResult, ttl_secs: Option<u64>) {
        let ttl = ttl_secs
            .map(Duration::from_secs)
            .unwrap_or(self.default_ttl);
        let expires_at = Instant::now() + ttl;
        *self.last_player_token.write().await =
            Some((result.player_request_po_token.clone(), expires_at));
        self.tokens.write().await.insert(
            video_id.to_string(),
            CachedToken { result, expires_at },
        );
    }

    pub async fn get(&self, video_id: &str) -> Option<PoTokenResult> {
        let map = self.tokens.read().await;
        if let Some(entry) = map.get(video_id) {
            if Instant::now() < entry.expires_at {
                return Some(entry.result.clone());
            }
        }
        None
    }

    /// Returns any non-expired session-level player PoToken (useful for web search/browse/player).
    pub async fn get_session_token(&self) -> Option<String> {
        let guard = self.last_player_token.read().await;
        if let Some((tok, exp)) = guard.as_ref() {
            if Instant::now() < *exp {
                return Some(tok.clone());
            }
        }
        None
    }

    /// Clears cached tokens on HTTP 403 rejection so the next attempt re-mints.
    pub async fn invalidate_all(&self) {
        self.tokens.write().await.clear();
        *self.last_player_token.write().await = None;
    }

    /// Optional external PoToken server support (compatible with `bgutil-ytdlp-pot-provider`).
    pub async fn fetch_from_external(
        &self,
        http: &reqwest::Client,
        base_url: &str,
        video_id: &str,
    ) -> Option<PoTokenResult> {
        let url = format!("{}/get_pot", base_url.trim_end_matches('/'));
        let resp = http
            .post(&url)
            .timeout(Duration::from_secs(10))
            .json(&json!({ "content_binding": video_id }))
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let val: serde_json::Value = resp.json().await.ok()?;
        let po_token = val
            .get("poToken")
            .or_else(|| val.get("po_token"))
            .and_then(|v| v.as_str())?;
        let res = PoTokenResult {
            player_request_po_token: po_token.to_string(),
            streaming_data_po_token: po_token.to_string(),
        };
        self.store(video_id, res.clone(), Some(3600)).await;
        Some(res)
    }
}

impl Default for PoTokenCache {
    fn default() -> Self {
        Self::new()
    }
}
