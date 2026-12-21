#!/usr/bin/env bash
set -euo pipefail
node mobile/prepare.mjs
version=$(node -p "require('./package.json').version")
app="$(mktemp -d)/Spacelibre.app"
mkdir -p "$app"
cp output/mobile/start.html "$app/"
cp output/mobile/icon120.png "$app/Icon60@2x.png"
cp output/mobile/icon180.png "$app/Icon60@3x.png"
cat > "$app/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "https://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>cn.spacelibre.ssh.preview</string>
<key>CFBundleDisplayName</key><string>spacelibre SSH</string>
<key>CFBundleName</key><string>Spacelibre</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleExecutable</key><string>Spacelibre</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>${version##*.}</string>
<key>CFBundleSupportedPlatforms</key><array><string>iPhoneSimulator</string></array>
<key>CFBundleIconFiles</key><array><string>Icon60</string></array>
<key>MinimumOSVersion</key><string>16.0</string>
<key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array>
<key>UILaunchScreen</key><dict/>
</dict></plist>
EOF
plutil -lint "$app/Info.plist"
xcrun --sdk iphonesimulator swiftc -parse-as-library -swift-version 5 -O \
  -sdk "$(xcrun --sdk iphonesimulator --show-sdk-path)" -target arm64-apple-ios16.0-simulator \
  mobile/ios/Main.swift -o "$app/Spacelibre"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
ditto -c -k --keepParent "$app" "output/spacelibre-ssh-$version-ios-simulator-arm64.zip"
if [[ "${CI:-}" == true ]]; then
  device=$(xcrun simctl list devices available -j | node -e '
    const devices = JSON.parse(require("fs").readFileSync(0)).devices;
    console.log(Object.values(devices).flat().filter(d=>d.name.startsWith("iPhone")).at(-1).udid)')
  xcrun simctl bootstatus "$device" -b
  xcrun simctl install "$device" "$app"
  xcrun simctl launch "$device" cn.spacelibre.ssh.preview
  sleep 6
  xcrun simctl io "$device" screenshot output/ios-screen.png
  xcrun simctl terminate "$device" cn.spacelibre.ssh.preview
fi
