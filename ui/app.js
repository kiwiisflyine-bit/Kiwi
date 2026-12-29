(function () {
  const { invoke } = window.__TAURI__.core;

  const state = {
    tab: "home",
    searchFilter: "songs",
    searchContinuation: null,
    searchQuery: "",
    queue: [],
    queueIndex: -1,
    currentSong: null,
    currentPlaylistId: null,
    subviewSongs: [],
    loginKind: "primary",
    sessionId: Math.random().toString(36).slice(2, 14),
    sessionStatus: null,
    potReady: false,
  };

  const audio = document.getElementById("audio");

  // ---- Utilities ----
  function $(id) {
    return document.getElementById(id);
  }

  let toastTimer = null;
  function showToast(msg, isErr = false) {
    const el = $("toast");
    el.textContent = msg;
    el.style.borderColor = isErr ? "#e25d5d" : "#7cc43e";
    el.classList.remove("hidden");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.classList.add("hidden"), isErr ? 7500 : 3200);
  }

  function fmtTime(sec) {
    if (!sec || isNaN(sec)) return "0:00";
    const s = Math.floor(sec);
    const m = Math.floor(s / 60);
    const r = s % 60;
    return `${m}:${r.toString().padStart(2, "0")}`;
  }

  function fmtBytes(bytes) {
    if (!bytes) return "";
    const mb = bytes / (1024 * 1024);
    return `${mb.toFixed(1)} MB`;
  }

  function esc(str) {
    return (str || "").replace(/[&<>"']/g, (c) => ({
      "&": "&amp;",
      "<": "&lt;",
      ">": "&gt;",
      '"': "&quot;",
      "'": "&#39;",
    }[c]));
  }

  // ---- Navigation ----
  function switchTab(tab) {
    state.tab = tab;
    document.querySelectorAll(".view").forEach((v) => v.classList.remove("active"));
    document.querySelectorAll(".tab").forEach((t) => t.classList.remove("active"));
    $(`view-${tab}`).classList.add("active");
    document.querySelector(`.tab[data-tab="${tab}"]`).classList.add("active");
    $("page-title").textContent = tab[0].toUpperCase() + tab.slice(1);
    if (tab !== "library") $("library-detail").classList.add("hidden");
    if (tab === "library") refreshLibrary();
    if (tab === "home") loadHome();
  }

  document.querySelectorAll(".tab").forEach((btn) => {
    btn.addEventListener("click", () => switchTab(btn.dataset.tab));
  });

  // ---- Sessions & Settings ----
  async function refreshSessionStatus() {
    try {
      const s = await invoke("get_session_status");
      state.sessionStatus = s;

      const badge = $("account-badge");
      if (s.primary_logged_in) {
        badge.textContent = s.primary_account?.name?.split(" ")[0] || "Account";
      } else {
        badge.textContent = "Login";
      }

      const pPill = $("primary-pill");
      if (s.primary_logged_in) {
        pPill.textContent = "Signed In";
        pPill.classList.add("ok");
        $("primary-info").textContent =
          `${s.primary_account?.name || "YouTube Account"}` +
          (s.primary_account?.email ? ` (${s.primary_account.email})` : "");
        $("btn-logout-primary").classList.remove("hidden");
      } else {
        pPill.textContent = "Guest";
        pPill.classList.remove("ok");
        $("primary-info").textContent = "Not logged in.";
        $("btn-logout-primary").classList.add("hidden");
      }

      const prPill = $("premium-pill");
      if (s.premium_logged_in) {
        const premLabel = s.premium_account?.is_premium ? "Premium" : "Signed In";
        prPill.textContent = premLabel;
        prPill.classList.add("ok");
        $("premium-info").textContent =
          `${s.premium_account?.name || "Stream Account"}` +
          (s.premium_account?.email ? ` (${s.premium_account.email})` : "");
        $("btn-logout-premium").classList.remove("hidden");
      } else {
        prPill.textContent = "Off";
        prPill.classList.remove("ok");
        $("premium-info").textContent = "Using Primary account for streaming.";
        $("btn-logout-premium").classList.add("hidden");
      }
    } catch (e) {
      showToast(`Status error: ${e}`, true);
    }
  }

  async function loadSettingsIntoUI() {
    const s = await invoke("get_settings");
    $("set-country").value = s.content_country || "US";
    $("set-audio-q").value = s.audio_quality || "auto";
    $("set-dl-q").value = s.download_quality || "high";
    $("set-pot-url").value = s.external_pot_url || "";
  }

  $("btn-account").addEventListener("click", async () => {
    await refreshSessionStatus();
    await loadSettingsIntoUI();
    $("settings-modal").classList.remove("hidden");
  });
  $("btn-close-settings").addEventListener("click", () => $("settings-modal").classList.add("hidden"));

  function openLoginModal(kind) {
    state.loginKind = kind;
    $("login-modal-title").textContent = kind === "premium" ? "Login Premium" : "Login Primary";
    $("login-cookies").value = "";
    $("login-datasync").value = "";
    $("login-error").textContent = "";
    $("login-modal").classList.remove("hidden");
  }

  // Native Google Sign-In callback invoked by Android's MainActivity WebView dialog.
  window.__kiwiOnNativeLogin = async function (kind, cookieStr) {
    showToast(`Verifying ${kind} account...`);
    try {
      const acc = await invoke("login_with_cookies", {
        kind,
        rawCookies: cookieStr,
        dataSyncId: null,
        visitorData: null,
      });
      showToast(`Signed in (${kind}): ${acc.name}`);
      await refreshSessionStatus();
      if (kind === "primary") {
        await runSync();
        loadHome();
      }
    } catch (e) {
      showToast(`Sign-in verification failed: ${e}`, true);
    }
  };

  function startLogin(kind) {
    if (window.KiwiNativeLogin && typeof window.KiwiNativeLogin.openLogin === "function") {
      window.KiwiNativeLogin.openLogin(kind);
    } else {
      openLoginModal(kind);
    }
  }

  $("btn-login-primary").addEventListener("click", () => startLogin("primary"));
  $("btn-login-premium").addEventListener("click", () => startLogin("premium"));
  $("btn-cookies-primary").addEventListener("click", () => openLoginModal("primary"));
  $("btn-cookies-premium").addEventListener("click", () => openLoginModal("premium"));
  $("btn-close-login").addEventListener("click", () => $("login-modal").classList.add("hidden"));
  $("btn-cancel-login").addEventListener("click", () => $("login-modal").classList.add("hidden"));

  $("btn-submit-login").addEventListener("click", async () => {
    const raw = $("login-cookies").value.trim();
    const dataSync = $("login-datasync").value.trim() || null;
    if (!raw) {
      $("login-error").textContent = "Please paste your music.youtube.com cookies.";
      return;
    }
    $("btn-submit-login").disabled = true;
    $("login-error").textContent = "Verifying...";
    try {
      const acc = await invoke("login_with_cookies", {
        kind: state.loginKind,
        rawCookies: raw,
        dataSyncId: dataSync,
        visitorData: null,
      });
      $("login-modal").classList.add("hidden");
      showToast(`Signed in (${state.loginKind}): ${acc.name}`);
      await refreshSessionStatus();
      if (state.loginKind === "primary") {
        await runSync();
        loadHome();
      }
    } catch (e) {
      $("login-error").textContent = String(e);
    } finally {
      $("btn-submit-login").disabled = false;
    }
  });

  $("btn-logout-primary").addEventListener("click", async () => {
    await invoke("logout", { kind: "primary" });
    showToast("Logged out of Primary");
    await refreshSessionStatus();
  });
  $("btn-logout-premium").addEventListener("click", async () => {
    await invoke("logout", { kind: "premium" });
    showToast("Logged out of Premium");
    await refreshSessionStatus();
  });

  $("btn-save-settings").addEventListener("click", async () => {
    const settings = {
      content_country: ($("set-country").value || "US").toUpperCase(),
      audio_quality: $("set-audio-q").value,
      download_quality: $("set-dl-q").value,
      external_pot_url: $("set-pot-url").value.trim() || null,
    };
    await invoke("save_settings", { settings });
    showToast("Settings saved");
    loadHome();
  });

  async function refreshPoToken(videoId) {
    $("pot-status").textContent = "Minting BotGuard PoToken...";
    try {
      await window.KiwiPoToken.mintAndStore(invoke, videoId || "dQw4w9WgXcQ", state.sessionId);
      state.potReady = true;
      $("pot-status").textContent = "PoToken ready (BotGuard verified).";
      return true;
    } catch (e) {
      $("pot-status").textContent = `PoToken fallback active (direct clients): ${e}`;
      return false;
    }
  }

  $("btn-refresh-pot").addEventListener("click", async () => {
    window.KiwiPoToken.reset();
    await invoke("clear_potoken_cache");
    const ok = await refreshPoToken(state.currentSong?.id);
    showToast(ok ? "PoToken refreshed" : "Using direct fallback clients", !ok);
  });

  // ---- Home ----
  async function loadHome() {
    $("home-status").textContent = "Loading recommendations...";
    try {
      const shelves = await invoke("get_home_feed");
      const wrap = $("home-shelves");
      wrap.innerHTML = "";
      if (!shelves.length) {
        $("home-status").textContent = "No shelves returned yet. Try logging into Primary or searching.";
        return;
      }
      $("home-status").textContent = "";
      for (const shelf of shelves) {
        const div = document.createElement("div");
        div.className = "shelf";
        const h = document.createElement("h3");
        h.textContent = shelf.title;
        div.appendChild(h);

        const row = document.createElement("div");
        row.className = "shelf-row";
        shelf.items.forEach((song, idx) => {
          const card = document.createElement("button");
          card.className = "shelf-card";
          card.innerHTML = `
            <img src="${esc(song.thumbnail_url || "")}" alt="" loading="lazy" />
            <div class="song-title">${esc(song.title)}</div>
            <div class="song-sub">${esc(song.artist)}</div>
          `;
          card.addEventListener("click", () => playFromList(shelf.items, idx));
          row.appendChild(card);
        });
        div.appendChild(row);
        wrap.appendChild(div);
      }
    } catch (e) {
      $("home-status").textContent = `Home error: ${e}`;
    }
  }

  // ---- Library & Sync ----
  async function runSync() {
    showToast("Syncing library from Primary account...");
    try {
      const res = await invoke("sync_library");
      if (res.errors && res.errors.length) {
        showToast(res.errors[0], true);
      } else {
        showToast(`Synced ${res.liked_count} liked songs, ${res.playlist_count} playlists`);
      }
      await refreshLibrary();
    } catch (e) {
      showToast(`Sync failed: ${e}`, true);
    }
  }

  $("btn-sync").addEventListener("click", runSync);

  async function refreshLibrary() {
    const [liked, dls, playlists] = await Promise.all([
      invoke("get_liked_songs"),
      invoke("list_downloads"),
      invoke("get_playlists"),
    ]);
    $("liked-count-sub").textContent = `${liked.length} songs`;
    $("downloads-count-sub").textContent = dls.length ? `${dls.length} offline` : "Offline";

    const list = $("library-playlists");
    list.innerHTML = "";
    if (!playlists.length) {
      list.innerHTML = `<div class="muted-note">No playlists yet. Login Primary and tap ↻ to sync.</div>`;
      return;
    }
    for (const p of playlists) {
      const row = document.createElement("div");
      row.className = "row";
      row.innerHTML = `
        <img src="${esc(p.thumbnail_url || "")}" alt="" />
        <div class="row-meta">
          <div class="song-title">${esc(p.name)}</div>
          <div class="song-sub">${p.song_count ? `${p.song_count} songs` : esc(p.subtitle || "Playlist")}</div>
        </div>
        <button class="danger-btn" title="Delete">✕</button>
      `;
      row.querySelector(".row-meta").addEventListener("click", () => openPlaylist(p));
      row.querySelector("img").addEventListener("click", () => openPlaylist(p));
      row.querySelector(".danger-btn").addEventListener("click", async (ev) => {
        ev.stopPropagation();
        if (!confirm(`Delete playlist "${p.name}"?`)) return;
        try {
          await invoke("delete_playlist", { playlistId: p.id });
          showToast("Playlist deleted");
          refreshLibrary();
        } catch (e) {
          showToast(`Delete failed: ${e}`, true);
        }
      });
      list.appendChild(row);
    }
  }

  function renderSongList(container, songs, opts = {}) {
    container.innerHTML = "";
    if (!songs.length) {
      container.innerHTML = `<div class="muted-note">No songs found.</div>`;
      return;
    }
    songs.forEach((song, idx) => {
      const row = document.createElement("div");
      row.className = "row";
      row.innerHTML = `
        <img src="${esc(song.thumbnail_url || "")}" alt="" loading="lazy" />
        <div class="row-meta">
          <div class="song-title">${esc(song.title)}</div>
          <div class="song-sub">${esc(song.artist)}${song.duration_text ? ` • ${esc(song.duration_text)}` : ""}${opts.extraSub ? ` • ${esc(opts.extraSub(song))}` : ""}</div>
        </div>
        <div class="row-actions">
          <button class="icon-btn like-btn ${song.is_liked ? "liked" : ""}" title="Like">${song.is_liked ? "♥" : "♡"}</button>
          ${opts.isDownloads
            ? `<button class="icon-btn del-btn" title="Remove">🗑</button>`
            : `<button class="icon-btn dl-btn" title="Download">${song.is_downloaded ? "✓" : "↓"}</button>`
          }
        </div>
      `;
      row.querySelector(".row-meta").addEventListener("click", () => playFromList(songs, idx));
      row.querySelector("img").addEventListener("click", () => playFromList(songs, idx));
      row.querySelector(".like-btn").addEventListener("click", async (ev) => {
        ev.stopPropagation();
        const next = !song.is_liked;
        try {
          await invoke("toggle_like", { song, like: next });
          song.is_liked = next;
          ev.currentTarget.textContent = next ? "♥" : "♡";
          ev.currentTarget.classList.toggle("liked", next);
          showToast(next ? "Added to Liked Songs" : "Removed from Liked Songs");
        } catch (e) {
          showToast(`Like error: ${e}`, true);
        }
      });
      if (opts.isDownloads) {
        row.querySelector(".del-btn").addEventListener("click", async (ev) => {
          ev.stopPropagation();
          await invoke("delete_download", { videoId: song.id });
          showToast("Download deleted");
          openDownloads();
        });
      } else {
        row.querySelector(".dl-btn").addEventListener("click", async (ev) => {
          ev.stopPropagation();
          const btn = ev.currentTarget;
          btn.textContent = "…";
          try {
            await triggerDownload(song);
            song.is_downloaded = true;
            btn.textContent = "✓";
          } catch (e) {
            btn.textContent = "↓";
            showToast(`Download failed: ${e}`, true);
          }
        });
      }
      container.appendChild(row);
    });
  }

  $("open-liked").addEventListener("click", async () => {
    const songs = await invoke("get_liked_songs");
    state.subviewSongs = songs;
    state.currentPlaylistId = null;
    $("subview-title").textContent = "Liked Songs";
    $("subview-actions").innerHTML = "";
    renderSongList($("subview-list"), songs);
    $("library-detail").classList.remove("hidden");
  });

  async function openDownloads() {
    const dls = await invoke("list_downloads");
    const songs = dls.map((d) => ({
      id: d.video_id,
      title: d.title,
      artist: d.artist,
      album: d.album,
      duration_text: fmtTime(d.duration_seconds),
      duration_seconds: d.duration_seconds,
      thumbnail_url: d.thumbnail_url,
      is_liked: false,
      is_downloaded: true,
      _size: d.file_size,
    }));
    state.subviewSongs = songs;
    state.currentPlaylistId = null;
    $("subview-title").textContent = "Downloads";
    $("subview-actions").innerHTML = "";
    renderSongList($("subview-list"), songs, {
      isDownloads: true,
      extraSub: (s) => fmtBytes(s._size),
    });
    $("library-detail").classList.remove("hidden");
  }
  $("open-downloads").addEventListener("click", openDownloads);

  async function openPlaylist(p, force = false) {
    state.currentPlaylistId = p.id;
    $("subview-title").textContent = p.name;
    $("subview-actions").innerHTML = `<button class="secondary-btn" id="btn-pl-refresh">↻ Refresh</button>`;
    $("btn-pl-refresh").addEventListener("click", () => openPlaylist(p, true));
    $("subview-list").innerHTML = `<div class="muted-note">Loading playlist...</div>`;
    $("library-detail").classList.remove("hidden");
    try {
      const songs = await invoke("get_playlist_songs", {
        playlistId: p.id,
        forceRefresh: force,
      });
      state.subviewSongs = songs;
      renderSongList($("subview-list"), songs);
    } catch (e) {
      $("subview-list").innerHTML = `<div class="error-note">${esc(String(e))}</div>`;
    }
  }

  $("btn-back-library").addEventListener("click", () => {
    $("library-detail").classList.add("hidden");
    refreshLibrary();
  });

  $("btn-play-all").addEventListener("click", () => {
    if (state.subviewSongs.length) playFromList(state.subviewSongs, 0);
  });

  $("btn-new-playlist").addEventListener("click", async () => {
    const title = prompt("New YouTube Music playlist name:");
    if (!title || !title.trim()) return;
    try {
      await invoke("create_playlist", { title: title.trim() });
      showToast("Playlist created");
      refreshLibrary();
    } catch (e) {
      showToast(`Create failed: ${e}`, true);
    }
  });

  // ---- Search ----
  document.querySelectorAll("#search-filters .chip").forEach((chip) => {
    chip.addEventListener("click", () => {
      document.querySelectorAll("#search-filters .chip").forEach((c) => c.classList.remove("active"));
      chip.classList.add("active");
      state.searchFilter = chip.dataset.filter;
      if ($("search-input").value.trim()) runSearch(false);
    });
  });

  $("search-form").addEventListener("submit", (e) => {
    e.preventDefault();
    runSearch(false);
  });

  $("btn-search-more").addEventListener("click", () => runSearch(true));

  async function runSearch(loadMore) {
    const q = $("search-input").value.trim();
    if (!q && !loadMore) return;
    if (!loadMore) {
      state.searchQuery = q;
      state.searchContinuation = null;
      $("search-results").innerHTML = `<div class="muted-note">Searching...</div>`;
    }
    try {
      const page = await invoke("search_music", {
        query: state.searchQuery,
        filter: state.searchFilter,
        continuation: loadMore ? state.searchContinuation : null,
      });
      state.searchContinuation = page.continuation || null;
      $("btn-search-more").classList.toggle("hidden", !state.searchContinuation);

      const container = $("search-results");
      if (!loadMore) container.innerHTML = "";

      if (page.songs && page.songs.length) {
        const songWrap = document.createElement("div");
        songWrap.className = "list";
        renderSongList(songWrap, page.songs);
        container.appendChild(songWrap);
      }
      if (page.playlists && page.playlists.length) {
        for (const p of page.playlists) {
          const row = document.createElement("div");
          row.className = "row";
          row.innerHTML = `
            <img src="${esc(p.thumbnail_url || "")}" alt="" />
            <div class="row-meta">
              <div class="song-title">${esc(p.name)}</div>
              <div class="song-sub">Playlist • ${esc(p.subtitle || "")}</div>
            </div>
          `;
          row.addEventListener("click", () => {
            switchTab("library");
            openPlaylist(p, true);
          });
          container.appendChild(row);
        }
      }
      if (!loadMore && (!page.songs || !page.songs.length) && (!page.playlists || !page.playlists.length)) {
        container.innerHTML = `<div class="muted-note">No results found.</div>`;
      }
    } catch (e) {
      $("search-results").innerHTML = `<div class="error-note">${esc(String(e))}</div>`;
    }
  }

  // ---- Playback & Downloads ----
  async function playFromList(list, index) {
    state.queue = list.slice();
    state.queueIndex = index;
    await playSong(list[index]);
  }

  async function playSong(song, excludedClients = []) {
    if (!song) return;
    if (excludedClients.length === 0) {
      state.currentSong = song;
      state.excludedClients = [];
    }
    $("mini-player").classList.remove("hidden");
    $("mini-title").textContent = song.title;
    $("mini-artist").textContent = excludedClients.length ? "Retrying stream..." : "Resolving stream...";
    $("mini-art").src = song.thumbnail_url || "";
    $("fp-title").textContent = song.title;
    $("fp-artist").textContent = song.artist;
    $("fp-art").src = song.thumbnail_url || "";
    updateLikeIcons(song.is_liked);

    // Mint a PoToken opportunistically in background if not offline.
    if (!song.is_downloaded && !state.potReady) {
      refreshPoToken(song.id).catch(() => {});
    }

    try {
      const info = await invoke("resolve_playback", {
        videoId: song.id,
        title: song.title,
        artist: song.artist,
        thumbnailUrl: song.thumbnail_url || null,
        excludeClients: excludedClients,
        forceFresh: excludedClients.length > 0,
      });
      state.currentPlaybackInfo = info;
      audio.src = info.stream_url;
      await audio.play().catch((err) => {
        showToast(`Audio play error: ${err?.message || err}`, true);
      });
      $("mini-artist").textContent = `${info.artist} • ${info.client_name}`;
      $("player-source-badge").textContent =
        info.is_offline ? "OFFLINE" : `${info.client_name} ${Math.round((info.bitrate || 0) / 1000)}k`;
      updatePlayButtons();
    } catch (e) {
      $("mini-artist").textContent = "Playback failed";
      showToast(`Playback failed: ${e}`, true);
    }
  }

  audio.addEventListener("error", async () => {
    const code = audio.error ? audio.error.code : "?";
    const msg = audio.error && audio.error.message ? audio.error.message : `MediaError code ${code}`;
    let proxyDiag = "";
    try {
      proxyDiag = await invoke("get_last_proxy_status");
    } catch (_) {}
    const info = state.currentPlaybackInfo;

    // Auto-failover to another YouTube client if the proxy hit 403/502 (up to 3 retries).
    if (
      state.currentSong &&
      info &&
      !info.is_offline &&
      (state.excludedClients || []).length < 3 &&
      (proxyDiag.includes("403") || proxyDiag.includes("502") || proxyDiag.includes("text/plain"))
    ) {
      state.excludedClients = [...(state.excludedClients || []), info.client_name];
      playSong(state.currentSong, state.excludedClients);
      return;
    }

    const meta = info ? ` [${info.client_name} itag=${info.itag} ${info.mime_type}]` : "";
    $("mini-artist").textContent = `Audio error (${code})`;
    showToast(`Audio error: ${msg}${meta} | ${proxyDiag}`, true);
  });

  async function triggerDownload(song) {
    showToast(`Downloading "${song.title}"...`);
    if (!state.potReady) {
      refreshPoToken(song.id).catch(() => {});
    }
    const entry = await invoke("download_song", { song });
    showToast(`Saved offline (${fmtBytes(entry.file_size)})`);
    return entry;
  }

  function updatePlayButtons() {
    const icon = audio.paused ? "▶" : "❚❚";
    $("btn-mini-play").textContent = icon;
    $("btn-fp-play").textContent = icon;
  }

  function updateLikeIcons(liked) {
    $("btn-mini-like").textContent = liked ? "♥" : "♡";
    $("btn-mini-like").classList.toggle("liked", !!liked);
    $("btn-fp-like").textContent = liked ? "♥" : "♡";
    $("btn-fp-like").classList.toggle("liked", !!liked);
  }

  function togglePlay() {
    if (!audio.src) return;
    if (audio.paused) audio.play().catch(() => {});
    else audio.pause();
    updatePlayButtons();
  }

  $("btn-mini-play").addEventListener("click", (e) => {
    e.stopPropagation();
    togglePlay();
  });
  $("btn-fp-play").addEventListener("click", togglePlay);

  $("btn-fp-prev").addEventListener("click", () => {
    if (state.queueIndex > 0) {
      state.queueIndex--;
      playSong(state.queue[state.queueIndex]);
    }
  });
  $("btn-fp-next").addEventListener("click", () => {
    if (state.queueIndex + 1 < state.queue.length) {
      state.queueIndex++;
      playSong(state.queue[state.queueIndex]);
    }
  });

  async function toggleCurrentLike() {
    if (!state.currentSong) return;
    const next = !state.currentSong.is_liked;
    try {
      await invoke("toggle_like", { song: state.currentSong, like: next });
      state.currentSong.is_liked = next;
      updateLikeIcons(next);
      showToast(next ? "Liked" : "Unliked");
    } catch (e) {
      showToast(`Like failed: ${e}`, true);
    }
  }
  $("btn-mini-like").addEventListener("click", (e) => {
    e.stopPropagation();
    toggleCurrentLike();
  });
  $("btn-fp-like").addEventListener("click", toggleCurrentLike);

  $("btn-player-download").addEventListener("click", async () => {
    if (!state.currentSong) return;
    try {
      await triggerDownload(state.currentSong);
      state.currentSong.is_downloaded = true;
    } catch (e) {
      showToast(`Download failed: ${e}`, true);
    }
  });

  $("btn-fp-mint").addEventListener("click", async () => {
    window.KiwiPoToken.reset();
    await invoke("clear_potoken_cache");
    const ok = await refreshPoToken(state.currentSong?.id);
    if (ok && state.currentSong) playSong(state.currentSong);
  });

  $("mini-expand").addEventListener("click", () => $("full-player").classList.remove("hidden"));
  $("btn-close-player").addEventListener("click", () => $("full-player").classList.add("hidden"));

  audio.addEventListener("play", updatePlayButtons);
  audio.addEventListener("pause", updatePlayButtons);
  audio.addEventListener("ended", () => {
    if (state.queueIndex + 1 < state.queue.length) {
      state.queueIndex++;
      playSong(state.queue[state.queueIndex]);
    }
  });
  audio.addEventListener("timeupdate", () => {
    const cur = audio.currentTime || 0;
    const dur = audio.duration || 0;
    const pct = dur ? (cur / dur) * 100 : 0;
    $("mini-progress-bar").style.width = `${pct}%`;
    $("fp-seek").value = pct;
    $("fp-cur").textContent = fmtTime(cur);
    $("fp-dur").textContent = fmtTime(dur);
  });
  $("fp-seek").addEventListener("input", () => {
    if (audio.duration) {
      audio.currentTime = (Number($("fp-seek").value) / 100) * audio.duration;
    }
  });

  // ---- Boot ----
  (async function init() {
    await refreshSessionStatus();
    refreshPoToken("dQw4w9WgXcQ").catch(() => {});
    loadHome();
    refreshLibrary();
  })();
})();
