#!/usr/bin/env python3
"""
Patches the Tauri-generated Android project after `tauri android init --ci`:
  1. Ensures `android:usesCleartextTraffic="true"` on <application> (handles multi-line tags)
     so WebView <audio> can stream from our 127.0.0.1 loopback HTTP Range proxy.
  2. Installs a native Google Sign-In WebView Dialog inside MainActivity.kt exposed as
     `window.KiwiNativeLogin.openLogin("primary" | "premium")`, matching Nugget's
     LoginWebView + LoginWebviewHarvest flow (desktop UA, isolated sign-in, cookie poll).
"""
import pathlib
import re
import sys

android_root = pathlib.Path("src-tauri/gen/android/app/src/main")
manifest_path = android_root / "AndroidManifest.xml"

if not manifest_path.exists():
    print(f"ERROR: {manifest_path} not found", file=sys.stderr)
    sys.exit(1)

# 1. Patch AndroidManifest.xml: force android:usesCleartextTraffic="true" (Tauri 2 emits
#    the placeholder `${usesCleartextTraffic}`, which evaluates to "false" in release!).
manifest = manifest_path.read_text(encoding="utf-8")
if re.search(r'android:usesCleartextTraffic="[^"]*"', manifest):
    new_manifest = re.sub(
        r'android:usesCleartextTraffic="[^"]*"',
        'android:usesCleartextTraffic="true"',
        manifest,
    )
else:
    new_manifest, count = re.subn(
        r"(<application\b)",
        r'\1 android:usesCleartextTraffic="true"',
        manifest,
        count=1,
    )
    if count == 0:
        print("ERROR: Could not find <application> tag in AndroidManifest.xml", file=sys.stderr)
        sys.exit(1)

# 1b. Add explicit network_security_config.xml allowing loopback HTTP (127.0.0.1 / localhost).
xml_dir = android_root / "res" / "xml"
xml_dir.mkdir(parents=True, exist_ok=True)
nsc_path = xml_dir / "network_security_config.xml"
nsc_path.write_text(
    '''<?xml version="1.0" encoding="utf-8"?>
<network-security-config>
    <domain-config cleartextTrafficPermitted="true">
        <domain includeSubdomains="true">127.0.0.1</domain>
        <domain includeSubdomains="true">localhost</domain>
    </domain-config>
</network-security-config>
''',
    encoding="utf-8",
)
if "networkSecurityConfig" not in new_manifest:
    new_manifest = re.sub(
        r"(<application\b)",
        r'\1 android:networkSecurityConfig="@xml/network_security_config"',
        new_manifest,
        count=1,
    )
manifest_path.write_text(new_manifest, encoding="utf-8")
print(f"Patched cleartext + networkSecurityConfig in {manifest_path}")

# 1c. Also force manifestPlaceholders["usesCleartextTraffic"] = "true" in app/build.gradle.kts.
gradle_path = pathlib.Path("src-tauri/gen/android/app/build.gradle.kts")
if gradle_path.exists():
    gtxt = gradle_path.read_text(encoding="utf-8")
    new_gtxt, gn = re.subn(
        r'manifestPlaceholders\["usesCleartextTraffic"\]\s*=\s*"[^"]*"',
        'manifestPlaceholders["usesCleartextTraffic"] = "true"',
        gtxt,
    )
    if gn > 0:
        gradle_path.write_text(new_gtxt, encoding="utf-8")
        print(f"Forced usesCleartextTraffic=true in {gradle_path} ({gn} replacement(s))")

# 2. Locate MainActivity.kt and detect its package name.
main_candidates = list((android_root / "java").rglob("MainActivity.kt"))
if not main_candidates:
    print("ERROR: MainActivity.kt not found under src-tauri/gen/android/app/src/main/java", file=sys.stderr)
    sys.exit(1)

