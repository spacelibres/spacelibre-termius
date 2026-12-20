import { request } from "node:http";
import { randomBytes } from "node:crypto";
import { chromium } from "playwright";
import { mkdtempSync, readFileSync, existsSync, mkdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";
import { execFileSync, spawn } from "node:child_process";
import { createInterface } from "node:readline";
import assert from "node:assert/strict";
const temp = mkdtempSync(join(tmpdir(), "spacelibre-web-"));
const gateway = resolve(
  "web/target/release/spacelibre-gateway" +
    (process.platform === "win32" ? ".exe" : ""),
);
const admin = (op, ...args) =>
  execFileSync(gateway, [op, temp, ...args], { encoding: "utf8" }).trim();
const bg = (exe, args) =>
  spawn(exe, args, { windowsHide: true, stdio: ["ignore", "pipe", "inherit"] });
const fixture = bg("python", ["tests/ssh_fixture.py", temp, "auth"]);
const reader = (p) =>
  createInterface({ input: p.stdout })[Symbol.asyncIterator]();
const lines = reader(fixture);
let service, browser;
const guard = setTimeout(() => {
  fixture.kill();
  service?.kill();
  process.exit(1);
}, 80000);
try {
  const menu = execFileSync(gateway, [], {
    input:
      "1\nnew-account\n2\nnew-account\ndemo\nTest\nlocalhost\n\nadmin\n7\n0\n",
    encoding: "utf8",
    env: { ...process.env, LOCALAPPDATA: temp, HOME: temp },
  });
  assert.ok(menu.includes("admin@localhost:22"));
  const port = (await lines.next()).value;
  const password = (await lines.next()).value;
  const alice = admin("add-user", "alice"),
    bob = admin("add-user", "bob");
  assert.ok(
    !readFileSync(join(temp, "account-alice.json"), "utf8").includes(alice),
  );
  for (const [user, id] of [
    ["alice", "alpha"],
    ["bob", "beta"],
  ])
    admin("grant", user, id, id, "127.0.0.1", port, "test");
  service = bg(gateway, ["serve", temp, "0"]);
  const url = (await reader(service).next()).value.split(" · ").at(-1);
  console.log("Test server ready", url);
  const crossOrigin = await new Promise((resolve, reject) => {
    const req = request(
      url + "/session",
      {
        headers: {
          Origin: "https://other.example",
          Connection: "Upgrade",
          Upgrade: "websocket",
          "Sec-WebSocket-Key": randomBytes(16).toString("base64"),
          "Sec-WebSocket-Version": "13",
        },
      },
      (res) => {
        res.resume();
        resolve(res.statusCode);
      },
    );
    req.on("error", reject);
    req.on("upgrade", (_, socket) => {
      socket.destroy();
      resolve(101);
    });
    req.end();
  });
  assert.equal(crossOrigin, 403);
  assert.equal((await fetch(url + "/account-alice.json")).status, 404);
  assert.equal(
    (await fetch(url + "/")).headers.get("cache-control"),
    "no-store",
  );
  browser = await chromium.launch({
    channel: process.env.BROWSER_CHANNEL || "chrome",
  });
  const errors = [];
  const open = async () => {
    const page = await browser.newPage({
      locale: "zh-CN",
      viewport: { width: 1280, height: 820 },
    });
    page.setDefaultTimeout(8000);
    page.on("pageerror", (e) => errors.push(String(e)));
    page.on("console", (msg) => {
      if (msg.type() === "error") console.log(msg.text().slice(0, 160));
    });
    const binary = page.waitForResponse((r) => r.url().endsWith(".wasm"));
    await page.goto(url);
    assert.equal((await binary).headers()["content-type"], "application/wasm");
    await page.locator("form").waitFor();
    return page;
  };
  const login = async (page, user, token) => {
    await page.locator("input[name=account]").fill(user);
    await page.locator("input[name=token]").fill(token);
    await page.locator("form button.primary").click();
  };
  const a = await open(),
    b = await open();
  mkdirSync("output/playwright", { recursive: true });
  const shot = (page, name) =>
    page.screenshot({ path: "output/playwright/" + name + ".png" });
  await shot(a, "web-login");
  await b.setViewportSize({ width: 390, height: 844 });
  const langs = JSON.parse(readFileSync("ui/languages.json", "utf8"));
  for (const code of Object.keys(langs)) {
    await b.locator("[name=language]").selectOption(code);
    await b.waitForFunction((c) => document.documentElement.lang === c, code);
    assert.ok(
      await b.evaluate(() =>
        [...document.querySelectorAll(".web-login,.signin,form")].every(
          (el) => el.scrollWidth <= el.clientWidth + 1,
        ),
      ),
      code,
    );
    if (code === "ar") await shot(b, "web-mobile");
  }
  await login(b, "alice", bob);
  await b.locator("[role=alert]").waitFor();
  await login(a, "alice", alice);
  await login(b, "bob", bob);
  await a.locator(".endpoint").first().waitFor();
  await b.locator(".endpoint").first().waitFor();
  assert.deepEqual(await a.locator(".web-nav .endpoint b").allTextContents(), [
    "alpha",
  ]);
  assert.deepEqual(await b.locator(".web-nav .endpoint b").allTextContents(), [
    "beta",
  ]);
  await shot(a, "web-hosts");
  const denied = await b.evaluate(
    (token) =>
      new Promise((resolve) => {
        const s = new WebSocket("ws://" + location.host + "/session");
        let granted = false;
        s.onopen = () => s.send(JSON.stringify({ account: "bob", token }));
        s.onmessage = (e) => {
          if (granted) {
            resolve(false);
            s.close();
            return;
          }
          granted = true;
          s.send(
            JSON.stringify({
              session: "x",
              epoch: 1,
              action: { op: "start", target: "alpha", cols: 80, rows: 24 },
            }),
          );
        };
        s.onclose = () => resolve(granted);
      }),
    bob,
  );
  assert.ok(denied);
  await a.locator(".web-nav .endpoint").click();
  const waitText = async (text) => {
    try {
      await a.waitForFunction(
        (t) => document.querySelector(".xterm-rows")?.textContent.includes(t),
        text,
      );
    } catch (e) {
      console.log(
        (await a.locator(".web-stage").innerText())
          .replaceAll(password, "[private]")
          .slice(0, 420),
      );
      throw e;
    }
  };
  await waitText("fingerprint");
  const fp = execFileSync("ssh-keygen", ["-lf", join(temp, "known")], {
    encoding: "utf8",
  }).split(/\s+/)[1];
  assert.ok((await a.locator(".xterm-rows").textContent()).includes(fp));
  await a.keyboard.type("yes");
  await a.keyboard.press("Enter");
  await waitText("password:");
  await a.keyboard.type(password);
  await a.keyboard.press("Enter");
  await waitText("loopback shell ready");
  await a.keyboard.type("check");
  await a.keyboard.press("Enter");
  await waitText("browser SSH OK");
  assert.ok(existsSync(join(temp, "known-alice")));
  assert.ok(!existsSync(join(temp, "known-bob")));
  await shot(a, "web-terminal");
  admin("revoke", "alice", "alpha");
  await a.locator("form").waitFor();
  assert.equal(await a.locator(".xterm").count(), 0);
  assert.equal(await b.locator(".web-nav .endpoint").count(), 1);
  admin("rotate", "bob");
  await b.locator("form").waitFor();
  await login(b, "bob", bob);
  await b.locator("[role=alert]").waitFor();
  assert.deepEqual(errors, []);
  console.log(
    "WebAssembly, 23 locales, two users, scoped hosts, OpenSSH, revocation and rotation OK",
  );
} finally {
  clearTimeout(guard);
  await browser?.close();
  fixture.kill();
  service?.kill();
}
