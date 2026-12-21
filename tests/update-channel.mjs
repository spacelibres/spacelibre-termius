import { generateKeyPairSync, sign } from "node:crypto";
import {
  mkdtempSync,
  readFileSync,
  writeFileSync,
  mkdirSync,
  copyFileSync,
  rmSync,
} from "node:fs";
import { spawnSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import assert from "node:assert/strict";
const root = mkdtempSync(join(tmpdir(), "spacelibre-channel-"));
const version = JSON.parse(readFileSync("package.json")).version;
const { publicKey, privateKey } = generateKeyPairSync("ed25519");
const files = JSON.parse(readFileSync("updates/files.json"));
const assets = [],
  targets = {};
for (const [platform, names] of Object.entries(files)) {
  const sha256 = "c".repeat(64);
  assets.push({
    name: "spacelibre-ssh-" + version + "-" + platform + ".update",
    state: "uploaded",
    size: 10,
    digest: "sha256:" + sha256,
  });
  targets[platform] = {
    bytes: 10,
    sha256,
    files: names.map(() => ({ bytes: 2, sha256 })),
  };
}
const windowsArtifacts = {
  setup: { bytes: 3, sha256: "a".repeat(64) },
  portable: { bytes: 4, sha256: "b".repeat(64) },
};
for (const [suffix, entry] of Object.entries({
  "-setup.exe": windowsArtifacts.setup,
  ".zip": windowsArtifacts.portable,
  "-enable-updates.exe": targets["windows-x64"].files[0],
})) {
  assets.push({
    name: "spacelibre-ssh-" + version + "-windows-x64" + suffix,
    state: "uploaded",
    size: entry.bytes,
    digest: "sha256:" + entry.sha256,
  });
}
const payload = Buffer.from(
  JSON.stringify({
    schema: "spacelibre-ssh/1",
    version,
    targets,
    windowsArtifacts,
  }),
);
const sealed = {
  payload: payload.toString("base64"),
  signature: sign(null, payload, privateKey).toString("base64"),
};
const release = {
  tag_name: "v" + version,
  draft: false,
  prerelease: false,
  assets,
};
const write = (path, obj) =>
  writeFileSync(join(root, path), JSON.stringify(obj));
const output = join(root, "spacelibre-update-v1.json");
function run(info, auth = sealed) {
  write("release.json", info);
  write("signed", auth);
  return spawnSync(
    process.execPath,
    [resolve("scripts/publish-update.mjs"), "release.json", "signed"],
    { cwd: root, encoding: "utf8" },
  );
}
try {
  mkdirSync(join(root, "updates"));
  for (const file of ["package.json", "updates/files.json"])
    copyFileSync(file, join(root, file));
  writeFileSync(
    join(root, "updates/public-key.txt"),
    publicKey
      .export({ format: "der", type: "spki" })
      .subarray(-32)
      .toString("base64"),
  );
  for (const change of [
    { draft: true },
    { prerelease: true },
    { tag_name: "v0.0.0" },
    { assets: assets.slice(1) },
    { assets: assets.slice(0, -1) },
    ...assets
      .slice(-3)
      .map((entry) => ({
        assets: assets.map((a) =>
          a === entry ? { ...a, digest: "wrong" } : a,
        ),
      })),
    { assets: assets.map((a) => ({ ...a, digest: "wrong" })) },
  ]) {
    assert.notEqual(run({ ...release, ...change }).status, 0);
  }
  assert.notEqual(run(release, { ...sealed, signature: "invalid" }).status, 0);
  assert.throws(() => readFileSync(output), { code: "ENOENT" });
  const ok = run(release);
  assert.equal(ok.status, 0, ok.stderr);
  assert.deepEqual(JSON.parse(readFileSync(output)), sealed);
  console.log("Release webhook validation passed");
} finally {
  rmSync(root, { recursive: true, force: true });
}
