use std::collections::HashSet;
use std::time::Duration;

use reqwest::header::{
    HeaderMap, HeaderValue, ACCEPT_LANGUAGE, AUTHORIZATION, CONTENT_TYPE, COOKIE, ORIGIN, REFERER,
    USER_AGENT,
};
use serde_json::{json, Value};
use thiserror::Error;
use tokio::sync::RwLock;

use crate::auth::sapisid_authorization_header;
use crate::innertube::client::YouTubeClient;
use crate::innertube::json_helpers::{collect_by_key, last_thumbnail_url, runs_text};
use crate::innertube::YouTubeService;
use crate::models::{AccountInfo, AuthState};

#[derive(Debug, Error)]
pub enum InnerTubeError {
    #[error("HTTP request failed: {0}")]
    Network(#[from] reqwest::Error),
    #[error("InnerTube HTTP {status}: {body}")]
    HttpStatus { status: u16, body: String },
    #[error("Invalid JSON response: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Truncated response: {0}")]
    Truncated(String),
}

#[derive(Debug, Clone, Default)]
pub struct PlayerRequestOptions {
    pub signature_timestamp: Option<i64>,
    pub po_token: Option<String>,
}

/// Shared InnerTube HTTP transport mirroring Nugget's `InnerTubeClient.swift`.
pub struct InnerTubeClient {
    service: YouTubeService,
    default_client: YouTubeClient,
    http: reqwest::Client,
    auth: RwLock<AuthState>,
    locale_gl: RwLock<String>,
    locale_hl: String,
}

impl InnerTubeClient {
    pub fn new(service: YouTubeService, default_client: YouTubeClient) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .expect("failed to build reqwest client");
        Self {
            service,
            default_client,
            http,
            auth: RwLock::new(AuthState::default()),
            locale_gl: RwLock::new("US".to_string()),
            locale_hl: "en".to_string(),
        }
    }

    pub fn music() -> Self {
        Self::new(YouTubeService::Music, YouTubeClient::web_remix())
    }

    pub fn youtube() -> Self {
        Self::new(YouTubeService::YouTube, YouTubeClient::web())
    }

    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    pub async fn update_auth(&self, auth: AuthState) {
        *self.auth.write().await = auth;
    }

    pub async fn clear_auth(&self) {
        *self.auth.write().await = AuthState::default();
    }

    pub async fn current_auth(&self) -> AuthState {
        self.auth.read().await.clone()
    }

    pub async fn update_country(&self, country: &str) {
        let gl = if country.trim().is_empty() {
            "US".to_string()
        } else {
            country.trim().to_uppercase()
        };
        *self.locale_gl.write().await = gl;
    }

    pub async fn ensure_visitor_data(&self) -> Result<(), InnerTubeError> {
        if self.auth.read().await.visitor_data.is_some() {
            return Ok(());
        }
        let home_id = match self.service {
            YouTubeService::Music => "FEmusic_home",
            YouTubeService::YouTube => "FEwhat_to_watch",
        };
        let _ = self.browse(Some(home_id), None, None, None).await?;
        Ok(())
    }

    pub async fn browse(
        &self,
        browse_id: Option<&str>,
        params: Option<&str>,
        continuation: Option<&str>,
        po_token: Option<&str>,
    ) -> Result<Value, InnerTubeError> {
        let client = &self.default_client;
        let mut body = json!({
            "context": self.context_value(client).await
        });
        let obj = body.as_object_mut().unwrap();
        if let Some(id) = browse_id {
            obj.insert("browseId".into(), json!(id));
        }
        if let Some(p) = params {
            obj.insert("params".into(), json!(p));
        }
        if let Some(c) = continuation {
            obj.insert("continuation".into(), json!(c));
        }
        if let Some(pot) = po_token {
            obj.insert(
                "serviceIntegrityDimensions".into(),
                json!({ "poToken": pot }),
            );
        }
        self.post("browse", &body, client).await
    }

    pub async fn search(
        &self,
        query: &str,
        params: Option<&str>,
        continuation: Option<&str>,
    ) -> Result<Value, InnerTubeError> {
        let client = &self.default_client;
        let mut body = json!({
            "context": self.context_value(client).await,
            "query": query
        });
        let obj = body.as_object_mut().unwrap();
        if let Some(p) = params {
            if !p.is_empty() {
                obj.insert("params".into(), json!(p));
            }
        }
        if let Some(c) = continuation {
            obj.insert("continuation".into(), json!(c));
        }
        self.post("search", &body, client).await
    }

