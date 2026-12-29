mod auth;
mod db;
mod downloads;
mod innertube;
mod library;
mod models;
mod stream_proxy;
mod streaming;

use std::path::PathBuf;
use std::sync::Arc;

use tauri::{Manager, State};
use tokio::sync::RwLock;

use crate::db::Database;
use crate::downloads::DownloadManager;
use crate::innertube::json_helpers::extract_continuation_token;
use crate::innertube::InnerTubeClient;
use crate::library::{
    parse_home_shelves, parse_library_playlists, parse_playlist_songs, parse_search_results,
    playlist_browse_id, search_filter_params,
};
use crate::models::{
    AccountInfo, AppSettings, DownloadEntry, HomeShelf, PlaybackInfo, PlaylistItem,
    SearchResultPage, SessionKind, SessionStatus, SongItem, SyncSummary,
};
use crate::stream_proxy::{ProxyTarget, StreamProxy};
use crate::streaming::{
    BotGuardChallenge, BotGuardService, PlayerJsHelper, PoTokenCache, PoTokenResult, StreamCache,
    StreamResolver,
};

pub struct AppState {
    pub db: Arc<Database>,
    pub primary_client: Arc<InnerTubeClient>,
    pub premium_client: Arc<InnerTubeClient>,
    pub stream_client: Arc<InnerTubeClient>,
    pub youtube_guest_client: Arc<InnerTubeClient>,
    pub po_cache: Arc<PoTokenCache>,
    pub player_js: Arc<PlayerJsHelper>,
    pub stream_cache: Arc<StreamCache>,
    pub downloads: Arc<DownloadManager>,
    pub proxy: Arc<StreamProxy>,
    pub primary_account: RwLock<Option<AccountInfo>>,
    pub premium_account: RwLock<Option<AccountInfo>>,
}

impl AppState {
    async fn refresh_stream_auth(&self) {
        let premium_auth = self.premium_client.current_auth().await;
        let primary_auth = self.primary_client.current_auth().await;
        if premium_auth.is_logged_in() {
            self.stream_client.update_auth(premium_auth).await;
        } else {
            self.stream_client.update_auth(primary_auth).await;
        }
        self.stream_cache.clear().await;
    }

    async fn hydrate_from_db(&self) {
        if let Ok(settings) = self.db.load_settings() {
            self.primary_client
                .update_country(&settings.content_country)
                .await;
            self.premium_client
                .update_country(&settings.content_country)
                .await;
            self.stream_client
                .update_country(&settings.content_country)
                .await;
            self.youtube_guest_client
                .update_country(&settings.content_country)
                .await;
        }
        if let Ok((Some(auth), acc)) = self.db.load_session(SessionKind::Primary) {
            self.primary_client.update_auth(auth).await;
            *self.primary_account.write().await = acc;
        }
        if let Ok((Some(auth), acc)) = self.db.load_session(SessionKind::Premium) {
            self.premium_client.update_auth(auth).await;
            *self.premium_account.write().await = acc;
        }
        self.refresh_stream_auth().await;
    }

    async fn is_premium_stream_active(&self) -> bool {
        self.premium_client.current_auth().await.is_logged_in()
    }
}

fn err_str(e: impl std::fmt::Display) -> String {
    e.to_string()
}

// ---- Auth & Accounts ----

#[tauri::command]
async fn get_session_status(state: State<'_, Arc<AppState>>) -> Result<SessionStatus, String> {
    let primary_logged_in = state.primary_client.current_auth().await.is_logged_in();
    let premium_logged_in = state.premium_client.current_auth().await.is_logged_in();
    let primary_account = state.primary_account.read().await.clone();
    let premium_account = state.premium_account.read().await.clone();
    let stream_source = if premium_logged_in {
        "premium".to_string()
    } else if primary_logged_in {
        "primary".to_string()
    } else {
        "guest".to_string()
    };

    Ok(SessionStatus {
        primary_logged_in,
        primary_account,
        premium_logged_in,
        premium_account,
        stream_source,
    })
}

