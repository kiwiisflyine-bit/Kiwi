#!/bin/bash
set -euo pipefail

cd "$(dirname "$0")"
ROOT_DIR="$(pwd)"
BUILD_DIR="$ROOT_DIR/build"
DERIVED_DATA="$BUILD_DIR/DerivedData"
STAGE_DIR="$BUILD_DIR/stage"
IPA_PATH="$BUILD_DIR/Kiwi.ipa"

mkdir -p "$BUILD_DIR" "$STAGE_DIR"

# Ensure Cargo, Node, and local node_modules/.bin are visible to Xcode's Build Phase shell.
NODE_BIN_DIR="$(dirname "$(command -v node || echo /usr/local/bin/node)")"
export PATH="$HOME/.cargo/bin:$NODE_BIN_DIR:$ROOT_DIR/node_modules/.bin:/usr/local/bin:/opt/homebrew/bin:$PATH"
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"

# 1. Patch generated iOS Info.plist so WKWebView can talk to our 127.0.0.1
#    loopback Range proxy and play audio in background.
INFO_PLIST="$(find src-tauri/gen/apple -maxdepth 3 -name "Info.plist" | grep -i "_iOS" | head -n 1 || true)"
if [ -n "$INFO_PLIST" ]; then
    echo "Patching $INFO_PLIST..."
    /usr/libexec/PlistBuddy -c "Add :NSAppTransportSecurity dict" "$INFO_PLIST" 2>/dev/null || true
    /usr/libexec/PlistBuddy -c "Set :NSAppTransportSecurity:NSAllowsLocalNetworking true" "$INFO_PLIST" 2>/dev/null \
        || /usr/libexec/PlistBuddy -c "Add :NSAppTransportSecurity:NSAllowsLocalNetworking bool true" "$INFO_PLIST" 2>/dev/null || true
    /usr/libexec/PlistBuddy -c "Add :UIBackgroundModes array" "$INFO_PLIST" 2>/dev/null || true
    /usr/libexec/PlistBuddy -c "Add :UIBackgroundModes:0 string audio" "$INFO_PLIST" 2>/dev/null || true
fi

# 2. Pre-build the Rust static library directly so any compiler error prints clearly in CI
#    (instead of being buried inside Xcode's PhaseScriptExecution log).
echo "=== Rust toolchain diagnostics ==="
echo "PATH=$PATH"
echo "CARGO_HOME=$CARGO_HOME RUSTUP_HOME=$RUSTUP_HOME"
which -a rustup cargo rustc || true
ACTIVE_TC="$(rustup show active-toolchain | awk '{print $1}')"
echo "Active toolchain: $ACTIVE_TC"
RUSTC_BIN="$(rustup which --toolchain "$ACTIVE_TC" rustc)"
CARGO_BIN="$(rustup which --toolchain "$ACTIVE_TC" cargo)"
SYSROOT="$("$RUSTC_BIN" --print sysroot)"
echo "RUSTC_BIN=$RUSTC_BIN"
echo "CARGO_BIN=$CARGO_BIN"
echo "SYSROOT=$SYSROOT"
ls -la "$SYSROOT/lib/rustlib/" || true

if ! ls "$SYSROOT/lib/rustlib/aarch64-apple-ios/lib/libstd-"*.rlib >/dev/null 2>&1; then
    echo "libstd for aarch64-apple-ios missing in $SYSROOT — reinstalling component..."
    rustup target remove --toolchain "$ACTIVE_TC" aarch64-apple-ios || true
    rustup target add --toolchain "$ACTIVE_TC" aarch64-apple-ios
fi
echo "iOS target libs:"
ls -la "$SYSROOT/lib/rustlib/aarch64-apple-ios/lib/" | head -n 10 || true

echo "Compiling Rust staticlib for aarch64-apple-ios (release)..."
RUSTC="$RUSTC_BIN" "$CARGO_BIN" build \
    --manifest-path "$ROOT_DIR/src-tauri/Cargo.toml" \
    --release \
    --target aarch64-apple-ios

# 3. Locate the generated Xcode project, scheme, and exact Release configuration name
#    (Tauri's xcodegen project typically uses lowercase 'release' rather than 'Release').
XCODEPROJ="$(find src-tauri/gen/apple -maxdepth 2 -name "*.xcodeproj" | head -n 1)"
if [ -z "$XCODEPROJ" ]; then
    echo "ERROR: No .xcodeproj found under src-tauri/gen/apple (run: npx tauri ios init --ci)"
    exit 1
fi

SCHEME="$(xcodebuild -list -project "$XCODEPROJ" | awk '/Schemes:/{flag=1;next} flag && /_iOS/{print $1; exit}')"
if [ -z "$SCHEME" ]; then
    SCHEME="$(xcodebuild -list -project "$XCODEPROJ" | awk '/Schemes:/{flag=1;next} flag && NF{print $1; exit}')"
fi