    pub async fn next(
        &self,
        video_id: &str,
        playlist_id: Option<&str>,
    ) -> Result<Value, InnerTubeError> {
        let client = &self.default_client;
        let mut body = json!({
            "context": self.context_value(client).await,
            "videoId": video_id,
            "isAudioOnly": true
        });
        if let Some(pid) = playlist_id {
            body.as_object_mut()
                .unwrap()
                .insert("playlistId".into(), json!(pid));
        }
        self.post("next", &body, client).await
    }

    pub async fn player(
        &self,
        video_id: &str,
        playlist_id: Option<&str>,
        client: &YouTubeClient,
        options: &PlayerRequestOptions,
    ) -> Result<Value, InnerTubeError> {
        let mut body = json!({
            "context": self.context_value(client).await,
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true
        });
        let obj = body.as_object_mut().unwrap();
        if !client.use_music_player_endpoint {
            obj.insert("videoCheckOk".into(), json!(true));
        }
        if let Some(pid) = playlist_id {
            obj.insert("playlistId".into(), json!(pid));
        }
        if let Some(sts) = options.signature_timestamp {
            let mut cpc = json!({ "signatureTimestamp": sts });
            if !client.use_music_player_endpoint {
                cpc.as_object_mut()
                    .unwrap()
                    .insert("html5Preference".into(), json!("HTML5_PREF_WANTS"));
            }
            obj.insert(
                "playbackContext".into(),
                json!({ "contentPlaybackContext": cpc }),
            );
        }
        if let Some(pot) = &options.po_token {
            obj.insert(
                "serviceIntegrityDimensions".into(),
                json!({ "poToken": pot }),
            );
        }
        if client.is_embedded {
            obj.insert(
                "thirdParty".into(),
                json!({ "embedUrl": format!("https://www.youtube.com/embed/{video_id}") }),
            );
        }
        self.post("player", &body, client).await
    }

    pub async fn account_menu(&self) -> Result<Value, InnerTubeError> {
        let client = &self.default_client;
        let body = json!({ "context": self.context_value(client).await });
        self.post("account/account_menu", &body, client).await
    }

    pub async fn account_info(&self) -> Result<AccountInfo, InnerTubeError> {
        let json = self.account_menu().await?;
        Ok(extract_account_info(&json))
    }

    pub async fn like(&self, video_id: &str) -> Result<Value, InnerTubeError> {
        let client = &self.default_client;
        let body = json!({
            "context": self.context_value(client).await,
            "target": { "videoId": video_id }
        });
        self.post("like/like", &body, client).await
    }

    pub async fn unlike(&self, video_id: &str) -> Result<Value, InnerTubeError> {
        let client = &self.default_client;
        let body = json!({
            "context": self.context_value(client).await,
            "target": { "videoId": video_id }
        });
        self.post("like/removelike", &body, client).await
    }

    pub async fn create_playlist(
        &self,
        title: &str,
        description: Option<&str>,
    ) -> Result<Value, InnerTubeError> {
        let client = &self.default_client;
        let mut body = json!({
            "context": self.context_value(client).await,
            "title": title
        });
        if let Some(desc) = description {
            body.as_object_mut()
                .unwrap()
                .insert("description".into(), json!(desc));
        }
        self.post("playlist/create", &body, client).await
    }

    pub async fn delete_playlist(&self, playlist_id: &str) -> Result<Value, InnerTubeError> {
        let client = &self.default_client;
        let body = json!({
            "context": self.context_value(client).await,
            "playlistId": playlist_id
        });
        self.post("playlist/delete", &body, client).await
    }

    pub async fn paginate<T, F, C>(
        &self,
        browse_id: &str,
        max_pages: usize,
        mut parse: F,
        mut next_token: C,
    ) -> Result<Vec<T>, InnerTubeError>
    where
        F: FnMut(&Value) -> Vec<T>,
        C: FnMut(&Value) -> Option<String>,
    {
        let mut all = Vec::new();
        let mut token: Option<String> = None;
        let mut seen = HashSet::new();
        let mut pages = 0usize;

        loop {
            let json = if let Some(ref tok) = token {
                self.browse(None, None, Some(tok), None).await?
            } else {
                self.browse(Some(browse_id), None, None, None).await?
            };
            all.extend(parse(&json));
            token = next_token(&json);
            pages += 1;

            if let Some(ref tok) = token {
                if !seen.insert(tok.clone()) {
                    return Err(InnerTubeError::Truncated(format!(
                        "paginate {browse_id}: repeated continuation token"
                    )));
                }
            } else {
                break;
            }
            if pages >= max_pages {
                log::warn!("paginate {browse_id}: reached {max_pages}-page cap");
                break;
            }
        }

        Ok(all)
    }

