// Run locally after verifying the three platform release archives.
import { execFileSync } from "node:child_process";
import { gzipSync } from "node:zlib";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, writeFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { seal } from "./update-key.mjs";
import assert from "node:assert/strict";
const version = JSON.parse(readFileSync("package.json")).version;
const inApp = process.argv[2] === "--in-app-only";
assert(process.argv.length === (inApp ? 3 : 2), "Unexpected release option");
const dir = inApp ? "output/channel-" + version : "output";
const prefix = dir + "/spacelibre-ssh-" + version + "-";
const paths = JSON.parse(readFileSync("updates/files.json"));
const sources = {
  "windows-x64": [".zip"],
  "linux-amd64": [".deb", "data.tar.zst"],
  "macos-universal": [".pkg", "Payload"],
};
const entry = (data) => ({
  bytes: data.length,
  sha256: createHash("sha256").update(data).digest("hex"),
});
const tar = (path, member, input) =>
  execFileSync("tar.exe", ["-xOf", path, member], {
    input,
    maxBuffer: 256 * 1024 * 1024,
    windowsHide: true,
  });
const targets = {};
const windowsArtifacts = {};
function verifyPublisher(file) {
  execFileSync(
    "pwsh.exe",
    [
      "-NoProfile",
      "-NonInteractive",
      "-File",
      "scripts/windows-sign.ps1",
      "-Mode",
      "Verify",
      "-Path",
      file,
    ],
    { windowsHide: true, stdio: "inherit" },
  );
}
function verifyWindows(parts, zip) {
  const setup = prefix + "windows-x64-setup.exe";
  const enable = prefix + "windows-x64-enable-updates.exe";
  verifyPublisher(setup);
  verifyPublisher(enable);
  assert(
    readFileSync(enable).equals(parts[0]),
    "The migration tool must match the signed desktop app",
  );
  const scratch = mkdtempSync("output/windows-check-");
  const file = join(scratch, "spacelibre-gateway.exe");
  try {
    writeFileSync(file, parts[1], { flag: "wx" });
    verifyPublisher(file);
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
  windowsArtifacts.setup = entry(readFileSync(setup));
  windowsArtifacts.portable = entry(zip);
}
for (const [platform, [ext, inner]] of Object.entries(sources)) {
  const path = prefix + platform + ext;
  const archive = inner ? tar(path, inner) : readFileSync(path);
  const parts = paths[platform].map((file) =>
    inner ? tar("-", "./" + file, archive) : tar(path, file),
  );
  assert(parts.every((buf) => buf.length > 0));
  const magic = {
    "windows-x64": "4d5a",
    "linux-amd64": "7f454c46",
    "macos-universal": "cafebabe",
  }[platform];
  for (const part of parts.slice(0, 2))
    assert(part.subarray(0, 4).toString("hex").startsWith(magic), platform);
  if (platform === "windows-x64") {
    assert(archive.equals(readFileSync(path)), "ZIP changed during extraction");
    if (!inApp) verifyWindows(parts, archive);
  }
  const data = gzipSync(Buffer.concat(parts), { level: 9 });
  writeFileSync(prefix + platform + ".update", data);
  targets[platform] = { ...entry(data), files: parts.map(entry) };
  console.log(platform, data.length);
}
writeFileSync(
  prefix + "update.signed",
  JSON.stringify(
    seal({
      schema: "spacelibre-ssh/1",
      version,
      targets,
      ...(inApp
        ? {
            distribution: "in-app-only",
            downloads: Object.fromEntries(
              [
                "linux-amd64.deb",
                "macos-universal.pkg",
                "android-preview.apk",
                "ios-simulator-arm64.zip",
              ].map((suffix) => [suffix, entry(readFileSync(prefix + suffix))]),
            ),
          }
        : { windowsArtifacts }),
    }),
  ) + "\n",
);
