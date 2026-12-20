#!/usr/bin/env bash
set -euo pipefail
version=$(node -p "require('./package.json').version")
for target in aarch64-apple-darwin x86_64-apple-darwin; do
  cargo build --release --locked --target "$target"
  cargo build --release --locked --target "$target" --manifest-path web/Cargo.toml --target-dir web/target --bin spacelibre-gateway
done
root=$(mktemp -d)
app="$root/spacelibre SSH.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create target/{aarch64,x86_64}-apple-darwin/release/spacelibre-termius -output "$app/Contents/MacOS/spacelibre-termius"
lipo "$app/Contents/MacOS/spacelibre-termius" -verify_arch arm64 x86_64
mkdir -p "$app/Contents/Helpers"
gateway="$app/Contents/Helpers/spacelibre-gateway"
lipo -create web/target/{aarch64,x86_64}-apple-darwin/release/spacelibre-gateway -output "$gateway"
lipo "$gateway" -verify_arch arm64 x86_64
codesign --force --sign - "$gateway"
test "$("$gateway" --version)" = "$version"
cp README.md CHANGELOG.md docs/features.md docs/web.md output/THIRD-PARTY-NOTICES.txt "$app/Contents/Resources/"
icons=$(mktemp -d)/app.iconset
mkdir "$icons"
for n in 16 32 128 256 512; do
  sips -z "$n" "$n" dist/app.png --out "$icons/icon_${n}x${n}.png" >/dev/null
  sips -z "$((n*2))" "$((n*2))" dist/app.png --out "$icons/icon_${n}x${n}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/AppIcon.icns"
cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>cn.spacelibre.ssh</string>
<key>CFBundleName</key><string>spacelibre SSH</string>
<key>CFBundleExecutable</key><string>spacelibre-termius</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleIconFile</key><string>AppIcon</string>
<key>CFBundleVersion</key><string>$version</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
EOF
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
pkgbuild --root "$root" --identifier cn.spacelibre.ssh --version "$version" --install-location /Applications "output/spacelibre-ssh-$version-macos-universal.pkg"
pkgutil --payload-files "output/spacelibre-ssh-$version-macos-universal.pkg" | grep 'Contents/MacOS/spacelibre-termius$'
pkgutil --payload-files "output/spacelibre-ssh-$version-macos-universal.pkg" | grep 'Contents/Helpers/spacelibre-gateway$'