#[tauri::command]
async fn login_with_cookies(
    kind: SessionKind,
    raw_cookies: String,
    data_sync_id: Option<String>,
    visitor_data: Option<String>,
    state: State<'_, Arc<AppState>>,
) -> Result<AccountInfo, String> {
    let imported = auth::import_session(&raw_cookies, data_sync_id, visitor_data).map_err(err_str)?;

    let client = match kind {
        SessionKind::Primary => &state.primary_client,
        SessionKind::Premium => &state.premium_client,
    };
    client.update_auth(imported.clone()).await;

    let account = client.account_info().await.map_err(|e| {
        format!("Session check failed: {e}. Verify cookies were copied from music.youtube.com while signed in.")
    })?;
    if account.name == "Guest" {
        client.clear_auth().await;
        return Err("Cookies parsed, but YouTube returned a Guest session. Please copy fresh signed-in cookies.".into());
    }

    // Grab updated visitorData if InnerTube returned one during account_menu.
    let latest_auth = client.current_auth().await;
    state
        .db
        .save_session(kind, &latest_auth, Some(&account))
        .map_err(err_str)?;

    match kind {
        SessionKind::Primary => *state.primary_account.write().await = Some(account.clone()),
        SessionKind::Premium => *state.premium_account.write().await = Some(account.clone()),
    }
    state.refresh_stream_auth().await;
    Ok(account)
}

#[tauri::command]
async fn logout(kind: SessionKind, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    match kind {
        SessionKind::Primary => {
            state.primary_client.clear_auth().await;
            *state.primary_account.write().await = None;
        }
        SessionKind::Premium => {
            state.premium_client.clear_auth().await;
            *state.premium_account.write().await = None;
        }
    }
    state.db.delete_session(kind).map_err(err_str)?;
    state.refresh_stream_auth().await;
    Ok(())
}

// ---- Home & Search (Primary account) ----

#[tauri::command]
async fn get_home_feed(state: State<'_, Arc<AppState>>) -> Result<Vec<HomeShelf>, String> {
    let _ = state.primary_client.ensure_visitor_data().await;
    let pot = state.po_cache.get_session_token().await;
    let mut shelves = match state
        .primary_client
        .browse(Some("FEmusic_home"), None, None, pot.as_deref())
        .await
    {
        Ok(json) => parse_home_shelves(&json, &state.db),
        Err(_) => Vec::new(),
    };

    // Guest fallback: if FEmusic_home returns empty or fails without login, load Explore/Charts
    // so users always get a default playable Home screen even signed out (like Nugget).
    if shelves.is_empty() {
        if let Ok(explore) = state
            .primary_client
            .browse(Some("FEmusic_explore"), None, None, None)
            .await
        {
            shelves = parse_home_shelves(&explore, &state.db);
        }
    }
    if shelves.is_empty() {
        if let Ok(charts) = state
            .primary_client
            .browse(Some("FEmusic_charts"), None, None, None)
            .await
        {
            shelves = parse_home_shelves(&charts, &state.db);
        }
    }
    Ok(shelves)
}

#[tauri::command]
async fn search_music(
    query: String,
    filter: Option<String>,
    continuation: Option<String>,
    state: State<'_, Arc<AppState>>,
) -> Result<SearchResultPage, String> {
    let q = query.trim();
    if q.is_empty() && continuation.is_none() {
        return Ok(SearchResultPage {
            songs: vec![],
            playlists: vec![],
            continuation: None,
        });
    }
    let params = filter.as_deref().and_then(search_filter_params);
    match state
        .primary_client
        .search(q, params, continuation.as_deref())
        .await
    {
        Ok(json) => Ok(parse_search_results(&json, &state.db)),
        Err(e) => {
            // Fall back to local library/downloaded search when offline.
            let local = state.db.search_local_songs(q).unwrap_or_default();
            if !local.is_empty() {
                Ok(SearchResultPage {
                    songs: local,
                    playlists: vec![],
                    continuation: None,
                })
            } else {
                Err(err_str(e))
            }
        }
    }
}

// ---- Library & Sync (Primary account) ----

