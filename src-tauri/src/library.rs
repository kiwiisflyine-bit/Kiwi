use std::collections::HashSet;

use serde_json::Value;

use crate::db::Database;
use crate::innertube::json_helpers::{
    collect_by_key, extract_continuation_token, last_thumbnail_url, parse_duration_seconds,
    runs_text,
};
use crate::models::{HomeShelf, PlaylistItem, SearchResultPage, SongItem};

/// Search filter `params` matching YouTube Music InnerTube protobuf values (raw base64, no URL-encoding).
pub fn search_filter_params(filter: &str) -> Option<&'static str> {
    match filter {
        "songs" => Some("EgWKAQIIAWoKEAMQBBAKEAkQEA=="),
        "videos" => Some("EgWKAQIQAWoKEAMQBBAKEAkQEA=="),
        "albums" => Some("EgWKAQIYAWoKEAMQBBAKEAkQEA=="),
        "artists" => Some("EgWKAQIgAWoKEAMQBBAKEAkQEA=="),
        "playlists" => Some("EgWKAQIoAWoKEAMQBBAKEAkQEA=="),
        _ => None,
    }
}

/// Parses a `musicResponsiveListItemRenderer` into a `SongItem` if it carries a videoId.
pub fn parse_responsive_song(renderer: &Value, db: &Database) -> Option<SongItem> {
    let video_id = renderer
        .pointer("/playlistItemData/videoId")
        .and_then(|v| v.as_str())
        .or_else(|| {
            renderer
                .pointer("/navigationEndpoint/watchEndpoint/videoId")
                .and_then(|v| v.as_str())
        })
        .or_else(|| {
            renderer
                .pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId")
                .and_then(|v| v.as_str())
        })?
        .to_string();

    if video_id.is_empty() {
        return None;
    }

    let set_video_id = renderer
        .pointer("/playlistItemData/playlistSetVideoId")
        .or_else(|| renderer.pointer("/navigationEndpoint/watchEndpoint/playlistSetVideoId"))
        .and_then(|v| v.as_str())
        .map(String::from);

    let flex = renderer
        .get("flexColumns")
        .and_then(|f| f.as_array())?;

    let title = flex
        .first()
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        .and_then(|t| runs_text(Some(t)))
        .unwrap_or_else(|| "Unknown title".into());

    let subtitle_raw = flex
        .get(1)
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        .and_then(|t| runs_text(Some(t)))
        .unwrap_or_default();

    let mut artist = String::new();
    let mut album: Option<String> = None;
    let mut duration_text: Option<String> = None;

    for part in subtitle_raw.split(" • ") {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        if matches!(p, "Song" | "Video" | "Episode" | "Single" | "Album") {
            continue;
        }
        if parse_duration_seconds(p).is_some() {
            duration_text = Some(p.to_string());
        } else if artist.is_empty() {
            artist = p.to_string();
        } else if album.is_none() && !p.to_lowercase().contains("play") && !p.to_lowercase().contains("view") {
            album = Some(p.to_string());
        }
    }

    if duration_text.is_none() {
        if let Some(fixed) = renderer.get("fixedColumns").and_then(|f| f.as_array()) {
            for col in fixed {
                if let Some(t) = runs_text(col.pointer("/musicResponsiveListItemFixedColumnRenderer/text")) {
                    if parse_duration_seconds(&t).is_some() {
                        duration_text = Some(t);
                        break;
                    }
                }
            }
        }
    }

    let duration_seconds = duration_text.as_deref().and_then(parse_duration_seconds);
    let thumbnail_url = last_thumbnail_url(renderer.pointer("/thumbnail/musicThumbnailRenderer/thumbnail"));

    Some(SongItem {
        is_liked: db.is_song_liked(&video_id),
        is_downloaded: db.is_song_downloaded(&video_id),
        id: video_id,
        title,
        artist: if artist.is_empty() {
            "YouTube Music".into()
        } else {
            artist
        },
        album,
        duration_text,
        duration_seconds,
        thumbnail_url,
        set_video_id,
    })
}

/// Parses a `musicTwoRowItemRenderer` (used in Home shelves & Library playlist grids).
pub fn parse_two_row_song(renderer: &Value, db: &Database) -> Option<SongItem> {
    let video_id = renderer
        .pointer("/navigationEndpoint/watchEndpoint/videoId")
        .or_else(|| {
            renderer.pointer("/thumbnailOverlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId")
        })
        .and_then(|v| v.as_str())?
        .to_string();
    if video_id.is_empty() {
        return None;
    }

    let title = runs_text(renderer.get("title")).unwrap_or_else(|| "Unknown".into());
    let artist = runs_text(renderer.get("subtitle")).unwrap_or_else(|| "YouTube Music".into());
    let thumbnail_url =
        last_thumbnail_url(renderer.pointer("/thumbnailRenderer/musicThumbnailRenderer/thumbnail"));

    Some(SongItem {
        is_liked: db.is_song_liked(&video_id),
        is_downloaded: db.is_song_downloaded(&video_id),
        id: video_id,
        title,
        artist,
        album: None,
        duration_text: None,
        duration_seconds: None,
        thumbnail_url,
        set_video_id: None,
    })
}

