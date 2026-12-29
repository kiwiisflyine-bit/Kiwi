use std::collections::HashSet;

use serde_json::Value;

use crate::db::Database;
use crate::innertube::json_helpers::{
    collect_by_key, extract_continuation_token, last_thumbnail_url, parse_duration_seconds,
    runs_text,
};
use crate::models::{
    AlbumDetail, AlbumItem, HomeChip, HomeFeedResponse, HomeItem, HomeShelf, PlaylistItem,
    SearchResultPage, SongItem,
};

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

fn is_community_section_title(title: &str) -> bool {
    let lower = title.to_lowercase();
    lower.contains("trending community") || lower.contains("from the community")
}

fn parse_home_chips(json: &Value) -> Vec<HomeChip> {
    let mut clouds = Vec::new();
    collect_by_key(json, "chipCloudRenderer", &mut clouds);
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    for cloud in clouds {
        let Some(chips) = cloud.get("chips").and_then(|c| c.as_array()) else {
            continue;
        };
        for c in chips {
            let Some(r) = c.get("chipCloudChipRenderer") else {
                continue;
            };
            let title = runs_text(r.get("text"))
                .unwrap_or_default()
                .trim()
                .to_string();
            if title.is_empty() || !seen.insert(title.to_lowercase()) {
                continue;
            }
            let nav = r
                .get("navigationEndpoint")
                .or_else(|| r.get("onSelectedCommand"));
            let params = nav
                .and_then(|n| n.pointer("/browseEndpoint/params"))
                .and_then(|p| p.as_str())
                .filter(|s| !s.is_empty())
                .map(String::from);
            out.push(HomeChip { title, params });
        }
        if !out.is_empty() {
            break;
        }
    }
    out
}

fn parse_home_items(contents: &[Value], db: &Database) -> Vec<HomeItem> {
    let mut items = Vec::new();
    let mut seen_songs = HashSet::new();
    let mut seen_playlists = HashSet::new();

    for c in contents {
        if let Some(r) = c.get("musicResponsiveListItemRenderer") {
            if let Some(s) = parse_responsive_song(r, db) {
                if seen_songs.insert(s.id.clone()) {
                    items.push(HomeItem::Song(s));
                }
            } else if let Some(p) = parse_playlist_renderer(r) {
                if seen_playlists.insert(p.id.clone()) {
                    items.push(HomeItem::Playlist(p));
                }
            }
        } else if let Some(r) = c.get("musicTwoRowItemRenderer") {
            if let Some(s) = parse_two_row_song(r, db) {
                if seen_songs.insert(s.id.clone()) {
                    items.push(HomeItem::Song(s));
                }
            } else if let Some(p) = parse_playlist_renderer(r) {
                if seen_playlists.insert(p.id.clone()) {
                    items.push(HomeItem::Playlist(p));
                }
            }
        }
    }
    items
}

fn build_home_shelf(raw_title: String, items: Vec<HomeItem>, idx: usize) -> Option<HomeShelf> {
    if items.is_empty() || is_community_section_title(&raw_title) {
        return None;
    }
    let lower = raw_title.to_lowercase();
    let all_songs = items.iter().all(|i| matches!(i, HomeItem::Song(_)));

    let (id, title, layout) = if lower.contains("quick pick") {
        ("quick_picks".to_string(), "Quick Picks".to_string(), "songs_grid")
    } else if lower.contains("listen again") || lower.contains("keep listening") {
        ("keep_listening".to_string(), "Keep Listening".to_string(), "cards")
    } else if lower.contains("forgotten") {
        (
            "forgotten_favorites".to_string(),
            "Forgotten Favorites".to_string(),
            "songs_grid",
        )
    } else {
        let layout = if all_songs { "songs_grid" } else { "cards" };
        (format!("homepage_{idx}"), raw_title, layout)
    };

    Some(HomeShelf {
        id,
        title,
        layout: layout.to_string(),
        items,
    })
}

