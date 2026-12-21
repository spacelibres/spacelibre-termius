import { createServer } from "node:tls";
import net from "node:net";
import { chromium } from "playwright";
import { once } from "node:events";
import { execFileSync, spawn } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, existsSync } from "node:fs";
import { createHash, X509Certificate } from "node:crypto";
import { resolve, join, sep } from "node:path";
import assert from "node:assert/strict";
const prefix = resolve("output") + sep + "temp-gw-";
const dir = mkdtempSync(prefix);
const win = process.platform === "win32";
const gitSSL = join(
  process.env.ProgramFiles || "C:/Program Files",
  "Git",
  "usr",
  "bin",
  "openssl.exe",
);
const ssl = win && existsSync(gitSSL) ? gitSSL : "openssl";
const guard = setTimeout(() => {
  svc?.kill();
  process.exitCode = 1;
  void browser?.close();
  server?.close();
}, 30000);
let server, browser, svc;
const pending = new Set();
try {
  const key = join(dir, "key.pem"),
    cert = join(dir, "cert.pem");
  execFileSync(
    ssl,
    [
      "req",
      "-new",
      "-x509",
      "-newkey",
      "rsa:2048",
      "-nodes",
      "-days",
      "1",
      "-subj",
      "/CN=127.0.0.1",
      "-addext",
      "subjectAltName=IP:127.0.0.1",
      "-keyout",
      key,
      "-out",
      cert,
    ],
    { stdio: "ignore", windowsHide: true },
  );
  const spki = createHash("sha256")
    .update(
      new X509Certificate(readFileSync(cert)).publicKey.export({
        type: "spki",
        format: "der",
      }),
    )
    .digest("base64");
  const local = "127.0.0.1",
    probe = net.createServer().listen(0, local);
  await once(probe, "listening");
  const port = probe.address().port;
  probe.close();
  server = createServer(
    { cert: readFileSync(cert), key: readFileSync(key) },
    (socket) => {
      const up = net.connect(port, local);
      for (const s of [up, socket]) {
        pending.add(s);
        s.on("error", () => s.destroy());
        s.on("close", () => pending.delete(s));
      }
      up.pipe(socket).pipe(up);
    },
  ).listen(0, local);
  await once(server, "listening");
  const origin = "https://127.0.0.1:" + server.address().port;
  const gateway = resolve(
    "web/target/release/spacelibre-gateway" + (win ? ".exe" : ""),
  );
  const admin = (op, ...args) =>
    execFileSync(gateway, [op, dir, ...args], {
      encoding: "utf8",
      windowsHide: true,
    }).trim();
  const token = admin("add-user", "mobiletest");
  admin("grant", "mobiletest", "demo", "demo", "127.0.0.1", "22", "test");
  svc = spawn(gateway, ["serve", dir, String(port), origin], {
    windowsHide: true,
  });
  await Promise.race([
    once(svc.stdout, "data"),
    once(svc, "exit").then(() => {
      throw Error("Gateway exited");
    }),
  ]);
  // Trust only this test's temporary certificate key in this isolated Chrome instance.
  browser = await chromium.launch({
    channel: process.env.BROWSER_CHANNEL || "chrome",
    args: ["--ignore-certificate-errors-spki-list=" + spki],
  });
  const page = await browser.newPage({
    locale: "zh-CN",
    isMobile: true,
    hasTouch: true,
    viewport: { width: 390, height: 800 },
  });
  page.setDefaultTimeout(6000);
  const errors = [];
  page.on("pageerror", (err) => errors.push(err.message));
  await page.setContent(readFileSync("output/mobile/start.html", "utf8"));
  await page.locator("input").fill(origin);
  await page.locator("button").tap();
  await page.waitForURL(origin + "/");
  await page.locator("input[name=account]").fill("mobiletest");
  await page.locator("input[name=token]").fill(token);
  await page.locator("form button.primary").tap();
  await page.locator(".endpoint").first().waitFor();
  assert.ok(await page.evaluate(() => isSecureContext));
  await page.locator('button[title="加密保险库"]').tap();
  assert.equal(
    (await page.locator("[name=vault-key]").inputValue()).length,
    44,
  );
  assert.deepEqual(errors, []);
  console.log(
    "HTTPS launcher → WASM → WSS → account sign-in → encrypted vault OK",
  );
} finally {
  clearTimeout(guard);
  await browser?.close();
  if (svc && svc.exitCode === null) {
    svc.kill();
    await once(svc, "close");
  }
  for (const s of pending) s.destroy();
  server?.close();
  if (dir.startsWith(prefix)) rmSync(dir, { recursive: true, force: true });
}
