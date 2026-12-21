import { createHash, generateKeyPairSync, sign } from "node:crypto";
import {
  existsSync,
  mkdtempSync,
  readFileSync,
  writeFileSync,
  mkdirSync,
  copyFileSync,
  rmSync,
} from "node:fs";
import { readArtifact } from "../scripts/update-artifact.mjs";
import { execFileSync, spawnSync } from "node:child_process";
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
function run(info, auth = sealed, ...args) {
  write("release.json", info);
  write("signed", auth);
  return spawnSync(
    process.execPath,
    [resolve("scripts/publish-update.mjs"), "release.json", "signed", ...args],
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
    ...assets.slice(-3).map((entry) => ({
      assets: assets.map((a) => (a === entry ? { ...a, digest: "wrong" } : a)),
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
  // The update-only decision is inside the signature. A missing installer alone
  // must never change the publishing policy.
  const prefix = "spacelibre-ssh-" + version + "-";
  const downloads = Object.fromEntries(
    [
      "linux-amd64.deb",
      "macos-universal.pkg",
      "android-preview.apk",
      "ios-simulator-arm64.zip",
    ].map((s) => [s, { bytes: 10, sha256: "c".repeat(64) }]),
  );
  function authorize(extra) {
    const raw = Buffer.from(
      JSON.stringify({
        schema: "spacelibre-ssh/1",
        version,
        targets,
        downloads,
        ...extra,
      }),
    );
    return {
      payload: raw.toString("base64"),
      signature: sign(null, raw, privateKey).toString("base64"),
    };
  }
  const auth = authorize({ distribution: "in-app-only" });
  function indexFor(auth) {
    const text = JSON.stringify(auth);
    return {
      state: "uploaded",
      size: Buffer.byteLength(text),
      digest: "sha256:" + createHash("sha256").update(text).digest("hex"),
    };
  }
  const index = indexFor(auth);
  const list = [
    ...assets.slice(0, 3),
    ...Object.keys(downloads).map((s) => ({ ...assets[0], name: prefix + s })),
    { ...index, name: prefix + "update.signed" },
    { ...index, name: "spacelibre-update-v1.json" },
  ];
  const info = { ...release, assets: list };
  const draft = { ...info, draft: true };
  rmSync(output);
  assert.notEqual(run(info, authorize({})).status, 0);
  assert.notEqual(run(info, authorize({ distribution: "unknown" })).status, 0);
  assert.notEqual(run(draft, auth).status, 0);
  assert.notEqual(run(info, auth, "--check-draft").status, 0);
  const checked = run(draft, auth, "--check-draft");
  assert.equal(checked.status, 0, checked.stderr);
  for (const extra of assets.slice(-3))
    assert.notEqual(run({ ...info, assets: [...list, extra] }, auth).status, 0);
  for (const entry of list) {
    const broken = list.map((a) =>
      a === entry ? { ...a, digest: "wrong" } : a,
    );
    assert.notEqual(
      run({ ...draft, assets: broken }, auth, "--check-draft").status,
      0,
    );
  }
  assert.throws(() => readFileSync(output), { code: "ENOENT" });
  const published = run(info, auth);
  assert.equal(published.status, 0, published.stderr);
  assert.deepEqual(JSON.parse(readFileSync(output)), auth);
  // New public Windows downloads are covered by the maintainer signature.
  // The unsigned channel never includes a standalone migration tool.
  const publicAuth = authorize({
    distribution: "windows-unsigned",
    downloads: {
      ...downloads,
      "windows-x64-setup.exe": windowsArtifacts.setup,
      "windows-x64.zip": windowsArtifacts.portable,
    },
  });
  const publicAssets = [
    ...list.slice(0, -2),
    ...assets.slice(-3, -1),
    ...list.slice(-2).map((a) => ({ ...a, ...indexFor(publicAuth) })),
  ];
  const publicRelease = { ...release, assets: publicAssets };
  const publicDraft = { ...publicRelease, draft: true };
  rmSync(output);
  const accepted = run(publicDraft, publicAuth, "--check-draft");
  assert.equal(accepted.status, 0, accepted.stderr);
  assert.equal(existsSync(output), false);
  for (const item of publicAssets) {
    for (const invalid of [
      publicAssets.filter((a) => a !== item),
      publicAssets.map((a) => (a === item ? { ...a, digest: "wrong" } : a)),
    ]) {
      assert.notEqual(
        run({ ...publicDraft, assets: invalid }, publicAuth, "--check-draft")
          .status,
        0,
      );
    }
  }
  for (const unexpected of [assets.at(-1), publicAssets[0]]) {
    assert.notEqual(
      run(
        { ...publicRelease, assets: [...publicAssets, unexpected] },
        publicAuth,
      ).status,
      0,
    );
  }
  assert.notEqual(run(publicRelease, auth).status, 0);
  assert.equal(existsSync(output), false);
  const live = run(publicRelease, publicAuth);
  assert.equal(live.status, 0, live.stderr);
  assert.deepEqual(JSON.parse(readFileSync(output)), publicAuth);
  if (process.platform === "win32") {
    const file = prefix + "windows-x64.zip";
    const original = join(root, "source.zip");
    const cached = join(root, "cached.zip");
    const nested = join(root, "unsigned");
    mkdirSync(nested);
    const bytes = Buffer.from([0, 255, 13, 10, 27, 0]);
    writeFileSync(join(nested, file), bytes);
    writeFileSync(join(root, file), bytes);
    const store = (names) => {
      if (existsSync(original)) rmSync(original);
      execFileSync("tar.exe", ["-a", "-cf", original, ...names], {
        cwd: root,
        windowsHide: true,
      });
      const data = readFileSync(original);
      return {
        data,
        digest: "sha256:" + createHash("sha256").update(data).digest("hex"),
      };
    };
    for (const path of [file, "unsigned/" + file]) {
      const archive = store([path]);
      writeFileSync(cached, "stale cache");
      await assert.rejects(
        readArtifact(cached, archive.digest, file, () =>
          Buffer.from("damaged"),
        ),
      );
      assert.deepEqual(
        await readArtifact(cached, archive.digest, file, () => archive.data),
        bytes,
      );
      assert.deepEqual(
        await readArtifact(cached, archive.digest, file, () =>
          assert.fail("unexpected download"),
        ),
        bytes,
      );
      await assert.rejects(
        readArtifact(
          cached,
          archive.digest,
          prefix + "missing.zip",
          () => archive.data,
        ),
      );
    }
    const both = store([file, "unsigned/" + file]);
    await assert.rejects(
      readArtifact(cached, both.digest, file, () => both.data),
    );
    console.log(
      "Windows ZIP files, digest mismatch, cache, missing and duplicate members verified",
    );
  }
  console.log(
    "Publisher-signed, in-app-only and unsigned Windows draft/webhook validation passed",
  );
} finally {
  rmSync(root, { recursive: true, force: true });
}
