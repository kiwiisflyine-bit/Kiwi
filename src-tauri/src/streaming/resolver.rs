use std::collections::HashMap;
use std::time::{Duration, Instant};

use thiserror::Error;
use tokio::sync::RwLock;

use crate::innertube::{InnerTubeClient, PlayerRequestOptions, YouTubeClient};
use crate::streaming::cipher::PlayerJsHelper;
use crate::streaming::format_selector::{
    parse_formats, select_audio_candidates, select_download_format,
};
use crate::streaming::potoken::PoTokenCache;

#[derive(Debug, Error)]
pub enum StreamError {
    #[error("Stream unplayable: {0}")]
    Unplayable(String),
    #[error("No streams available for this track")]
    NoStreams,
    #[error("All fallback clients failed: {0}")]
    AllClientsFailed(String),
}

#[derive(Debug, Clone)]
pub struct ResolvedStream {
    pub video_id: String,
    pub stream_url: String,
    pub user_agent: String,
    pub mime_type: String,
    pub itag: i64,
    pub bitrate: i64,
    pub client_name: String,
    pub title: Option<String>,
    pub author: Option<String>,
    pub duration_seconds: Option<u64>,
    pub used_potoken: bool,
    pub expires_at: Instant,
}

/// Caches resolved remote stream URLs and clears them on account/country change or 403.
pub struct StreamCache {
    map: RwLock<HashMap<String, ResolvedStream>>,
}

impl StreamCache {
    pub fn new() -> Self {
        Self {
            map: RwLock::new(HashMap::new()),
        }
    }

    pub async fn get(&self, video_id: &str, key_suffix: &str) -> Option<ResolvedStream> {
        let key = format!("{video_id}:{key_suffix}");
        let guard = self.map.read().await;
        guard.get(&key).and_then(|s| {
            // Keep a 2-minute safety margin before expiry.
            if Instant::now() + Duration::from_secs(120) < s.expires_at {
                Some(s.clone())
            } else {
                None
            }
        })
    }

    pub async fn insert(&self, key_suffix: &str, stream: ResolvedStream) {
        let key = format!("{}:{key_suffix}", stream.video_id);
        self.map.write().await.insert(key, stream);
    }

    pub async fn clear(&self) {
        self.map.write().await.clear();
    }
}

impl Default for StreamCache {
    fn default() -> Self {
        Self::new()
    }
}

struct FallbackEntry {
    client: YouTubeClient,
    skip_validation: bool,
}

/// Client fallback chains mirroring Nugget's `ClientFallbackChain.swift`.
fn build_fallback_chain(prefer_aac256: bool) -> Vec<FallbackEntry> {
    let direct = vec![
        FallbackEntry {
            client: YouTubeClient::vision_os(),
            skip_validation: false,
        },
        FallbackEntry {
            client: YouTubeClient::android_vr_1_65_10(),
            skip_validation: false,
        },
        FallbackEntry {
            client: YouTubeClient::android_vr_1_61_48(),
            skip_validation: false,
        },
        FallbackEntry {
            client: YouTubeClient::android_vr_1_43_32(),
            skip_validation: false,
        },
        FallbackEntry {
            client: YouTubeClient::tv_html5_simply_embedded(),
            skip_validation: false,
        },
        FallbackEntry {
            client: YouTubeClient::ios(),
            skip_validation: true,
        },
        FallbackEntry {
            client: YouTubeClient::tv_html5(),
            skip_validation: false,
        },
        FallbackEntry {
            client: YouTubeClient::mobile_android(),
            skip_validation: false,
        },
    ];

    if prefer_aac256 {
        let mut chain = vec![
            FallbackEntry {
                client: YouTubeClient::web_music(),
                skip_validation: false,
            },
            FallbackEntry {
                client: YouTubeClient::web_remix(),
                skip_validation: false,
            },
        ];
        chain.extend(direct);
        chain.push(FallbackEntry {
            client: YouTubeClient::web(),
            skip_validation: true,
        });
        chain
    } else {
        let mut chain = direct;
        chain.push(FallbackEntry {
            client: YouTubeClient::web_remix(),
            skip_validation: false,
        });
        chain.push(FallbackEntry {
            client: YouTubeClient::web(),
            skip_validation: true,
        });
        chain
    }
}

pub struct StreamResolver;

