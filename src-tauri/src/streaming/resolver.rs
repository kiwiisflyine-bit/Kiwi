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
        youtube_guest_client: &InnerTubeClient,
        po_cache: &PoTokenCache,
        player_js: &PlayerJsHelper,
        stream_cache: &StreamCache,
        external_pot_url: Option<&str>,
        audio_quality: &str,
        for_download: bool,
        prefer_aac256: bool,
        bypass_cache: bool,
        skip_clients: &[String],
    ) -> Result<ResolvedStream, StreamError> {
        let cache_key = if for_download {
            format!("dl:{audio_quality}")
        } else {
            format!("play:{audio_quality}")
        };
        if !bypass_cache {
            if let Some(cached) = stream_cache.get(video_id, &cache_key).await {
                if !skip_clients.iter().any(|c| c == &cached.client_name) {
                    return Ok(cached);
                }
            }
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

        let mut errors = Vec::new();
        let mut timeout_fallback: Option<ResolvedStream> = None;

        // Pass 1: music.youtube.com (uses Premium or Primary cookies if logged in).
        let music_chain = build_fallback_chain(prefer_aac256);
        if let Some(ok) = Self::try_chain(
            video_id,
            stream_client,
            music_chain,
            po_result.as_ref(),
            session_pot.as_deref(),
            sts,
            po_cache,
            audio_quality,
            for_download,
            skip_clients,
            "music",
            &mut timeout_fallback,
            &mut errors,
        )
        .await
        {
            if !for_download {
                stream_cache.insert(&cache_key, ok.clone()).await;
            }
            return Ok(ok);
        }

        // Pass 2: www.youtube.com guest fallback (matches Nugget's youtube fallback chain
        // for tracks playable without YouTube Music login/cookies).
        let yt_chain = vec![
            FallbackEntry {
                client: YouTubeClient::android_vr_1_65_10(),
                skip_validation: false,
            },
            FallbackEntry {
                client: YouTubeClient::vision_os(),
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
                client: YouTubeClient::mobile_android(),
                skip_validation: false,
            },
        ];
        if let Some(ok) = Self::try_chain(
            video_id,
            youtube_guest_client,
            yt_chain,
            po_result.as_ref(),
            session_pot.as_deref(),
            sts,
            po_cache,
            audio_quality,
            for_download,
            skip_clients,
            "yt",
            &mut timeout_fallback,
            &mut errors,
        )
        .await
        {
            if !for_download {
                stream_cache.insert(&cache_key, ok.clone()).await;
            }
            return Ok(ok);
        }

        // Pass 3: only fall back on network TIMEOUT (never on an explicit HTTP 403 rejection!).
        if let Some(fb) = timeout_fallback {
            log::warn!(
                "Falling back to timeout-unvalidated stream for {video_id} ({})",
                fb.client_name
            );
            return Ok(fb);
        }

        Err(StreamError::AllClientsFailed(errors.join(" | ")))
    }

    #[allow(clippy::too_many_arguments)]
    async fn try_chain(
        video_id: &str,
        inner_tube: &InnerTubeClient,
        chain: Vec<FallbackEntry>,
        po_result: Option<&crate::streaming::potoken::PoTokenResult>,
        session_pot: Option<&str>,
        sts: Option<i64>,
        po_cache: &PoTokenCache,
        audio_quality: &str,
        for_download: bool,
        skip_clients: &[String],
        tag: &str,
        timeout_fallback: &mut Option<ResolvedStream>,
        errors: &mut Vec<String>,
    ) -> Option<ResolvedStream> {
        for entry in chain {
            let client = &entry.client;
            if skip_clients.iter().any(|c| c == client.client_name) {
                continue;
            }
            let player_pot = if client.use_web_po_tokens {
                po_result
                    .map(|p| p.player_request_po_token.clone())
                    .or_else(|| session_pot.map(String::from))
            } else {
                None
            };
            let stream_pot = if client.use_web_po_tokens {
                po_result
                    .map(|p| p.streaming_data_po_token.clone())
                    .or_else(|| session_pot.map(String::from))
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

            let response = match inner_tube.player(video_id, None, client, &options).await {
                Ok(r) => r,
                Err(e) => {
                    let msg = e.to_string();
                    let short: String = msg.chars().take(120).collect();
                    errors.push(format!("{tag}/{}: {short}", client.client_name));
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
                    errors.push(format!("{tag}/{}: no streamingData ({status}: {reason})", client.client_name));
                    continue;
                }
            };

            let formats = parse_formats(streaming_data);
            if status != "OK" && !client.skip_player_response_validation && formats.is_empty() {
                errors.push(format!("{tag}/{}: unplayable ({reason})", client.client_name));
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
                // Playback fallback: HLS manifest (ONLY on iOS — Android WebView `<audio>`
                // cannot decode application/x-mpegURL and throws "no supported source was found").
                if !for_download && cfg!(target_os = "ios") {
                    if let Some(hls) = streaming_data
                        .get("hlsManifestUrl")
                        .and_then(|u| u.as_str())
                        .filter(|s| !s.is_empty())
                    {
                        return Some(ResolvedStream {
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
                        });
                    }
                }
                errors.push(format!("{tag}/{}: no direct audio format", client.client_name));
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

            let resolved = ResolvedStream {
                video_id: video_id.to_string(),
                stream_url: final_url.clone(),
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

            if !entry.skip_validation {
                match validate_stream_range(
                    inner_tube.http(),
                    &final_url,
                    client.user_agent,
                    client.client_name,
                    po_cache,
                )
                .await
                {
                    RangeCheck::Ok => {}
                    RangeCheck::Rejected(code) => {
                        // Never return a URL that YouTube explicitly rejected with 403/text!
                        errors.push(format!("{tag}/{}: rejected ({code})", client.client_name));
                        continue;
                    }
                    RangeCheck::Timeout => {
                        if timeout_fallback.is_none() {
                            *timeout_fallback = Some(resolved);
                        }
                        errors.push(format!("{tag}/{}: range check timed out", client.client_name));
                        continue;
                    }
                }
            }

            return Some(resolved);
        }
        None
    }
}

pub fn build_media_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .http1_only()
        .pool_max_idle_per_host(6)
        .pool_idle_timeout(Duration::from_secs(45))
        .tcp_keepalive(Duration::from_secs(30))
        .timeout(Duration::from_secs(30))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

pub fn apply_client_headers(
    mut req: reqwest::RequestBuilder,
    user_agent: &str,
    client_name: &str,
) -> reqwest::RequestBuilder {
    req = req
        .header("User-Agent", user_agent)
        .header("Accept-Encoding", "identity");
    match client_name {
        "WEB_MUSIC" | "WEB_REMIX" => {
            req = req
                .header("Origin", "https://music.youtube.com")
                .header("Referer", "https://music.youtube.com/");
        }
        "WEB" | "TVHTML5" | "TVHTML5_SIMPLY_EMBEDDED_PLAYER" => {
            req = req
                .header("Origin", "https://www.youtube.com")
                .header("Referer", "https://www.youtube.com/");
        }
        _ => {}
    }
    req
}

pub fn extract_clen_from_url(raw_url: &str) -> Option<u64> {
    let parsed = url::Url::parse(raw_url).ok()?;
    for (k, v) in parsed.query_pairs() {
        if k == "clen" {
            if let Ok(n) = v.parse::<u64>() {
                if n > 0 {
                    return Some(n);
                }
            }
        }
    }
    None
}

pub fn with_range_query(raw_url: &str, start: u64, end: Option<u64>) -> String {
    let range_val = match end {
        Some(e) => format!("{start}-{e}"),
        None => format!("{start}-"),
    };
    if let Ok(mut parsed) = url::Url::parse(raw_url) {
        let kept: Vec<(String, String)> = parsed
            .query_pairs()
            .filter(|(k, _)| k != "range")
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
        parsed.query_pairs_mut().clear();
        {
            let mut qp = parsed.query_pairs_mut();
            for (k, v) in kept {
                qp.append_pair(&k, &v);
            }
            qp.append_pair("range", &range_val);
        }
        return parsed.to_string();
    }
    if raw_url.contains('?') {
        format!("{raw_url}&range={range_val}")
    } else {
        format!("{raw_url}?range={range_val}")
    }
}

pub async fn fetch_range_with_fallback(
    http: &reqwest::Client,
    url: &str,
    user_agent: &str,
    client_name: &str,
    start: u64,
    end: Option<u64>,
    timeout: Duration,
) -> Result<reqwest::Response, reqwest::Error> {
    // 1. Try `&range=start-end` query param (preferred by googlevideo edges).
    let ranged_url = with_range_query(url, start, end);
    let first = apply_client_headers(
        http.get(&ranged_url).timeout(timeout),
        user_agent,
        client_name,
    )
    .send()
    .await?;

    if first.status().as_u16() != 403 {
        return Ok(first);
    }

    // 2. Retry original URL with standard HTTP `Range:` header.
    let range_hdr = match end {
        Some(e) => format!("bytes={start}-{e}"),
        None => format!("bytes={start}-"),
    };
    let second = apply_client_headers(
        http.get(url).timeout(timeout).header("Range", range_hdr),
        user_agent,
        client_name,
    )
    .send()
    .await?;

    if second.status().as_u16() != 403 || start > 0 {
        return Ok(second);
    }

    // 3. Final fallback from byte 0: plain GET with no range at all.
    apply_client_headers(http.get(url).timeout(timeout), user_agent, client_name)
        .send()
        .await
}

enum RangeCheck {
    Ok,
    Rejected(String),
    Timeout,
}

fn append_po_token(url: &str, pot: &str) -> String {
    let encoded: String = url::form_urlencoded::byte_serialize(pot.as_bytes()).collect();
    if url.contains('?') {
        format!("{url}&pot={encoded}")
    } else {
        format!("{url}?pot={encoded}")
    }
}

async fn validate_stream_range(
    _http: &reqwest::Client,
    url: &str,
    user_agent: &str,
    client_name: &str,
    po_cache: &PoTokenCache,
) -> RangeCheck {
    static MEDIA_HTTP: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    let media_http = MEDIA_HTTP.get_or_init(build_media_http_client);
    let res = fetch_range_with_fallback(
        media_http,
        url,
        user_agent,
        client_name,
        0,
        Some(65_535),
        Duration::from_secs(7),
    )
    .await;

    match res {
        Ok(mut r) => {
            let status = r.status().as_u16();
            let ct = r
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_lowercase();
            if status == 403 {
                po_cache.invalidate_all().await;
                return RangeCheck::Rejected("HTTP 403".into());
            }
            if !(200..=299).contains(&status) {
                return RangeCheck::Rejected(format!("HTTP {status}"));
            }
            if ct.starts_with("text/") {
                return RangeCheck::Rejected(format!("ct={ct}"));
            }
            match r.chunk().await {
                Ok(Some(b)) if !b.is_empty() => RangeCheck::Ok,
                Ok(_) => RangeCheck::Rejected("empty body".into()),
                Err(e) => RangeCheck::Rejected(format!("read error: {e}")),
            }
        }
        Err(_) => RangeCheck::Timeout,
    }
}
