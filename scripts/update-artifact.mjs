import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";

const digest = (data) =>
  "sha256:" + createHash("sha256").update(data).digest("hex");

// Keep the release allowlist independent of the contents of downloaded ZIPs.
export function channelArtifacts(distribution) {
  assert(["in-app-only", "windows-unsigned"].includes(distribution));
  return {
    "desktop-Linux": ["linux-amd64.deb"],
    "desktop-macOS": ["macos-universal.pkg"],
    "mobile-android": ["android-preview.apk"],
    "mobile-ios": ["ios-simulator-arm64.zip"],
    ...(distribution === "windows-unsigned" && {
      "desktop-Windows": ["windows-x64-setup.exe", "windows-x64.zip"],
    }),
  };
}

// GitHub Actions ZIPs require the central directory. Windows tar can report
// success with no members for a pipe. Always provide a seekable verified file.
export async function readArtifact(path, expected, file, download) {
  assert.match(expected, /^sha256:[0-9a-f]{64}$/);
  assert.match(file, /^spacelibre-ssh-0\.0\.\d+-[a-z0-9.-]+$/);
  if (!existsSync(path) || digest(readFileSync(path)) !== expected) {
    const bytes = await download();
    assert.equal(digest(bytes), expected, file);
    writeFileSync(path, bytes);
  }
  assert.equal(digest(readFileSync(path)), expected, file);
  const tar = (flag, ...args) =>
    execFileSync("tar.exe", [flag, path, ...args], {
      windowsHide: true,
      maxBuffer: 128 * 1024 * 1024,
    });
  const members = tar("-tf")
    .toString()
    .split(/\r?\n/)
    .filter((name) => name === file || name === "unsigned/" + file);
  assert.equal(members.length, 1, file);
  const result = tar("-xOf", members[0]);
  assert(result.length > 0, file);
  assert.equal(
    digest(readFileSync(path)),
    expected,
    "Artifact changed during extraction",
  );
  return result;
}