CONFIG="$(xcodebuild -list -project "$XCODEPROJ" | awk '/Build Configurations:/{flag=1;next} flag && /^[[:space:]]*[rR]elease[[:space:]]*$/{gsub(/^[[:space:]]+|[[:space:]]+$/,""); print; exit}')"
if [ -z "$CONFIG" ]; then
    CONFIG="release"
fi

echo "Building project=$XCODEPROJ scheme=$SCHEME configuration=$CONFIG"

# Also copy libkiwi_lib.a into Externals path expected by Tauri's Xcode project
# and patch the "Build Rust Code" phase to expose PATH (and avoid redundant failure).
PBXPROJ="$XCODEPROJ/project.pbxproj"
EXTERNALS_DIR="$ROOT_DIR/src-tauri/gen/apple/Externals/arm64/$CONFIG"
mkdir -p "$EXTERNALS_DIR"
LIB_SRC="$ROOT_DIR/src-tauri/target/aarch64-apple-ios/release/libkiwi_lib.a"
if [ -f "$LIB_SRC" ]; then
    cp -f "$LIB_SRC" "$EXTERNALS_DIR/libapp.a"
    echo "Staged $LIB_SRC -> $EXTERNALS_DIR/libapp.a"
else
    echo "ERROR: Expected compiled staticlib not found at $LIB_SRC"
    ls -la "$ROOT_DIR/src-tauri/target/aarch64-apple-ios/release/" || true
    exit 1
fi

# Make sure Tauri's Build Rust Code phase uses our already-built libapp.a cleanly
# (keeps xcodebuild fast and avoids stripped-PATH / code-sign issues in Xcode's /bin/sh).
python3 - "$PBXPROJ" <<'PY'
import re, sys, pathlib
p = pathlib.Path(sys.argv[1])
txt = p.read_text(encoding="utf-8")
# Inspect and replace only the "Build Rust Code" shellScript body so it verifies libapp.a exists
# and copies it if needed, rather than failing inside stripped Xcode /bin/sh.
pattern = re.compile(
    r'(name = "Build Rust Code";\s*(?:[^{}]|\n)*?shellScript = ")((?:\\.|[^"\\])*)(";)',
    re.MULTILINE,
)
def repl(m):
    script = (
        'echo \\"Using prebuilt Rust staticlib from build_ipa.sh\\"\\n'
        'test -f \\"${SRCROOT}/Externals/arm64/${CONFIGURATION}/libapp.a\\"\\n'
    )
    return m.group(1) + script + m.group(3)
new_txt, n = pattern.subn(repl, txt)
if n > 0:
    p.write_text(new_txt, encoding="utf-8")
    print(f"Patched {n} 'Build Rust Code' script phase(s) in {p}")
else:
    print("Note: 'Build Rust Code' phase not matched by regex; leaving project.pbxproj unchanged.")
PY

XCODE_VERSION_ARGS=()
if [ -n "${CURRENT_PROJECT_VERSION:-}" ]; then
    XCODE_VERSION_ARGS+=("CURRENT_PROJECT_VERSION=$CURRENT_PROJECT_VERSION")
fi

# 4. Compile unsigned iOS device app (same signing-bypass flags as Nugget's build_ipa.sh).
xcodebuild -project "$XCODEPROJ" \
    -scheme "$SCHEME" \
    -configuration "$CONFIG" \
    -derivedDataPath "$DERIVED_DATA" \
    -destination 'generic/platform=iOS' \
    build \
    CODE_SIGN_IDENTITY="" \
    CODE_SIGNING_REQUIRED=NO \
    CODE_SIGN_ENTITLEMENTS="" \
    CODE_SIGNING_ALLOWED="NO" \
    ${XCODE_VERSION_ARGS[@]+"${XCODE_VERSION_ARGS[@]}"}

APP_PATH="$(find "$DERIVED_DATA/Build/Products" -maxdepth 2 -type d -name "*.app" | head -n 1)"
if [ -z "$APP_PATH" ] || [ ! -d "$APP_PATH" ]; then
    echo "ERROR: Built .app not found under $DERIVED_DATA/Build/Products"
    find "$DERIVED_DATA/Build/Products" -maxdepth 3 || true
    exit 1
fi

rm -rf "$STAGE_DIR/Payload"
mkdir -p "$STAGE_DIR/Payload"
cp -r "$APP_PATH" "$STAGE_DIR/Payload/Kiwi.app"

codesign --remove "$STAGE_DIR/Payload/Kiwi.app" 2>/dev/null || true
rm -rf "$STAGE_DIR/Payload/Kiwi.app/_CodeSignature" "$STAGE_DIR/Payload/Kiwi.app/embedded.mobileprovision"

cd "$STAGE_DIR"
rm -f "$IPA_PATH"
zip -qr "$IPA_PATH" "Payload"
rm -rf "$STAGE_DIR/Payload"

echo "Unsigned IPA created at $IPA_PATH"
