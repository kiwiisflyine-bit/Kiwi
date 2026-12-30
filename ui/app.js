(function () {
  const { invoke } = window.__TAURI__.core;

  const ICONS = {
    play: `<svg class="ico" viewBox="0 0 24 24" fill="currentColor"><path d="M8 5v14l11-7z"/></svg>`,
    pause: `<svg class="ico" viewBox="0 0 24 24" fill="currentColor"><rect x="6" y="5" width="4" height="14" rx="1.2"/><rect x="14" y="5" width="4" height="14" rx="1.2"/></svg>`,
    heartOutline: `<svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20.84 4.61a5.5 5.5 0 0 0-7.78 0L12 5.67l-1.06-1.06a5.5 5.5 0 0 0-7.78 7.78L12 21.23l8.84-8.84a5.5 5.5 0 0 0 0-7.78z"/></svg>`,
    heartFilled: `<svg class="ico" viewBox="0 0 24 24" fill="currentColor"><path d="M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54L12 21.35z"/></svg>`,
    download: `<svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3v12"/><polyline points="7 10 12 15 17 10"/><path d="M5 20h14"/></svg>`,
    check: `<svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>`,
    spinner: `<svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.3" stroke-linecap="round"><path d="M21 12a9 9 0 1 1-6.219-8.56"/></svg>`,
    trash: `<svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/><path d="M10 11v6"/><path d="M14 11v6"/><path d="M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2"/></svg>`,
    close: `<svg class="ico-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/></svg>`,
    refresh: `<svg class="ico-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 1 1-2.64-6.36"/><polyline points="21 3 21 9 15 9"/></svg>`,
    sun: `<svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="4"/><line x1="12" y1="2" x2="12" y2="4"/><line x1="12" y1="20" x2="12" y2="22"/><line x1="4.93" y1="4.93" x2="6.34" y2="6.34"/><line x1="17.66" y1="17.66" x2="19.07" y2="19.07"/><line x1="2" y1="12" x2="4" y2="12"/><line x1="20" y1="12" x2="22" y2="12"/><line x1="4.93" y1="19.07" x2="6.34" y2="17.66"/><line x1="17.66" y1="6.34" x2="19.07" y2="4.93"/></svg>`,
    moon: `<svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"/></svg>`,
    disc: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="2.5"/></svg>`,
    clock: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><polyline points="12 7 12 12 15 14"/></svg>`,
    bookmark: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M19 21l-7-5-7 5V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2z"/></svg>`,
  };

  const state = {
    tab: "home",
    homeChips: [],
    selectedHomeChip: null,
    homeContinuation: null,
    homeCache: null,
    homeSeenIds: new Set(),
    searchFilter: "songs",
    searchContinuation: null,
    searchQuery: "",
    queue: [],
    queueIndex: -1,
    currentSong: null,
    currentPlaylistId: null,
    currentPlaybackInfo: null,
    excludedClients: [],
    isSeeking: false,
    resumeAt: 0,
    freshRetried: false,
    playSeq: 0,
    playerSnap: "half",
    shuffle: false,
    repeatMode: "off",
    themePref: localStorage.getItem("kiwi-theme") || "dark",
    recommendedAlbums: [],
    currentLyrics: [],
    subviewSongs: [],
    loginKind: "primary",
    sessionId: Math.random().toString(36).slice(2, 14),
    sessionStatus: null,
    potReady: false,
  };

  const audio = document.getElementById("audio");

  function $(id) {
    return document.getElementById(id);
  }

  let toastTimer = null;
  function showToast(msg, isErr = false) {
    const el = $("toast");
    el.textContent = msg;
    el.classList.toggle("is-err", !!isErr);
    el.classList.remove("hidden");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.classList.add("hidden"), isErr ? 7500 : 3000);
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

  // ---- Theme (Dark / Light / System) ----
  const lightMedia = window.matchMedia ? window.matchMedia("(prefers-color-scheme: light)") : null;
  function resolveTheme(pref) {
    if (pref === "system") {
      return lightMedia && lightMedia.matches ? "light" : "dark";
    }
    return pref === "light" ? "light" : "dark";
  }

  function applyTheme(pref) {
    state.themePref = pref || "dark";
    try {
      localStorage.setItem("kiwi-theme", state.themePref);
    } catch (_) {}
    const resolved = resolveTheme(state.themePref);
    document.documentElement.dataset.theme = resolved;
    document.documentElement.dataset.themePref = state.themePref;
    const meta = $("meta-theme-color");
    if (meta) meta.setAttribute("content", resolved === "light" ? "#f3f5f3" : "#070807");

    const themeBtn = $("btn-theme");
    if (themeBtn) {
      themeBtn.innerHTML = resolved === "light" ? ICONS.moon : ICONS.sun;
      themeBtn.setAttribute("title", resolved === "light" ? "Switch to Dark Mode" : "Switch to Light Mode");
    }
    document.querySelectorAll("#theme-switcher .seg-btn").forEach((b) => {
      b.classList.toggle("active", b.dataset.themeChoice === state.themePref);
    });
    if (typeof applyCustomPalette === "function") applyCustomPalette();
    if (typeof drawSquiggle === "function") drawSquiggle();
  }

  // ---- Experimental Preferences (persisted in localStorage) ----
  const DEFAULT_DARK_COLORS = { bg: "#060707", card: "#161818", btn: "#202222" };
  const DEFAULT_LIGHT_COLORS = { bg: "#f1f2f4", card: "#ffffff", btn: "#e4e6e5" };
  const DEFAULT_BLUR = { blurPx: 22, blurAlpha: 55 };

  const EXP_DEFAULTS = {
    fullPlayBtn: true,
    fpTheme: "blur",   // "blur" | "app"
    blurPx: DEFAULT_BLUR.blurPx,
    blurAlpha: DEFAULT_BLUR.blurAlpha,
    sqSpeed: 4.4,      // 0.5..10
    sqWaveLen: 28,     // 14..56 px
    sqHeight: 4.2,     // 1.2..8.0 px
    darkColors: Object.assign({}, DEFAULT_DARK_COLORS),
    lightColors: Object.assign({}, DEFAULT_LIGHT_COLORS),
    customDark: false,
    customLight: false,
  };

  function loadExp() {
    try {
      const saved = JSON.parse(localStorage.getItem("kiwi-exp") || "{}");
      const merged = Object.assign({}, EXP_DEFAULTS, saved && typeof saved === "object" ? saved : {});
      merged.darkColors = Object.assign({}, DEFAULT_DARK_COLORS, (saved && saved.darkColors) || {});
      merged.lightColors = Object.assign({}, DEFAULT_LIGHT_COLORS, (saved && saved.lightColors) || {});
      return merged;
    } catch (_) {
      return Object.assign({}, EXP_DEFAULTS, {
        darkColors: Object.assign({}, DEFAULT_DARK_COLORS),
        lightColors: Object.assign({}, DEFAULT_LIGHT_COLORS),
      });
    }
  }

  const exp = loadExp();

  function saveExp() {
    try {
      localStorage.setItem("kiwi-exp", JSON.stringify(exp));
    } catch (_) {}
  }

  function hexToRgba(hex, alpha) {
    const clean = (hex || "").replace("#", "");
    if (clean.length !== 6) return hex;
    const r = parseInt(clean.slice(0, 2), 16);
    const g = parseInt(clean.slice(2, 4), 16);
    const b = parseInt(clean.slice(4, 6), 16);
    if (!Number.isFinite(r) || !Number.isFinite(g) || !Number.isFinite(b)) return hex;
    return `rgba(${r}, ${g}, ${b}, ${alpha})`;
  }

  function applyCustomPalette() {
    const root = document.documentElement;
    const isLight = root.dataset.theme === "light";
    const useCustom = isLight ? exp.customLight : exp.customDark;
    const palette = isLight ? exp.lightColors : exp.darkColors;
    const vars = ["--bg", "--surface", "--surface-2", "--surface-solid", "--tile-bg", "--tile-bg-active"];
    if (!useCustom) {
      vars.forEach((v) => root.style.removeProperty(v));
      const meta = $("meta-theme-color");
      if (meta) meta.setAttribute("content", isLight ? "#f1f2f4" : "#060707");
      return;
    }
    root.style.setProperty("--bg", palette.bg);
    root.style.setProperty("--surface", palette.card);
    root.style.setProperty("--surface-solid", palette.card);
    root.style.setProperty("--surface-2", hexToRgba(palette.btn, isLight ? 0.55 : 0.72));
    root.style.setProperty("--tile-bg", palette.btn);
    root.style.setProperty("--tile-bg-active", hexToRgba(palette.btn, isLight ? 0.85 : 0.92));
    const meta = $("meta-theme-color");
    if (meta) meta.setAttribute("content", palette.bg);
  }

  function isFpLight() {
    return exp.fpTheme === "app" && document.documentElement.dataset.theme === "light";
  }

  function applyExpSettings() {
    applyCustomPalette();
    const overlay = $("full-player");
    const more = $("fp-more-modal");
    if (overlay) {
      overlay.dataset.fpTheme = exp.fpTheme === "app" ? "app" : "blur";
      overlay.dataset.fullPlay = exp.fullPlayBtn ? "true" : "false";
      // Safe blur cap on Android WebView to avoid compositor tile artifacts.
      const isAndroid = /android/i.test(navigator.userAgent || "");
      const safeBlur = isAndroid ? Math.min(28, Number(exp.blurPx) || 0) : (Number(exp.blurPx) || 0);
      const tintAlpha = Math.max(0.06, Math.min(0.92, 1 - (Number(exp.blurAlpha) || 55) / 100));
      overlay.style.setProperty("--fp-blur-px", `${safeBlur}px`);
      overlay.style.setProperty("--fp-grad-top", Math.min(0.9, tintAlpha * 0.65).toFixed(2));
      overlay.style.setProperty("--fp-grad-mid", Math.min(0.94, tintAlpha * 1.15).toFixed(2));
      overlay.style.setProperty("--fp-grad-bot", Math.min(0.97, tintAlpha * 1.48).toFixed(2));
    }
    if (more) {
      more.dataset.fpTheme = exp.fpTheme === "app" ? "app" : "blur";
    }

    // Sync controls inside Settings > Experimental
    const toggle = $("exp-full-play");
    if (toggle) toggle.checked = !!exp.fullPlayBtn;
    document.querySelectorAll("#exp-fp-theme-switcher .seg-btn").forEach((b) => {
      b.classList.toggle("active", b.dataset.fpTheme === exp.fpTheme);
    });
    const blurBox = $("exp-blur-controls");
    if (blurBox) blurBox.classList.toggle("hidden", exp.fpTheme === "app");

    const bindVal = (id, val, suffix) => {
      const inp = $(id);
      if (inp) inp.value = String(val);
      const lbl = $(`${id}-val`);
      if (lbl) lbl.textContent = `${val}${suffix}`;
    };
    bindVal("exp-blur-px", exp.blurPx, "px");
    bindVal("exp-blur-alpha", exp.blurAlpha, "%");
    bindVal("exp-sq-speed", exp.sqSpeed, "");
    bindVal("exp-sq-wave", exp.sqWaveLen, "px");
    bindVal("exp-sq-height", exp.sqHeight, "px");

    const setInput = (id, val) => { const el = $(id); if (el) el.value = val; };
    setInput("exp-dark-bg", exp.darkColors.bg);
    setInput("exp-dark-card", exp.darkColors.card);
    setInput("exp-dark-btn", exp.darkColors.btn);
    setInput("exp-light-bg", exp.lightColors.bg);
    setInput("exp-light-card", exp.lightColors.card);
    setInput("exp-light-btn", exp.lightColors.btn);

    if (typeof drawSquiggle === "function") drawSquiggle();
    if (typeof syncAllMarquees === "function") syncAllMarquees();
  }

  function setupExperimentalSettings() {
    const toggle = $("exp-full-play");
    if (toggle) {
      toggle.addEventListener("change", () => {
        exp.fullPlayBtn = !!toggle.checked;
        saveExp();
        applyExpSettings();
      });
    }
    document.querySelectorAll("#exp-fp-theme-switcher .seg-btn").forEach((btn) => {
      btn.addEventListener("click", () => {
        exp.fpTheme = btn.dataset.fpTheme === "app" ? "app" : "blur";
        saveExp();
        applyExpSettings();
      });
    });

    const wireRange = (id, key, suffix, isFloat = false) => {
      const inp = $(id);
      if (!inp) return;
      inp.addEventListener("input", () => {
        const v = isFloat ? parseFloat(inp.value) : parseInt(inp.value, 10);
        if (!Number.isFinite(v)) return;
        exp[key] = v;
        const lbl = $(`${id}-val`);
        if (lbl) lbl.textContent = `${v}${suffix}`;
        saveExp();
        applyExpSettings();
        if (key.startsWith("sq")) ensureSquiggleAnim();
      });
    };
    wireRange("exp-blur-px", "blurPx", "px", false);
    wireRange("exp-blur-alpha", "blurAlpha", "%", false);
    wireRange("exp-sq-speed", "sqSpeed", "", true);
    wireRange("exp-sq-wave", "sqWaveLen", "px", false);
    wireRange("exp-sq-height", "sqHeight", "px", true);

    const wireColor = (id, mode, key) => {
      const inp = $(id);
      if (!inp) return;
      inp.addEventListener("input", () => {
        if (mode === "dark") {
          exp.darkColors[key] = inp.value;
          exp.customDark = true;
        } else {
          exp.lightColors[key] = inp.value;
          exp.customLight = true;
        }
        saveExp();
        applyCustomPalette();
      });
    };
    wireColor("exp-dark-bg", "dark", "bg");
    wireColor("exp-dark-card", "dark", "card");
    wireColor("exp-dark-btn", "dark", "btn");
    wireColor("exp-light-bg", "light", "bg");
    wireColor("exp-light-card", "light", "card");
    wireColor("exp-light-btn", "light", "btn");

    const btnResetBlur = $("btn-reset-blur");
    if (btnResetBlur) {
      btnResetBlur.addEventListener("click", () => {
        exp.blurPx = DEFAULT_BLUR.blurPx;
        exp.blurAlpha = DEFAULT_BLUR.blurAlpha;
        saveExp();
        applyExpSettings();
        showToast("Blur settings reset");
      });
    }
    const btnResetDark = $("btn-reset-dark");
    if (btnResetDark) {
      btnResetDark.addEventListener("click", () => {
        exp.darkColors = Object.assign({}, DEFAULT_DARK_COLORS);
        exp.customDark = false;
        saveExp();
        applyExpSettings();
        showToast("Dark theme colors reset");
      });
    }
    const btnResetLight = $("btn-reset-light");
    if (btnResetLight) {
      btnResetLight.addEventListener("click", () => {
        exp.lightColors = Object.assign({}, DEFAULT_LIGHT_COLORS);
        exp.customLight = false;
        saveExp();
        applyExpSettings();
        showToast("Light theme colors reset");
      });
    }
  }

  // ---- Gentle Marquee with Fading Edges (activates ONLY when text overflows) ----
  function syncMarquee(wrapId, textId, text) {
    const wrap = $(wrapId);
    const span = $(textId);
    if (!wrap || !span) return;
    if (typeof text === "string") {
      span.textContent = text;
    }
    wrap.classList.remove("is-marquee");
    wrap.style.removeProperty("--marquee-dist");
    wrap.style.removeProperty("--marquee-dur");
    // Measure after layout
    requestAnimationFrame(() => {
      const wrapW = wrap.clientWidth;
      const textW = span.scrollWidth;
      const overflow = textW - wrapW;
      if (wrapW > 0 && overflow > 6) {
        const dist = overflow + 18;
        const dur = Math.max(7, Math.min(20, dist / 26 + 4.5));
        wrap.style.setProperty("--marquee-dist", `${-dist}px`);
        wrap.style.setProperty("--marquee-dur", `${dur.toFixed(1)}s`);
        wrap.classList.add("is-marquee");
      }
    });
  }

  function syncAllMarquees() {
    syncMarquee("mini-title-wrap", "mini-title");
    syncMarquee("fp-title-wrap", "fp-title");
  }

  window.addEventListener("resize", () => {
    syncAllMarquees();
  });

  if (lightMedia && lightMedia.addEventListener) {
    lightMedia.addEventListener("change", () => {
      if (state.themePref === "system") applyTheme("system");
    });
  }

  $("btn-theme").addEventListener("click", () => {
    const resolved = resolveTheme(state.themePref);
    applyTheme(resolved === "light" ? "dark" : "light");
  });

  document.querySelectorAll("#theme-switcher .seg-btn").forEach((btn) => {
    btn.addEventListener("click", () => applyTheme(btn.dataset.themeChoice));
  });

  // ---- Android-style Squiggly SeekBar (sine wave played + straight line unplayed) ----
  const seekState = {
    progressPct: 0,
    phase: 0,
    amp: 0,
    scrubbing: false,
    rafId: 0,
    lastTs: 0,
    width: 0,
    height: 0,
    dpr: 1,
  };

  function drawSquiggle() {
    const wrap = $("fp-squiggle");
    const canvas = $("fp-squiggle-canvas");
    if (!wrap || !canvas) return;

    const rect = wrap.getBoundingClientRect();
    const w = Math.max(1, Math.round(rect.width));
    const h = Math.max(1, Math.round(rect.height));
    const dpr = Math.min(window.devicePixelRatio || 1, 3);
    if (seekState.width !== w || seekState.height !== h || seekState.dpr !== dpr) {
      seekState.width = w;
      seekState.height = h;
      seekState.dpr = dpr;
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
    }

    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);

    const padX = 8;
    const cy = h / 2;
    const usableW = Math.max(1, w - padX * 2);
    const pct = clamp(seekState.progressPct || 0, 0, 100);
    const thumbX = padX + usableW * (pct / 100);
    wrap.setAttribute("aria-valuenow", String(Math.round(pct)));

    const lightFp = isFpLight();
    const activeStroke = lightFp ? "#101311" : "#ffffff";
    const trackStroke = lightFp ? "rgba(16, 19, 17, 0.22)" : "rgba(255, 255, 255, 0.28)";

    // Unplayed portion: single straight line
    if (thumbX < w - padX) {
      ctx.beginPath();
      ctx.moveTo(thumbX, cy);
      ctx.lineTo(w - padX, cy);
      ctx.strokeStyle = trackStroke;
      ctx.lineWidth = 3;
      ctx.lineCap = "round";
      ctx.stroke();
    }

    // Played portion: continuously animating sine wave (flattens smoothly when paused)
    if (thumbX > padX) {
      const waveLen = Math.max(12, Number(exp.sqWaveLen) || 28);
      const freq = (Math.PI * 2) / waveLen;
      const amp = seekState.amp;
      ctx.beginPath();
      if (amp < 0.08) {
        ctx.moveTo(padX, cy);
        ctx.lineTo(thumbX, cy);
      } else {
        const step = 1.5;
        let first = true;
        for (let x = padX; x <= thumbX; x += step) {
          const edgeL = Math.min(1, (x - padX) / 8);
          const edgeR = Math.min(1, (thumbX - x) / 10);
          const env = edgeL * edgeR;
          const y = cy + Math.sin(x * freq + seekState.phase) * amp * env;
          if (first) {
            ctx.moveTo(x, y);
            first = false;
          } else {
            ctx.lineTo(x, y);
          }
        }
        ctx.lineTo(thumbX, cy);
      }
      ctx.strokeStyle = activeStroke;
      ctx.lineWidth = 3;
      ctx.lineCap = "round";
      ctx.lineJoin = "round";
      ctx.stroke();
    }

    // Thumb circle at playhead
    ctx.save();
    ctx.beginPath();
    ctx.arc(thumbX, cy, seekState.scrubbing ? 7.5 : 5.8, 0, Math.PI * 2);
    ctx.fillStyle = activeStroke;
    ctx.shadowColor = lightFp ? "rgba(0, 0, 0, 0.18)" : "rgba(0, 0, 0, 0.42)";
    ctx.shadowBlur = 5;
    ctx.fill();
    ctx.restore();
  }

  function isSquiggleVisible() {
    const overlay = $("full-player");
    return !document.hidden && overlay && !overlay.classList.contains("hidden") && state.playerSnap !== "full";
  }

  function tickSquiggle(ts) {
    seekState.rafId = 0;
    if (!isSquiggleVisible()) {
      seekState.lastTs = 0;
      return;
    }
    const dt = seekState.lastTs ? Math.min(0.05, (ts - seekState.lastTs) / 1000) : 0.016;
    seekState.lastTs = ts;

    const playing = !audio.paused && !audio.ended && !!audio.src;
    const targetAmp = playing ? Math.max(0.8, Math.min(9, Number(exp.sqHeight) || 4.2)) : 0;
    const lerp = 1 - Math.exp(-dt * 9);
    seekState.amp += (targetAmp - seekState.amp) * lerp;
    if (Math.abs(targetAmp - seekState.amp) < 0.04) seekState.amp = targetAmp;

    if (playing) {
      // Negative phase advance moves crests left-to-right ahead in the seekbar.
      const speed = Math.max(0.4, Math.min(12, Number(exp.sqSpeed) || 4.4));
      seekState.phase -= dt * speed;
      if (seekState.phase < -Math.PI * 200) seekState.phase += Math.PI * 200;
      if (!state.isSeeking) {
        const dur = effectiveDuration();
        if (dur > 0) {
          const cur = audio.currentTime || 0;
          seekState.progressPct = clamp((cur / dur) * 100, 0, 100);
        }
      }
    }

    drawSquiggle();

    if (playing || seekState.amp > 0.04) {
      seekState.rafId = requestAnimationFrame(tickSquiggle);
    } else {
      seekState.lastTs = 0;
    }
  }

  function ensureSquiggleAnim() {
    if (!isSquiggleVisible()) {
      if (seekState.rafId) {
        cancelAnimationFrame(seekState.rafId);
        seekState.rafId = 0;
        seekState.lastTs = 0;
      }
      return;
    }
    drawSquiggle();
    if (!seekState.rafId) {
      seekState.lastTs = 0;
      seekState.rafId = requestAnimationFrame(tickSquiggle);
    }
  }

  function setSeekFill(pct) {
    seekState.progressPct = clamp(pct || 0, 0, 100);
    if (isSquiggleVisible()) {
      drawSquiggle();
    }
  }

  function markPlayingRows() {
    const activeId = state.currentSong?.id;
    document.querySelectorAll(".row[data-song-id], .home-song-row[data-song-id]").forEach((row) => {
      row.classList.toggle("playing", !!activeId && row.dataset.songId === activeId);
    });
  }

  function renderHomeSkeleton() {
    const gridRows = Array.from({ length: 4 })
      .map(() => `<div class="skel-row" style="height:58px;margin:0"></div>`)
      .join("");
    $("home-shelves").innerHTML = `
      <div class="skel-shelf">
        <div class="skel-line"></div>
        <div class="home-song-grid" style="--grid-rows:4;grid-auto-columns:min(296px,82vw)">
          ${gridRows}
        </div>
      </div>
      <div class="skel-shelf">
        <div class="skel-line" style="width:168px"></div>
        <div class="shelf-row">
          <div class="skel-card" style="flex:0 0 156px;height:198px"></div>
          <div class="skel-card" style="flex:0 0 156px;height:198px"></div>
          <div class="skel-card" style="flex:0 0 156px;height:198px"></div>
        </div>
      </div>`;
  }

  function renderListSkeleton(container, count = 5) {
    container.innerHTML = Array.from({ length: count })
      .map(() => `<div class="skel-row"></div>`)
      .join("");
  }

  // ---- Navigation ----
  function switchTab(tab) {
    state.tab = tab;
    document.querySelectorAll(".view").forEach((v) => v.classList.remove("active"));
    document.querySelectorAll(".tab").forEach((t) => t.classList.remove("active"));
    $(`view-${tab}`).classList.add("active");
    document.querySelector(`.tab[data-tab="${tab}"]`).classList.add("active");
    $("page-title").textContent = tab[0].toUpperCase() + tab.slice(1);
    if (tab !== "library" && state.currentPlaylistId !== "__history__") {
      $("library-detail").classList.add("hidden");
    }
    if (tab === "library") refreshLibrary();
    if (tab === "home" && !state.homeCache) loadHome();
  }

  document.querySelectorAll(".tab").forEach((btn) => {
    btn.addEventListener("click", () => switchTab(btn.dataset.tab));
  });

  // Close modals when tapping dimmed backdrop
  ["settings-modal", "login-modal", "fp-more-modal"].forEach((id) => {
    const modal = $(id);
    modal.addEventListener("click", (e) => {
      if (e.target === modal) modal.classList.add("hidden");
    });
  });

  // ---- Sessions & Settings ----
  async function refreshSessionStatus() {
    try {
      const s = await invoke("get_session_status");
      state.sessionStatus = s;

      const badge = $("account-badge");
      const dot = $("account-dot");
      if (s.primary_logged_in) {
        badge.textContent = s.primary_account?.name?.split(" ")[0] || "Account";
        dot.classList.add("online");
      } else {
        badge.textContent = "Login";
        dot.classList.remove("online");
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
        prPill.textContent = s.premium_account?.is_premium ? "Premium" : "Signed In";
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
        loadHome(true);
      }
    } catch (e) {
      showToast(`Sign-in verification failed: ${e}`, true);
    }
  };

  async function startLogin(kind) {
    if (window.KiwiNativeLogin && typeof window.KiwiNativeLogin.openLogin === "function") {
      window.KiwiNativeLogin.openLogin(kind);
      return;
    }
    try {
      const cookies = await invoke("open_native_login", { kind });
      if (cookies && typeof cookies === "string" && cookies.trim()) {
        await window.__kiwiOnNativeLogin(kind, cookies);
      }
    } catch (e) {
      if (String(e).includes("unsupported")) {
        openLoginModal(kind);
      } else {
        showToast(`Sign-in error: ${e}`, true);
      }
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
        loadHome(true);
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
    loadHome(true);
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
    loadHome(true);
  });

  async function refreshPoToken(videoId) {
    $("pot-status").textContent = "Refreshing token...";
    try {
      await window.KiwiPoToken.mintAndStore(invoke, videoId || "dQw4w9WgXcQ", state.sessionId);
      state.potReady = true;
      $("pot-status").textContent = "PoToken ready.";
      return true;
    } catch (e) {
      $("pot-status").textContent = `Fallback clients active: ${e}`;
      return false;
    }
  }

  $("btn-refresh-pot").addEventListener("click", async () => {
    window.KiwiPoToken.reset();
    await invoke("clear_potoken_cache");
    const ok = await refreshPoToken(state.currentSong?.id);
    showToast(ok ? "PoToken refreshed" : "Using direct fallback clients", !ok);
  });

  // ---- Home (Nugget Layout: Chips + 4-row Song Grids + Square Cards) ----
  function renderHomeChips() {
    const bar = $("home-chips");
    bar.innerHTML = "";
    const chips = state.homeChips || [];
    if (!chips.length) {
      bar.classList.add("hidden");
      return;
    }
    bar.classList.remove("hidden");

    if (state.selectedHomeChip) {
      const clearBtn = document.createElement("button");
      clearBtn.className = "home-chip-clear";
      clearBtn.setAttribute("aria-label", "Clear selected tag");
      clearBtn.innerHTML = ICONS.close;
      clearBtn.addEventListener("click", () => selectHomeChip(null));
      bar.appendChild(clearBtn);
    }

    chips.forEach((chip) => {
      const active = state.selectedHomeChip && state.selectedHomeChip.title === chip.title;
      const btn = document.createElement("button");
      btn.className = "chip" + (active ? " active" : "");
      btn.textContent = chip.title;
      btn.addEventListener("click", () => {
        if (active) selectHomeChip(null);
        else selectHomeChip(chip);
      });
      bar.appendChild(btn);
    });
  }

  function renderHomeShelfElement(shelf) {
    const div = document.createElement("div");
    div.className = "shelf";

    const head = document.createElement("div");
    head.className = "home-section-head";
    const h = document.createElement("h3");
    h.textContent = shelf.title;
    head.appendChild(h);
    div.appendChild(head);

    const items = shelf.items || [];
    const activeId = state.currentSong?.id;

    // Extract playable songs list for queue playback.
    const songsOnly = items
      .filter((it) => it && it.kind === "song")
      .map((it) => it);

    if (shelf.layout === "songs_grid" && songsOnly.length) {
      const grid = document.createElement("div");
      grid.className = "home-song-grid";
      const rows = Math.max(1, Math.min(4, songsOnly.length));
      grid.style.setProperty("--grid-rows", String(rows));

      songsOnly.forEach((song, idx) => {
        const row = document.createElement("div");
        row.className = "home-song-row" + (activeId && song.id === activeId ? " playing" : "");
        row.dataset.songId = song.id;
        row.style.animationDelay = `${Math.min(idx, 12) * 18}ms`;
        row.innerHTML = `
          <img src="${esc(song.thumbnail_url || "")}" alt="" loading="lazy" />
          <div class="row-meta">
            <div class="song-title">${esc(song.title)}</div>
            <div class="song-sub">${esc(song.artist)}${song.duration_text ? ` • ${esc(song.duration_text)}` : ""}</div>
          </div>
          <button class="icon-btn like-btn ${song.is_liked ? "liked" : ""}" title="Like" aria-label="Like">${song.is_liked ? ICONS.heartFilled : ICONS.heartOutline}</button>
        `;
        row.querySelector(".row-meta").addEventListener("click", () => playFromList(songsOnly, idx));
        row.querySelector("img").addEventListener("click", () => playFromList(songsOnly, idx));
        row.querySelector(".like-btn").addEventListener("click", async (ev) => {
          ev.stopPropagation();
          const btn = ev.currentTarget;
          const next = !song.is_liked;
          try {
            await invoke("toggle_like", { song, like: next });
            song.is_liked = next;
            btn.innerHTML = next ? ICONS.heartFilled : ICONS.heartOutline;
            btn.classList.toggle("liked", next);
            if (state.currentSong?.id === song.id) {
              state.currentSong.is_liked = next;
              updateLikeIcons(next);
            }
            showToast(next ? "Added to Liked Songs" : "Removed from Liked Songs");
          } catch (e) {
            showToast(`Like error: ${e}`, true);
          }
        });
        grid.appendChild(row);
      });
      div.appendChild(grid);
      return div;
    }

    // Horizontal square card carousel (mixed items: songs & playlists).
    const row = document.createElement("div");
    row.className = "shelf-row";
    items.forEach((item, idx) => {
      const isPlaylist = item.kind === "playlist";
      const card = document.createElement("button");
      card.className = "shelf-card";
      card.style.animationDelay = `${Math.min(idx, 8) * 28}ms`;
      const sub = isPlaylist
        ? (item.song_count ? `${item.song_count} songs` : (item.subtitle || "Playlist"))
        : (item.artist || "YouTube Music");
      const title = isPlaylist ? item.name : item.title;
      card.innerHTML = `
        <div class="shelf-art-wrap">
          <img src="${esc(item.thumbnail_url || "")}" alt="" loading="lazy" />
          ${isPlaylist ? `<span class="shelf-kind-pill">Playlist</span>` : `<span class="shelf-play-badge">${ICONS.play}</span>`}
        </div>
        <div class="song-title">${esc(title)}</div>
        <div class="song-sub">${esc(sub)}</div>
      `;
      card.addEventListener("click", () => {
        if (isPlaylist) {
          openPlaylist(item, true);
        } else {
          const songIdx = songsOnly.findIndex((s) => s.id === item.id);
          playFromList(songsOnly, songIdx >= 0 ? songIdx : 0);
        }
      });
      row.appendChild(card);
    });
    div.appendChild(row);
    return div;
  }

  function renderHomeShelves(shelves, append = false) {
    const wrap = $("home-shelves");
    if (!append) {
      wrap.innerHTML = "";
      state.homeSeenIds = new Set();
    }
    if (!append && (!shelves || !shelves.length)) {
      $("home-status").textContent = "No recommendations yet. Sign in to Primary or search for a song.";
      return;
    }
    $("home-status").textContent = "";
    (shelves || []).forEach((shelf) => {
      if (!shelf || !shelf.items || !shelf.items.length) return;
      if (state.homeSeenIds.has(shelf.id)) return;
      state.homeSeenIds.add(shelf.id);
      wrap.appendChild(renderHomeShelfElement(shelf));
    });
  }

  async function selectHomeChip(chip) {
    const isAllReset = chip && chip.title.toLowerCase() === "all" && !chip.params;
    if (!chip || isAllReset) {
      state.selectedHomeChip = null;
      renderHomeChips();
      if (state.homeCache) {
        state.homeContinuation = state.homeCache.continuation || null;
        renderHomeShelves(state.homeCache.shelves, false);
        $("btn-home-more").classList.toggle("hidden", !state.homeContinuation);
      } else {
        loadHome(true);
      }
      return;
    }

    state.selectedHomeChip = chip;
    renderHomeChips();
    renderHomeSkeleton();
    $("home-status").textContent = "";
    $("btn-home-more").classList.add("hidden");

    try {
      const feed = await invoke("get_home_feed", {
        params: chip.params || null,
        continuation: null,
      });
      if (!state.selectedHomeChip || state.selectedHomeChip.title !== chip.title) return;
      state.homeContinuation = feed.continuation || null;
      renderHomeShelves(feed.shelves, false);
      $("btn-home-more").classList.toggle("hidden", !state.homeContinuation);
    } catch (e) {
      state.selectedHomeChip = null;
      renderHomeChips();
      if (state.homeCache) renderHomeShelves(state.homeCache.shelves, false);
      showToast(`Topic load failed: ${e}`, true);
    }
  }

  async function loadHome(force = false) {
    if (!force && state.homeCache && !state.selectedHomeChip) {
      renderHomeChips();
      renderHomeShelves(state.homeCache.shelves, false);
      $("btn-home-more").classList.toggle("hidden", !state.homeContinuation);
      return;
    }
    if (!$("home-shelves").children.length || force) {
      renderHomeSkeleton();
    }
    $("home-status").textContent = "";
    $("btn-home-more").classList.add("hidden");
    try {
      const feed = await invoke("get_home_feed", {
        params: null,
        continuation: null,
      });
      state.homeChips = feed.chips || [];
      state.selectedHomeChip = null;
      state.homeContinuation = feed.continuation || null;
      state.homeCache = feed;
      renderHomeChips();
      renderHomeShelves(feed.shelves, false);
      $("btn-home-more").classList.toggle("hidden", !state.homeContinuation);
    } catch (e) {
      $("home-shelves").innerHTML = "";
      $("home-status").textContent = `Home error: ${e}`;
    }
  }

  async function loadMoreHome() {
    if (!state.homeContinuation) return;
    const btn = $("btn-home-more");
    btn.disabled = true;
    btn.textContent = "Loading...";
    try {
      const feed = await invoke("get_home_feed", {
        params: null,
        continuation: state.homeContinuation,
      });
      state.homeContinuation = feed.continuation || null;
      renderHomeShelves(feed.shelves, true);
      if (state.homeCache && !state.selectedHomeChip) {
        state.homeCache.continuation = state.homeContinuation;
        state.homeCache.shelves = [...state.homeCache.shelves, ...(feed.shelves || [])];
      }
      btn.classList.toggle("hidden", !state.homeContinuation);
    } catch (e) {
      showToast(`Load more failed: ${e}`, true);
    } finally {
      btn.disabled = false;
      btn.textContent = "Load more";
    }
  }

  $("btn-home-more").addEventListener("click", loadMoreHome);

  async function openHistory() {
    resetSubviewHero();
    state.currentPlaylistId = "__history__";
    $("subview-title").textContent = "History";
    $("subview-actions").innerHTML = "";
    renderListSkeleton($("subview-list"), 6);
    $("library-detail").classList.remove("hidden");
    try {
      const songs = await invoke("get_play_history");
      state.subviewSongs = songs;
      renderSongList($("subview-list"), songs);
    } catch (e) {
      $("subview-list").innerHTML = `<div class="error-note">${esc(String(e))}</div>`;
    }
  }
  $("btn-history").addEventListener("click", openHistory);

  // ---- Library & Sync ----
  async function runSync() {
    const syncBtn = $("btn-sync");
    syncBtn.classList.add("spinning", "is-syncing");
    showToast("Syncing library...");
    try {
      const res = await invoke("sync_library");
      if (res.errors && res.errors.length) {
        showToast(res.errors[0], true);
      } else {
        showToast(`Synced ${res.liked_count} liked songs, ${res.playlist_count} playlists`);
      }
      await refreshLibrary();
      state.homeCache = null;
      if (state.tab === "home") loadHome(true);
    } catch (e) {
      showToast(`Sync failed: ${e}`, true);
    } finally {
      syncBtn.classList.remove("spinning", "is-syncing");
    }
  }

  $("btn-sync").addEventListener("click", runSync);

  async function refreshLibrary() {
    const [liked, dls, playlists] = await Promise.all([
      invoke("get_liked_songs"),
      invoke("list_downloads"),
      invoke("get_playlists"),
    ]);
    $("liked-count-sub").textContent = `${liked.length} ${liked.length === 1 ? "song" : "songs"}`;
    $("downloads-count-sub").textContent = dls.length ? `${dls.length} offline` : "Offline";

    const list = $("library-playlists");
    list.innerHTML = "";
    if (!playlists.length) {
      list.innerHTML = `<div class="status-note">No playlists yet. Login Primary and tap Sync.</div>`;
      return;
    }
    playlists.forEach((p, idx) => {
      const row = document.createElement("div");
      row.className = "row";
      row.style.animationDelay = `${Math.min(idx, 10) * 28}ms`;
      row.innerHTML = `
        <img src="${esc(p.thumbnail_url || "")}" alt="" />
        <div class="row-meta">
          <div class="song-title">${esc(p.name)}</div>
          <div class="song-sub">${p.song_count ? `${p.song_count} songs` : esc(p.subtitle || "Playlist")}</div>
        </div>
        <button class="danger-btn" title="Delete" aria-label="Delete playlist">${ICONS.close}</button>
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
    });
  }

  function renderSongList(container, songs, opts = {}) {
    container.innerHTML = "";
    if (!songs.length) {
      container.innerHTML = `<div class="status-note">No songs found.</div>`;
      return;
    }
    const activeId = state.currentSong?.id;
    songs.forEach((song, idx) => {
      const row = document.createElement("div");
      row.className = "row" + (activeId && song.id === activeId ? " playing" : "");
      row.dataset.songId = song.id;
      row.style.animationDelay = `${Math.min(idx, 12) * 22}ms`;
      row.innerHTML = `
        <img src="${esc(song.thumbnail_url || "")}" alt="" loading="lazy" />
        <div class="row-meta">
          <div class="song-title">${esc(song.title)}</div>
          <div class="song-sub">${esc(song.artist)}${song.duration_text ? ` • ${esc(song.duration_text)}` : ""}${opts.extraSub ? ` • ${esc(opts.extraSub(song))}` : ""}</div>
        </div>
        <div class="row-actions">
          <button class="icon-btn like-btn ${song.is_liked ? "liked" : ""}" title="Like" aria-label="Like">${song.is_liked ? ICONS.heartFilled : ICONS.heartOutline}</button>
          ${opts.isDownloads
            ? `<button class="icon-btn del-btn" title="Remove" aria-label="Remove download">${ICONS.trash}</button>`
            : `<button class="icon-btn dl-btn ${song.is_downloaded ? "dl-done" : ""}" title="Download" aria-label="Download">${song.is_downloaded ? ICONS.check : ICONS.download}</button>`
          }
        </div>
      `;
      row.querySelector(".row-meta").addEventListener("click", () => playFromList(songs, idx));
      row.querySelector("img").addEventListener("click", () => playFromList(songs, idx));
      row.querySelector(".like-btn").addEventListener("click", async (ev) => {
        ev.stopPropagation();
        const btn = ev.currentTarget;
        const next = !song.is_liked;
        try {
          await invoke("toggle_like", { song, like: next });
          song.is_liked = next;
          btn.innerHTML = next ? ICONS.heartFilled : ICONS.heartOutline;
          btn.classList.toggle("liked", next);
          if (state.currentSong?.id === song.id) {
            state.currentSong.is_liked = next;
            updateLikeIcons(next);
          }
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
          if (btn.classList.contains("spinning")) return;
          btn.classList.add("spinning");
          btn.innerHTML = ICONS.spinner;
          try {
            await triggerDownload(song);
            song.is_downloaded = true;
            btn.classList.remove("spinning");
            btn.classList.add("dl-done");
            btn.innerHTML = ICONS.check;
          } catch (e) {
            btn.classList.remove("spinning");
            btn.innerHTML = ICONS.download;
            showToast(`Download failed: ${e}`, true);
          }
        });
      }
      container.appendChild(row);
    });
  }

  function resetSubviewHero() {
    const hero = $("subview-hero");
    hero.innerHTML = "";
    hero.classList.add("hidden");
  }

  $("open-liked").addEventListener("click", async () => {
    resetSubviewHero();
    $("subview-title").textContent = "Liked Songs";
    $("subview-actions").innerHTML = "";
    renderListSkeleton($("subview-list"), 5);
    $("library-detail").classList.remove("hidden");
    const songs = await invoke("get_liked_songs");
    state.subviewSongs = songs;
    state.currentPlaylistId = null;
    renderSongList($("subview-list"), songs);
  });

  async function openDownloads() {
    resetSubviewHero();
    $("subview-title").textContent = "Downloads";
    $("subview-actions").innerHTML = "";
    renderListSkeleton($("subview-list"), 4);
    $("library-detail").classList.remove("hidden");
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
    renderSongList($("subview-list"), songs, {
      isDownloads: true,
      extraSub: (s) => fmtBytes(s._size),
    });
  }
  $("open-downloads").addEventListener("click", openDownloads);

  async function openPlaylist(p, force = false) {
    resetSubviewHero();
    state.currentPlaylistId = p.id;
    $("subview-title").textContent = p.name;
    $("subview-actions").innerHTML = `<button class="secondary-btn" id="btn-pl-refresh">${ICONS.refresh}<span>Refresh</span></button>`;
    $("btn-pl-refresh").addEventListener("click", () => openPlaylist(p, true));
    renderListSkeleton($("subview-list"), 6);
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

  async function openAlbum(album) {
    if (!album || !album.id) return;
    closeFullPlayer({ immediate: true });
    state.currentPlaylistId = `__album__:${album.id}`;
    $("subview-title").textContent = album.title || "Album";
    $("subview-actions").innerHTML = "";
    const hero = $("subview-hero");
    hero.classList.remove("hidden");
    hero.innerHTML = `
      <img src="${esc(album.thumbnail_url || "")}" alt="" />
      <div class="subview-hero-meta">
        <div class="subview-hero-title">${esc(album.title || "Album")}</div>
        <div class="subview-hero-sub">${esc(album.artist || "YouTube Music")}${album.saves_text ? ` • ${esc(album.saves_text)}` : ""}</div>
      </div>
    `;
    renderListSkeleton($("subview-list"), 6);
    $("library-detail").classList.remove("hidden");

    try {
      const detail = await invoke("get_album_songs", { browseId: album.id });
      const info = detail.album || album;
      $("subview-title").textContent = info.title || album.title || "Album";
      const metaParts = [info.artist || album.artist || "YouTube Music"];
      if (info.song_count) metaParts.push(`${info.song_count} songs`);
      if (info.duration_text) metaParts.push(info.duration_text);
      hero.innerHTML = `
        <img src="${esc(info.thumbnail_url || album.thumbnail_url || "")}" alt="" />
        <div class="subview-hero-meta">
          <div class="subview-hero-title">${esc(info.title || album.title || "Album")}</div>
          <div class="subview-hero-sub">${esc(metaParts.join(" • "))}</div>
        </div>
      `;
      state.subviewSongs = detail.songs || [];
      renderSongList($("subview-list"), state.subviewSongs);
    } catch (e) {
      $("subview-list").innerHTML = `<div class="error-note">${esc(String(e))}</div>`;
    }
  }

  function openQueueView() {
    resetSubviewHero();
    closeFullPlayer({ immediate: true });
    state.currentPlaylistId = "__queue__";
    $("subview-title").textContent = "Queue";
    $("subview-actions").innerHTML = "";
    state.subviewSongs = state.queue.slice();
    $("library-detail").classList.remove("hidden");
    renderSongList($("subview-list"), state.subviewSongs);
  }

  $("btn-back-library").addEventListener("click", () => {
    resetSubviewHero();
    $("library-detail").classList.add("hidden");
    state.currentPlaylistId = null;
    if (state.tab === "library") refreshLibrary();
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
      renderListSkeleton($("search-results"), 6);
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
        page.playlists.forEach((p, idx) => {
          const row = document.createElement("div");
          row.className = "row";
          row.style.animationDelay = `${Math.min(idx, 10) * 24}ms`;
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
        });
      }
      if (!loadMore && (!page.songs || !page.songs.length) && (!page.playlists || !page.playlists.length)) {
        container.innerHTML = `<div class="status-note">No results found.</div>`;
      }
    } catch (e) {
      $("search-results").innerHTML = `<div class="error-note">${esc(String(e))}</div>`;
    }
  }

  // ---- Playback & Downloads ----
  function updatePlayerArtwork(url) {
    const src = url || "";
    $("mini-art").src = src;
    $("fp-art").src = src;
    const mirror = $("fp-art-mirror");
    if (mirror) mirror.src = src;
  }

  function renderFpQueue() {
    const row = $("fp-queue-row");
    if (!row) return;
    row.innerHTML = "";
    const queue = state.queue || [];
    if (!queue.length) {
      row.innerHTML = `<div class="status-note">Queue is empty.</div>`;
      return;
    }
    queue.forEach((s, idx) => {
      const isCurrent = idx === state.queueIndex || (state.currentSong && s.id === state.currentSong.id);
      const card = document.createElement("button");
      card.type = "button";
      card.className = "fp-q-card" + (isCurrent ? " active" : "");
      card.innerHTML = `
        <div class="fp-q-art-wrap">
          <img src="${esc(s.thumbnail_url || "")}" alt="" loading="lazy" />
        </div>
        <div class="fp-q-title">${esc(s.title)}</div>
        <div class="fp-q-artist">${esc(s.artist)}</div>
      `;
      card.addEventListener("click", () => {
        state.queueIndex = idx;
        playSong(s);
      });
      row.appendChild(card);
    });
  }

  let lastLyricIdx = -1;
  function updateSlidingLyrics(pct = 0) {
    const prevEl = $("fp-lyric-prev");
    const currEl = $("fp-lyric-curr");
    const track = $("fp-lyric-track");
    if (!prevEl || !currEl || !track) return;

    const lines = state.currentLyrics || [];
    if (!lines.length) {
      lastLyricIdx = -1;
      prevEl.innerHTML = "&nbsp;";
      currEl.innerHTML = `<span class="lyric-dots" aria-label="Lyrics waiting"><span></span><span></span><span></span></span>`;
      track.classList.remove("sliding");
      return;
    }

    const idx = Math.max(
      0,
      Math.min(lines.length - 1, Math.floor((Math.max(0, Math.min(99.9, pct)) / 100) * lines.length))
    );
    if (idx === lastLyricIdx) return;
    lastLyricIdx = idx;

    prevEl.textContent = idx > 0 ? lines[idx - 1] : "\u00A0";
    currEl.textContent = lines[idx];
    track.classList.remove("sliding");
    void track.offsetWidth;
    track.classList.add("sliding");
  }

  function renderFpLyrics(lines) {
    lastLyricIdx = -1;
    state.currentLyrics = lines || [];
    updateSlidingLyrics(seekState.progressPct || 0);
  }

  function renderFpAlbums(albums) {
    const list = $("fp-albums-list");
    if (!list) return;
    list.innerHTML = "";
    if (!albums || !albums.length) {
      list.innerHTML = `<div class="status-note">No recommended albums available yet.</div>`;
      return;
    }
    albums.forEach((album) => {
      const card = document.createElement("button");
      card.type = "button";
      card.className = "fp-album-card";
      const metaItems = [];
      if (album.song_count) {
        metaItems.push(`<span class="fp-album-meta-item">${ICONS.disc}<span>${album.song_count} Songs</span></span>`);
      } else {
        metaItems.push(`<span class="fp-album-meta-item">${ICONS.disc}<span>Album</span></span>`);
      }
      if (album.duration_text) {
        metaItems.push(`<span class="fp-album-meta-item">${ICONS.clock}<span>${esc(album.duration_text)}</span></span>`);
      }
      if (album.saves_text) {
        metaItems.push(`<span class="fp-album-meta-item">${ICONS.bookmark}<span>${esc(album.saves_text)}</span></span>`);
      }
      card.innerHTML = `
        <div class="fp-album-top">
          <img src="${esc(album.thumbnail_url || "")}" alt="" loading="lazy" />
          <div class="fp-album-info">
            <div class="fp-album-title">${esc(album.title)}</div>
            <div class="fp-album-artist">by ${esc(album.artist || "YouTube Music")}</div>
          </div>
        </div>
        <div class="fp-album-divider"></div>
        <div class="fp-album-meta">${metaItems.join("")}</div>
      `;
      card.addEventListener("click", () => openAlbum(album));
      list.appendChild(card);
    });
  }

  async function loadPlayerExtras(song, seq) {
    renderFpLyrics([]);
    const list = $("fp-albums-list");
    if (list) {
      list.innerHTML = `<div class="skel-row" style="height:106px"></div><div class="skel-row" style="height:106px"></div>`;
    }
    try {
      const extras = await invoke("get_player_extras", {
        videoId: song.id,
        artist: song.artist || null,
      });
      if (seq !== state.playSeq) return;
      state.currentLyrics = extras.lyrics || [];
      state.recommendedAlbums = extras.albums || [];
      renderFpLyrics(state.currentLyrics);
      renderFpAlbums(state.recommendedAlbums);
    } catch (_) {
      if (seq !== state.playSeq) return;
      renderFpLyrics([]);
      renderFpAlbums([]);
    }
  }

  function clamp(v, min, max) {
    return v < min ? min : (v > max ? max : v);
  }

  function smoothstep(edge0, edge1, x) {
    const t = clamp((x - edge0) / (edge1 - edge0), 0, 1);
    return t * t * (3 - 2 * t);
  }

  function computeHalfOffsetY() {
    const sheet = $("fp-sheet");
    const sheetH = sheet.getBoundingClientRect().height || Math.round(window.innerHeight - 48);
    const dragH = sheet.querySelector(".fp-drag-zone")?.offsetHeight || 28;
    const headH = sheet.querySelector(".fp-full-header")?.offsetHeight || 38;
    const metaH = sheet.querySelector(".fp-meta")?.offsetHeight || 62;
    const lyricsH = sheet.querySelector("#fp-lyrics")?.offsetHeight || 48;
    const halfCtrlsH = $("fp-half-controls")?.offsetHeight || 152;
    const safeB = parseInt(getComputedStyle(document.documentElement).getPropertyValue("--safe-bottom") || "0", 10) || 0;
    const visibleH = Math.min(Math.round(window.innerHeight * 0.62), Math.max(336, dragH + headH + metaH + lyricsH + halfCtrlsH + 62 + safeB));
    return Math.max(0, Math.round(sheetH - visibleH));
  }

  function computeDismissOffsetY() {
    const sheet = $("fp-sheet");
    const sheetH = sheet.getBoundingClientRect().height || Math.round(window.innerHeight - 48);
    return Math.ceil(sheetH + 28);
  }

  const fpMotion = {
    offsetY: 0,
    maxOffset: 320,
    dismissOffset: 760,
    tweenId: 0,
    els: null,
  };

  function getFpEls() {
    if (!fpMotion.els) {
      fpMotion.els = {
        overlay: $("full-player"),
        sheet: $("fp-sheet"),
        scroller: $("fp-scroll-area"),
        artStack: $("fp-art-stack"),
        stageDim: $("fp-stage-dim"),
        topMore: $("btn-fp-more"),
        swapHalf: $("btn-close-player-half"),
        swapFull: $("btn-fp-more-full"),
        fullPlayBtn: $("btn-fp-play-full"),
        halfControls: $("fp-half-controls"),
        fullDock: $("fp-action-row"),
        expanded: $("fp-expanded-body"),
      };
    }
    return fpMotion.els;
  }

  function cancelPlayerTween() {
    if (fpMotion.tweenId) {
      cancelAnimationFrame(fpMotion.tweenId);
      fpMotion.tweenId = 0;
    }
  }

  // Single GPU-only frame writer: interpolates sheet, overlay fade, artwork, and every inner control smoothly from progress p (0=half, 1=full).
  function applyPlayerOffset(offsetY) {
    const els = getFpEls();
    fpMotion.offsetY = offsetY;
    const maxOff = Math.max(1, fpMotion.maxOffset);
    const dismissOff = Math.max(maxOff + 1, fpMotion.dismissOffset);

    const p = clamp(1 - offsetY / maxOff, 0, 1);
    const dismissP = offsetY > maxOff ? clamp((offsetY - maxOff) / (dismissOff - maxOff), 0, 1) : 0;

    els.sheet.style.transform = `translate3d(0, ${offsetY.toFixed(1)}px, 0)`;
    els.overlay.style.opacity = (1 - dismissP * 0.94).toFixed(3);

    // Subtle GPU scale & black dim overlay on full-screen mirrored artwork stack
    if (els.artStack) {
      const pausedExtra = els.artStack.classList.contains("paused") ? 0.02 : 0;
      const artScale = 1 + pausedExtra + p * 0.04;
      els.artStack.style.transform = `translate3d(0, ${(-p * 18).toFixed(1)}px, 0) scale(${artScale.toFixed(3)})`;
    }
    if (els.stageDim) {
      els.stageDim.style.opacity = (p * 0.24).toFixed(3);
    }

    // Half-mode elements fade smoothly OUT across the first half of the slide (0.04 -> 0.50)
    const halfAlpha = 1 - smoothstep(0.04, 0.5, p);
    const halfSlide = smoothstep(0, 0.55, p);
    if (els.topMore) {
      els.topMore.style.opacity = halfAlpha.toFixed(3);
      els.topMore.style.transform = `scale(${(1 - halfSlide * 0.14).toFixed(3)})`;
    }
    // Header swap slot: Cross (Half) fades out -> More/Details (Full) fades in; Heart stays anchored right beside it!
    if (els.swapHalf) {
      els.swapHalf.style.opacity = halfAlpha.toFixed(3);
      els.swapHalf.style.transform = `scale(${(1 - halfSlide * 0.16).toFixed(3)})`;
    }
    if (els.halfControls) {
      els.halfControls.style.opacity = halfAlpha.toFixed(3);
      els.halfControls.style.transform = `translate3d(0, ${(halfSlide * 26).toFixed(1)}px, 0) scale(${(1 - halfSlide * 0.04).toFixed(3)})`;
    }

    // Full-mode More button, optional Play/Pause button & 5-icon dock fade smoothly IN past halfway (0.44 -> 0.92)
    const fullAlpha = smoothstep(0.44, 0.92, p);
    const fullLift = 1 - fullAlpha;
    if (els.swapFull) {
      els.swapFull.style.opacity = fullAlpha.toFixed(3);
      els.swapFull.style.transform = `scale(${(0.84 + fullAlpha * 0.16).toFixed(3)})`;
    }
    if (els.fullPlayBtn) {
      els.fullPlayBtn.style.opacity = fullAlpha.toFixed(3);
      els.fullPlayBtn.style.transform = `scale(${(0.82 + fullAlpha * 0.18).toFixed(3)})`;
    }
    if (els.fullDock) {
      els.fullDock.style.opacity = fullAlpha.toFixed(3);
      els.fullDock.style.transform = `translate3d(0, ${(fullLift * 14).toFixed(1)}px, 0)`;
    }

    // Queue & Recommended Albums glide softly upward right under your finger (0.28 -> 0.96)
    const expAlpha = smoothstep(0.28, 0.96, p);
    const expY = (1 - smoothstep(0.18, 1, p)) * 88;
    if (els.expanded) {
      els.expanded.style.opacity = expAlpha.toFixed(3);
      els.expanded.style.transform = `translate3d(0, ${expY.toFixed(1)}px, 0)`;
    }
  }

  function animatePlayerTo(targetOffset, durationMs, onDone) {
    const els = getFpEls();
    cancelPlayerTween();
    const fromOffset = fpMotion.offsetY;
    const dist = targetOffset - fromOffset;
    if (Math.abs(dist) < 0.75) {
      applyPlayerOffset(targetOffset);
      els.overlay.classList.remove("is-animating");
      if (onDone) onDone();
      return;
    }

    els.overlay.classList.add("is-animating");
    const dur = Math.max(200, Math.min(480, durationMs));
    const startTime = performance.now();

    const tick = (now) => {
      const t = clamp((now - startTime) / dur, 0, 1);
      // Soft exponential ease-out matching native iOS sheet deceleration
      const eased = 1 - Math.pow(1 - t, 3.6);
      applyPlayerOffset(fromOffset + dist * eased);
      if (t < 1) {
        fpMotion.tweenId = requestAnimationFrame(tick);
      } else {
        fpMotion.tweenId = 0;
        applyPlayerOffset(targetOffset);
        els.overlay.classList.remove("is-animating");
        if (onDone) onDone();
      }
    };
    fpMotion.tweenId = requestAnimationFrame(tick);
  }

  function setPlayerSnap(snap, opts = {}) {
    const els = getFpEls();
    const next = snap === "full" ? "full" : "half";
    fpMotion.maxOffset = computeHalfOffsetY();
    fpMotion.dismissOffset = computeDismissOffsetY();
    state.playerSnap = next;

    const target = next === "full" ? 0 : fpMotion.maxOffset;
    if (next === "half" && els.scroller) {
      els.scroller.scrollTop = 0;
    }

    if (opts.immediate) {
      cancelPlayerTween();
      els.overlay.classList.remove("is-animating", "is-dragging");
      els.overlay.dataset.snap = next;
      applyPlayerOffset(target);
      if (next === "full") updateSlidingLyrics(seekState.progressPct || 0);
      syncAllMarquees();
      ensureSquiggleAnim();
      return;
    }

    els.overlay.dataset.snap = next;
    const distRatio = clamp(Math.abs(target - fpMotion.offsetY) / Math.max(1, fpMotion.maxOffset), 0.35, 1);
    const speedBoost = opts.velocity ? clamp(Math.abs(opts.velocity) * 90, 0, 110) : 0;
    const dur = Math.round(410 * Math.pow(distRatio, 0.55) - speedBoost * 0.45);
    animatePlayerTo(target, opts.duration || dur, () => {
      if (next === "full") updateSlidingLyrics(seekState.progressPct || 0);
      syncAllMarquees();
      ensureSquiggleAnim();
    });
  }

  function openFullPlayer() {
    const els = getFpEls();
    renderFpQueue();
    cancelPlayerTween();
    els.overlay.classList.remove("closing", "is-dragging");
    els.overlay.dataset.snap = "half";
    state.playerSnap = "half";
    if (els.scroller) {
      els.scroller.scrollTop = 0;
      els.scroller.classList.remove("is-scrolled");
    }
    fpMotion.maxOffset = computeHalfOffsetY();
    fpMotion.dismissOffset = computeDismissOffsetY();
    applyPlayerOffset(fpMotion.dismissOffset);
    els.overlay.classList.remove("hidden");
    syncAllMarquees();
    ensureSquiggleAnim();
    requestAnimationFrame(() => {
      animatePlayerTo(fpMotion.maxOffset, 390);
    });
  }

  function closeFullPlayer(opts = {}) {
    const els = getFpEls();
    cancelPlayerTween();
    state.playerSnap = "half";
    els.overlay.classList.remove("is-dragging");
    if (els.scroller) els.scroller.scrollTop = 0;

    if (opts.immediate || els.overlay.classList.contains("hidden")) {
      els.overlay.classList.remove("is-animating", "closing");
      els.overlay.dataset.snap = "half";
      els.overlay.classList.add("hidden");
      fpMotion.maxOffset = computeHalfOffsetY();
      fpMotion.dismissOffset = computeDismissOffsetY();
      applyPlayerOffset(fpMotion.dismissOffset);
      ensureSquiggleAnim();
      return;
    }

    fpMotion.maxOffset = computeHalfOffsetY();
    fpMotion.dismissOffset = computeDismissOffsetY();
    els.overlay.classList.add("closing");
    els.overlay.dataset.snap = "half";
    const remaining = clamp((fpMotion.dismissOffset - fpMotion.offsetY) / Math.max(1, fpMotion.dismissOffset), 0.3, 1);
    const speedBoost = opts.velocity ? clamp(Math.abs(opts.velocity) * 70, 0, 90) : 0;
    const dur = Math.round(350 * Math.pow(remaining, 0.55) - speedBoost * 0.4);
    animatePlayerTo(fpMotion.dismissOffset, opts.duration || dur, () => {
      els.overlay.classList.remove("closing");
      els.overlay.classList.add("hidden");
      ensureSquiggleAnim();
    });
  }

  function setupPlayerDrag() {
    const els = getFpEls();
    const { overlay, sheet, scroller } = els;
    let startY = 0;
    let startOffset = 0;
    let latestOffset = 0;
    let rafId = 0;
    let dragging = false;
    let moved = false;
    let ignoreHandleClick = false;
    let samples = [];

    const canStartFrom = (target) => {
      if (!target) return false;
      if (target.closest("input, .fp-squiggle, .fp-queue-row, .fp-album-card, .fp-bare-btn, .fp-full-play-btn, .fp-dock-btn, .fp-ctrl-btn, .fp-play-circle, .fp-link-btn")) {
        return false;
      }
      if (target.closest(".fp-scroll-area") && state.playerSnap === "full" && scroller && scroller.scrollTop > 2) {
        return false;
      }
      return true;
    };

    const recordSample = (y) => {
      const now = performance.now();
      samples.push({ y, t: now });
      while (samples.length > 5 || (samples.length > 2 && now - samples[0].t > 120)) {
        samples.shift();
      }
    };

    const computeVelocity = () => {
      if (samples.length < 2) return 0;
      const first = samples[0];
      const last = samples[samples.length - 1];
      const dt = last.t - first.t;
      if (dt < 6) return 0;
      return (last.y - first.y) / dt; // px per ms (+down, -up)
    };

    const flushFrame = () => {
      rafId = 0;
      applyPlayerOffset(latestOffset);
    };

    const onStart = (y, target) => {
      if (overlay.classList.contains("hidden") || overlay.classList.contains("closing")) return false;
      if (!canStartFrom(target)) return false;
      // Interrupt any running snap animation seamlessly right at its live position
      const wasAnimating = !!fpMotion.tweenId;
      cancelPlayerTween();
      fpMotion.maxOffset = computeHalfOffsetY();
      fpMotion.dismissOffset = computeDismissOffsetY();
      dragging = true;
      moved = false;
      startY = y;
      startOffset = wasAnimating ? fpMotion.offsetY : (state.playerSnap === "full" ? 0 : fpMotion.maxOffset);
      latestOffset = startOffset;
      samples = [{ y, t: performance.now() }];
      overlay.classList.remove("is-animating");
      return true;
    };

    const onMove = (y, e) => {
      if (!dragging) return;
      const dy = y - startY;
      // In full mode dragging UP inside scroll area, hand control back to native scroll.
      if (state.playerSnap === "full" && !moved && dy < -5 && e && e.target && e.target.closest(".fp-scroll-area")) {
        dragging = false;
        if (rafId) { cancelAnimationFrame(rafId); rafId = 0; }
        overlay.classList.remove("is-dragging");
        return;
      }
      if (!moved && Math.abs(dy) < 5) return;
      moved = true;
      overlay.classList.add("is-dragging");
      if (e && e.cancelable) e.preventDefault();

      recordSample(y);
      const raw = startOffset + dy;
      // Soft rubber-band resistance above Full
      if (raw < 0) {
        latestOffset = Math.max(-28, raw * 0.16);
      } else {
        latestOffset = Math.min(fpMotion.dismissOffset, raw);
      }
      if (!rafId) rafId = requestAnimationFrame(flushFrame);
    };

    const onEnd = (y) => {
      if (!dragging) return;
      dragging = false;
      if (rafId) { cancelAnimationFrame(rafId); rafId = 0; applyPlayerOffset(latestOffset); }
      recordSample(y);
      const vy = computeVelocity();
      const dy = y - startY;
      overlay.classList.remove("is-dragging");

      if (!moved) return;
      ignoreHandleClick = true;
      setTimeout(() => { ignoreHandleClick = false; }, 140);

      const maxOff = fpMotion.maxOffset;
      const current = fpMotion.offsetY;

      // Velocity-aware native-feeling sheet decisions:
      // Quick flick down from Half (or dragging past Half+95px) smoothly glides off-screen
      if (current > maxOff + 95 || (state.playerSnap === "half" && current > maxOff + 24 && vy > 0.55)) {
        closeFullPlayer({ velocity: vy });
        return;
      }

      // Quick flick UP from anywhere -> smoothly glide to Full
      if (vy < -0.45) {
        setPlayerSnap("full", { velocity: vy });
        return;
      }

      // Quick flick DOWN from Full -> smoothly glide to Half (never jumps straight to hidden)
      if (vy > 0.5 && current <= maxOff + 24) {
        setPlayerSnap("half", { velocity: vy });
        return;
      }

      // Slow drag -> settle cleanly to nearest detent
      if (current < maxOff * 0.52) {
        setPlayerSnap("full", { velocity: vy });
      } else if (dy < -42 && state.playerSnap === "half") {
        setPlayerSnap("full", { velocity: vy });
      } else {
        setPlayerSnap("half", { velocity: vy });
      }
    };

    sheet.addEventListener("touchstart", (e) => {
      if (e.touches.length) onStart(e.touches[0].clientY, e.target);
    }, { passive: true });
    sheet.addEventListener("touchmove", (e) => {
      if (dragging && e.touches.length) onMove(e.touches[0].clientY, e);
    }, { passive: false });
    sheet.addEventListener("touchend", (e) => {
      if (dragging && e.changedTouches.length) onEnd(e.changedTouches[0].clientY);
    });
    sheet.addEventListener("touchcancel", () => {
      if (dragging) {
        dragging = false;
        if (rafId) { cancelAnimationFrame(rafId); rafId = 0; }
        overlay.classList.remove("is-dragging");
        setPlayerSnap(state.playerSnap);
      }
    });

    sheet.addEventListener("pointerdown", (e) => {
      if (e.pointerType === "touch") return;
      onStart(e.clientY, e.target);
    });
    window.addEventListener("pointermove", (e) => {
      if (e.pointerType === "touch" || !dragging) return;
      onMove(e.clientY, e);
    });
    window.addEventListener("pointerup", (e) => {
      if (e.pointerType === "touch" || !dragging) return;
      onEnd(e.clientY);
    });

    const toggleSnap = () => {
      if (ignoreHandleClick) return;
      setPlayerSnap(state.playerSnap === "full" ? "half" : "full");
    };
    $("fp-handle").addEventListener("click", toggleSnap);
  }

  async function playFromList(list, index) {
    state.queue = list.slice();
    state.queueIndex = index;
    await playSong(list[index]);
  }

  async function playSong(song, excludedClients = [], opts = {}) {
    if (!song) return;
    const isRetry = !!opts.isRetry;
    const resumeAt = Number(opts.resumeAt) || 0;
    const seq = ++state.playSeq;

    if (excludedClients.length === 0 && !isRetry) {
      state.currentSong = song;
      state.excludedClients = [];
      state.freshRetried = false;
      state.resumeAt = 0;
    } else if (resumeAt > 0) {
      state.resumeAt = resumeAt;
    }

    $("mini-player").classList.remove("hidden");
    syncMarquee("mini-title-wrap", "mini-title", song.title);
    $("mini-artist").textContent = isRetry || excludedClients.length ? "Retrying stream..." : "Loading...";
    syncMarquee("fp-title-wrap", "fp-title", song.title);
    $("fp-artist").textContent = song.artist;
    updatePlayerArtwork(song.thumbnail_url);
    updateLikeIcons(song.is_liked);
    setPlayerDownloadState(song.is_downloaded ? "done" : "idle");
    markPlayingRows();
    renderFpQueue();
    if (excludedClients.length === 0 && !isRetry) {
      loadPlayerExtras(song, seq);
    }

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
        forceFresh: isRetry || excludedClients.length > 0,
      });
      if (seq !== state.playSeq) return;

      state.currentPlaybackInfo = info;
      const initDur = effectiveDuration();
      const targetPos = resumeAt > 0 ? Math.min(resumeAt, initDur > 1 ? initDur - 1 : resumeAt) : 0;
      const initPct = initDur > 0 ? Math.min(100, (targetPos / initDur) * 100) : 0;
      $("fp-cur").textContent = fmtTime(targetPos);
      $("fp-dur").textContent = fmtTime(initDur);
      setSeekFill(initPct);

      audio.src = info.stream_url;
      if (targetPos > 0) {
        const applyResume = () => {
          if (seq !== state.playSeq) return;
          try {
            const d = effectiveDuration();
            audio.currentTime = d > 1 ? Math.min(targetPos, d - 1) : targetPos;
          } catch (_) {}
          state.resumeAt = 0;
        };
        if (audio.readyState >= 1) {
          applyResume();
        } else {
          audio.addEventListener("loadedmetadata", applyResume, { once: true });
        }
      }

      await audio.play().catch((err) => {
        if (seq !== state.playSeq) return;
        showToast(`Audio play error: ${err?.message || err}`, true);
      });
      if (seq !== state.playSeq) return;

      $("mini-artist").textContent = info.is_offline ? `${info.artist} • Offline` : info.artist;
      const badgeLabel = info.is_offline ? "Offline mix" : "Song mix";
      const fullBadge = $("fp-full-badge");
      if (fullBadge) fullBadge.textContent = badgeLabel;
      updatePlayButtons();
    } catch (e) {
      if (seq !== state.playSeq) return;
      $("mini-artist").textContent = "Playback failed";
      showToast(`Playback failed: ${e}`, true);
    }
  }

  let lastBgHiddenAt = 0;
  let lastAutoRetryAt = 0;

  document.addEventListener("visibilitychange", () => {
    if (document.hidden) {
      lastBgHiddenAt = Date.now();
      ensureSquiggleAnim();
    } else {
      ensureSquiggleAnim();
      if (lastBgHiddenAt > 0 && Date.now() - lastBgHiddenAt > 20_000) {
        // Returned from background after >20s: allow seamless stream refresh if OS reclaimed socket or URL expired.
        state.freshRetried = false;
        if (state.currentSong && audio.error) {
          const resumeAt = audio.currentTime || state.resumeAt || 0;
          playSong(state.currentSong, [], { isRetry: true, resumeAt });
        }
      }
    }
  });

  audio.addEventListener("error", async () => {
    const code = audio.error ? audio.error.code : "?";
    const msg = audio.error && audio.error.message ? audio.error.message : `MediaError code ${code}`;
    let proxyDiag = "";
    try {
      proxyDiag = await invoke("get_last_proxy_status");
    } catch (_) {}
    const info = state.currentPlaybackInfo;
    const resumeAt = audio.currentTime || state.resumeAt || 0;
    const now = Date.now();
    const cooledDown = now - lastAutoRetryAt > 12_000;

    const retryable =
      proxyDiag.includes("403") ||
      proxyDiag.includes("502") ||
      proxyDiag.includes("text/plain") ||
      proxyDiag.includes("upstream error") ||
      proxyDiag.includes("mid-stream") ||
      proxyDiag.includes("no proxy request") ||
      proxyDiag.includes("broken") ||
      proxyDiag.includes("reset") ||
      code === 2 ||
      code === 3 ||
      code === 4;

    if (state.currentSong && info && !info.is_offline && retryable) {
      // First failure (or after returning from background): refresh URL cleanly at current position.
      if (!state.freshRetried || cooledDown) {
        state.freshRetried = true;
        lastAutoRetryAt = now;
        playSong(state.currentSong, [], { isRetry: true, resumeAt });
        return;
      }
      // Subsequent failures: exclude failing client and try next fallback.
      const prev = state.excludedClients || [];
      if (prev.length < 6) {
        const nextExcluded = prev.includes(info.client_name) ? prev : [...prev, info.client_name];
        if (nextExcluded.length > prev.length) {
          state.excludedClients = nextExcluded;
          lastAutoRetryAt = now;
          playSong(state.currentSong, nextExcluded, { isRetry: true, resumeAt });
          return;
        }
      }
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
    const paused = audio.paused;
    const icon = paused ? ICONS.play : ICONS.pause;
    $("btn-mini-play").innerHTML = icon;
    $("btn-fp-play").innerHTML = icon;
    const fullBtn = $("btn-fp-play-full");
    if (fullBtn) fullBtn.innerHTML = icon;
    const artStack = $("fp-art-stack");
    if (artStack) artStack.classList.toggle("paused", paused);
    ensureSquiggleAnim();
  }

  function updateLikeIcons(liked) {
    const icon = liked ? ICONS.heartFilled : ICONS.heartOutline;
    ["btn-mini-like", "btn-fp-like"].forEach((id) => {
      const el = $(id);
      if (el) {
        el.innerHTML = icon;
        el.classList.toggle("liked", !!liked);
      }
    });
  }

  function setPlayerDownloadState(mode) {
    ["btn-player-download", "btn-player-download-half"].forEach((id) => {
      const btn = $(id);
      if (!btn) return;
      btn.classList.toggle("spinning", mode === "spinning");
      btn.classList.toggle("dl-done", mode === "done");
      btn.innerHTML = mode === "spinning" ? ICONS.spinner : mode === "done" ? ICONS.check : ICONS.download;
    });
  }

  function syncShuffleButtons() {
    ["btn-fp-shuffle", "btn-fp-shuffle-half"].forEach((id) => {
      const btn = $(id);
      if (btn) btn.classList.toggle("active", state.shuffle);
    });
  }

  function togglePlay() {
    if (!audio.src) {
      if (state.currentSong) playSong(state.currentSong);
      return;
    }
    if (audio.paused) {
      audio.play().catch(() => {
        if (state.currentSong) {
          playSong(state.currentSong, [], { isRetry: true, resumeAt: audio.currentTime || 0 });
        }
      });
    } else {
      audio.pause();
    }
    updatePlayButtons();
  }

  $("btn-mini-play").addEventListener("click", (e) => {
    e.stopPropagation();
    togglePlay();
  });
  $("btn-fp-play").addEventListener("click", togglePlay);
  $("btn-fp-play-full").addEventListener("click", togglePlay);

  function playNextTrack() {
    if (!state.queue.length) return;
    if (state.shuffle && state.queue.length > 1) {
      let next = state.queueIndex;
      while (next === state.queueIndex) {
        next = Math.floor(Math.random() * state.queue.length);
      }
      state.queueIndex = next;
      playSong(state.queue[state.queueIndex]);
      return;
    }
    if (state.queueIndex + 1 < state.queue.length) {
      state.queueIndex++;
      playSong(state.queue[state.queueIndex]);
    } else if (state.repeatMode === "all") {
      state.queueIndex = 0;
      playSong(state.queue[0]);
    }
  }

  $("btn-fp-prev").addEventListener("click", () => {
    if (audio.currentTime > 3) {
      audio.currentTime = 0;
      return;
    }
    if (state.queueIndex > 0) {
      state.queueIndex--;
      playSong(state.queue[state.queueIndex]);
    }
  });
  $("btn-fp-next").addEventListener("click", playNextTrack);

  function toggleShuffle() {
    state.shuffle = !state.shuffle;
    syncShuffleButtons();
    showToast(state.shuffle ? "Shuffle on" : "Shuffle off");
  }
  $("btn-fp-shuffle").addEventListener("click", toggleShuffle);
  $("btn-fp-shuffle-half").addEventListener("click", toggleShuffle);

  $("btn-fp-repeat").addEventListener("click", () => {
    const order = ["off", "all", "one"];
    const nextIdx = (order.indexOf(state.repeatMode) + 1) % order.length;
    state.repeatMode = order[nextIdx];
    $("btn-fp-repeat").classList.toggle("active", state.repeatMode !== "off");
    const label = state.repeatMode === "one" ? "Repeat one" : state.repeatMode === "all" ? "Repeat all" : "Repeat off";
    showToast(label);
  });

  function getPinnedIds() {
    try {
      const raw = JSON.parse(localStorage.getItem("kiwi-pins") || "[]");
      return Array.isArray(raw) ? raw : [];
    } catch (_) {
      return [];
    }
  }

  function setPinnedIds(ids) {
    try {
      localStorage.setItem("kiwi-pins", JSON.stringify(ids));
    } catch (_) {}
  }

  function syncVolumeSlider() {
    const vol = Number.isFinite(audio.volume) ? audio.volume : 1;
    const slider = $("more-volume");
    if (slider) {
      slider.value = String(vol);
      slider.style.setProperty("--vol-pct", `${Math.round(vol * 100)}%`);
    }
  }

  function openMoreSheet() {
    const song = state.currentSong;
    if (!song) return;
    const info = state.currentPlaybackInfo;
    $("more-source-badge").textContent = info?.is_offline ? "Offline mix" : "Song mix";
    $("more-title").textContent = song.title || "SONG NAME";
    $("more-artist").textContent = song.artist || "Artist Name";
    const pinned = getPinnedIds().includes(song.id);
    $("more-pin-label").textContent = pinned ? "Unpin from quick picks" : "Pin to quick picks";
    $("more-dl-label").textContent = song.is_downloaded ? "Downloaded" : "Download";
    syncVolumeSlider();
    $("fp-more-modal").classList.remove("hidden");
  }

  $("btn-fp-more").addEventListener("click", openMoreSheet);
  $("btn-fp-more-full").addEventListener("click", openMoreSheet);
  $("btn-queue-view-all").addEventListener("click", openQueueView);

  $("more-volume").addEventListener("input", () => {
    const val = Math.max(0, Math.min(1, Number($("more-volume").value)));
    audio.volume = val;
    $("more-volume").style.setProperty("--vol-pct", `${Math.round(val * 100)}%`);
  });

  $("btn-more-playlist").addEventListener("click", () => {
    $("fp-more-modal").classList.add("hidden");
    showToast("Open Library to add or create playlists");
  });

  $("btn-more-share").addEventListener("click", async () => {
    const song = state.currentSong;
    if (!song) return;
    const url = `https://music.youtube.com/watch?v=${song.id}`;
    $("fp-more-modal").classList.add("hidden");
    if (navigator.share) {
      try {
        await navigator.share({ title: song.title, text: `${song.title} — ${song.artist}`, url });
        return;
      } catch (_) {}
    }
    try {
      await navigator.clipboard.writeText(url);
      showToast("Link copied to clipboard");
    } catch (_) {
      showToast(url);
    }
  });

  $("btn-more-artist").addEventListener("click", () => {
    const song = state.currentSong;
    if (!song) return;
    $("fp-more-modal").classList.add("hidden");
    closeFullPlayer({ immediate: true });
    switchTab("search");
    $("search-input").value = song.artist || "";
    runSearch(false);
  });

  $("btn-more-album").addEventListener("click", () => {
    const song = state.currentSong;
    if (!song) return;
    $("fp-more-modal").classList.add("hidden");
    const firstAlbum = (state.recommendedAlbums || [])[0];
    if (firstAlbum) {
      openAlbum(firstAlbum);
    } else {
      closeFullPlayer({ immediate: true });
      switchTab("search");
      $("search-input").value = song.album || song.title || "";
      runSearch(false);
    }
  });

  $("btn-more-pin").addEventListener("click", () => {
    const song = state.currentSong;
    if (!song) return;
    const pins = getPinnedIds();
    const exists = pins.includes(song.id);
    const next = exists ? pins.filter((id) => id !== song.id) : [song.id, ...pins.slice(0, 15)];
    setPinnedIds(next);
    $("more-pin-label").textContent = exists ? "Pin to quick picks" : "Unpin from quick picks";
    $("fp-more-modal").classList.add("hidden");
    showToast(exists ? "Removed from Quick Picks" : "Pinned to Quick Picks");
  });

  $("btn-more-download").addEventListener("click", async () => {
    const song = state.currentSong;
    if (!song) return;
    $("fp-more-modal").classList.add("hidden");
    if (song.is_downloaded) {
      showToast("Already downloaded offline");
      return;
    }
    try {
      await triggerDownload(song);
      song.is_downloaded = true;
      setPlayerDownloadState("done");
    } catch (e) {
      showToast(`Download failed: ${e}`, true);
    }
  });

  $("btn-more-details").addEventListener("click", () => {
    const song = state.currentSong;
    const info = state.currentPlaybackInfo;
    $("fp-more-modal").classList.add("hidden");
    if (!song) return;
    const parts = [
      info?.is_offline ? "Offline" : `${info?.client_name || "?"} ${Math.round((info?.bitrate || 0) / 1000)}K`,
      info?.itag ? `itag ${info.itag}` : null,
      info?.mime_type ? info.mime_type.split(";")[0] : null,
      `ID ${song.id}`,
    ].filter(Boolean);
    showToast(parts.join(" • "));
  });

  async function toggleCurrentLike() {
    if (!state.currentSong) return;
    const song = state.currentSong;
    const next = !song.is_liked;
    // Update heart immediately for crisp tactile response.
    song.is_liked = next;
    updateLikeIcons(next);
    state.queue.forEach((s) => { if (s.id === song.id) s.is_liked = next; });
    document.querySelectorAll(`.row[data-song-id="${song.id}"] .like-btn, .home-song-row[data-song-id="${song.id}"] .like-btn`).forEach((btn) => {
      btn.innerHTML = next ? ICONS.heartFilled : ICONS.heartOutline;
      btn.classList.toggle("liked", next);
    });
    try {
      await invoke("toggle_like", { song, like: next });
      showToast(next ? "Added to Liked Songs" : "Removed from Liked Songs");
    } catch (e) {
      // Revert if backend call failed
      song.is_liked = !next;
      updateLikeIcons(!next);
      state.queue.forEach((s) => { if (s.id === song.id) s.is_liked = !next; });
      document.querySelectorAll(`.row[data-song-id="${song.id}"] .like-btn, .home-song-row[data-song-id="${song.id}"] .like-btn`).forEach((btn) => {
        btn.innerHTML = !next ? ICONS.heartFilled : ICONS.heartOutline;
        btn.classList.toggle("liked", !next);
      });
      showToast(`Like failed: ${e}`, true);
    }
  }
  $("btn-mini-like").addEventListener("click", (e) => {
    e.stopPropagation();
    toggleCurrentLike();
  });
  $("btn-fp-like").addEventListener("click", toggleCurrentLike);

  async function handlePlayerDownload() {
    if (!state.currentSong) return;
    if ($("btn-player-download")?.classList.contains("spinning")) return;
    setPlayerDownloadState("spinning");
    try {
      await triggerDownload(state.currentSong);
      state.currentSong.is_downloaded = true;
      setPlayerDownloadState("done");
    } catch (e) {
      setPlayerDownloadState("idle");
      showToast(`Download failed: ${e}`, true);
    }
  }
  $("btn-player-download").addEventListener("click", handlePlayerDownload);
  $("btn-player-download-half").addEventListener("click", handlePlayerDownload);

  $("btn-fp-mint").addEventListener("click", async () => {
    window.KiwiPoToken.reset();
    await invoke("clear_potoken_cache");
    const ok = await refreshPoToken(state.currentSong?.id);
    if (ok && state.currentSong) playSong(state.currentSong);
  });

  $("mini-expand").addEventListener("click", openFullPlayer);
  $("btn-close-player").addEventListener("click", () => closeFullPlayer());
  $("btn-close-player-half").addEventListener("click", () => closeFullPlayer());
  $("btn-fp-collapse").addEventListener("click", () => {
    if (state.playerSnap === "full") setPlayerSnap("half");
    else closeFullPlayer();
  });

  audio.addEventListener("play", updatePlayButtons);
  audio.addEventListener("pause", updatePlayButtons);
  audio.addEventListener("ended", () => {
    if (state.repeatMode === "one" && state.currentSong) {
      audio.currentTime = 0;
      audio.play().catch(() => {});
      return;
    }
    playNextTrack();
  });
  function effectiveDuration() {
    const metaDur =
      Number(state.currentPlaybackInfo?.duration_seconds) ||
      Number(state.currentSong?.duration_seconds) ||
      0;
    const rawDur = Number(audio.duration);
    const validRaw = Number.isFinite(rawDur) && rawDur > 0 ? rawDur : 0;

    // Android WebView can misreport duration (e.g. 2x length) on fragmented MP4
    // streams over HTTP 206. Prefer metadata duration when it exists and disagrees.
    if (metaDur > 0) {
      if (!validRaw || Math.abs(validRaw - metaDur) > 5) {
        return metaDur;
      }
    }
    return validRaw;
  }

  audio.addEventListener("timeupdate", () => {
    if (state.isSeeking) return;
    const cur = audio.currentTime || 0;
    const dur = effectiveDuration();
    // Avoid trailing silence if a video/audio container reports extra empty time.
    if (dur > 0 && cur >= dur + 0.5 && state.queueIndex + 1 < state.queue.length) {
      state.queueIndex++;
      playSong(state.queue[state.queueIndex]);
      return;
    }
    const pct = dur ? Math.min(100, (cur / dur) * 100) : 0;
    $("mini-progress-bar").style.width = `${pct}%`;
    setSeekFill(pct);
    updateSlidingLyrics(pct);
    $("fp-cur").textContent = fmtTime(Math.min(cur, dur || cur));
    $("fp-dur").textContent = fmtTime(dur);
  });

  // Interactive Squiggly SeekBar (tap-to-seek & drag-to-scrub)
  function setupSquiggleSeek() {
    const bar = $("fp-squiggle");
    if (!bar) return;
    drawSquiggle();
    let scrubbing = false;
    let lastPct = 0;

    const pctFromClientX = (x) => {
      const r = bar.getBoundingClientRect();
      const padX = 8;
      const usable = Math.max(1, r.width - padX * 2);
      return Math.max(0, Math.min(100, ((x - r.left - padX) / usable) * 100));
    };

    const preview = (x) => {
      lastPct = pctFromClientX(x);
      setSeekFill(lastPct);
      updateSlidingLyrics(lastPct);
      const dur = effectiveDuration();
      if (dur > 0) $("fp-cur").textContent = fmtTime((lastPct / 100) * dur);
    };

    const startScrub = (x) => {
      scrubbing = true;
      seekState.scrubbing = true;
      state.isSeeking = true;
      try { if (navigator.vibrate) navigator.vibrate(8); } catch (_) {}
      preview(x);
    };

    const endScrub = () => {
      if (!scrubbing) return;
      scrubbing = false;
      seekState.scrubbing = false;
      state.isSeeking = false;
      const dur = effectiveDuration();
      if (dur > 0 && audio.src) {
        const target = Math.max(0, Math.min(Math.max(0, dur - 0.25), (lastPct / 100) * dur));
        try { audio.currentTime = target; } catch (_) {}
      }
      ensureSquiggleAnim();
    };

    bar.addEventListener("pointerdown", (e) => {
      e.stopPropagation();
      startScrub(e.clientX);
      try { bar.setPointerCapture(e.pointerId); } catch (_) {}
    });
    bar.addEventListener("pointermove", (e) => {
      if (!scrubbing) return;
      e.stopPropagation();
      preview(e.clientX);
    });
    bar.addEventListener("pointerup", (e) => {
      if (!scrubbing) return;
      e.stopPropagation();
      endScrub();
    });
    bar.addEventListener("pointercancel", endScrub);

    bar.addEventListener("touchstart", (e) => {
      if (e.touches.length) {
        e.stopPropagation();
        if (!scrubbing) startScrub(e.touches[0].clientX);
      }
    }, { passive: true });
    bar.addEventListener("touchmove", (e) => {
      if (!scrubbing || !e.touches.length) return;
      e.stopPropagation();
      if (e.cancelable) e.preventDefault();
      preview(e.touches[0].clientX);
    }, { passive: false });
    bar.addEventListener("touchend", (e) => {
      if (!scrubbing) return;
      e.stopPropagation();
      endScrub();
    });
  }

  // Dynamic edge-fade tracking: show top/left fades only when actually scrolled.
  function setupScrollFadeTracking() {
    const scroller = $("fp-scroll-area");
    if (scroller) {
      scroller.addEventListener("scroll", () => {
        scroller.classList.toggle("is-scrolled", scroller.scrollTop > 4);
      }, { passive: true });
    }
    const qRow = $("fp-queue-row");
    if (qRow) {
      const wrap = qRow.closest(".fp-queue-fade-wrap");
      const update = () => {
        if (wrap) wrap.classList.toggle("is-scrolled-x", qRow.scrollLeft > 4);
      };
      qRow.addEventListener("scroll", update, { passive: true });
      update();
    }
  }

  // ---- Boot ----
  (async function init() {
    applyTheme(state.themePref);
    applyExpSettings();
    setupExperimentalSettings();
    setupScrollFadeTracking();
    setupPlayerDrag();
    setupSquiggleSeek();
    await refreshSessionStatus();
    refreshPoToken("dQw4w9WgXcQ").catch(() => {});
    loadHome();
    refreshLibrary();
  })();
})();
