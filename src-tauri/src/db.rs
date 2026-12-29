use std::path::Path;
use std::sync::Mutex;

use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};

use crate::models::{
    AccountInfo, AppSettings, AuthState, DownloadEntry, PlaylistItem, SessionKind, SongItem,
};

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(db_path: &Path) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS sessions (
                kind TEXT PRIMARY KEY,
                auth_json TEXT NOT NULL,
                account_json TEXT,
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS songs (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                artist TEXT NOT NULL,
                album TEXT,
                duration_text TEXT,
                duration_seconds INTEGER,
                thumbnail_url TEXT,
                is_liked INTEGER NOT NULL DEFAULT 0,
                liked_position INTEGER
            );

            CREATE TABLE IF NOT EXISTS playlists (
                id TEXT PRIMARY KEY,
                browse_id TEXT,
                name TEXT NOT NULL,
                subtitle TEXT,
                thumbnail_url TEXT,
                song_count INTEGER NOT NULL DEFAULT 0,
                is_editable INTEGER NOT NULL DEFAULT 1,
                synced_at INTEGER
            );

            CREATE TABLE IF NOT EXISTS playlist_songs (
                playlist_id TEXT NOT NULL,
                song_id TEXT NOT NULL,
                position INTEGER NOT NULL,
                set_video_id TEXT,
                PRIMARY KEY (playlist_id, position)
            );

            CREATE TABLE IF NOT EXISTS downloads (
                video_id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                artist TEXT NOT NULL,
                album TEXT,
                thumbnail_url TEXT,
                duration_seconds INTEGER,
                file_path TEXT NOT NULL,
                mime_type TEXT NOT NULL,
                file_size INTEGER NOT NULL,
                itag INTEGER NOT NULL,
                bitrate INTEGER NOT NULL,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS play_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                video_id TEXT NOT NULL,
                played_at INTEGER NOT NULL
            );
            "#,
        )?;
        Ok(())
    }

    fn now_ts() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }

    // ---- Sessions ----

    pub fn save_session(
        &self,
        kind: SessionKind,
        auth: &AuthState,
        account: Option<&AccountInfo>,
    ) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let auth_json = serde_json::to_string(auth)?;
        let account_json = account.map(serde_json::to_string).transpose()?;
        conn.execute(
            "INSERT INTO sessions (kind, auth_json, account_json, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(kind) DO UPDATE SET
               auth_json = excluded.auth_json,
               account_json = COALESCE(excluded.account_json, sessions.account_json),
               updated_at = excluded.updated_at",
            params![kind.as_str(), auth_json, account_json, Self::now_ts()],
        )?;
        Ok(())
    }

    pub fn load_session(&self, kind: SessionKind) -> Result<(Option<AuthState>, Option<AccountInfo>)> {
        let conn = self.conn.lock().unwrap();
        let row: Option<(String, Option<String>)> = conn
            .query_row(
                "SELECT auth_json, account_json FROM sessions WHERE kind = ?1",
                params![kind.as_str()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        match row {
            Some((auth_s, acc_s)) => {
                let auth: AuthState = serde_json::from_str(&auth_s)?;
                let acc: Option<AccountInfo> =
                    acc_s.as_deref().map(serde_json::from_str).transpose()?;
                Ok((Some(auth), acc))
            }
            None => Ok((None, None)),
        }
    }

    pub fn delete_session(&self, kind: SessionKind) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM sessions WHERE kind = ?1", params![kind.as_str()])?;
        Ok(())
    }

    // ---- Settings ----

    pub fn load_settings(&self) -> Result<AppSettings> {
        let conn = self.conn.lock().unwrap();
        let mut s = AppSettings::default();
        let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        for row in rows.flatten() {
            match row.0.as_str() {
                "content_country" => s.content_country = row.1,
                "audio_quality" => s.audio_quality = row.1,
                "download_quality" => s.download_quality = row.1,
                "external_pot_url" => {
                    s.external_pot_url = if row.1.trim().is_empty() {
                        None
                    } else {
                        Some(row.1)
                    }
                }
                _ => {}
            }
        }
        Ok(s)
    }

    pub fn save_settings(&self, s: &AppSettings) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let pairs = [
            ("content_country", s.content_country.clone()),
            ("audio_quality", s.audio_quality.clone()),
            ("download_quality", s.download_quality.clone()),
            (
                "external_pot_url",
                s.external_pot_url.clone().unwrap_or_default(),
            ),
        ];
        for (k, v) in pairs {
            conn.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![k, v],
            )?;
        }
        Ok(())
    }

    // ---- Songs & Likes ----

    pub fn upsert_song(&self, song: &SongItem) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO songs (id, title, artist, album, duration_text, duration_seconds, thumbnail_url)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET
               title = excluded.title,
               artist = excluded.artist,
               album = COALESCE(excluded.album, songs.album),
               duration_text = COALESCE(excluded.duration_text, songs.duration_text),
               duration_seconds = COALESCE(excluded.duration_seconds, songs.duration_seconds),
               thumbnail_url = COALESCE(excluded.thumbnail_url, songs.thumbnail_url)",
            params![
                song.id,
                song.title,
                song.artist,
                song.album,
                song.duration_text,
                song.duration_seconds.map(|d| d as i64),
                song.thumbnail_url
            ],
        )?;
        Ok(())
    }

    pub fn replace_liked_songs(&self, songs: &[SongItem]) -> Result<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("UPDATE songs SET is_liked = 0, liked_position = NULL", [])?;
        for (idx, s) in songs.iter().enumerate() {
            tx.execute(
                "INSERT INTO songs (id, title, artist, album, duration_text, duration_seconds, thumbnail_url, is_liked, liked_position)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8)
                 ON CONFLICT(id) DO UPDATE SET
                   title = excluded.title,
                   artist = excluded.artist,
                   album = COALESCE(excluded.album, songs.album),
                   duration_text = COALESCE(excluded.duration_text, songs.duration_text),
                   duration_seconds = COALESCE(excluded.duration_seconds, songs.duration_seconds),
                   thumbnail_url = COALESCE(excluded.thumbnail_url, songs.thumbnail_url),
                   is_liked = 1,
                   liked_position = excluded.liked_position",
                params![
                    s.id,
                    s.title,
                    s.artist,
                    s.album,
                    s.duration_text,
                    s.duration_seconds.map(|d| d as i64),
                    s.thumbnail_url,
                    idx as i64
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn set_song_liked(&self, song: &SongItem, liked: bool) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let pos: Option<i64> = if liked {
            let min_pos: Option<i64> = conn
                .query_row("SELECT MIN(liked_position) FROM songs WHERE is_liked = 1", [], |r| r.get(0))
                .ok()
                .flatten();
            Some(min_pos.unwrap_or(0) - 1)
        } else {
            None
        };
        conn.execute(
            "INSERT INTO songs (id, title, artist, album, duration_text, duration_seconds, thumbnail_url, is_liked, liked_position)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(id) DO UPDATE SET
               is_liked = excluded.is_liked,
               liked_position = excluded.liked_position",
            params![
                song.id,
                song.title,
                song.artist,
                song.album,
                song.duration_text,
                song.duration_seconds.map(|d| d as i64),
                song.thumbnail_url,
                if liked { 1 } else { 0 },
                pos
            ],
        )?;
        Ok(())
    }

    pub fn get_liked_songs(&self) -> Result<Vec<SongItem>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT s.id, s.title, s.artist, s.album, s.duration_text, s.duration_seconds, s.thumbnail_url,
                    s.is_liked, EXISTS(SELECT 1 FROM downloads d WHERE d.video_id = s.id)
             FROM songs s
             WHERE s.is_liked = 1
             ORDER BY COALESCE(s.liked_position, 999999) ASC, s.title ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(SongItem {
                id: r.get(0)?,
                title: r.get(1)?,
                artist: r.get(2)?,
                album: r.get(3)?,
                duration_text: r.get(4)?,
                duration_seconds: r.get::<_, Option<i64>>(5)?.map(|v| v as u64),
                thumbnail_url: r.get(6)?,
                is_liked: r.get::<_, i64>(7)? != 0,
                is_downloaded: r.get::<_, i64>(8)? != 0,
                set_video_id: None,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn search_local_songs(&self, query: &str) -> Result<Vec<SongItem>> {
        let conn = self.conn.lock().unwrap();
        let pattern = format!("%{}%", query.trim());
        let mut stmt = conn.prepare(
            "SELECT s.id, s.title, s.artist, s.album, s.duration_text, s.duration_seconds, s.thumbnail_url,
                    s.is_liked, EXISTS(SELECT 1 FROM downloads d WHERE d.video_id = s.id)
             FROM songs s
             WHERE s.title LIKE ?1 OR s.artist LIKE ?1
             LIMIT 50",
        )?;
        let rows = stmt.query_map(params![pattern], |r| {
            Ok(SongItem {
                id: r.get(0)?,
                title: r.get(1)?,
                artist: r.get(2)?,
                album: r.get(3)?,
                duration_text: r.get(4)?,
                duration_seconds: r.get::<_, Option<i64>>(5)?.map(|v| v as u64),
                thumbnail_url: r.get(6)?,
                is_liked: r.get::<_, i64>(7)? != 0,
                is_downloaded: r.get::<_, i64>(8)? != 0,
                set_video_id: None,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    // ---- Playlists ----

    pub fn replace_playlists(&self, playlists: &[PlaylistItem]) -> Result<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let now = Self::now_ts();
        tx.execute("DELETE FROM playlists", [])?;
        for p in playlists {
            tx.execute(
                "INSERT INTO playlists (id, browse_id, name, subtitle, thumbnail_url, song_count, is_editable, synced_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    p.id,
                    p.browse_id,
                    p.name,
                    p.subtitle,
                    p.thumbnail_url,
                    p.song_count as i64,
                    if p.is_editable { 1 } else { 0 },
                    now
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn upsert_playlist(&self, p: &PlaylistItem) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO playlists (id, browse_id, name, subtitle, thumbnail_url, song_count, is_editable, synced_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name,
               subtitle = COALESCE(excluded.subtitle, playlists.subtitle),
               thumbnail_url = COALESCE(excluded.thumbnail_url, playlists.thumbnail_url),
               song_count = excluded.song_count,
               synced_at = excluded.synced_at",
            params![
                p.id,
                p.browse_id,
                p.name,
                p.subtitle,
                p.thumbnail_url,
                p.song_count as i64,
                if p.is_editable { 1 } else { 0 },
                Self::now_ts()
            ],
        )?;
        Ok(())
    }

    pub fn delete_playlist(&self, id: &str) -> Result<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM playlist_songs WHERE playlist_id = ?1", params![id])?;
        tx.execute("DELETE FROM playlists WHERE id = ?1", params![id])?;
        tx.commit()?;
        Ok(())
    }

    pub fn get_playlists(&self) -> Result<Vec<PlaylistItem>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, browse_id, name, subtitle, thumbnail_url, song_count, is_editable
             FROM playlists ORDER BY name ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(PlaylistItem {
                id: r.get(0)?,
                browse_id: r.get(1)?,
                name: r.get(2)?,
                subtitle: r.get(3)?,
                thumbnail_url: r.get(4)?,
                song_count: r.get::<_, i64>(5)?.max(0) as u32,
                is_editable: r.get::<_, i64>(6)? != 0,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn replace_playlist_songs(&self, playlist_id: &str, songs: &[SongItem]) -> Result<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM playlist_songs WHERE playlist_id = ?1",
            params![playlist_id],
        )?;
        for (idx, s) in songs.iter().enumerate() {
            tx.execute(
                "INSERT INTO songs (id, title, artist, album, duration_text, duration_seconds, thumbnail_url)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(id) DO UPDATE SET
                   title = excluded.title,
                   artist = excluded.artist,
                   thumbnail_url = COALESCE(excluded.thumbnail_url, songs.thumbnail_url)",
                params![
                    s.id,
                    s.title,
                    s.artist,
                    s.album,
                    s.duration_text,
                    s.duration_seconds.map(|d| d as i64),
                    s.thumbnail_url
                ],
            )?;
            tx.execute(
                "INSERT INTO playlist_songs (playlist_id, song_id, position, set_video_id)
                 VALUES (?1, ?2, ?3, ?4)",
                params![playlist_id, s.id, idx as i64, s.set_video_id],
            )?;
        }
        tx.execute(
            "UPDATE playlists SET song_count = ?1 WHERE id = ?2",
            params![songs.len() as i64, playlist_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn get_playlist_songs(&self, playlist_id: &str) -> Result<Vec<SongItem>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT s.id, s.title, s.artist, s.album, s.duration_text, s.duration_seconds, s.thumbnail_url,
                    s.is_liked, EXISTS(SELECT 1 FROM downloads d WHERE d.video_id = s.id), ps.set_video_id
             FROM playlist_songs ps
             JOIN songs s ON s.id = ps.song_id
             WHERE ps.playlist_id = ?1
             ORDER BY ps.position ASC",
        )?;
        let rows = stmt.query_map(params![playlist_id], |r| {
            Ok(SongItem {
                id: r.get(0)?,
                title: r.get(1)?,
                artist: r.get(2)?,
                album: r.get(3)?,
                duration_text: r.get(4)?,
                duration_seconds: r.get::<_, Option<i64>>(5)?.map(|v| v as u64),
                thumbnail_url: r.get(6)?,
                is_liked: r.get::<_, i64>(7)? != 0,
                is_downloaded: r.get::<_, i64>(8)? != 0,
                set_video_id: r.get(9)?,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    // ---- Downloads ----

    pub fn save_download(&self, entry: &DownloadEntry) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO downloads (video_id, title, artist, album, thumbnail_url, duration_seconds, file_path, mime_type, file_size, itag, bitrate, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(video_id) DO UPDATE SET
               file_path = excluded.file_path,
               mime_type = excluded.mime_type,
               file_size = excluded.file_size,
               itag = excluded.itag,
               bitrate = excluded.bitrate,
               created_at = excluded.created_at",
            params![
                entry.video_id,
                entry.title,
                entry.artist,
                entry.album,
                entry.thumbnail_url,
                entry.duration_seconds.map(|d| d as i64),
                entry.file_path,
                entry.mime_type,
                entry.file_size as i64,
                entry.itag,
                entry.bitrate,
                entry.created_at
            ],
        )?;
        Ok(())
    }

    pub fn get_download(&self, video_id: &str) -> Result<Option<DownloadEntry>> {
        let conn = self.conn.lock().unwrap();
        let entry = conn
            .query_row(
                "SELECT video_id, title, artist, album, thumbnail_url, duration_seconds, file_path, mime_type, file_size, itag, bitrate, created_at
                 FROM downloads WHERE video_id = ?1",
                params![video_id],
                |r| {
                    Ok(DownloadEntry {
                        video_id: r.get(0)?,
                        title: r.get(1)?,
                        artist: r.get(2)?,
                        album: r.get(3)?,
                        thumbnail_url: r.get(4)?,
                        duration_seconds: r.get::<_, Option<i64>>(5)?.map(|v| v as u64),
                        file_path: r.get(6)?,
                        mime_type: r.get(7)?,
                        file_size: r.get::<_, i64>(8)?.max(0) as u64,
                        itag: r.get(9)?,
                        bitrate: r.get(10)?,
                        created_at: r.get(11)?,
                    })
                },
            )
            .optional()?;
        Ok(entry)
    }

    pub fn list_downloads(&self) -> Result<Vec<DownloadEntry>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT video_id, title, artist, album, thumbnail_url, duration_seconds, file_path, mime_type, file_size, itag, bitrate, created_at
             FROM downloads ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(DownloadEntry {
                video_id: r.get(0)?,
                title: r.get(1)?,
                artist: r.get(2)?,
                album: r.get(3)?,
                thumbnail_url: r.get(4)?,
                duration_seconds: r.get::<_, Option<i64>>(5)?.map(|v| v as u64),
                file_path: r.get(6)?,
                mime_type: r.get(7)?,
                file_size: r.get::<_, i64>(8)?.max(0) as u64,
                itag: r.get(9)?,
                bitrate: r.get(10)?,
                created_at: r.get(11)?,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn delete_download(&self, video_id: &str) -> Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let path: Option<String> = conn
            .query_row(
                "SELECT file_path FROM downloads WHERE video_id = ?1",
                params![video_id],
                |r| r.get(0),
            )
            .optional()?;
        conn.execute("DELETE FROM downloads WHERE video_id = ?1", params![video_id])?;
        Ok(path)
    }

    pub fn record_play(&self, video_id: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO play_history (video_id, played_at) VALUES (?1, ?2)",
            params![video_id, Self::now_ts()],
        )?;
        Ok(())
    }

    pub fn get_recent_songs(&self, limit: usize) -> Result<Vec<SongItem>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT s.id, s.title, s.artist, s.album, s.duration_text, s.duration_seconds, s.thumbnail_url,
                    s.is_liked, EXISTS(SELECT 1 FROM downloads d WHERE d.video_id = s.id)
             FROM play_history h
             JOIN songs s ON s.id = h.video_id
             GROUP BY s.id
             ORDER BY MAX(h.played_at) DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |r| {
            Ok(SongItem {
                id: r.get(0)?,
                title: r.get(1)?,
                artist: r.get(2)?,
                album: r.get(3)?,
                duration_text: r.get(4)?,
                duration_seconds: r.get::<_, Option<i64>>(5)?.map(|v| v as u64),
                thumbnail_url: r.get(6)?,
                is_liked: r.get::<_, i64>(7)? != 0,
                is_downloaded: r.get::<_, i64>(8)? != 0,
                set_video_id: None,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn get_forgotten_favorites(&self, limit: usize) -> Result<Vec<SongItem>> {
        let conn = self.conn.lock().unwrap();
        let cutoff = Self::now_ts() - 14 * 86_400;
        let mut stmt = conn.prepare(
            "SELECT s.id, s.title, s.artist, s.album, s.duration_text, s.duration_seconds, s.thumbnail_url,
                    s.is_liked, EXISTS(SELECT 1 FROM downloads d WHERE d.video_id = s.id),
                    MAX(h.played_at) AS last_played
             FROM songs s
             LEFT JOIN play_history h ON h.video_id = s.id
             WHERE s.is_liked = 1
             GROUP BY s.id
             HAVING last_played IS NULL OR last_played < ?1
             ORDER BY COALESCE(last_played, 0) ASC, COALESCE(s.liked_position, 999999) DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![cutoff, limit as i64], |r| {
            Ok(SongItem {
                id: r.get(0)?,
                title: r.get(1)?,
                artist: r.get(2)?,
                album: r.get(3)?,
                duration_text: r.get(4)?,
                duration_seconds: r.get::<_, Option<i64>>(5)?.map(|v| v as u64),
                thumbnail_url: r.get(6)?,
                is_liked: r.get::<_, i64>(7)? != 0,
                is_downloaded: r.get::<_, i64>(8)? != 0,
                set_video_id: None,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn is_song_liked(&self, video_id: &str) -> bool {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT is_liked FROM songs WHERE id = ?1",
            params![video_id],
            |r| r.get::<_, i64>(0),
        )
        .map(|v| v != 0)
        .unwrap_or(false)
    }

    pub fn is_song_downloaded(&self, video_id: &str) -> bool {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT 1 FROM downloads WHERE video_id = ?1",
            params![video_id],
            |_| Ok(()),
        )
        .is_ok()
    }
}
