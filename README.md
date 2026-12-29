# Kiwi

Minimal personal **YouTube Music** client written in **Rust** (Tauri 2) targeting both **Android** (`.apk`) and **iOS** (unsigned `.ipa` for AltStore / Feather / SideStore), modeled after Nugget's architecture.

## Features

1. **Dual Login (Primary & Premium)**
   - **Primary YouTube Account**: Drives Home recommendations (`FEmusic_home`), Library sync, Liked Songs (`VLLM`), playlists (`FEmusic_liked_playlists` + `VL<id>`), likes, and playlist create/delete.
   - **Premium Stream Account** *(optional)*: Used solely for playback/downloads (prioritizing `itag 141` 256kbps AAC via `aac256Chain`). Automatically falls back to Primary if not signed in.
   - Login uses a built-in Cookie / `cookies.txt` importer (same `SessionImporter` + `SAPISIDHASH` logic as Nugget) and verifies live against `account/account_menu`.
2. **Search**
   - Songs, Videos, Playlists, and All filters via InnerTube `/search` with pagination (`Load more`) and automatic offline fallback against local SQLite library.
3. **Library**
   - **Liked Songs** synced from YouTube Music
   - **Downloads** folder (offline audio saved to app data `downloads/`, playable with full seeking offline)
   - **Playlists** synced from YouTube Music, plus create/delete synced to your Primary account.
4. **PoToken, BotGuard, Auth & Fallback Chain**
   - `streaming/botguard.rs` ports Nugget's `BotGuardService` (`/api/jnn/v1/Create`, descramble, `/api/jnn/v1/GenerateIT`).
   - `ui/po_token.js` ports Nugget's `po_token.html` BotGuard VM runner inside the native WebView.
   - Optional **external PoToken server URL** (compatible with `bgutil-ytdlp-pot-provider` `/get_pot`).
   - `streaming/cipher.rs` fetches & caches `signatureTimestamp` from `player.js`.
   - `streaming/resolver.rs` mirrors Nugget's `ClientFallbackChain` (`VISIONOS` → `ANDROID_VR` → `TVHTML5_SIMPLY_EMBEDDED_PLAYER` → `IOS` → `TVHTML5` → `ANDROID` → `WEB_REMIX` → `WEB`, or `WEB_MUSIC`/`WEB_REMIX` first when Premium is active), performs 1 KiB `Range` validation, and invalidates cached PoTokens on HTTP 403.
   - `stream_proxy.rs` runs a loopback `127.0.0.1` HTTP Range proxy so `<audio>` on Android & iOS plays remote YouTube streams with the exact resolving client's `User-Agent` (avoiding CORS/403 issues) and seeks local downloads cleanly.
5. **GitHub Actions Builders**
   - `.github/workflows/nightly.yml`:
     - Android APK on `ubuntu-latest`
     - Unsigned iOS IPA on **`macos-15-intel`** (same `runs-on` as Nugget's `nightly.yml` to avoid long queues)
   - `.github/workflows/release.yml`: Manual `workflow_dispatch` release publisher (also defaults to `macos-15-intel`; change to `macos-26` if you want exact parity with Nugget's `release.yml`).

## How to Build on GitHub

1. Push this folder to a GitHub repository (`main` branch).
2. Open the **Actions** tab — **Kiwi Nightly Build (Android & iOS)** will run automatically.
3. Download artifacts:
   - `Kiwi-Android-APK` -> sideload on Android
   - `Kiwi-iOS-IPA` -> sideload via AltStore / SideStore / Feather

## How to Log In (Primary & Premium)

1. Open `https://music.youtube.com` in a desktop or mobile browser signed into the account.
2. Copy the full `Cookie` request header (DevTools → Network → any `music.youtube.com` request → Headers → `Cookie`) or export Netscape `cookies.txt`.
3. In Kiwi, tap **Login** → **Login Primary** (and optionally **Login Premium**) → paste cookies → **Verify & Save**.

> Note: Keep `cookies` private; they act as your signed-in YouTube session. Kiwi stores them only in its local SQLite database (`kiwi.db`).