#[tauri::command]
async fn sync_library(state: State<'_, Arc<AppState>>) -> Result<SyncSummary, String> {
    let mut summary = SyncSummary {
        liked_count: 0,
        playlist_count: 0,
        errors: vec![],
    };

    if !state.primary_client.current_auth().await.is_logged_in() {
        summary
            .errors
            .push("Sign in to Primary YouTube account to sync Library.".into());
        return Ok(summary);
    }

    // 1. Sync Liked Songs (LM / VLLM).
    let db_liked = Arc::clone(&state.db);
    match state
        .primary_client
        .paginate(
            "VLLM",
            30,
            |json| parse_playlist_songs(json, &db_liked),
            extract_continuation_token,
        )
        .await
    {
        Ok(songs) => {
            summary.liked_count = songs.len();
            if let Err(e) = state.db.replace_liked_songs(&songs) {
                summary.errors.push(format!("Save liked songs: {e}"));
            }
        }
        Err(e) => summary.errors.push(format!("Liked songs sync: {e}")),
    }

    // 2. Sync Playlists (FEmusic_liked_playlists).
    match state
        .primary_client
        .paginate(
            "FEmusic_liked_playlists",
            20,
            parse_library_playlists,
            extract_continuation_token,
        )
        .await
    {
        Ok(playlists) => {
            summary.playlist_count = playlists.len();
            if let Err(e) = state.db.replace_playlists(&playlists) {
                summary.errors.push(format!("Save playlists: {e}"));
            }
        }
        Err(e) => summary.errors.push(format!("Playlists sync: {e}")),
    }

    Ok(summary)
}

#[tauri::command]
async fn get_liked_songs(state: State<'_, Arc<AppState>>) -> Result<Vec<SongItem>, String> {
    state.db.get_liked_songs().map_err(err_str)
}

#[tauri::command]
async fn get_playlists(state: State<'_, Arc<AppState>>) -> Result<Vec<PlaylistItem>, String> {
    state.db.get_playlists().map_err(err_str)
}

#[tauri::command]
async fn get_playlist_songs(
    playlist_id: String,
    force_refresh: bool,
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<SongItem>, String> {
    if !force_refresh {
        let cached = state.db.get_playlist_songs(&playlist_id).unwrap_or_default();
        if !cached.is_empty() {
            return Ok(cached);
        }
    }

    let browse_id = playlist_browse_id(&playlist_id);
    let db_ref = Arc::clone(&state.db);
    let songs = state
        .primary_client
        .paginate(
            &browse_id,
            50,
            |json| parse_playlist_songs(json, &db_ref),
            extract_continuation_token,
        )
        .await
        .map_err(err_str)?;

    state
        .db
        .replace_playlist_songs(&playlist_id, &songs)
        .map_err(err_str)?;
    Ok(songs)
}

#[tauri::command]
async fn create_playlist(
    title: String,
    state: State<'_, Arc<AppState>>,
) -> Result<PlaylistItem, String> {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return Err("Playlist title cannot be empty".into());
    }
    let resp = state
        .primary_client
        .create_playlist(trimmed, None)
        .await
        .map_err(err_str)?;
    let id = resp
        .get("playlistId")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "YouTube did not return a playlistId".to_string())?
        .to_string();
    let item = PlaylistItem {
        browse_id: Some(playlist_browse_id(&id)),
        id,
        name: trimmed.to_string(),
        subtitle: Some("YouTube Music".into()),
        thumbnail_url: None,
        song_count: 0,
        is_editable: true,
    };
    state.db.upsert_playlist(&item).map_err(err_str)?;
    Ok(item)
}

#[tauri::command]
async fn delete_playlist(
    playlist_id: String,
    state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    if state.primary_client.current_auth().await.is_logged_in() {
        state
            .primary_client
            .delete_playlist(&playlist_id)
            .await
            .map_err(err_str)?;
    }
    state.db.delete_playlist(&playlist_id).map_err(err_str)
}

#[tauri::command]
async fn toggle_like(
    song: SongItem,
    like: bool,
    state: State<'_, Arc<AppState>>,
) -> Result<bool, String> {
    if state.primary_client.current_auth().await.is_logged_in() {
        if like {
            state.primary_client.like(&song.id).await.map_err(err_str)?;
        } else {
            state
                .primary_client
                .unlike(&song.id)
                .await
                .map_err(err_str)?;
        }
    }
    state.db.set_song_liked(&song, like).map_err(err_str)?;
    Ok(like)
}

// ---- Playback & Offline Downloads ----