fn parse_home_sections_from_json(json: &Value, db: &Database) -> Vec<HomeShelf> {
    let section_contents = json
        .pointer("/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents")
        .or_else(|| json.pointer("/continuationContents/sectionListContinuation/contents"))
        .and_then(|c| c.as_array());

    let mut shelves = Vec::new();
    let mut idx = 0usize;

    if let Some(sections) = section_contents {
        for sec in sections {
            if let Some(carousel) = sec.get("musicCarouselShelfRenderer") {
                let title = runs_text(
                    carousel.pointer("/header/musicCarouselShelfBasicHeaderRenderer/title"),
                )
                .unwrap_or_else(|| "Recommended".into());
                if let Some(contents) = carousel.get("contents").and_then(|c| c.as_array()) {
                    let items = parse_home_items(contents, db);
                    if let Some(s) = build_home_shelf(title, items, idx) {
                        shelves.push(s);
                        idx += 1;
                    }
                }
            } else if let Some(immersive) = sec.get("musicImmersiveCarouselShelfRenderer") {
                let title = runs_text(
                    immersive.pointer("/header/musicCarouselShelfBasicHeaderRenderer/title"),
                )
                .unwrap_or_else(|| "Featured".into());
                if let Some(contents) = immersive.get("contents").and_then(|c| c.as_array()) {
                    let items = parse_home_items(contents, db);
                    if let Some(s) = build_home_shelf(title, items, idx) {
                        shelves.push(s);
                        idx += 1;
                    }
                }
            } else if let Some(shelf) = sec.get("musicShelfRenderer") {
                let title = runs_text(
                    shelf.pointer("/header/musicShelfHeaderRenderer/title"),
                )
                .or_else(|| runs_text(shelf.get("title")))
                .unwrap_or_else(|| "Trending".into());
                if let Some(contents) = shelf.get("contents").and_then(|c| c.as_array()) {
                    let items = parse_home_items(contents, db);
                    if let Some(s) = build_home_shelf(title, items, idx) {
                        shelves.push(s);
                        idx += 1;
                    }
                }
            } else if let Some(grid) = sec.get("gridRenderer") {
                let title = runs_text(grid.pointer("/header/gridHeaderRenderer/title"))
                    .unwrap_or_else(|| "More".into());
                if let Some(raw_items) = grid.get("items").and_then(|c| c.as_array()) {
                    let items = parse_home_items(raw_items, db);
                    if let Some(s) = build_home_shelf(title, items, idx) {
                        shelves.push(s);
                        idx += 1;
                    }
                }
            }
        }
    }

    // Fallback recursive scan if the response didn't use the standard singleColumn path.
    if shelves.is_empty() {
        let mut carousels = Vec::new();
        collect_by_key(json, "musicCarouselShelfRenderer", &mut carousels);
        for carousel in carousels {
            let title = runs_text(
                carousel.pointer("/header/musicCarouselShelfBasicHeaderRenderer/title"),
            )
            .unwrap_or_else(|| "Recommended".into());
            if let Some(contents) = carousel.get("contents").and_then(|c| c.as_array()) {
                let items = parse_home_items(contents, db);
                if let Some(s) = build_home_shelf(title, items, idx) {
                    shelves.push(s);
                    idx += 1;
                }
            }
        }
        let mut list_shelves = Vec::new();
        collect_by_key(json, "musicShelfRenderer", &mut list_shelves);
        for shelf in list_shelves {
            let title = runs_text(shelf.pointer("/header/musicShelfHeaderRenderer/title"))
                .or_else(|| runs_text(shelf.get("title")))
                .unwrap_or_else(|| "Trending".into());
            if let Some(contents) = shelf.get("contents").and_then(|c| c.as_array()) {
                let items = parse_home_items(contents, db);
                if let Some(s) = build_home_shelf(title, items, idx) {
                    shelves.push(s);
                    idx += 1;
                }
            }
        }
    }

    shelves
}

pub fn parse_home_page(json: &Value, db: &Database) -> HomeFeedResponse {
    let chips = parse_home_chips(json);
    let shelves = parse_home_sections_from_json(json, db);
    let continuation = json
        .pointer("/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/continuations/0/nextContinuationData/continuation")
        .or_else(|| {
            json.pointer("/continuationContents/sectionListContinuation/continuations/0/nextContinuationData/continuation")
        })
        .and_then(|v| v.as_str())
        .map(String::from)
        .or_else(|| extract_continuation_token(json));
    HomeFeedResponse {
        chips,
        shelves,
        continuation,
    }
}

pub fn parse_home_continuation(json: &Value, db: &Database) -> HomeFeedResponse {
    let shelves = parse_home_sections_from_json(json, db);
    let continuation = json
        .pointer("/continuationContents/sectionListContinuation/continuations/0/nextContinuationData/continuation")
        .and_then(|v| v.as_str())
        .map(String::from)
        .or_else(|| extract_continuation_token(json));
    HomeFeedResponse {
        chips: vec![],
        shelves,
        continuation,
    }
}

