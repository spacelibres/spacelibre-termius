// The published-release webhook supplies metadata, never code or URLs to execute.
import { readFileSync, writeFileSync } from "node:fs";
import { createHash, verify } from "node:crypto";
import assert from "node:assert/strict";
import { channelArtifacts } from "./update-artifact.mjs";
const release = JSON.parse(readFileSync(process.argv[2]));
const version = JSON.parse(readFileSync("package.json")).version;
const draft = process.argv[4] === "--check-draft";
assert.equal(process.argv.length, draft ? 5 : 4);
assert.equal(release.draft, draft);
assert.equal(release.prerelease, false);
assert.equal(release.tag_name, "v" + version);
const prefix = "spacelibre-ssh-" + version + "-";
const sealed = readFileSync(process.argv[3]);
assert(sealed.length <= 32768);
const { payload, signature } = JSON.parse(sealed);
const bytes = Buffer.from(payload, "base64");
const key = Buffer.concat([
  Buffer.from("302a300506032b6570032100", "hex"),
  Buffer.from(readFileSync("updates/public-key.txt", "utf8").trim(), "base64"),
]);
assert(
  verify(
    null,
    bytes,
    { key, format: "der", type: "spki" },
    Buffer.from(signature, "base64"),
  ),
  "Invalid update signature",
);
const data = JSON.parse(bytes);
assert.equal(data.schema, "spacelibre-ssh/1");
assert.equal(data.version, version);
const expected = new Set();
function checkAsset(suffix, signed, name = prefix + suffix) {
  assert(Number.isSafeInteger(signed.bytes) && signed.bytes > 0, suffix);
  assert.match(signed.sha256, /^[0-9a-f]{64}$/, suffix);
  expected.add(name);
  const asset = release.assets.find((a) => a.name === name);
  assert(asset && asset.state === "uploaded", suffix);
  assert.equal(asset.size, signed.bytes);
  assert.equal(asset.digest, "sha256:" + signed.sha256);
}
const channel = data.distribution !== undefined;
if (channel) {
  assert(!data.windowsArtifacts);
  const allowed = Object.values(channelArtifacts(data.distribution)).flat();
  assert.deepEqual(Object.keys(data.downloads).sort(), allowed.slice().sort());
  for (const suffix of allowed) checkAsset(suffix, data.downloads[suffix]);
  const identity = {
    bytes: sealed.length,
    sha256: createHash("sha256").update(sealed).digest("hex"),
  };
  checkAsset("update.signed", identity);
  checkAsset("index", identity, "spacelibre-update-v1.json");
} else {
  checkAsset("windows-x64-setup.exe", data.windowsArtifacts.setup);
  checkAsset("windows-x64.zip", data.windowsArtifacts.portable);
  checkAsset(
    "windows-x64-enable-updates.exe",
    data.targets["windows-x64"].files[0],
  );
}
for (const [platform, files] of Object.entries(
  JSON.parse(readFileSync("updates/files.json")),
)) {
  const signed = data.targets[platform];
  checkAsset(platform + ".update", signed);
  assert.equal(signed.files.length, files.length);
}
if (channel) {
  // Reject extra files, including a standalone migration tool, and duplicates.
  assert.equal(release.assets.length, expected.size);
  assert(release.assets.every((a) => expected.has(a.name)));
}
if (!draft) writeFileSync("spacelibre-update-v1.json", sealed);