#[tauri::command]
async fn resolve_playback(
    video_id: String,
    title: Option<String>,
    artist: Option<String>,
    thumbnail_url: Option<String>,
    exclude_clients: Option<Vec<String>>,
    force_fresh: Option<bool>,
    state: State<'_, Arc<AppState>>,
) -> Result<PlaybackInfo, String> {
    // Play offline file first if downloaded!
    if let Ok(Some(dl)) = state.db.get_download(&video_id) {
        let p = PathBuf::from(&dl.file_path);
        if p.exists() {
            let proxy_url = state
                .proxy
                .register(
                    &format!("dl_{video_id}"),
                    ProxyTarget::Local {
                        path: p,
                        mime_type: dl.mime_type.clone(),
                    },
                )
                .await;
            let _ = state.db.record_play(&video_id);
            return Ok(PlaybackInfo {
                video_id: dl.video_id,
                title: dl.title,
                artist: dl.artist,
                thumbnail_url: dl.thumbnail_url.or(thumbnail_url),
                stream_url: proxy_url,
                mime_type: dl.mime_type,
                bitrate: dl.bitrate,
                itag: dl.itag,
                client_name: "OFFLINE".into(),
                duration_seconds: dl.duration_seconds,
                is_offline: true,
                used_potoken: false,
            });
        }
    }

    let settings = state.db.load_settings().unwrap_or_default();
    let prefer_aac256 =
        state.is_premium_stream_active().await || settings.audio_quality == "aac256";
    let skip = exclude_clients.unwrap_or_default();
    let bypass = force_fresh.unwrap_or(false);
    if bypass {
        state.stream_cache.clear().await;
    }

    let resolved = StreamResolver::resolve(
        &video_id,
        &state.stream_client,
        &state.youtube_guest_client,
        &state.po_cache,
        &state.player_js,
        &state.stream_cache,
        settings.external_pot_url.as_deref(),
        &settings.audio_quality,
        false,
        prefer_aac256,
        bypass,
        &skip,
    )
    .await
    .map_err(err_str)?;

    let stream_url = if resolved.mime_type == "application/x-mpegURL" {
        // HLS manifests play directly in iOS WKWebView / compatible engines.
        resolved.stream_url.clone()
    } else {
        state
            .proxy
            .register(
                &video_id,
                ProxyTarget::Remote {
                    url: resolved.stream_url.clone(),
                    user_agent: resolved.user_agent.clone(),
                    client_name: resolved.client_name.clone(),
                    mime_type: resolved.mime_type.clone(),
                },
            )
            .await
    };

    let _ = state.db.record_play(&video_id);

    Ok(PlaybackInfo {
        video_id,
        title: title
            .or(resolved.title)
            .unwrap_or_else(|| "Unknown title".into()),
        artist: artist
            .or(resolved.author)
            .unwrap_or_else(|| "YouTube Music".into()),
        thumbnail_url,
        stream_url,
        mime_type: resolved.mime_type,
        bitrate: resolved.bitrate,
        itag: resolved.itag,
        client_name: resolved.client_name,
        duration_seconds: resolved.duration_seconds,
        is_offline: false,
        used_potoken: resolved.used_potoken,
    })
}

#[tauri::command]
async fn download_song(
    song: SongItem,
    state: State<'_, Arc<AppState>>,
) -> Result<DownloadEntry, String> {
    let settings = state.db.load_settings().unwrap_or_default();
    let prefer_aac256 =
        state.is_premium_stream_active().await || settings.download_quality == "aac256";

    let mut failed_clients: Vec<String> = Vec::new();
    let mut last_err = String::from("Download failed");
    let _ = state.db.upsert_song(&song);

    // Retry across different clients if a download URL returns 403 or drops mid-stream.
    for _ in 0..5 {
        let resolved = match StreamResolver::resolve(
            &song.id,
            &state.stream_client,
            &state.youtube_guest_client,
            &state.po_cache,
            &state.player_js,
            &state.stream_cache,
            settings.external_pot_url.as_deref(),
            &settings.download_quality,
            true,
            prefer_aac256,
            true,
            &failed_clients,
        )
        .await
        {
            Ok(r) => r,
            Err(e) => {
                last_err = e.to_string();
                break;
            }
        };

        match state
            .downloads
            .download_stream(
                &resolved,
                &song.title,
                &song.artist,
                song.album.clone(),
                song.thumbnail_url.clone(),
                &state.db,
            )
            .await
        {
            Ok(entry) => return Ok(entry),
            Err(e) => {
                last_err = e.to_string();
                failed_clients.push(resolved.client_name);
            }
        }
    }

    Err(last_err)
}

