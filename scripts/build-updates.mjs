// Run locally after verifying the three platform release archives.
import { execFileSync } from "node:child_process";
import { gzipSync } from "node:zlib";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { seal } from "./update-key.mjs";
import assert from "node:assert/strict";
const version = JSON.parse(readFileSync("package.json")).version;
const prefix = "output/spacelibre-ssh-" + version + "-";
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
for (const [platform, [ext, inner]] of Object.entries(sources)) {
  const path = prefix + platform + ext;
  const archive = inner && tar(path, inner);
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
  if (platform === "windows-x64")
    writeFileSync(prefix + platform + "-enable-updates.exe", parts[0]);
  const data = gzipSync(Buffer.concat(parts), { level: 9 });
  writeFileSync(prefix + platform + ".update", data);
  targets[platform] = { ...entry(data), files: parts.map(entry) };
  console.log(platform, data.length);
}
writeFileSync(
  prefix + "update.signed",
  JSON.stringify(seal({ schema: "spacelibre-ssh/1", version, targets })) + "\n",
);