    async fn context_value(&self, client: &YouTubeClient) -> Value {
        let auth = self.auth.read().await;
        let gl = self.locale_gl.read().await.clone();

        let mut c = json!({
            "clientName": client.client_name,
            "clientVersion": client.client_version,
            "gl": gl,
            "hl": self.locale_hl
        });
        let cmap = c.as_object_mut().unwrap();
        if let Some(vd) = &auth.visitor_data {
            cmap.insert("visitorData".into(), json!(vd));
        }
        if client.include_user_agent_in_context {
            cmap.insert("userAgent".into(), json!(client.user_agent));
        }
        if let Some(v) = client.os_name {
            cmap.insert("osName".into(), json!(v));
        }
        if let Some(v) = client.os_version {
            cmap.insert("osVersion".into(), json!(v));
        }
        if let Some(v) = client.device_make {
            cmap.insert("deviceMake".into(), json!(v));
        }
        if let Some(v) = client.device_model {
            cmap.insert("deviceModel".into(), json!(v));
        }
        if let Some(v) = client.android_sdk_version {
            cmap.insert("androidSdkVersion".into(), json!(v));
        }
        if let Some(v) = client.platform {
            cmap.insert("platform".into(), json!(v));
        }
        if let Some(v) = client.embed_url {
            cmap.insert("embedUrl".into(), json!(v));
        }

        // Mirrors Nugget: omit onBehalfOfUser/DATASYNC_ID for normal primary logins
        // so WEB browse and account_menu don't return HTTP 500.
        json!({
            "client": c,
            "request": {
                "internalExperimentFlags": [],
                "useSsl": true
            },
            "user": {
                "lockedSafetyMode": false
            }
        })
    }

    async fn build_headers(&self, client: &YouTubeClient) -> HeaderMap {
        let auth = self.auth.read().await;
        let gl = self.locale_gl.read().await.clone();
        let origin = self.service.origin();

        let mut h = HeaderMap::new();
        h.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        h.insert(
            "X-Goog-Api-Format-Version",
            HeaderValue::from_static("1"),
        );
        if let Ok(v) = HeaderValue::from_str(&client.client_id.to_string()) {
            h.insert("X-YouTube-Client-Name", v);
        }
        if let Ok(v) = HeaderValue::from_str(client.client_version) {
            h.insert("X-YouTube-Client-Version", v);
        }
        if client.login_supported {
            if let Ok(v) = HeaderValue::from_str(origin) {
                h.insert(ORIGIN, v.clone());
                h.insert("X-Origin", v);
            }
            if let Ok(v) = HeaderValue::from_str(&format!("{origin}/")) {
                h.insert(REFERER, v);
            }
        }
        if let Ok(v) = HeaderValue::from_str(client.user_agent) {
            h.insert(USER_AGENT, v);
        }
        if let Ok(v) = HeaderValue::from_str(&format!("en-{gl},en;q=0.9")) {
            h.insert(ACCEPT_LANGUAGE, v);
        }
        if let Some(vd) = &auth.visitor_data {
            if let Ok(v) = HeaderValue::from_str(vd) {
                h.insert("X-Goog-Visitor-Id", v);
            }
        }
        if client.login_supported && auth.is_logged_in() {
            h.insert("X-Goog-AuthUser", HeaderValue::from_static("0"));
            let cookie_str = auth.cookie_header();
            if let Ok(v) = HeaderValue::from_str(&cookie_str) {
                h.insert(COOKIE, v);
            }
            if let Some(sapisid) = &auth.sapisid {
                let auth_header = sapisid_authorization_header(sapisid, origin);
                if let Ok(v) = HeaderValue::from_str(&auth_header) {
                    h.insert(AUTHORIZATION, v);
                }
            }
        }
        h
    }

