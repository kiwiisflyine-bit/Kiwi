// BotGuard PoToken minter ported directly from Nugget's `SwiftyTube/po_token.html`
// + `PoTokenGenerator.swift`. Runs inside the app's native WebView and stores
// minted tokens in Rust's `PoTokenCache`.

(function () {
  let poTokenMinter = null;
  let minterExpiresAt = 0;

  function b64ToU8(b64) {
    const fixed = b64.replace(/-/g, "+").replace(/_/g, "/");
    const padded = fixed + "=".repeat((4 - (fixed.length % 4)) % 4);
    const bin = atob(padded);
    const out = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
    return out;
  }

  function u8ToB64(u8) {
    let bin = "";
    for (let i = 0; i < u8.length; i++) bin += String.fromCharCode(u8[i]);
    return btoa(bin);
  }

  function loadBotGuard(globalName, program) {
    const bgVm = window[globalName];
    if (!bgVm || typeof bgVm.a !== "function") {
      throw new Error("[BotGuardClient]: VM not found or missing loader");
    }
    let bgVmFunctions = null;
    bgVm.a(
      program,
      function (asyncSnapshotFunction) {
        bgVmFunctions = { asyncSnapshotFunction };
      },
      true,
      undefined,
      function () {},
      [[], []]
    );

    return new Promise((resolve, reject) => {
      let attempts = 0;
      const timer = setInterval(() => {
        if (bgVmFunctions && bgVmFunctions.asyncSnapshotFunction) {
          clearInterval(timer);
          resolve(bgVmFunctions);
        } else if (++attempts >= 10000) {
          clearInterval(timer);
          reject(new Error("[BotGuardClient]: Timeout waiting for asyncSnapshotFunction"));
        }
      }, 1);
    });
  }

  function takeSnapshot(vmFns, webPoSignalOutput) {
    return new Promise((resolve, reject) => {
      try {
        vmFns.asyncSnapshotFunction(
          (response) => resolve(response),
          [undefined, undefined, webPoSignalOutput, undefined]
        );
      } catch (e) {
        reject(e);
      }
    });
  }

  async function ensureMinter(invoke) {
    if (poTokenMinter && Date.now() < minterExpiresAt) return poTokenMinter;

    const challenge = await invoke("botguard_create_challenge");
    if (!challenge.interpreter_javascript) {
      throw new Error("BotGuard challenge missing interpreter JS");
    }
    new Function(challenge.interpreter_javascript)();

    const vmFns = await loadBotGuard(challenge.global_name, challenge.program);
    const webPoSignalOutput = [];
    const bgResponse = await takeSnapshot(vmFns, webPoSignalOutput);

    const [integrityB64, expiresInSec] = await invoke("botguard_generate_it", {
      botguardResponse: bgResponse,
    });
    const getMinter = webPoSignalOutput[0];
    if (typeof getMinter !== "function") {
      throw new Error("webPoSignalOutput[0] is not a function");
    }
    const integrityU8 = b64ToU8(integrityB64);
    const minterResult = getMinter(integrityU8);
    poTokenMinter =
      minterResult && typeof minterResult.then === "function"
        ? await minterResult
        : minterResult;

    const ttlMs = Math.max(60, (expiresInSec || 3600) - 120) * 1000;
    minterExpiresAt = Date.now() + ttlMs;
    return poTokenMinter;
  }

  async function mintForIdentifier(minter, identifier) {
    const enc = new TextEncoder().encode(identifier);
    const res = minter(enc);
    const u8 = res && typeof res.then === "function" ? await res : res;
    if (!(u8 instanceof Uint8Array)) {
      throw new Error("mintCallback did not return Uint8Array");
    }
    return u8ToB64(u8);
  }

  window.KiwiPoToken = {
    async mintAndStore(invoke, videoId, sessionId) {
      const minter = await ensureMinter(invoke);
      const playerToken = await mintForIdentifier(minter, sessionId || "KIWI_SESSION");
      const streamingToken = await mintForIdentifier(minter, videoId || "dQw4w9WgXcQ");
      await invoke("store_potoken", {
        videoId: videoId || "SESSION",
        playerToken,
        streamingToken,
      });
      return { playerToken, streamingToken };
    },
    reset() {
      poTokenMinter = null;
      minterExpiresAt = 0;
    },
  };
})();