main_kt = main_candidates[0]
orig = main_kt.read_text(encoding="utf-8")
print(f"Original {main_kt}:\n{orig}\n---")
pkg_match = re.search(r"^\s*package\s+([A-Za-z0-9_.]+)", orig, re.MULTILINE)
pkg = pkg_match.group(1) if pkg_match else "com.personal.kiwi"

# Preserve whatever TauriActivity import (if any) Tauri 2 actually generated.
# In modern Tauri 2, TauriActivity lives in the app's own package (no import needed),
# or in a package-specific import line emitted by `tauri android init`.
extra_tauri_imports = [
    line.strip()
    for line in orig.splitlines()
    if line.strip().startswith("import ") and "TauriActivity" in line
]
base_class_match = re.search(r"class\s+MainActivity\s*:\s*([A-Za-z0-9_.]+)\s*\(", orig)
base_class = base_class_match.group(1) if base_class_match else "TauriActivity"
extra_imports_block = ("\n" + "\n".join(extra_tauri_imports)) if extra_tauri_imports else ""

kotlin_code = f'''package {pkg}

import android.annotation.SuppressLint
import android.app.Dialog
import android.graphics.Color
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.Gravity
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.JavascriptInterface
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import org.json.JSONObject{extra_imports_block}

class MainActivity : {base_class}() {{
    private var appWebView: WebView? = null
    private val mainHandler = Handler(Looper.getMainLooper())

    override fun onCreate(savedInstanceState: Bundle?) {{
        super.onCreate(savedInstanceState)
    }}

    @SuppressLint("SetJavaScriptEnabled")
    override fun onWebViewCreate(webView: WebView) {{
        super.onWebViewCreate(webView)
        appWebView = webView
        webView.settings.javaScriptEnabled = true
        webView.settings.domStorageEnabled = true
        webView.settings.mediaPlaybackRequiresUserGesture = false
        webView.settings.mixedContentMode = WebSettings.MIXED_CONTENT_ALWAYS_ALLOW
        webView.addJavascriptInterface(KiwiLoginBridge(), "KiwiNativeLogin")
    }}

    inner class KiwiLoginBridge {{
        @JavascriptInterface
        fun isAvailable(): Boolean = true

        @JavascriptInterface
        fun openLogin(kind: String) {{
            val safeKind = if (kind == "premium") "premium" else "primary"
            mainHandler.post {{ showGoogleLoginDialog(safeKind) }}
        }}
    }}

    @SuppressLint("SetJavaScriptEnabled")
    private fun showGoogleLoginDialog(kind: String) {{
        val dialog = Dialog(this, android.R.style.Theme_Black_NoTitleBar_Fullscreen)
        var captured = false
        var dismissed = false
        val cookieManager = CookieManager.getInstance()
        cookieManager.setAcceptCookie(true)

        val root = LinearLayout(this).apply {{
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Color.parseColor("#0f1210"))
            layoutParams = ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT
            )
        }}

        val bar = LinearLayout(this).apply {{
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundColor(Color.parseColor("#171c19"))
            setPadding(32, 24, 24, 24)
        }}

        val title = TextView(this).apply {{
            text = if (kind == "premium") "Sign in: Premium Account" else "Sign in: Primary Account"
            setTextColor(Color.WHITE)
            textSize = 16f
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }}

        val cancelBtn = Button(this).apply {{
            text = "Close"
            setTextColor(Color.parseColor("#7cc43e"))
            setBackgroundColor(Color.TRANSPARENT)
            setOnClickListener {{
                dismissed = true
                dialog.dismiss()
            }}
        }}

        bar.addView(title)
        bar.addView(cancelBtn)
        root.addView(bar)

        val loginWebView = WebView(this).apply {{
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                0,
                1f
            )
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            settings.databaseEnabled = true
            // Desktop UA matches Nugget's LoginWebviewHarvest rule so Google returns complete cookies.
            settings.userAgentString =
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.5 Safari/605.1.15"
        }}

        cookieManager.setAcceptThirdPartyCookies(loginWebView, true)

        fun deliverResult(cookieStr: String) {{
            val jsonKind = JSONObject.quote(kind)
            val jsonCookies = JSONObject.quote(cookieStr)
            mainHandler.post {{
                appWebView?.evaluateJavascript(
                    "window.__kiwiOnNativeLogin && window.__kiwiOnNativeLogin($jsonKind, $jsonCookies);",
                    null
                )
            }}
        }}

        fun mergeCookies(): String {{
            val map = linkedMapOf<String, String>()
            val sources = listOf(
                cookieManager.getCookie("https://www.youtube.com"),
                cookieManager.getCookie("https://youtube.com"),
                cookieManager.getCookie("https://music.youtube.com")
            )
            for (raw in sources) {{
                if (raw.isNullOrBlank()) continue
                for (pair in raw.split(";")) {{
                    val idx = pair.indexOf('=')
                    if (idx > 0) {{
                        val k = pair.substring(0, idx).trim()
                        val v = pair.substring(idx + 1).trim()
                        if (k.isNotEmpty()) map[k] = v
                    }}
                }}
            }}
            return map.entries.joinToString("; ") {{ "${{it.key}}=${{it.value}}" }}
        }}

        fun hasSapisid(cookieStr: String): Boolean =
            cookieStr.contains("__Secure-3PSAPISID=") || cookieStr.contains("SAPISID=")

        fun hasRotatingTokens(cookieStr: String): Boolean =
            cookieStr.contains("__Secure-3PSIDTS=") || cookieStr.contains("__Secure-1PSIDTS=")

        fun startCookiePoll(attempt: Int) {{
            if (captured || dismissed) return
            mainHandler.postDelayed({{
                if (captured || dismissed) return@postDelayed
                cookieManager.flush()
                val merged = mergeCookies()
                val ready = hasSapisid(merged) && ((hasRotatingTokens(merged) && attempt >= 3) || attempt >= 15)
                if (ready) {{
                    captured = true
                    deliverResult(merged)
                    dialog.dismiss()
                }} else if (attempt < 25) {{
                    startCookiePoll(attempt + 1)
                }} else if (hasSapisid(merged)) {{
                    captured = true
                    deliverResult(merged)
                    dialog.dismiss()
                }}
            }}, 1000L)
        }}

        loginWebView.webViewClient = object : WebViewClient() {{
            override fun shouldOverrideUrlLoading(view: WebView?, request: WebResourceRequest?): Boolean {{
                return false
            }}

            override fun onPageFinished(view: WebView?, url: String?) {{
                super.onPageFinished(view, url)
                val u = url ?: return
                if (u.contains("music.youtube.com") && !captured && !dismissed) {{
                    // Hide YouTube Music "Get the app" promo banners.
                    view?.evaluateJavascript(
                        "(function(){{var s=document.createElement('style');s.textContent='ytmusic-app-promo-renderer,#smart-banner,.smart-banner{{display:none!important}}';document.head.appendChild(s);}})();",
                        null
                    )
                    startCookiePoll(1)
                }}
            }}
        }}

        dialog.setOnDismissListener {{
            dismissed = true
            try {{
                loginWebView.stopLoading()
                loginWebView.destroy()
            }} catch (_: Exception) {{}}
        }}

        root.addView(loginWebView)
        dialog.setContentView(root)
        dialog.show()

        // Clear existing WebView cookies before starting login so Primary & Premium accounts stay isolated.
        cookieManager.removeAllCookies {{
            cookieManager.flush()
            loginWebView.loadUrl("https://accounts.google.com/ServiceLogin?service=youtube&continue=https://music.youtube.com")
        }}
    }}
}}
'''

main_kt.write_text(kotlin_code, encoding="utf-8")
print(f"Wrote native Google Sign-In WebView bridge to {main_kt} (package {pkg})")
