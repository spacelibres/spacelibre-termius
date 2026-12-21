#!/usr/bin/env bash
set -euo pipefail
node mobile/prepare.mjs
version=$(node -p "require('./package.json').version")
tools="$ANDROID_HOME/build-tools/35.0.0"
platform="$ANDROID_HOME/platforms/android-35/android.jar"
scratch=$(mktemp -d)
mkdir -p "$scratch"/{res/drawable-xxxhdpi,assets,classes,dex}
cp output/mobile/start.html "$scratch/assets/"
cp output/mobile/icon192.png "$scratch/res/drawable-xxxhdpi/icon.png"
"$tools/aapt2" compile --dir "$scratch/res" -o "$scratch/res.zip"
"$tools/aapt2" link -o "$scratch/app.apk" -I "$platform" "$scratch/res.zip" \
  -A "$scratch/assets" --manifest mobile/android/AndroidManifest.xml \
  --min-sdk-version 29 --target-sdk-version 35 --version-code "${version##*.}" --version-name "$version"
javac --release 11 -cp "$platform" -d "$scratch/classes" mobile/android/MainActivity.java
jar cf "$scratch/classes.jar" -C "$scratch/classes" .
"$tools/d8" --lib "$platform" --min-api 29 --output "$scratch/dex" "$scratch/classes.jar"
(cd "$scratch/dex" && zip -q ../app.apk classes.dex)
"$tools/zipalign" -f 4 "$scratch/app.apk" "$scratch/aligned.apk"
# Disposable preview identity. Release keys are never read or stored in the repository.
export PREVIEW_PASSWORD=$(openssl rand -hex 32)
keytool -genkeypair -keystore "$scratch/preview.p12" -storepass:env PREVIEW_PASSWORD \
  -alias preview -keyalg RSA -keysize 3072 -validity 3650 -dname "CN=spacelibre SSH preview"
dest="output/spacelibre-ssh-$version-android-preview.apk"
"$tools/apksigner" sign --ks "$scratch/preview.p12" --ks-pass env:PREVIEW_PASSWORD \
  --out "$dest" "$scratch/aligned.apk"
"$tools/apksigner" verify --verbose "$dest"
"$tools/aapt" dump badging "$dest" > "$scratch/info.txt"
grep -F "versionName='$version'" "$scratch/info.txt"
unzip -Z1 "$dest" | grep -x 'assets/start.html'
unzip -Z1 "$dest" | grep -x 'classes.dex'
