// Offline signing. Only the 32-byte verification key belongs in this repository.
import { execFileSync } from "node:child_process";
import {
  createPrivateKey,
  createPublicKey,
  generateKeyPairSync,
  sign,
} from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
const folder = join(process.env.LOCALAPPDATA, "spacelibre", "release-keys");
const path = join(folder, "spacelibre-ssh-v1.dpapi");
const pin = "updates/public-key.txt";

function dpapi(input, operation) {
  return execFileSync(
    "pwsh.exe",
    [
      "-NoProfile",
      "-NonInteractive",
      "-Command",
      "$ErrorActionPreference='Stop';$data=[Convert]::FromBase64String([Console]::In.ReadToEnd());" +
        "[Console]::Write([Convert]::ToBase64String([Security.Cryptography.ProtectedData]::" +
        operation +
        "($data, $null, [Security.Cryptography.DataProtectionScope]::CurrentUser)))",
    ],
    { input, windowsHide: true, encoding: "ascii" },
  );
}
function pub(key) {
  return createPublicKey(key)
    .export({ type: "spki", format: "der" })
    .subarray(-32)
    .toString("base64");
}
if (process.argv[2] === "--init") {
  assert(!existsSync(pin) && !existsSync(path), "Key already exists");
  const { privateKey } = generateKeyPairSync("ed25519");
  const der = privateKey.export({ type: "pkcs8", format: "der" });
  const blob = dpapi(der.toString("base64"), "Protect");
  assert(der.equals(Buffer.from(dpapi(blob, "Unprotect"), "base64")));
  mkdirSync(folder, { recursive: true });
  mkdirSync("updates", { recursive: true });
  writeFileSync(path, blob, { flag: "wx" });
  writeFileSync(pin, pub(privateKey) + "\n", { flag: "wx" });
}

export function seal(data) {
  const key = createPrivateKey({
    key: Buffer.from(dpapi(readFileSync(path, "ascii"), "Unprotect"), "base64"),
    type: "pkcs8",
    format: "der",
  });
  assert.equal(
    pub(key),
    readFileSync(pin, "utf8").trim(),
    "Wrong signing identity",
  );
  const payload = Buffer.from(JSON.stringify(data));
  return {
    payload: payload.toString("base64"),
    signature: sign(null, payload, key).toString("base64"),
  };
}