pub fn parse_radio_songs(json: &Value, db: &Database) -> Vec<SongItem> {
    let mut renderers = Vec::new();
    collect_by_key(json, "playlistPanelVideoRenderer", &mut renderers);
    let mut songs = Vec::new();
    let mut seen = HashSet::new();

    for r in renderers {
        let Some(video_id) = r.get("videoId").and_then(|v| v.as_str()) else {
            continue;
        };
        if video_id.is_empty() || !seen.insert(video_id.to_string()) {
            continue;
        }
        let title = runs_text(r.get("title")).unwrap_or_else(|| "Unknown".into());
        let artist_raw = runs_text(r.get("shortBylineText"))
            .or_else(|| runs_text(r.get("longBylineText")))
            .unwrap_or_else(|| "YouTube Music".into());
        let artist = artist_raw
            .split(" • ")
            .next()
            .unwrap_or(&artist_raw)
            .trim()
            .to_string();
        let duration_text = runs_text(r.get("lengthText"));
        let duration_seconds = duration_text.as_deref().and_then(parse_duration_seconds);
        let thumbnail_url = last_thumbnail_url(r.get("thumbnail"));

        songs.push(SongItem {
            is_liked: db.is_song_liked(video_id),
            is_downloaded: db.is_song_downloaded(video_id),
            id: video_id.to_string(),
            title,
            artist: if artist.is_empty() {
                "YouTube Music".into()
            } else {
                artist
            },
            album: None,
            duration_text,
            duration_seconds,
            thumbnail_url,
            set_video_id: None,
        });
    }
    songs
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

pub fn extract_next_tab_browse_id(json: &Value, title_contains: &str) -> Option<String> {
    let tabs = json
        .pointer("/contents/singleColumnMusicWatchNextResultsRenderer/tabbedRenderer/watchNextTabbedResultsRenderer/tabs")
        .and_then(|t| t.as_array())?;
    let needle = title_contains.to_lowercase();
    for tab in tabs {
        let Some(r) = tab.get("tabRenderer") else {
            continue;
        };
        let title = r
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_lowercase();
        if title.contains(&needle) {
            if let Some(id) = r
                .pointer("/endpoint/browseEndpoint/browseId")
                .and_then(|v| v.as_str())
            {
                if !id.is_empty() {
                    return Some(id.to_string());
                }
            }
        }
    }
    None
}

pub fn parse_album_renderer(renderer: &Value) -> Option<AlbumItem> {
    let browse_id = renderer
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(|v| v.as_str())?;
    if !browse_id.starts_with("MPREb_") && !browse_id.starts_with("OLAK5uy_") {
        let page_type = renderer
            .pointer("/navigationEndpoint/browseEndpoint/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if page_type != "MUSIC_PAGE_TYPE_ALBUM" {
            return None;
        }
    }

    let title = runs_text(renderer.get("title")).or_else(|| {
        renderer
            .pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text")
            .and_then(|t| runs_text(Some(t)))
    })?;
    if title.trim().is_empty() {
        return None;
    }

    let subtitle_raw = runs_text(renderer.get("subtitle"))
        .or_else(|| {
            renderer
                .pointer("/flexColumns/1/musicResponsiveListItemFlexColumnRenderer/text")
                .and_then(|t| runs_text(Some(t)))
        })
        .unwrap_or_default();

    let mut artist = String::new();
    let mut year_or_meta: Option<String> = None;
    for part in subtitle_raw.split(" • ") {
        let p = part.trim();
        if p.is_empty() || matches!(p, "Album" | "Single" | "EP" | "Playlist") {
            continue;
        }
        if p.len() == 4 && p.chars().all(|c| c.is_ascii_digit()) {
            year_or_meta = Some(p.to_string());
        } else if artist.is_empty() {
            artist = p.to_string();
        } else if year_or_meta.is_none() {
            year_or_meta = Some(p.to_string());
        }
    }

    let thumbnail_url =
        last_thumbnail_url(renderer.pointer("/thumbnailRenderer/musicThumbnailRenderer/thumbnail"))
            .or_else(|| {
                last_thumbnail_url(renderer.pointer("/thumbnail/musicThumbnailRenderer/thumbnail"))
            });

    Some(AlbumItem {
        id: browse_id.to_string(),
        title,
        artist: if artist.is_empty() {
            "YouTube Music".into()
        } else {
            artist
        },
        subtitle: if subtitle_raw.is_empty() {
            None
        } else {
            Some(subtitle_raw)
        },
        thumbnail_url,
        song_count: None,
        duration_text: None,
        saves_text: year_or_meta,
    })
}

pub fn parse_recommended_albums(json: &Value) -> Vec<AlbumItem> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    let mut two_rows = Vec::new();
    collect_by_key(json, "musicTwoRowItemRenderer", &mut two_rows);
    for r in two_rows {
        if let Some(album) = parse_album_renderer(r) {
            if seen.insert(album.id.clone()) {
                out.push(album);
            }
        }
    }

    let mut resp = Vec::new();
    collect_by_key(json, "musicResponsiveListItemRenderer", &mut resp);
    for r in resp {
        if let Some(album) = parse_album_renderer(r) {
            if seen.insert(album.id.clone()) {
                out.push(album);
            }
        }
    }

    out
}

