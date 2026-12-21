// The published-release webhook supplies metadata, never code or URLs to execute.
import { readFileSync, writeFileSync } from "node:fs";
import { verify } from "node:crypto";
import assert from "node:assert/strict";
const release = JSON.parse(readFileSync(process.argv[2]));
const version = JSON.parse(readFileSync("package.json")).version;
assert(!release.draft && !release.prerelease);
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
function checkAsset(suffix, signed) {
  const asset = release.assets.find((a) => a.name === prefix + suffix);
  assert(asset && asset.state === "uploaded", suffix);
  assert.equal(asset.size, signed.bytes);
  assert.equal(asset.digest, "sha256:" + signed.sha256);
}
checkAsset("windows-x64-setup.exe", data.windowsArtifacts.setup);
checkAsset("windows-x64.zip", data.windowsArtifacts.portable);
checkAsset(
  "windows-x64-enable-updates.exe",
  data.targets["windows-x64"].files[0],
);
for (const [platform, files] of Object.entries(
  JSON.parse(readFileSync("updates/files.json")),
)) {
  const signed = data.targets[platform];
  checkAsset(platform + ".update", signed);
  assert.equal(signed.files.length, files.length);
}
writeFileSync("spacelibre-update-v1.json", sealed);
