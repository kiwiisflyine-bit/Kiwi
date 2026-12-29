use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionKind {
    Primary,
    Premium,
}

impl SessionKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            SessionKind::Primary => "primary",
            SessionKind::Premium => "premium",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AuthState {
    pub cookies: std::collections::BTreeMap<String, String>,
    pub sapisid: Option<String>,
    pub visitor_data: Option<String>,
    pub data_sync_id: Option<String>,
}

impl AuthState {
    pub fn is_logged_in(&self) -> bool {
        self.sapisid.as_ref().is_some_and(|s| !s.is_empty()) && !self.cookies.is_empty()
    }

    pub fn cookie_header(&self) -> String {
        self.cookies
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("; ")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountInfo {
    pub name: String,
    pub email: Option<String>,
    pub channel_handle: Option<String>,
    pub thumbnail_url: Option<String>,
    pub channel_id: Option<String>,
    pub is_premium: Option<bool>,
}

impl Default for AccountInfo {
    fn default() -> Self {
        Self {
            name: "Guest".into(),
            email: None,
            channel_handle: None,
            thumbnail_url: None,
            channel_id: None,
            is_premium: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SongItem {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_text: Option<String>,
    pub duration_seconds: Option<u64>,
    pub thumbnail_url: Option<String>,
    pub is_liked: bool,
    pub is_downloaded: bool,
    pub set_video_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistItem {
    pub id: String,
    pub browse_id: Option<String>,
    pub name: String,
    pub subtitle: Option<String>,
    pub thumbnail_url: Option<String>,
    pub song_count: u32,
    pub is_editable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HomeChip {
    pub title: String,
    pub params: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum HomeItem {
    Song(SongItem),
    Playlist(PlaylistItem),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HomeShelf {
    pub id: String,
    pub title: String,
    pub layout: String, // "songs_grid" | "cards"
    pub items: Vec<HomeItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HomeFeedResponse {
    pub chips: Vec<HomeChip>,
    pub shelves: Vec<HomeShelf>,
    pub continuation: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlbumItem {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub subtitle: Option<String>,
    pub thumbnail_url: Option<String>,
    pub song_count: Option<u32>,
    pub duration_text: Option<String>,
    pub saves_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlbumDetail {
    pub album: AlbumItem,
    pub songs: Vec<SongItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerExtras {
    pub albums: Vec<AlbumItem>,
    pub lyrics: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResultPage {
    pub songs: Vec<SongItem>,
    pub playlists: Vec<PlaylistItem>,
    pub continuation: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadEntry {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub thumbnail_url: Option<String>,
    pub duration_seconds: Option<u64>,
    pub file_path: String,
    pub mime_type: String,
    pub file_size: u64,
    pub itag: i64,
    pub bitrate: i64,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub content_country: String,
    pub audio_quality: String,
    pub download_quality: String,
    pub external_pot_url: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            content_country: "US".into(),
            audio_quality: "auto".into(),
            download_quality: "high".into(),
            external_pot_url: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionStatus {
    pub primary_logged_in: bool,
    pub primary_account: Option<AccountInfo>,
    pub premium_logged_in: bool,
    pub premium_account: Option<AccountInfo>,
    pub stream_source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybackInfo {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub thumbnail_url: Option<String>,
    pub stream_url: String,
    pub mime_type: String,
    pub bitrate: i64,
    pub itag: i64,
    pub client_name: String,
    pub duration_seconds: Option<u64>,
    pub is_offline: bool,
    pub used_potoken: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncSummary {
    pub liked_count: usize,
    pub playlist_count: usize,
    pub errors: Vec<String>,
}