    async fn post(
        &self,
        endpoint: &str,
        body: &Value,
        client: &YouTubeClient,
    ) -> Result<Value, InnerTubeError> {
        let url = format!("{}/{endpoint}", self.service.base_url());
        let max_attempts = 3u32;
        let mut last_err: Option<InnerTubeError> = None;

        for attempt in 0..max_attempts {
            let headers = self.build_headers(client).await;
            let resp = self
                .http
                .post(&url)
                .headers(headers)
                .json(body)
                .send()
                .await;

            match resp {
                Ok(r) => {
                    let status = r.status().as_u16();
                    let text = r.text().await.unwrap_or_default();
                    if (200..=299).contains(&status) {
                        let parsed: Value = serde_json::from_str(&text)?;
                        if let Some(vd) = parsed
                            .pointer("/responseContext/visitorData")
                            .and_then(|v| v.as_str())
                        {
                            self.auth.write().await.visitor_data = Some(vd.to_string());
                        }
                        return Ok(parsed);
                    }
                    let err = InnerTubeError::HttpStatus {
                        status,
                        body: text.chars().take(400).collect(),
                    };
                    if status >= 500 || status == 429 {
                        last_err = Some(err);
                    } else {
                        return Err(err);
                    }
                }
                Err(e) => {
                    last_err = Some(InnerTubeError::Network(e));
                }
            }

            if attempt + 1 < max_attempts {
                tokio::time::sleep(Duration::from_millis(350 * (attempt as u64 + 1))).await;
            }
        }

        Err(last_err.unwrap())
    }
}

/// Parses `account/account_menu` JSON mirroring Nugget's `InnerTubeClient.extractAccountInfo`.
pub fn extract_account_info(json: &Value) -> AccountInfo {
    let menu = json
        .get("actions")
        .and_then(|a| a.as_array())
        .and_then(|arr| arr.first())
        .and_then(|a| a.pointer("/openPopupAction/popup"))
        .and_then(|p| {
            p.get("multiPageMenuRenderer")
                .or_else(|| p.get("musicMultiPageMenuRenderer"))
        });

    let Some(menu) = menu else {
        return AccountInfo::default();
    };
    let Some(header) = menu.pointer("/header/activeAccountHeaderRenderer") else {
        return AccountInfo::default();
    };

    let name = runs_text(header.get("accountName")).unwrap_or_else(|| "Guest".into());
    let email = runs_text(header.get("email"));
    let channel_handle = runs_text(header.get("channelHandle"));
    let thumbnail_url = last_thumbnail_url(header.get("accountPhoto"));
    let channel_id = find_channel_id(header);
    let is_premium = detect_premium(json, menu);

    AccountInfo {
        name,
        email,
        channel_handle,
        thumbnail_url,
        channel_id,
        is_premium,
    }
}

fn find_channel_id(node: &Value) -> Option<String> {
    let mut browse_ids = Vec::new();
    collect_by_key(node, "browseId", &mut browse_ids);
    for b in browse_ids {
        if let Some(s) = b.as_str() {
            if s.starts_with("UC") {
                return Some(s.to_string());
            }
        }
    }
    None
}

fn detect_premium(json: &Value, menu: &Value) -> Option<bool> {
    if let Some(sections) = menu.get("sections").and_then(|s| s.as_array()) {
        for sec in sections {
            if let Some(items) = sec
                .pointer("/multiPageMenuSectionRenderer/items")
                .and_then(|i| i.as_array())
            {
                for item in items {
                    let Some(link) = item.get("compactLinkRenderer") else {
                        continue;
                    };
                    let title = runs_text(link.get("title"))
                        .unwrap_or_default()
                        .to_lowercase();
                    let browse_id = link
                        .pointer("/navigationEndpoint/browseEndpoint/browseId")
                        .and_then(|b| b.as_str())
                        .unwrap_or("");
                    let url = link
                        .pointer("/navigationEndpoint/urlEndpoint/url")
                        .and_then(|u| u.as_str())
                        .unwrap_or("")
                        .to_lowercase();
                    let icon = link
                        .pointer("/icon/iconType")
                        .and_then(|i| i.as_str())
                        .unwrap_or("")
                        .to_uppercase();

                    if url.contains("music_premium")
                        || browse_id == "FEmusic_unlimited"
                        || title.contains("get music premium")
                        || title.contains("try music premium")
                        || title.contains("get youtube premium")
                    {
                        return Some(false);
                    }
                    if icon == "PAID_MEMBERSHIP"
                        || title.contains("paid membership")
                        || title.contains("premium benefit")
                    {
                        return Some(true);
                    }
                }
            }
        }
    }

    if let Some(params_lists) = json
        .pointer("/responseContext/serviceTrackingParams")
        .and_then(|s| s.as_array())
    {
        for entry in params_lists {
            if let Some(params) = entry.get("params").and_then(|p| p.as_array()) {
                for p in params {
                    let key = p.get("key").and_then(|k| k.as_str()).unwrap_or("");
                    let val = p
                        .get("value")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_lowercase();
                    if key == "yt_music_premium" || key == "is_premium" {
                        if val == "1" || val == "true" {
                            return Some(true);
                        }
                        if val == "0" || val == "false" {
                            return Some(false);
                        }
                    }
                }
            }
        }
    }
    None
}
