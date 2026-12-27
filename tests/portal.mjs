import assert from "node:assert/strict";
import { createHash, randomBytes } from "node:crypto";
import { execFileSync, spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { resolve, join } from "node:path";
import { tmpdir } from "node:os";
import { chromium } from "playwright";
process.env.SPACELIBRE_DISABLE_UPDATES = "1";
mkdirSync("output/playwright", { recursive: true });
const exe = resolve(
  "web/target/release/spacelibre-gateway" +
    (process.platform === "win32" ? ".exe" : ""),
);
const cliVersion = () =>
  execFileSync(exe, ["--version"], {
    encoding: "utf8",
    windowsHide: true,
  }).trim();
const dir = mkdtempSync(join(tmpdir(), "sl-portal-"));
const cli = (op, ...args) =>
  execFileSync(exe, [op, dir, ...args], {
    encoding: "utf8",
    windowsHide: true,
  }).trim();
const service = spawn(exe, ["serve", dir, "0"], {
  stdio: ["ignore", "pipe", "inherit"],
  windowsHide: true,
});
let browser;
try {
  const url = (
    await createInterface({ input: service.stdout })
      [Symbol.asyncIterator]()
      .next()
  ).value
    .split(" · ")
    .at(-1);
  const admin = cli("add-user", "operator");
  cli("portal-admin", "operator", "on");
  browser = await chromium.launch({
    channel: process.env.BROWSER_CHANNEL || "chrome",
  });
  const page = await browser.newPage({
    locale: "en-US",
    colorScheme: "light",
    viewport: { width: 1366, height: 830 },
  });
  page.setDefaultTimeout(15000);
  // Use the real WASM renderer with a disposable, local catalog.
  const installers = [
    "windows-x64-setup.exe",
    "windows-x64.zip",
    "linux-amd64.deb",
    "macos-universal.pkg",
    "android-preview.apk",
    "ios-simulator-arm64.zip",
  ];
  const listing = {
    schema: "spacelibre-ssh/1",
    version: cliVersion(),
    distribution: "windows-unsigned",
    downloads: Object.fromEntries(
      installers.map((s) => [s, { bytes: 4096, sha256: "a".repeat(64) }]),
    ),
  };
  await page.route("**/releases/spacelibre-update-v1.json", (route) =>
    route.fulfill({
      json: {
        payload: Buffer.from(JSON.stringify(listing)).toString("base64"),
      },
    }),
  );
  await page.goto(url + "/downloads");
  await page.locator(".download-item a").nth(5).waitFor();
  assert.deepEqual(
    await page
      .locator(".download-item a")
      .evaluateAll((links) => links.map((l) => l.getAttribute("href"))),
    installers.map(
      (s) =>
        "/releases/v" +
        listing.version +
        "/spacelibre-ssh-" +
        listing.version +
        "-" +
        s,
    ),
  );
  // The verified paths above are hosted by Caddy. Use a real same-origin
  // response without Content-Disposition to test the browser's saved name.
  for (const [index, suffix] of installers.entries()) {
    const link = page.locator(".download-item a").nth(index);
    await link.evaluate((a) => (a.href = "/api/v1/version"));
    const [file] = await Promise.all([
      page.waitForEvent("download"),
      link.click(),
    ]);
    assert.equal(
      file.suggestedFilename(),
      "spacelibre-ssh-" + listing.version + "-" + suffix,
    );
    assert.equal(await file.failure(), null);
    await file.delete();
  }
  await page.locator(".download-item summary").first().click();
  assert.ok(
    await page
      .locator(".download-item details code")
      .first()
      .evaluate(
        (el) => el.scrollWidth <= el.clientWidth && el.innerText.length === 64,
      ),
  );
  await page.locator(".signin img").evaluate((img) => img.decode());
  await page.screenshot({ path: "output/playwright/downloads.png" });
  await page.setViewportSize({ width: 390, height: 844 });
  await page.locator("select[name=language]").selectOption("ar");
  await page.waitForFunction(() => document.documentElement.dir === "rtl");
  assert.ok(
    await page.evaluate(
      () =>
        document.documentElement.scrollWidth <= innerWidth &&
        document.querySelector(".downloads").scrollWidth <=
          document.querySelector(".downloads").clientWidth,
    ),
  );
  await page.locator(".web-options button").click();
  await page.waitForFunction(
    () => document.documentElement.dataset.mode === "dark",
  );
  assert.ok(
    await page.evaluate(
      () =>
        getComputedStyle(document.querySelector(".portal-links a")).color ===
        getComputedStyle(document.documentElement).color,
    ),
  );
  await page.screenshot({ path: "output/playwright/downloads-mobile.png" });
  listing.version = "../invalid";
  await page.reload();
  await page.locator(".downloads [role=alert]").waitFor();
  assert.equal(await page.locator(".download-item").count(), 0);
  await page.setViewportSize({ width: 1366, height: 830 });
  await page.goto(url);
  await page.locator("select[name=language]").selectOption("en");
  await page.waitForFunction(() => document.documentElement.lang === "en");
  const signIn = async (user, token) => {
    await page.locator("input[name=account]").fill(user);
    await page.locator("input[name=token]").fill(token);
    await page.locator("form button.primary").click();
    await page.locator(".portal-mcp").waitFor();
  };
  await page.locator(".signin img").evaluate((i) => i.decode());
  await page.waitForTimeout(350);
  assert.equal(
    await (await fetch(url + "/api/v1/version")).text(),
    cliVersion(),
  );
  await page.screenshot({ path: "output/playwright/portal-login.png" });
  await page.setViewportSize({ width: 390, height: 844 });
  await page.screenshot({ path: "output/playwright/portal-mobile.png" });
  await page.setViewportSize({ width: 1366, height: 830 });
  await signIn("operator", admin);
  await page.locator(".portal-admin").click();
  page.on("dialog", (d) => d.accept());
  const action = page.locator("select[name=change]");
  const submit = page.locator(".portal-content button.primary");
  for (const op of ["new_host", "new_team"]) {
    await action.selectOption(op);
    await page
      .locator("input[name=resource]")
      .fill(op === "new_host" ? "dev" : "ops");
    if (op === "new_host") {
      await page.locator("input[name=label]").fill("Development");
      await page.locator("input[name=address]").fill("dev.invalid");
      await page.locator("input[name=user]").fill("worker");
      assert.equal(await page.locator("input[name=port]").inputValue(), "22");
    }
    await submit.click();
    await page.locator(".portal-register").waitFor();
    await signIn("operator", admin);
    await page.locator(".portal-admin").click();
  }
  await action.selectOption("new_team");
  await page.locator("input[name=resource]").fill("ops");
  await submit.click();
  await page.locator(".portal-content [role=alert]").waitFor();
  await action.selectOption("invite");
  await page.locator(".portal-content input[name=account]").fill("member");
  await page.locator(".portal-content button.primary").click();
  const invite = await page.locator("[name=issued]").inputValue();
  assert.equal(invite.length, 43);
  const signup = await browser.newPage({ locale: "en-US" });
  await signup.goto(url);
  await signup.locator(".portal-register").click();
  await signup.locator("input[name=account]").fill("member");
  await signup.locator("input[name=invitation]").fill(invite);
  await signup.locator("form button.primary").click();
  const member = await signup.locator("[name=issued]").inputValue();
  assert.equal(member.length, 43);
  const replay = await fetch(url + "/api/v1/register", {
    method: "POST",
    headers: { "Content-Type": "application/json", Origin: url },
    body: JSON.stringify({ account: "member", invitation: invite }),
  });
  assert.equal(replay.status, 403);
  await signup.close();
  await page.locator("select[name=change]").selectOption("grant");
  await page.locator("select[name=resource]").selectOption("dev");
  await page.locator(".portal-content button.primary").click();
  await page.locator("[role=status]").waitFor();
  await page.locator("select[name=change]").selectOption("read");
  await page.locator("select[name=resource]").selectOption("ops");
  await page.locator(".portal-content button.primary").click();
  await page.locator("[role=status]").waitFor();
  await page.locator(".portal-user").filter({ hasText: "member" }).waitFor();
  assert.equal(
    JSON.parse(readFileSync(join(dir, "account-member.json"))).teams.ops,
    "read",
  );
  await action.selectOption("inspect");
  await submit.click();
  await page.locator(".portal-scope").filter({ hasText: "dev" }).waitFor();
  assert.ok(
    (await page.locator(".portal-scope").textContent()).includes("ops"),
  );
  await action.selectOption("remove_host");
  await page.locator("select[name=resource]").selectOption("dev");
  await submit.click();
  await page.locator(".portal-content [role=alert]").waitFor();
  await page.keyboard.press("Escape");
  await page.reload();
  await page.locator(".portal-admin").waitFor();
  const operatorCookie = (await page.context().cookies()).find(
    (c) => c.name === "sl-login",
  );
  assert.ok(
    operatorCookie?.httpOnly &&
      operatorCookie.sameSite === "Strict" &&
      operatorCookie.expires > Date.now() / 1000,
  );
  await page.locator("button[title='Sign out']").click();
  await page.locator("input[name=account]").waitFor();
  const revoked = await fetch(url + "/api/v1/session", {
    method: "POST",
    headers: {
      Origin: url,
      Cookie: "sl-login=" + operatorCookie.value,
      "Content-Type": "application/json",
    },
    body: JSON.stringify({ op: "resume" }),
  });
  assert.equal(revoked.status, 200);
  assert.equal((await revoked.json()).account, "");
  await page.reload();
  await signIn("member", member);
  await page.reload();
  await page.locator(".portal-mcp").waitFor();
  assert.equal(await page.locator(".portal-admin").count(), 0);
  const denied = await page.evaluate(
    (token) =>
      new Promise((resolve) => {
        const s = new WebSocket("ws://" + location.host + "/session");
        s.onopen = () => s.send(JSON.stringify({ account: "member", token }));
        s.onmessage = (e) => {
          const m = JSON.parse(e.data);
          if (m.account)
            s.send(
              JSON.stringify({
                rpc: 73,
                request: { op: "portal", change: { action: "directory" } },
              }),
            );
          else if (m.rpc === 73) {
            s.close();
            resolve(m.error);
          }
        };
      }),
    member,
  );
  assert.equal(denied, true);
  const desktop = (token, body) =>
    fetch(url + "/api/v1/desktop", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Authorization: "Bearer " + token,
        "X-Forwarded-For": "192.0.2.41",
      },
      body: JSON.stringify(body),
    });
  // Fresh browser and anonymous desktop. No gateway user, invitation or cookie.
  const password = randomBytes(12).toString("base64url");
  const pc = "PC." + randomBytes(32).toString("base64url");
  const quick = {
    op: "quick",
    os: "Windows",
    digest: createHash("sha256")
      .update("spacelibre-quick-v1/" + password)
      .digest("base64url"),
  };
  const port = new URL(url).port === "51111" ? 51112 : 51111;
  const opened = await desktop(pc, { ...quick, port });
  assert.equal(opened.status, 200);
  assert.equal((await opened.json()).account, "PC");
  const redeem = (origin) =>
    fetch(url + "/api/v1/quick", {
      method: "POST",
      headers: { "Content-Type": "application/json", Origin: origin },
      body: JSON.stringify({ op: "login", password }),
    });
  assert.equal((await redeem("https://untrusted.invalid")).status, 403);
  // Follow the desktop's top-level POST in a clean browser without typing.
  const auto = await browser.newPage();
  const launch = url + "/api/v1/quick/launch";
  const origin = "http://127.0.0.1:" + port;
  const post = (source, code = password) =>
    fetch(launch, {
      method: "POST",
      redirect: "manual",
      headers: { Origin: source },
      body: new URLSearchParams({ password: code }),
    });
  assert.equal((await post("https://untrusted.invalid")).status, 403);
  assert.equal(
    (await post("http://127.0.0.1:51113")).headers.has("set-cookie"),
    false,
  );
  assert.equal((await fetch(launch)).status, 405);
  await auto.route(origin + "/quick/test", (route) =>
    route.fulfill({
      contentType: "text/html",
      headers: { "referrer-policy": "origin", "cache-control": "no-store" },
      body: `<form method="post" action="${launch}"><input type="hidden" name="password" value="${password}"></form><script>history.replaceState(null,"","/");document.forms[0].submit()</script>`,
    }),
  );
  const locations = [];
  auto.on("request", (request) => locations.push(request.url()));
  await auto.goto(origin + "/quick/test", { waitUntil: "commit" });
  await auto.locator(".quick-workspace").waitFor();
  assert.equal(auto.url(), url + "/quick");
  assert.ok(
    locations.includes(launch) &&
      locations.every((location) => !location.includes(password)),
  );
  const cookie = (await auto.context().cookies(url)).find(
    (item) => item.name === "sl-sync",
  );
  assert.ok(cookie?.httpOnly && cookie.sameSite === "Strict");
  assert.equal((await post(origin)).headers.has("set-cookie"), false);
  assert.equal((await redeem(url)).status, 403);
  await auto.reload();
  await auto.locator(".quick-workspace").waitFor();
  await auto.close();
  // Older clients and manual fallback still use the ordinary same-origin API.
  assert.equal((await desktop(pc, quick)).status, 200);
  assert.equal((await post(origin)).headers.has("set-cookie"), false);
  const fresh = await browser.newPage({
    locale: "zh-CN",
    viewport: { width: 1280, height: 820 },
  });
  await fresh.goto(url + "/quick");
  const input = fresh.locator("input[name=quickPassword]");
  await input.waitFor();
  assert.equal(await fresh.locator("input").count(), 1);
  assert.equal(await fresh.locator(".portal-register").count(), 0);
  await fresh.screenshot({ path: "output/playwright/quick-login.png" });
  await input.fill(password);
  await fresh.locator(".quick-workspace").waitFor();
  assert.equal(fresh.url(), url + "/quick");
  assert.equal((await redeem(url)).status, 403);
  assert.equal(
    await fresh.evaluate(() =>
      JSON.stringify([sessionStorage, localStorage]).includes("token"),
    ),
    false,
  );
  assert.equal(
    (
      await desktop(pc, {
        op: "sync",
        hosts: [
          {
            host: {
              name: "Guest SSH",
              address: "guest.invalid",
              user: "me",
              port: 2222,
            },
            requests: [{ id: "e", date: Date.now() - 720000 }],
          },
        ],
      })
    ).status,
    200,
  );
  await fresh.locator(".sync-refresh").click();
  await fresh.getByText("me@guest.invalid:2222").waitFor();
  await fresh.reload();
  await fresh.getByText("me@guest.invalid:2222").waitFor();
  await fresh.goto(url);
  await fresh.getByText("me@guest.invalid:2222").waitFor();
  const ticket = (await fresh.context().cookies()).find(
    (c) => c.name === "sl-sync",
  );
  assert.ok(
    ticket?.httpOnly &&
      ticket.sameSite === "Strict" &&
      ticket.expires > Date.now() / 1000 + 29 * 86400,
  );
  assert.equal(
    await fresh.evaluate(() => document.cookie.includes("sl-sync")),
    false,
  );
  fresh.on("dialog", (d) => d.accept());
  await fresh.locator(".recovery").click();
  const recovery = await fresh.locator("[name=recovery]").inputValue();
  assert.equal(recovery.length, 87);
  const second = await browser.newPage({ locale: "en-US" });
  await second.goto(url + "/quick");
  await second.locator("[name=quickPassword]").fill(recovery);
  await second.getByText("me@guest.invalid:2222").waitFor();
  await second.locator(".sync-row summary").waitFor();
  await second.locator(".sync-row .host-open").click();
  await second.locator(".web-page .locked-host").waitFor();
  assert.equal(
    await second
      .locator("[name=account],[name=token],.panes,.team-button,.portal-mcp")
      .count(),
    0,
  );
  assert.equal(second.url(), url + "/quick#ssh");
  assert.equal(
    (await second.context().cookies()).some((c) => c.name === "sl-login"),
    false,
  );
  await second.reload();
  await second.locator(".web-page .locked-host").waitFor();
  await second.locator(".back-sync").click();
  await second.locator(".sync-actions .primary").click();
  await second.locator(".web-page .locked-host").waitFor();
  await second.screenshot({ path: "output/playwright/quick-ssh.png" });
  await second.setViewportSize({ width: 360, height: 760 });
  const languages = second.locator("select[name=language]");
  await languages.selectOption("ar");
  await second.waitForFunction(() => document.documentElement.dir === "rtl");
  await second.screenshot({ path: "output/playwright/quick-ssh-rtl.png" });
  for (const section of [".web-top", ".web-nav", ".pc-id", ".web-stage"]) {
    assert.ok(
      await second
        .locator(section)
        .evaluate((e) => e.scrollWidth <= e.clientWidth + 1),
      section,
    );
  }
  await languages.selectOption("en");
  await second.waitForFunction(() => document.documentElement.dir === "ltr");
  await second.locator("button[title='Sign out']").click();
  await second.locator("input[name=quickPassword]").waitFor();
  await second.goto(url + "/quick#ssh");
  await second.locator("input[name=quickPassword]").waitFor();
  await second.close();
  // A regular quick ticket cannot approve its own host or request a new destination.
  const ask = (op, address) =>
    fetch(url + "/api/v1/quick", {
      method: "POST",
      headers: {
        Origin: url,
        Cookie: "sl-sync=" + ticket.value,
        "Content-Type": "application/json",
      },
      body: JSON.stringify({
        op,
        host: { name: "Guest SSH", address, user: "me", port: 2222 },
      }),
    });
  assert.equal((await ask("host_allow", "guest.invalid")).status, 403);
  const stale = await fetch(url + "/api/v1/quick", {
    method: "POST",
    headers: {
      Origin: url,
      Cookie: "sl-sync=" + ticket.value,
      "Content-Type": "application/json",
      "X-Sync-View": "a-different-tab",
    },
    body: JSON.stringify({
      op: "host_request",
      host: {
        name: "Guest SSH",
        address: "guest.invalid",
        user: "me",
        port: 2222,
      },
    }),
  });
  assert.equal(stale.status, 409);
  assert.equal((await ask("host_request", "other.invalid")).status, 403);
  await fresh.locator(".grant-request").click();
  await fresh.locator('[data-state="pending"]').waitFor();
  await fresh.locator(".grant-cancel").click();
  await fresh.locator(".grant-request").click();
  await fresh.locator('[data-state="pending"]').waitFor();
  const reviewer = await browser.newPage({ locale: "en-US" });
  reviewer.on("dialog", (d) => d.accept());
  await reviewer.goto(url + "/?account");
  await reviewer.locator("input[name=account]").fill("operator");
  await reviewer.locator("input[name=token]").fill(admin);
  await reviewer.locator("form button.primary").click();
  await reviewer.locator(".portal-grants").click();
  await reviewer
    .locator(".grant-row")
    .getByText("me@guest.invalid:2222")
    .waitFor();
  await reviewer.screenshot({ path: "output/playwright/grants.png" });
  await reviewer.locator(".grant-deny").click();
  await reviewer.locator(".grant-row").waitFor({ state: "detached" });
  await fresh.locator(".sync-refresh").click();
  await fresh.locator('[data-state="declined"]').waitFor();
  await reviewer.close();
  await fresh.reload();
  await fresh.getByText("me@guest.invalid:2222").waitFor();
  const catalog = [
    "Production API",
    "Build runner",
    "Metrics",
    "Database replica",
    "Backup NAS",
    "Documentation",
    "Edge router",
    "QA sandbox",
    "Demo",
    "Monitoring",
    "Staging",
    "Worker",
  ].map((name, i) => ({
    host: {
      name,
      user: ["ops", "build", "dev"][i % 3],
      address:
        [
          "api",
          "build",
          "metrics",
          "db",
          "backup",
          "docs",
          "edge",
          "qa",
          "demo",
          "monitor",
          "staging",
          "worker",
        ][i] + ".example.org",
      port: i % 3 ? 22 : 2200,
    },
    requests: Array.from({ length: 1 + (i % 4) }, (_, j) => ({
      id: "r-" + i + "-" + j,
      date: Date.now() - (i + 1) * 75000 - j * 3600000,
    })),
  }));
  assert.equal((await desktop(pc, { op: "sync", hosts: catalog })).status, 200);
  await fresh.locator(".sync-refresh").click();
  await fresh.getByText("Build runner", { exact: true }).waitFor();
  assert.equal(await fresh.locator(".sync-row").count(), 13);
  assert.equal(await fresh.locator(".brand-panel").isVisible(), false);
  const grid = fresh.locator(".host-grid");
  const wide = await grid.boundingBox();
  assert.ok(wide.width >= 1280 * 0.92 && wide.height >= 820 * 0.65);
  await fresh.mouse.move(0, 0);
  await fresh.waitForTimeout(200);
  await fresh.screenshot({ path: "output/playwright/recovered-hosts.png" });
  await fresh.locator(".host-switch button").last().click();
  assert.equal(await fresh.locator(".sync-row").count(), 31);
  await fresh.locator(".host-search input").fill("build.example");
  assert.equal(await fresh.locator(".sync-row").count(), 2);
  await fresh.locator(".host-search input").fill("");
  await fresh.locator(".host-switch button").first().click();
  await fresh.locator(".sync-row summary").first().click();
  await fresh.locator(".web-options button").click();
  await fresh.waitForFunction(
    () => document.documentElement.dataset.mode === "dark",
  );
  await fresh.waitForTimeout(240);
  await fresh.screenshot({ path: "output/playwright/recovered-dark.png" });
  await fresh.locator(".web-options button").click();
  await fresh.locator(".sync-row summary").first().click();
  await fresh.setViewportSize({ width: 390, height: 844 });
  await fresh.locator("select[name=language]").selectOption("ar");
  await fresh.waitForFunction(() => document.documentElement.dir === "rtl");
  assert.ok(
    await fresh
      .locator(".quick-workspace")
      .evaluate((e) => e.scrollWidth <= e.clientWidth + 1),
  );
  assert.ok(
    await grid.evaluate(
      (e) =>
        e.scrollWidth <= e.clientWidth + 1 && e.scrollHeight > e.clientHeight,
    ),
  );
  await fresh.mouse.move(0, 0);
  await fresh.waitForTimeout(200);
  await fresh.screenshot({ path: "output/playwright/quick-mobile.png" });
  await fresh.locator(".sync-logout").click();
  await input.waitFor();
  await input.fill(password);
  await fresh.locator(".quick-login [role=alert]").waitFor();
  await fresh.reload();
  await fresh.locator("input[name=quickPassword]").waitFor();
  assert.equal(
    (
      await fetch(url + "/api/v1/quick", {
        method: "POST",
        headers: {
          Origin: url,
          Cookie: "sl-sync=" + ticket.value,
          "Content-Type": "application/json",
        },
        body: JSON.stringify({ op: "records" }),
      })
    ).status,
    403,
  );
  await fresh.close();
  assert.equal((await desktop(pc, { op: "stop" })).status, 200);
  const proof = randomBytes(32).toString("base64url");
  const code = createHash("sha256")
    .update(proof)
    .digest()
    .subarray(0, 12)
    .toString("base64url");
  assert.deepEqual(
    await (await desktop(proof, { op: "begin", os: "Windows" })).json(),
    { ip: "127.0.0.1", os: "Windows" },
  );
  assert.equal((await desktop(code, { op: "poll" })).status, 403);
  assert.deepEqual(await (await desktop(proof, { op: "poll" })).json(), {
    pending: true,
  });
  await page.locator(".portal-device").click();
  await page.locator("input[name=pair]").fill(code);
  const prompted = page.waitForEvent("dialog");
  await page.locator(".portal-content form .primary").click();
  assert.match((await prompted).message(), /Windows · IP 127.0.0.1/);
  await page.locator(".portal-content [role=status]").waitFor();
  const device = await (await desktop(proof, { op: "poll" })).json();
  assert.equal(device.account, "member");
  assert.equal((await desktop(proof, { op: "poll" })).status, 403);
  const host = {
    name: "Laptop",
    user: "dev",
    address: "desktop.invalid",
    port: 2200,
  };
  const request = {
    op: "sync",
    hosts: [{ host, requests: [{ id: "e1", date: Date.now() }] }],
  };
  assert.equal(
    (
      await desktop(device.session, {
        op: "sync",
        hosts: [{ host: { ...host, key: "never" }, requests: [] }],
      })
    ).status,
    422,
  );
  assert.equal(
    (
      await desktop(device.session, {
        op: "sync",
        hosts: [{ host: { ...host, port: 0 }, requests: [] }],
      })
    ).status,
    422,
  );
  const reply = await (await desktop(device.session, request)).json();
  const paired = await browser.newPage({ locale: "en-US" });
  const pairedCode = randomBytes(12).toString("base64url");
  assert.equal(
    (
      await desktop(device.session, {
        ...quick,
        digest: createHash("sha256")
          .update("spacelibre-quick-v1/" + pairedCode)
          .digest("base64url"),
      })
    ).status,
    200,
  );
  await paired.goto(url + "/quick");
  await paired.locator("[name=quickPassword]").fill(pairedCode);
  await paired.locator(".sync-actions .primary").click();
  await paired.locator(".web-nav button.endpoint").waitFor();
  assert.equal(await paired.locator(".web-top > code").innerText(), "member");
  assert.equal(
    await paired.locator(".team-button,.portal-mcp,[name=token]").count(),
    0,
  );
  assert.equal(
    await paired.evaluate(
      () =>
        new Promise((resolve) => {
          const ws = new WebSocket(
            new URL("/session", location.href.replace(/^http/, "ws")),
          );
          ws.onopen = () => ws.send(JSON.stringify({ quick: true }));
          let n = 0;
          ws.onmessage = () => {
            if (++n > 1) return resolve(false);
            ws.send(JSON.stringify({ rpc: 1, request: { op: "list" } }));
          };
          ws.onclose = () => resolve(n === 1);
        }),
    ),
    true,
  );
  assert.equal(reply.rows.length, 2);
  assert.equal(reply.rows[0].grant, null);
  assert.equal(reply.rows[0].visits.length, 1);
  await page.getByRole("button", { name: "Refresh", exact: true }).click();
  await page
    .locator(".device-peer")
    .getByText(/Windows/)
    .waitFor();
  await page.getByText("dev@desktop.invalid:2200").waitFor();
  assert.equal(
    await page
      .locator(".sync-row")
      .filter({ hasText: "Laptop" })
      .locator("button")
      .count(),
    0,
  );
  assert.equal(await page.locator(".endpoint").count(), 1);
  await page.screenshot({ path: "output/playwright/sync-web.png" });
  await page.setViewportSize({ width: 390, height: 844 });
  assert.ok(
    await page
      .locator(".portal-content")
      .evaluate((e) => e.scrollWidth <= e.clientWidth + 1),
  );
  await page.screenshot({ path: "output/playwright/sync-mobile.png" });
  await page.setViewportSize({ width: 1366, height: 830 });
  await page.getByRole("button", { name: "Clear synced data" }).click();
  await page
    .getByText("dev@desktop.invalid:2200")
    .waitFor({ state: "detached" });
  assert.equal((await desktop(device.session, request)).status, 403);
  await paired.locator("[name=quickPassword]").waitFor({ timeout: 9000 });
  await paired.close();
  await page.keyboard.press("Escape");
  await page.locator(".portal-mcp").click();
  await page.locator(".portal-actions .primary").click();
  const mcp = await page.locator("[name=issued]").inputValue();
  const call = (token, extra = {}) =>
    fetch(url + "/mcp", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Accept: "application/json, text/event-stream",
        Authorization: "Bearer " + token,
        "Mcp-Method": "tools/call",
        "Mcp-Name": "host_inventory",
        "MCP-Protocol-Version": "2026-07-28",
        ...extra,
      },
      body: JSON.stringify({
        jsonrpc: "2.0",
        id: 1,
        method: "tools/call",
        params: {
          name: "host_inventory",
          arguments: {},
          _meta: {
            "io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientCapabilities": {},
          },
        },
      }),
    });
  assert.equal((await call(member)).status, 401);
  assert.equal(
    (await call(mcp, { Origin: "https://evil.invalid" })).status,
    403,
  );
  assert.equal((await call(mcp, { "Mcp-Name": "other" })).status, 400);
  assert.deepEqual(
    (await (await call(mcp)).json()).result.structuredContent.hosts.map(
      (v) => v.id,
    ),
    ["dev"],
  );
  await page.locator(".portal-actions button:not(.primary)").click();
  await page.locator("[name=issued]").waitFor({ state: "detached" });
  await page.locator("[role=status]").waitFor();
  assert.equal((await call(mcp)).status, 401);
  const log = cli("audit");
  for (const s of [
    admin,
    invite,
    member,
    mcp,
    proof,
    code,
    device.session,
    pc,
    password,
  ])
    assert.ok(!log.includes(s));
  console.log(
    "Operator, one-time registration, scoped host and team grants, denial, MCP HTTP, revocation and audit redaction passed",
  );
} finally {
  await browser?.close();
  service.kill();
  if (service.exitCode === null && service.signalCode === null)
    await new Promise((done) => service.once("exit", done));
  rmSync(dir, { recursive: true, force: true });
}