#[tauri::command]
async fn list_downloads(state: State<'_, Arc<AppState>>) -> Result<Vec<DownloadEntry>, String> {
    state.db.list_downloads().map_err(err_str)
}

#[tauri::command]
async fn delete_download(
    video_id: String,
    state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    if let Some(path) = state.db.delete_download(&video_id).map_err(err_str)? {
        DownloadManager::remove_file(&path);
    }
    Ok(())
}

// ---- Settings ----

#[tauri::command]
async fn get_settings(state: State<'_, Arc<AppState>>) -> Result<AppSettings, String> {
    state.db.load_settings().map_err(err_str)
}

#[tauri::command]
async fn save_settings(
    settings: AppSettings,
    state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    state.db.save_settings(&settings).map_err(err_str)?;
    state
        .primary_client
        .update_country(&settings.content_country)
        .await;
    state
        .premium_client
        .update_country(&settings.content_country)
        .await;
    state
        .stream_client
        .update_country(&settings.content_country)
        .await;
    state
        .youtube_guest_client
        .update_country(&settings.content_country)
        .await;
    state.stream_cache.clear().await;
    Ok(())
}

// ---- BotGuard & PoToken Bridge (called by ui/po_token.html) ----

#[tauri::command]
async fn botguard_create_challenge(
    state: State<'_, Arc<AppState>>,
) -> Result<BotGuardChallenge, String> {
    BotGuardService::create_challenge(state.stream_client.http())
        .await
        .map_err(err_str)
}

#[tauri::command]
async fn botguard_generate_it(
    botguard_response: String,
    state: State<'_, Arc<AppState>>,
) -> Result<(String, i64), String> {
    BotGuardService::generate_integrity_token(state.stream_client.http(), &botguard_response)
        .await
        .map_err(err_str)
}

#[tauri::command]
async fn store_potoken(
    video_id: String,
    player_token: String,
    streaming_token: String,
    state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    state
        .po_cache
        .store(
            &video_id,
            PoTokenResult {
                player_request_po_token: player_token,
                streaming_data_po_token: streaming_token,
            },
            None,
        )
        .await;
    Ok(())
}

#[tauri::command]
async fn get_last_proxy_status(state: State<'_, Arc<AppState>>) -> Result<String, String> {
    Ok(state
        .proxy
        .last_status()
        .await
        .unwrap_or_else(|| "no proxy request received yet".to_string()))
}

#[tauri::command]
async fn clear_potoken_cache(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    state.po_cache.invalidate_all().await;
    state.stream_cache.clear().await;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = env_logger::try_init();

    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| PathBuf::from("."));
            let db_path = data_dir.join("kiwi.db");
            let downloads_dir = data_dir.join("downloads");

            let db = Arc::new(Database::open(&db_path).expect("failed to open sqlite db"));
            let downloads = Arc::new(DownloadManager::new(downloads_dir));
            let proxy = Arc::new(
                tauri::async_runtime::block_on(StreamProxy::start())
                    .expect("failed to start local stream proxy"),
            );

            let state = Arc::new(AppState {
                db,
                primary_client: Arc::new(InnerTubeClient::music()),
                premium_client: Arc::new(InnerTubeClient::music()),
                stream_client: Arc::new(InnerTubeClient::music()),
                youtube_guest_client: Arc::new(InnerTubeClient::youtube()),
                po_cache: Arc::new(PoTokenCache::new()),
                player_js: Arc::new(PlayerJsHelper::new()),
                stream_cache: Arc::new(StreamCache::new()),
                downloads,
                proxy,
                primary_account: RwLock::new(None),
                premium_account: RwLock::new(None),
            });

            tauri::async_runtime::block_on(state.hydrate_from_db());
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_session_status,
            login_with_cookies,
            logout,
            get_home_feed,
            search_music,
            sync_library,
            get_liked_songs,
            get_playlists,
            get_playlist_songs,
            create_playlist,
            delete_playlist,
            toggle_like,
            resolve_playback,
            download_song,
            list_downloads,
            delete_download,
            get_settings,
            save_settings,
            botguard_create_challenge,
            botguard_generate_it,
            store_potoken,
            clear_potoken_cache,
            get_last_proxy_status,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Kiwi");
}