impl StreamResolver {
    #[allow(clippy::too_many_arguments)]
    pub async fn resolve(
        video_id: &str,
        stream_client: &InnerTubeClient,
        po_cache: &PoTokenCache,
        player_js: &PlayerJsHelper,
        stream_cache: &StreamCache,
        external_pot_url: Option<&str>,
        audio_quality: &str,
        for_download: bool,
        prefer_aac256: bool,
    ) -> Result<ResolvedStream, StreamError> {
        let cache_key = if for_download {
            format!("dl:{audio_quality}")
        } else {
            format!("play:{audio_quality}")
        };
        if let Some(cached) = stream_cache.get(video_id, &cache_key).await {
            return Ok(cached);
        }

        // Look up cached PoToken (or query external bgutil server if configured).
        let mut po_result = po_cache.get(video_id).await;
        if po_result.is_none() {
            if let Some(ext_url) = external_pot_url.filter(|s| !s.trim().is_empty()) {
                po_result = po_cache
                    .fetch_from_external(stream_client.http(), ext_url, video_id)
                    .await;
            }
        }
        let session_pot = po_cache.get_session_token().await;
        let sts = player_js.signature_timestamp(stream_client.http()).await;

        let chain = build_fallback_chain(prefer_aac256);
        let mut errors = Vec::new();

        for entry in chain {
            let client = &entry.client;
            let player_pot = if client.use_web_po_tokens {
                po_result
                    .as_ref()
                    .map(|p| p.player_request_po_token.clone())
                    .or_else(|| session_pot.clone())
            } else {
                None
            };
            let stream_pot = if client.use_web_po_tokens {
                po_result
                    .as_ref()
                    .map(|p| p.streaming_data_po_token.clone())
                    .or_else(|| session_pot.clone())
            } else {
                None
            };
            let req_sts = if client.use_signature_timestamp {
                sts
            } else {
                None
            };

            let options = PlayerRequestOptions {
                signature_timestamp: req_sts,
                po_token: player_pot,
            };

            let response = match stream_client.player(video_id, None, client, &options).await {
                Ok(r) => r,
                Err(e) => {
                    errors.push(format!("{}: {e}", client.client_name));
                    continue;
                }
            };

            let status = response
                .pointer("/playabilityStatus/status")
                .and_then(|s| s.as_str())
                .unwrap_or("");
            let reason = response
                .pointer("/playabilityStatus/reason")
                .and_then(|s| s.as_str())
                .unwrap_or("Unknown");
            let streaming_data = match response.get("streamingData") {
                Some(sd) => sd,
                None => {
                    errors.push(format!("{}: no streamingData ({status}: {reason})", client.client_name));
                    continue;
                }
            };

            let formats = parse_formats(streaming_data);
            if status != "OK" && !client.skip_player_response_validation && formats.is_empty() {
                errors.push(format!("{}: unplayable ({reason})", client.client_name));
                continue;
            }

            let video_details = response.get("videoDetails");
            let title = video_details
                .and_then(|v| v.get("title"))
                .and_then(|t| t.as_str())
                .map(String::from);
            let author = video_details
                .and_then(|v| v.get("author"))
                .and_then(|t| t.as_str())
                .map(String::from);
            let duration_seconds = video_details
                .and_then(|v| v.get("lengthSeconds"))
                .and_then(|t| t.as_str())
                .and_then(|s| s.parse::<u64>().ok());
            let expires_secs = streaming_data
                .get("expiresInSeconds")
                .and_then(|e| e.as_str())
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(21_000);

            let picked = if for_download {
                select_download_format(&formats, audio_quality)
            } else {
                select_audio_candidates(&formats, audio_quality)
                    .into_iter()
                    .next()
            };

            let Some(format) = picked else {
                // Playback fallback: HLS manifest (e.g. IOS client SABR-only responses).
                if !for_download {
                    if let Some(hls) = streaming_data
                        .get("hlsManifestUrl")
                        .and_then(|u| u.as_str())
                        .filter(|s| !s.is_empty())
                    {
                        let resolved = ResolvedStream {
                            video_id: video_id.to_string(),
                            stream_url: hls.to_string(),
                            user_agent: client.user_agent.to_string(),
                            mime_type: "application/x-mpegURL".to_string(),
                            itag: 0,
                            bitrate: 128_000,
                            client_name: client.client_name.to_string(),
                            title,
                            author,
                            duration_seconds,
                            used_potoken: false,
                            expires_at: Instant::now() + Duration::from_secs(expires_secs),
                        };
                        stream_cache.insert(&cache_key, resolved.clone()).await;
                        return Ok(resolved);
                    }
                }
                errors.push(format!("{}: no direct audio format", client.client_name));
                continue;
            };

            let mut final_url = format.url.clone().unwrap_or_default();
            let mut used_pot = false;
            if let Some(pot) = &stream_pot {
                if client.use_web_po_tokens && !final_url.contains("pot=") {
                    final_url = append_po_token(&final_url, pot);
                    used_pot = true;
                }
            }

            if !entry.skip_validation {
                let valid = validate_stream_range(
                    stream_client.http(),
                    &final_url,
                    client.user_agent,
                    po_cache,
                )
                .await;
                if !valid {
                    errors.push(format!("{}: range check rejected (403/timeout)", client.client_name));
                    continue;
                }
            }

            let resolved = ResolvedStream {
                video_id: video_id.to_string(),
                stream_url: final_url,
                user_agent: client.user_agent.to_string(),
                mime_type: format.mime_type,
                itag: format.itag,
                bitrate: format.bitrate,
                client_name: client.client_name.to_string(),
                title,
                author,
                duration_seconds,
                used_potoken: used_pot,
                expires_at: Instant::now() + Duration::from_secs(expires_secs),
            };
            stream_cache.insert(&cache_key, resolved.clone()).await;
            return Ok(resolved);
        }

        Err(StreamError::AllClientsFailed(errors.join(" | ")))
    }
}

fn append_po_token(url: &str, pot: &str) -> String {
    let encoded: String = url::form_urlencoded::byte_serialize(pot.as_bytes()).collect();
    if url.contains('?') {
        format!("{url}&pot={encoded}")
    } else {
        format!("{url}?pot={encoded}")
    }
}

/// 1 KiB Range GET validation matching Nugget's `StreamResolver.validateStream`.
async fn validate_stream_range(
    http: &reqwest::Client,
    url: &str,
    user_agent: &str,
    po_cache: &PoTokenCache,
) -> bool {
    let resp = http
        .get(url)
        .timeout(Duration::from_secs(5))
        .header("Range", "bytes=0-1023")
        .header("User-Agent", user_agent)
        .send()
        .await;

    match resp {
        Ok(r) => {
            let status = r.status().as_u16();
            if status == 403 {
                po_cache.invalidate_all().await;
                return false;
            }
            (200..=299).contains(&status)
        }
        Err(_) => false,
    }
}
