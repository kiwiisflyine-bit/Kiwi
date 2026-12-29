#!/bin/bash
set -euo pipefail

cd "$(dirname "$0")"
ROOT_DIR="$(pwd)"
BUILD_DIR="$ROOT_DIR/build"
DERIVED_DATA="$BUILD_DIR/DerivedData"
STAGE_DIR="$BUILD_DIR/stage"
IPA_PATH="$BUILD_DIR/Kiwi.ipa"

mkdir -p "$BUILD_DIR" "$STAGE_DIR"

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

# 2. Locate the generated Xcode project & iOS scheme.
XCODEPROJ="$(find src-tauri/gen/apple -maxdepth 2 -name "*.xcodeproj" | head -n 1)"
if [ -z "$XCODEPROJ" ]; then
    echo "ERROR: No .xcodeproj found under src-tauri/gen/apple (run: npx tauri ios init --ci)"
    exit 1
fi

SCHEME="$(xcodebuild -list -project "$XCODEPROJ" | awk '/Schemes:/{flag=1;next} flag && /_iOS/{print $1; exit}')"
if [ -z "$SCHEME" ]; then
    SCHEME="$(xcodebuild -list -project "$XCODEPROJ" | awk '/Schemes:/{flag=1;next} flag && NF{print $1; exit}')"
fi
echo "Building project=$XCODEPROJ scheme=$SCHEME"

XCODE_VERSION_ARGS=()
if [ -n "${CURRENT_PROJECT_VERSION:-}" ]; then
    XCODE_VERSION_ARGS+=("CURRENT_PROJECT_VERSION=$CURRENT_PROJECT_VERSION")
fi

# 3. Compile unsigned iOS device app (same signing-bypass flags as Nugget's build_ipa.sh).
xcodebuild -project "$XCODEPROJ" \
    -scheme "$SCHEME" \
    -configuration Release \
    -derivedDataPath "$DERIVED_DATA" \
    -destination 'generic/platform=iOS' \
    build \
    CODE_SIGN_IDENTITY="" \
    CODE_SIGNING_REQUIRED=NO \
    CODE_SIGN_ENTITLEMENTS="" \
    CODE_SIGNING_ALLOWED="NO" \
    ${XCODE_VERSION_ARGS[@]+"${XCODE_VERSION_ARGS[@]}"}

APP_PATH="$(find "$DERIVED_DATA/Build/Products/Release-iphoneos" -maxdepth 1 -name "*.app" | head -n 1)"
if [ -z "$APP_PATH" ] || [ ! -d "$APP_PATH" ]; then
    echo "ERROR: Built .app not found under $DERIVED_DATA/Build/Products/Release-iphoneos"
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
