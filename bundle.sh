#!/bin/bash
set -e

BUNDLE_NAME="dblue Crusher"
BUNDLE_DIR="target/release/${BUNDLE_NAME}.vst"

# Build both architectures
cargo build --release
cargo build --release --target x86_64-apple-darwin

# Create bundle structure
mkdir -p "${BUNDLE_DIR}/Contents/MacOS"

# Create universal binary with lipo
lipo -create \
    target/release/libdblue_crusher.dylib \
    target/x86_64-apple-darwin/release/libdblue_crusher.dylib \
    -output "${BUNDLE_DIR}/Contents/MacOS/${BUNDLE_NAME}"

# Create PkgInfo
echo -n "BNDL????" > "${BUNDLE_DIR}/Contents/PkgInfo"

# Create Info.plist
cat > "${BUNDLE_DIR}/Contents/Info.plist" << 'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>English</string>
    <key>CFBundleExecutable</key>
    <string>dblue Crusher</string>
    <key>CFBundleGetInfoString</key>
    <string>dblue Crusher 1.0.0</string>
    <key>CFBundleIdentifier</key>
    <string>com.dblue.crusher</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>dblue Crusher</string>
    <key>CFBundlePackageType</key>
    <string>BNDL</string>
    <key>CFBundleShortVersionString</key>
    <string>1.0.0</string>
    <key>CFBundleSignature</key>
    <string>dCr5</string>
    <key>CFBundleVersion</key>
    <string>1.0.0</string>
    <key>CSResourcesFileMapped</key>
    <true/>
</dict>
</plist>
PLIST

echo "Bundle created at: ${BUNDLE_DIR}"
file "${BUNDLE_DIR}/Contents/MacOS/${BUNDLE_NAME}"
echo ""
echo "To install, run:"
echo "  sudo cp -r \"${BUNDLE_DIR}\" \"/Library/Audio/Plug-Ins/VST/\""
