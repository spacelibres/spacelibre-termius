#!/usr/bin/env bash
# Only run on the disposable Ubuntu GitHub-hosted runner.
set -euo pipefail
test "${GITHUB_ACTIONS:-}" = true
image='system-images;android-35;google_apis;x86_64'
export PATH="$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/emulator:$ANDROID_HOME/platform-tools:$PATH"
if ! test -w /dev/kvm; then sudo setfacl -m "u:$(id -un):rw" /dev/kvm; fi
sdkmanager --install "emulator" "$image" > "$RUNNER_TEMP/android-install.log"
# CLI tools and emulator versions can choose different per-user AVD directories.
export ANDROID_USER_HOME="$RUNNER_TEMP/android-user"
export ANDROID_AVD_HOME="$ANDROID_USER_HOME/avd"
mkdir -p "$ANDROID_AVD_HOME"
device="$ANDROID_AVD_HOME/preview.avd"
echo no | avdmanager create avd -n preview -p "$device" -k "$image" -d pixel_6
test -s "$device/config.ini"
if ! test -s "$ANDROID_AVD_HOME/preview.ini"; then
  printf 'avd.ini.encoding=UTF-8\npath=%s\ntarget=android-35\n' "$device" > "$ANDROID_AVD_HOME/preview.ini"
fi
emulator -list-avds | grep -Fx preview
emulator -avd preview -no-window -no-audio -no-boot-anim -no-snapshot -gpu swiftshader > "$RUNNER_TEMP/emulator.log" 2>&1 &
pid=$!
trap 'adb emu kill || true' EXIT
for _ in {1..120}; do
  if ! kill -0 "$pid"; then tail -50 "$RUNNER_TEMP/emulator.log"; exit 1; fi
  if [[ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" == "1" ]]; then break; fi
  sleep 3
done
adb shell getprop sys.boot_completed | grep -q 1
adb shell input keyevent KEYCODE_WAKEUP
adb shell wm dismiss-keyguard
adb install output/*-android-preview.apk
adb shell am start -W -n cn.spacelibre.ssh.preview/.MainActivity
sleep 6
adb shell pidof cn.spacelibre.ssh.preview
adb exec-out screencap -p > output/android-screen.png