pub fn parse_album_detail(json: &Value, browse_id: &str, db: &Database) -> AlbumDetail {
    let header = json
        .pointer("/header/musicResponsiveHeaderRenderer")
        .or_else(|| json.pointer("/header/musicDetailHeaderRenderer"));

    let title = header
        .and_then(|h| runs_text(h.get("title")))
        .unwrap_or_else(|| "Album".into());

    let subtitle = header.and_then(|h| runs_text(h.get("subtitle")));
    let second_subtitle = header.and_then(|h| runs_text(h.get("secondSubtitle")));
    let strapline = header
        .and_then(|h| runs_text(h.get("straplineTextOne")))
        .unwrap_or_default();

    let mut artist = strapline;
    if artist.is_empty() {
        if let Some(sub) = subtitle.as_deref() {
            for part in sub.split(" • ") {
                let p = part.trim();
                if p.is_empty() || matches!(p, "Album" | "Single" | "EP") {
                    continue;
                }
                if p.len() == 4 && p.chars().all(|c| c.is_ascii_digit()) {
                    continue;
                }
                artist = p.to_string();
                break;
            }
        }
    }

    let mut song_count: Option<u32> = None;
    let mut duration_text: Option<String> = None;
    if let Some(meta) = second_subtitle.as_deref() {
        for part in meta.split(" • ") {
            let p = part.trim();
            let lower = p.to_lowercase();
            if lower.contains("song") || lower.contains("track") {
                if let Some(num_s) = p.split_whitespace().next() {
                    song_count = num_s.replace(',', "").parse::<u32>().ok();
                }
            } else if lower.contains("min") || lower.contains("hour") || lower.contains("sec") {
                duration_text = Some(p.to_string());
            }
        }
    }

    let thumbnail_url = header
        .and_then(|h| last_thumbnail_url(h.pointer("/thumbnail/musicThumbnailRenderer/thumbnail")))
        .or_else(|| {
            header.and_then(|h| {
                last_thumbnail_url(h.pointer("/thumbnail/croppedSquareThumbnailRenderer/thumbnail"))
            })
        });

    let mut resp = Vec::new();
    collect_by_key(json, "musicResponsiveListItemRenderer", &mut resp);
    let mut songs = Vec::new();
    for r in resp {
        if let Some(mut s) = parse_responsive_song(r, db) {
            if s.artist == "YouTube Music" && !artist.is_empty() {
                s.artist = artist.clone();
            }
            if s.thumbnail_url.is_none() {
                s.thumbnail_url = thumbnail_url.clone();
            }
            if s.album.is_none() {
                s.album = Some(title.clone());
            }
            songs.push(s);
        }
    }

    if song_count.is_none() && !songs.is_empty() {
        song_count = Some(songs.len() as u32);
    }

    AlbumDetail {
        album: AlbumItem {
            id: browse_id.to_string(),
            title,
            artist: if artist.is_empty() {
                "YouTube Music".into()
            } else {
                artist
            },
            subtitle,
            thumbnail_url,
            song_count,
            duration_text,
            saves_text: None,
        },
        songs,
    }
}

pub fn parse_plain_lyrics(json: &Value) -> Vec<String> {
    let mut shelves = Vec::new();
    collect_by_key(json, "musicDescriptionShelfRenderer", &mut shelves);
    for s in shelves {
        if let Some(text) = runs_text(s.get("description")) {
            let lines: Vec<String> = text
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect();
            if !lines.is_empty() {
                return lines;
            }
        }
    }
    vec![]
}
