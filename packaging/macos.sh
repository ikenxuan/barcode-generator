#!/usr/bin/env bash
set -euo pipefail
binary=${1:?path to bargen}
version=${2:?version}
arch=${3:?architecture}
mkdir -p artifacts target
stage=$(mktemp -d "$PWD/target/package-XXXXXXXX")
app="$stage/Bargen.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m755 "$binary" "$app/Contents/MacOS/bargen"
cp icons/icon.icns fonts/OFL.txt LICENSE "$app/Contents/Resources/"
cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>io.github.ikenxuan.bargen</string>
<key>CFBundleExecutable</key><string>bargen</string>
<key>CFBundleName</key><string>Bargen</string>
<key>CFBundleDisplayName</key><string>条码生成器</string>
<key>CFBundleIconFile</key><string>icon.icns</string>
<key>CFBundleShortVersionString</key><string>${version%%-*}</string>
<key>CFBundleVersion</key><string>${version%%-*}</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
EOF
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
ln -s /Applications "$stage/Applications"
image="artifacts/Bargen-${version}-macos-${arch}.dmg"
hdiutil create -ov -format UDZO -volname Bargen -srcfolder "$stage" "$image"
hdiutil verify "$image"