pub fn parse_playlist_renderer(renderer: &Value) -> Option<PlaylistItem> {
    let raw_id = renderer
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(|v| v.as_str())?;
    if raw_id.is_empty() {
        return None;
    }
    // Exclude Liked Music pseudo-playlist (LM/VLLM) since it maps to Liked Songs.
    if raw_id == "LM" || raw_id == "VLLM" || raw_id == "FEmusic_liked_playlists" {
        return None;
    }
    // Must look like a playlist browseId (VL...)
    if !raw_id.starts_with("VL") && !raw_id.starts_with("PL") && !raw_id.starts_with("RD") {
        return None;
    }

    let clean_id = raw_id.strip_prefix("VL").unwrap_or(raw_id).to_string();
    let title = runs_text(renderer.get("title")).or_else(|| {
        renderer
            .pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text")
            .and_then(|t| runs_text(Some(t)))
    })?;

    if title.eq_ignore_ascii_case("Liked Music") || title.eq_ignore_ascii_case("Episodes for Later") {
        return None;
    }

    let subtitle = runs_text(renderer.get("subtitle")).or_else(|| {
        renderer
            .pointer("/flexColumns/1/musicResponsiveListItemFlexColumnRenderer/text")
            .and_then(|t| runs_text(Some(t)))
    });
    let thumbnail_url =
        last_thumbnail_url(renderer.pointer("/thumbnailRenderer/musicThumbnailRenderer/thumbnail"))
            .or_else(|| {
                last_thumbnail_url(renderer.pointer("/thumbnail/musicThumbnailRenderer/thumbnail"))
            });

    Some(PlaylistItem {
        id: clean_id,
        browse_id: Some(if raw_id.starts_with("VL") {
            raw_id.to_string()
        } else {
            format!("VL{raw_id}")
        }),
        name: title,
        subtitle,
        thumbnail_url,
        song_count: 0,
        is_editable: true,
    })
}

pub fn parse_home_shelves(json: &Value, db: &Database) -> Vec<HomeShelf> {
    let mut carousels = Vec::new();
    collect_by_key(json, "musicCarouselShelfRenderer", &mut carousels);

    let mut shelves = Vec::new();
    for shelf in carousels {
        let title = runs_text(
            shelf.pointer("/header/musicCarouselShelfBasicHeaderRenderer/title"),
        )
        .unwrap_or_else(|| "Recommended".into());

        let mut items = Vec::new();
        let mut seen = HashSet::new();
        if let Some(contents) = shelf.get("contents").and_then(|c| c.as_array()) {
            for c in contents {
                let song = c
                    .get("musicResponsiveListItemRenderer")
                    .and_then(|r| parse_responsive_song(r, db))
                    .or_else(|| {
                        c.get("musicTwoRowItemRenderer")
                            .and_then(|r| parse_two_row_song(r, db))
                    });
                if let Some(s) = song {
                    if seen.insert(s.id.clone()) {
                        items.push(s);
                    }
                }
            }
        }
        if !items.is_empty() {
            shelves.push(HomeShelf { title, items });
        }
    }

    // Also parse plain `musicShelfRenderer` (used in guest Home / Explore responses).
    let mut list_shelves = Vec::new();
    collect_by_key(json, "musicShelfRenderer", &mut list_shelves);
    for shelf in list_shelves {
        let title = runs_text(shelf.get("title")).unwrap_or_else(|| "Trending".into());
        let mut items = Vec::new();
        let mut seen = HashSet::new();
        if let Some(contents) = shelf.get("contents").and_then(|c| c.as_array()) {
            for c in contents {
                if let Some(s) = c
                    .get("musicResponsiveListItemRenderer")
                    .and_then(|r| parse_responsive_song(r, db))
                {
                    if seen.insert(s.id.clone()) {
                        items.push(s);
                    }
                }
            }
        }
        if !items.is_empty() {
            shelves.push(HomeShelf { title, items });
        }
    }
    shelves
}

pub fn parse_search_results(json: &Value, db: &Database) -> SearchResultPage {
    let mut resp_items = Vec::new();
    collect_by_key(json, "musicResponsiveListItemRenderer", &mut resp_items);

    let mut songs = Vec::new();
    let mut playlists = Vec::new();
    let mut seen_songs = HashSet::new();
    let mut seen_playlists = HashSet::new();

    for r in resp_items {
        if let Some(song) = parse_responsive_song(r, db) {
            if seen_songs.insert(song.id.clone()) {
                songs.push(song);
            }
        } else if let Some(pl) = parse_playlist_renderer(r) {
            if seen_playlists.insert(pl.id.clone()) {
                playlists.push(pl);
            }
        }
    }

    let continuation = extract_continuation_token(json);
    SearchResultPage {
        songs,
        playlists,
        continuation,
    }
}

pub fn parse_library_playlists(json: &Value) -> Vec<PlaylistItem> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    let mut two_rows = Vec::new();
    collect_by_key(json, "musicTwoRowItemRenderer", &mut two_rows);
    for r in two_rows {
        if let Some(p) = parse_playlist_renderer(r) {
            if seen.insert(p.id.clone()) {
                out.push(p);
            }
        }
    }

    let mut resp = Vec::new();
    collect_by_key(json, "musicResponsiveListItemRenderer", &mut resp);
    for r in resp {
        if let Some(p) = parse_playlist_renderer(r) {
            if seen.insert(p.id.clone()) {
                out.push(p);
            }
        }
    }

    out
}

pub fn parse_playlist_songs(json: &Value, db: &Database) -> Vec<SongItem> {
    let mut resp = Vec::new();
    collect_by_key(json, "musicResponsiveListItemRenderer", &mut resp);
    let mut songs = Vec::new();
    for r in resp {
        if let Some(s) = parse_responsive_song(r, db) {
            songs.push(s);
        }
    }
    songs
}

pub fn playlist_browse_id(playlist_id: &str) -> String {
    if playlist_id.starts_with("VL") {
        playlist_id.to_string()
    } else {
        format!("VL{playlist_id}")
    }
}
