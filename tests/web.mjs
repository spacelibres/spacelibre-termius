import { request } from "node:http";
import { randomBytes, createHmac, createHash } from "node:crypto";
import { chromium } from "playwright";
import {
  mkdtempSync,
  renameSync,
  readFileSync,
  existsSync,
  mkdirSync,
  writeFileSync,
} from "node:fs";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";
import { execFileSync, spawn } from "node:child_process";
import { createInterface } from "node:readline";
import assert from "node:assert/strict";
process.env.SPACELIBRE_DISABLE_UPDATES = "1";
const temp = mkdtempSync(join(tmpdir(), "spacelibre-web-"));
const gateway = resolve(
  "web/target/release/spacelibre-gateway" +
    (process.platform === "win32" ? ".exe" : ""),
);
const usage = execFileSync(gateway, ["--help"], { encoding: "utf8" }).trim();
for (const guide of ["docs/reference.md", "docs/reference.zh-CN.md"])
  assert(
    readFileSync(guide, "utf8")
      .replaceAll("\r\n", "\n")
      .includes(usage.replaceAll("\r\n", "\n")),
    guide + " disagrees with gateway help",
  );
assert.equal(
  execFileSync(gateway, ["--version"], { encoding: "utf8" }).trim(),
  JSON.parse(readFileSync("package.json")).version,
);
const admin = (op, ...args) =>
  execFileSync(gateway, [op, temp, ...args], { encoding: "utf8" }).trim();
const bg = (exe, args) =>
  spawn(exe, args, { windowsHide: true, stdio: ["ignore", "pipe", "inherit"] });
const fixture = bg("python", ["tests/ssh_fixture.py", temp, "auth"]);
const secondDir = join(temp, "second");
mkdirSync(secondDir);
const secondFixture = bg("python", ["tests/ssh_fixture.py", secondDir, "auth"]);
const reader = (p) =>
  createInterface({ input: p.stdout })[Symbol.asyncIterator]();
const lines = reader(fixture);
const secondLines = reader(secondFixture);
let service, browser, federated, model;
const guard = setTimeout(
  () => {
    fixture.kill();
    secondFixture.kill();
    service?.kill();
    process.exit(1);
  },
  process.env.CI ? 180000 : 80000,
);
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
  const secondPort = (await secondLines.next()).value;
  const secondPassword = (await secondLines.next()).value;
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
  admin("support-agent", "bob", "on");
  admin("team", "alice", "ops", "write");
  admin("team", "bob", "ops", "write");
  const eve = admin("add-user", "eve"),
    ted = admin("add-user", "ted");
  admin("team", "eve", "ops", "read");
  admin("grant", "eve", "third", "third", "127.0.0.1", port, "test");
  const totp = new URL(admin("totp-enable", "ted"));
  const secret = totp.searchParams.get("secret");
  const bits = [...secret]
    .map((c) =>
      "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567"
        .indexOf(c)
        .toString(2)
        .padStart(5, "0"),
    )
    .join("");
  const key = Buffer.from(bits.match(/.{8}/g).map((x) => parseInt(x, 2)));
  const code = () => {
    const counter = Buffer.alloc(8);
    counter.writeBigUInt64BE(BigInt(Math.floor(Date.now() / 30000)));
    const mac = createHmac("sha1", key).update(counter).digest();
    return ((mac.readUInt32BE(mac.at(-1) & 15) & 0x7fffffff) % 1000000)
      .toString()
      .padStart(6, "0");
  };
  let questions = [];
  const http = await import("node:http");
  model = http.createServer(async (req, res) => {
    let raw = "";
    for await (const chunk of req) raw += chunk;
    questions.push(JSON.parse(raw));
    res.writeHead(200, { "content-type": "application/json" });
    res.end(JSON.stringify({ response: "model reply <b>plain text</b>" }));
  });
  await new Promise((r) => model.listen(0, "127.0.0.1", r));
  writeFileSync(
    join(temp, "ai.json"),
    JSON.stringify({
      provider: "ollama",
      port: model.address().port,
      model: "test",
      accounts: ["alice"],
      daily_limit: 1,
    }),
  );
  service = bg(gateway, ["serve", temp, "0"]);
  const url = (await reader(service).next()).value.split(" · ").at(-1);
  console.log("Test server ready", url);
  const api = (path, data, headers = {}, base = url) =>
    fetch(base + "/api/v1/" + path, {
      method: "POST",
      headers: { "Content-Type": "application/json", ...headers },
      body: JSON.stringify(data),
    });
  assert.equal(
    (await api("hosts", { account: "ted", token: ted })).status,
    401,
  );
  const one = { account: "ted", token: ted, otp: code() };
  assert.equal((await api("hosts", one)).status, 200);
  assert.equal((await api("hosts", one)).status, 401);
  const inventory = await (
    await api("inventory", { account: "alice", token: alice })
  ).json();
  assert.deepEqual(inventory, JSON.parse(admin("inventory", "alice")));
  assert.deepEqual(inventory.spacelibre.hosts, ["ssh_alpha"]);
  const ansible = (...args) =>
    JSON.parse(
      execFileSync(gateway, args, {
        encoding: "utf8",
        env: {
          ...process.env,
          SPACELIBRE_API_URL: url,
          SPACELIBRE_ACCOUNT: "alice",
          SPACELIBRE_TOKEN: alice,
          SPACELIBRE_OTP: "",
        },
      }),
    );
  assert.deepEqual(ansible("--list"), inventory);
  assert.deepEqual(
    ansible("--host", "ssh_alpha"),
    inventory._meta.hostvars.ssh_alpha,
  );
  assert.deepEqual(ansible("--host", "ssh_beta"), {});
  const stage = admin("add-user", "stage");
  const cloud = join(temp, "aws.json");
  writeFileSync(
    cloud,
    JSON.stringify({
      Reservations: [
        {
          Instances: [
            {
              State: { Name: "running" },
              InstanceId: "i-demo",
              PrivateIpAddress: "192.0.2.87",
            },
          ],
        },
      ],
    }),
  );
  assert.deepEqual(JSON.parse(admin("aws-list", cloud)), [
    ["i-demo", "i-demo", "192.0.2.87"],
  ]);
  admin("aws-grant", cloud, "stage", "i-demo", "operator");
  assert.equal(
    JSON.parse(admin("inventory", "stage"))._meta.hostvars["ssh_i-demo"]
      .ansible_host,
    "192.0.2.87",
  );
  const sync = (op) =>
    JSON.parse(admin(op, "aws", "stage", "operator", "i-demo", cloud));
  assert.equal(sync("cloud-plan").applied, false);
  const targets = () => JSON.parse(admin("inventory", "stage"))._meta.hostvars;
  assert.equal(Object.keys(targets()).length, 1);
  assert.ok(sync("cloud-sync").applied);
  assert.equal(targets()["ssh_cloud-aws-i-demo"].ansible_host, "192.0.2.87");
  const live = readFileSync(cloud, "utf8");
  writeFileSync(cloud, live.replace("192.0.2.87", "192.0.2.88"));
  sync("cloud-sync");
  assert.equal(targets()["ssh_cloud-aws-i-demo"].ansible_host, "192.0.2.88");
  assert.equal(targets()["ssh_i-demo"].ansible_host, "192.0.2.87");
  writeFileSync(cloud, live.replace("running", "stopped"));
  assert.deepEqual(sync("cloud-sync").revoked, ["cloud-aws-i-demo"]);
  assert.equal(Object.keys(targets()).length, 1);
  assert.ok(JSON.parse(admin("vanta-summary")).events["cloud.sync"] >= 3);
  admin("billing-require", "stage");
  const stageAuth = { account: "stage", token: stage };
  assert.equal((await api("hosts", stageAuth)).status, 401);
  admin("billing-off", "stage");
  assert.equal((await api("hosts", stageAuth)).status, 200);
  admin("sso-link", "ted", "test@example.org");
  admin("totp-disable", "ted");
  const shared = randomBytes(32).toString("hex");
  writeFileSync(
    join(temp, "sso.json"),
    JSON.stringify({ proxy_secret: shared, domains: ["example.org"] }),
  );
  assert.equal(
    (await api("hosts", { account: "ted", token: ted })).status,
    401,
  );
  // Reserve a loopback port for a second gateway configured for the external HTTPS origin.
  const { createServer } = await import("node:net");
  const server = createServer();
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  const second = server.address().port;
  await new Promise((r) => server.close(r));
  const webhookSecret = "whsec_" + randomBytes(32).toString("hex");
  process.env.STRIPE_WEBHOOK_SECRET = webhookSecret;
  process.env.STRIPE_PRICE_ID = "price_demo";
  process.env.STRIPE_WEBHOOK_MODE = "test";
  federated = bg(gateway, [
    "serve",
    temp,
    String(second),
    "https://test.example.org",
  ]);
  await reader(federated).next();
  admin("billing-require", "stage");
  const state = () =>
    JSON.parse(readFileSync(join(temp, "account-stage.json"), "utf8"));
  const now = Math.floor(Date.now() / 1000);
  const subscription = {
    object: "subscription",
    id: "sub_demo",
    customer: "cus_demo",
    status: "active",
    metadata: {
      spacelibre_account: "stage",
      spacelibre_reference: state().stripe.reference,
    },
    items: {
      data: [{ price: { id: "price_demo" }, current_period_end: now + 900 }],
    },
  };
  const event = async (
    sequence,
    overrides = {},
    ts = now,
    sign = webhookSecret,
    mode = false,
    type = "updated",
  ) => {
    const body = JSON.stringify({
      type: "customer.subscription." + type,
      id: "evt_" + sequence,
      created: now - 20 + sequence,
      livemode: mode,
      data: { object: { ...subscription, ...overrides } },
    });
    const signature = createHmac("sha256", sign)
      .update(ts + "." + body)
      .digest("hex");
    return (
      await fetch("http://127.0.0.1:" + second + "/api/v1/stripe/webhook", {
        method: "POST",
        body,
        headers: { "Stripe-Signature": "t=" + ts + ",v1=" + signature },
      })
    ).status;
  };
  assert.equal(await event(1, {}, now, "bad"), 400);
  assert.equal(await event(1, {}, now - 350), 400);
  assert.equal(await event(1, {}, now, webhookSecret, true), 400);
  assert.equal(
    await event(1, { metadata: { spacelibre_account: "stage" } }),
    204,
  );
  assert.equal(state().paid_until, 0);
  assert.equal(await event(2, {}, now, webhookSecret, false, "created"), 204);
  assert.equal((await api("hosts", stageAuth)).status, 200);
  assert.equal(
    await event(3, {
      items: {
        data: [{ price: { id: "price_demo" }, current_period_end: now + 3600 }],
      },
    }),
    204,
  );
  assert.equal(state().paid_until, now + 3600);
  await event(3);
  await event(2);
  await event(4, { id: "sub_wrong", status: "canceled" });
  assert.equal(state().paid_until, now + 3600);
  await event(5, { status: "past_due" });
  assert.equal((await api("hosts", stageAuth)).status, 401);
  await event(6);
  assert.equal(state().paid_until, now + 900);
  await event(7, { status: "canceled" }, now, webhookSecret, false, "deleted");
  await event(8);
  assert.equal(state().paid_until, 0);
  admin("billing-reset", "stage");
  await event(9);
  assert.equal(state().paid_until, 0);
  admin("billing-off", "stage");
  const auth = (email, secret = shared) =>
    api(
      "hosts",
      { account: "ted" },
      { "x-spacelibre-proxy": secret, "x-spacelibre-email": email },
      "http://127.0.0.1:" + second,
    );
  assert.equal((await auth("test@example.org", "invalid")).status, 401);
  assert.equal((await auth("test@example.org")).status, 200);
  admin("sso-link", "ted", "test@other.example.org");
  assert.equal((await auth("test@other.example.org")).status, 401);
  federated.kill();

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
  let deniedLogins = 0;
  const open = async () => {
    const page = await browser.newPage({
      locale: "zh-CN",
      viewport: { width: 1280, height: 820 },
    });
    page.setDefaultTimeout(process.env.CI ? 20000 : 8000);
    page.on("pageerror", (e) => errors.push(String(e)));
    page.on("console", (msg) => {
      if (
        msg.type() === "error" &&
        msg.location().url === url + "/api/v1/session" &&
        msg.text().includes("403 (Forbidden)")
      ) {
        deniedLogins++;
        return;
      }
      if (msg.type() === "error") errors.push(msg.text().slice(0, 160));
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
  await a
    .locator("img[alt=spacelibre]")
    .first()
    .evaluate((img) => img.decode());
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
  await b.locator("[name=language]").selectOption("zh-CN");
  await b.waitForFunction(() => document.documentElement.lang === "zh-CN");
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
  assert.equal(await b.locator(".ai-button").count(), 0);
  await a.locator(".ai-button").click();
  const ask = a.locator("textarea[name=ai-prompt]");
  await ask.fill("edited question");
  assert.deepEqual(questions, []);
  await a.locator("dialog[open] .primary").click();
  await a.locator(".ai-reply pre").waitFor();
  assert.equal(
    await a.locator(".ai-reply pre").textContent(),
    "model reply <b>plain text</b>",
  );
  assert.deepEqual(questions, [
    { model: "test", prompt: "edited question", stream: false },
  ]);
  await shot(a, "ai-model");
  await a.locator("dialog[open] .primary").click();
  await a.locator("dialog[open] [role=alert]").waitFor();
  assert.equal(questions.length, 1);
  assert.ok(
    !readFileSync(join(temp, "audit.jsonl"), "utf8").includes(
      "edited question",
    ),
  );
  await a.keyboard.press("Escape");
  await a.locator(".support-button").click();
  await a.locator("textarea[name=support]").fill("example ticket");
  await a.locator("dialog[open] .primary").click();
  await a.locator(".ticket").waitFor();
  assert.equal(
    JSON.parse(admin("tickets", "alice"))[0].question,
    "example ticket",
  );
  assert.deepEqual(JSON.parse(admin("tickets", "bob")), []);
  execFileSync(gateway, ["ticket-reply", temp, "alice", "1"], {
    input: "operator reply",
  });
  admin("ticket-close", "alice", "1");
  await a.locator("dialog[open] button[title=刷新]").click();
  await a.locator("blockquote").filter({ hasText: "operator reply" }).waitFor();
  await shot(a, "support");
  assert.equal(await a.locator(".queue-mode").count(), 0);
  await a.locator(".ticket .reopen").click();
  await a.locator("textarea[name=answer]").fill("follow-up");
  await a.locator(".ticket .answer").click();
  await a.locator("blockquote").filter({ hasText: "follow-up" }).waitFor();
  await b.locator(".support-button").click();
  await b.locator(".queue-mode").click();
  await b.locator(".ticket .claim").click();
  await b.locator("textarea[name=answer]").fill("agent reply");
  await b.locator(".ticket .answer").click();
  await b.locator("blockquote").filter({ hasText: "agent reply" }).waitFor();
  await shot(b, "agent-queue");
  assert.equal(JSON.parse(admin("support-queue"))[0].assigned, "bob");
  await b.locator(".ticket .finish").click();
  await b.locator(".ticket").waitFor({ state: "detached" });
  await b.keyboard.press("Escape");
  await a.locator("dialog[open] button[title=刷新]").click();
  await a.locator("blockquote").filter({ hasText: "agent reply" }).waitFor();
  await a.keyboard.press("Escape");
  const teamVault = async (page) => {
    await page.locator('button[title="加密保险库"]').click();
    await page.locator("[name=vault-scope]").selectOption("ops");
  };
  const unlock = async (page, k) => {
    await page.locator("[name=vault-key]").fill(k);
    await page.locator("dialog[open] form .primary").click();
  };
  const closeDialog = (page) => page.keyboard.press("Escape");
  await teamVault(a);
  const vaultKey = await a.locator("[name=vault-key]").inputValue();
  assert.equal(vaultKey.length, 44);
  await a.locator("dialog[open] input[type=checkbox]").check();
  await a.locator("dialog[open] form .primary").click();
  await a.locator("[name=entry-name]").fill("shared-log");
  await a.locator("[name=entry-text]").fill("private-data-async");
  await a.locator("dialog[open] .primary").click();
  await a.locator("dialog[open] code").filter({ hasText: "v1" }).waitFor();
  const encrypted = readFileSync(join(temp, "vault-team-ops.json"), "utf8");
  assert.ok(
    ![vaultKey, "private-data-async", "shared-log"].some((s) =>
      encrypted.includes(s),
    ),
  );
  await teamVault(b);
  await unlock(b, randomBytes(32).toString("base64"));
  await b.locator("dialog[open] [role=alert]").waitFor();
  await unlock(b, vaultKey);
  assert.equal(
    await b.locator("[name=entry-text]").inputValue(),
    "private-data-async",
  );
  assert.ok(await b.locator("dialog[open] h2").isVisible());
  assert.ok(await b.locator("[name=entry]").isVisible());
  await shot(b, "mobile-vault");
  await a.locator("[name=entry-text]").fill("concurrent");
  await b.locator("[name=entry-text]").fill("second user");
  await b.locator("dialog[open] .primary").click();
  await b.locator("dialog[open] code").filter({ hasText: "v2" }).waitFor();
  await a.locator("dialog[open] .primary").click({ timeout: 6000 });
  await a.locator("dialog[open] [role=alert]").waitFor();
  assert.equal(await a.locator("[name=entry-text]").inputValue(), "concurrent");
  await closeDialog(a);
  await closeDialog(b);
  const device = await open();
  await a.locator('button[title="加密保险库"]').click();
  const privateKey = await a.locator("[name=vault-key]").inputValue();
  assert.notEqual(vaultKey, privateKey);
  await a.locator("dialog[open] input[type=checkbox]").check();
  await a.locator("dialog[open] form .primary").click();
  await a.locator("[name=entry-text]").fill("personal first");
  await a.locator("dialog[open] .primary").click();
  await a.locator("dialog[open] code").filter({ hasText: "v1" }).waitFor();
  await login(device, "alice", alice);
  await device.locator('button[title="加密保险库"]').click();
  await unlock(device, privateKey);
  assert.equal(
    await device.locator("[name=entry-text]").inputValue(),
    "personal first",
  );
  await a.locator("[name=entry-text]").fill("synced edit");
  await a.locator("dialog[open] .primary").click();
  await device.waitForFunction(
    () => document.querySelector("[name=entry-text]")?.value === "synced edit",
  );
  await device.close();
  await closeDialog(a);
  const raw = async (account, token) =>
    b.evaluate(
      async ({ account, token }) => {
        const sock = new WebSocket("ws://" + location.host + "/session");
        const next = () =>
          new Promise(
            (res) => (sock.onmessage = (e) => res(JSON.parse(e.data))),
          );
        await new Promise((res) => (sock.onopen = res));
        sock.send(JSON.stringify({ account, token }));
        await next();
        const ask = async (request) => {
          sock.send(JSON.stringify({ rpc: 1, request }));
          return await next();
        };
        const list = (await ask({ op: "list" })).data;
        const results = { length: list.length };
        if (list.length) {
          const room = list[0].id;
          results.canType = (await ask({ op: "join", room })).data;
          if (
            !(await ask({ op: "list" })).data.find((r) => r.id === room)?.joined
          )
            throw Error("Missing shared terminal subscription");
          results.denied = (
            await ask({ op: "type", room, text: "restricted" })
          ).error;
          results.noWrite = (
            await ask({
              op: "save",
              team: "ops",
              revision: 2,
              data: btoa("x".repeat(40)),
            })
          ).error;
        }
        sock.close();
        return results;
      },
      { account, token },
    );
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
  // Start from a saved personal endpoint in a fresh page. Only the separate
  // signed-in gateway session can authorize this matching target.
  const pc = "PC." + randomBytes(32).toString("base64url");
  const once = randomBytes(12).toString("base64url");
  const syncPc = async (body) => {
    const r = await fetch(url + "/api/v1/desktop", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Authorization: "Bearer " + pc,
      },
      body: JSON.stringify(body),
    });
    assert.equal(r.status, 200);
  };
  await syncPc({
    op: "quick",
    os: "Windows",
    digest: createHash("sha256")
      .update("spacelibre-quick-v1/" + once)
      .digest("base64url"),
  });
  await syncPc({
    op: "sync",
    hosts: [
      {
        host: {
          address: "127.0.0.1",
          port: Number(port),
          name: "Personal host",
          user: "test",
        },
        requests: [],
      },
    ],
  });
  await a.goto(url + "/quick");
  await a.locator("[name=quickPassword]").fill(once);
  await a.locator(".sync-row .host-open").click();
  await a.locator(".web-nav .endpoint").waitFor();
  // A separate browser with only a quick cookie needs no gateway account.
  const personalContext = await browser.newContext({ locale: "en-US" });
  const personal = await personalContext.newPage();
  const pass = randomBytes(12).toString("base64url");
  await syncPc({
    op: "quick",
    os: "Windows",
    digest: createHash("sha256")
      .update("spacelibre-quick-v1/" + pass)
      .digest("base64url"),
  });
  await personal.goto(url + "/quick");
  await personal.locator("[name=quickPassword]").fill(pass);
  let socketCount = 0;
  personal.on("websocket", () => socketCount++);
  await personal.locator(".sync-actions .primary").click();
  await personal.locator(".locked-host").waitFor();
  const pcId = await personal.locator(".pc-id").innerText();
  assert.match(pcId, /^[a-f0-9]{32}$/);
  personal.on("dialog", (d) => d.accept());
  const requestHost = async (name) => {
    const row = personal.locator(".locked-host").filter({ hasText: name });
    await row.locator(".grant-request").click();
    await row.locator('[data-state="pending"]').waitFor();
    assert.equal(personal.url(), url + "/quick#ssh");
  };
  // The public address is only rendered. No SSH connection leaves the fixture.
  const personalProof = randomBytes(32).toString("base64url");
  const publicHost = {
    name: "Personal public",
    user: "demo",
    address: "8.8.8.8",
    port: 22,
  };
  await syncPc({
    op: "personal",
    proof: personalProof,
    enroll: true,
    entries: [
      { host: publicHost, sealed: randomBytes(60).toString("base64url") },
      {
        host: {
          name: "Personal host",
          user: "test",
          address: "127.0.0.1",
          port: Number(port),
        },
        sealed: randomBytes(60).toString("base64url"),
      },
    ],
  });
  const selfTarget = personal
    .locator(".web-nav button.endpoint")
    .filter({ hasText: publicHost.name });
  await selfTarget.waitFor({ timeout: 12000 });
  await personal.locator(".locked-host .grant-request").waitFor();
  assert.equal(await personal.locator(".panes").count(), 0);
  await syncPc({ op: "personal_remove", proof: personalProof });
  await selfTarget.waitFor({ state: "detached", timeout: 12000 });
  assert.equal(socketCount, 1);
  const operatorKey = admin("add-user", "approver");
  admin("portal-admin", "approver", "on");
  const operatorPage = async (p) => {
    p.on("dialog", (d) => d.accept());
    await p.goto(url + "/?account");
    await p.locator("[name=account]").fill("approver");
    await p.locator("[name=token]").fill(operatorKey);
    await p.locator("form button.primary").click();
    await p.locator(".portal-grants").click();
  };
  const reviewer = await browser.newPage({ locale: "en-US" });
  await operatorPage(reviewer);
  await reviewer.getByText("No requests", { exact: true }).waitFor();
  await requestHost("Personal host");
  await reviewer.bringToFront();
  await reviewer
    .locator(".grant-row")
    .getByText("ID · " + pcId)
    .waitFor();
  await reviewer.locator(".grant-allow").click();
  await reviewer.locator(".grant-revoke").waitFor();
  const openHost = (name) =>
    personal
      .locator(".web-nav button.endpoint")
      .filter({ hasText: name })
      .click({ timeout: 12000 });
  await personal.bringToFront();
  await openHost("Personal host");
  const shell = (text) =>
    personal.waitForFunction(
      (t) => document.querySelector(".xterm-rows")?.textContent.includes(t),
      text,
    );
  await shell("fingerprint");
  const expected = execFileSync("ssh-keygen", ["-lf", join(temp, "known")], {
    encoding: "utf8",
  }).split(/\s+/)[1];
  assert.ok(
    (await personal.locator(".xterm-rows").textContent()).includes(expected),
  );
  await personal.keyboard.type("yes");
  await personal.keyboard.press("Enter");
  await shell("password:");
  await personal.keyboard.type(password);
  await personal.keyboard.press("Enter");
  await shell("loopback shell ready");
  assert.equal(
    await personal.locator("[name=account],[name=token],.team-button").count(),
    0,
  );
  // Adding a grant and revoking it must leave the first shell interactive.
  await syncPc({
    op: "sync",
    hosts: [
      {
        host: {
          name: "Second host",
          user: "test",
          address: "127.0.0.1",
          port: Number(secondPort),
        },
        requests: [],
      },
    ],
  });
  await requestHost("Second host");
  await reviewer.bringToFront();
  const secondRow = reviewer
    .locator(".grant-row")
    .filter({ hasText: "Second host" });
  await secondRow.locator(".grant-allow").click({ timeout: 14000 });
  await secondRow.locator(".grant-revoke").waitFor();
  await personal.bringToFront();
  await openHost("Second host");
  const activeText = (t) =>
    personal.waitForFunction(
      (text) =>
        document
          .querySelector(".panes:not([hidden]) .xterm-rows")
          ?.textContent.includes(text),
      t,
      { timeout: 13000 },
    );
  await activeText("fingerprint");
  const secondFingerprint = execFileSync(
    "ssh-keygen",
    ["-lf", join(secondDir, "known")],
    { encoding: "utf8" },
  ).split(/\s+/)[1];
  assert.ok(
    (
      await personal.locator(".panes:not([hidden]) .xterm-rows").textContent()
    ).includes(secondFingerprint),
  );
  await personal.keyboard.type("yes");
  await personal.keyboard.press("Enter");
  await activeText("password:");
  await personal.keyboard.type(secondPassword);
  await personal.keyboard.press("Enter");
  await activeText("loopback shell ready");
  assert.equal(await personal.locator(".panes").count(), 2);
  await secondRow.locator(".grant-revoke").click();
  await personal
    .locator(".panes:not([hidden]) .end")
    .filter({ hasText: "Revoked" })
    .waitFor({ timeout: 9000 });
  assert.equal(await personal.locator(".panes .end").count(), 1);
  await personal.locator(".web-tabs .row").getByText("Personal host").click();
  await personal.waitForFunction(() =>
    document.activeElement?.classList.contains("xterm-helper-textarea"),
  );
  await personal.keyboard.type("check");
  await personal.keyboard.press("Enter");
  await activeText("browser SSH OK");
  assert.equal(socketCount, 1);
  await reviewer.close();
  const operatorTab = await personal.context().newPage();
  await operatorPage(operatorTab);
  await personal.bringToFront();
  await personal
    .locator(".locked-host")
    .filter({ hasText: "Second host" })
    .getByRole("button", { name: "Approve and connect" })
    .click();
  await activeText("password:");
  assert.equal(socketCount, 1);
  await operatorTab.close();
  await personalContext.close();
  await syncPc({ op: "stop" });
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
  await a.locator(".team-button").click();
  await a.locator("[name=control]").check();
  await a.locator("dialog[open] .primary").click();
  await a.locator(".room").waitFor();
  await shot(a, "collaborate");
  assert.deepEqual(await raw("eve", eve), {
    length: 1,
    canType: false,
    denied: true,
    noWrite: true,
  });
  await closeDialog(a);
  await b.locator(".team-button").click();
  await b.locator(".room button").click();
  await b.locator(".team-terminal .xterm").waitFor();
  await b.waitForFunction(() =>
    document.activeElement?.classList.contains("xterm-helper-textarea"),
  );
  await b.keyboard.type("check");
  await b.keyboard.press("Enter");
  await b.waitForFunction(() =>
    document
      .querySelector(".team-terminal .xterm-rows")
      ?.textContent.includes("browser SSH OK"),
  );
  assert.ok(
    !(await b.locator(".team-terminal .xterm-rows").textContent()).includes(
      "fingerprint",
    ),
  );
  await waitText("browser SSH OK");
  assert.ok(existsSync(join(temp, "known-alice")));
  assert.ok(!existsSync(join(temp, "known-bob")));
  await shot(a, "web-terminal");
  admin("revoke", "alice", "alpha");
  await a.locator("form").waitFor();
  assert.equal(await a.locator(".xterm").count(), 0);
  await b.locator(".team-terminal").waitFor({ state: "detached" });
  // Only a local admin can bind a key. Exercise a real OpenSSH process on
  // loopback, with a deliberately mismatched test fixture pin first.
  const managed = admin("add-user", "managed");
  const grant = () =>
    admin("grant", "managed", "db", "DB", "127.0.0.1", port, "test");
  grant();
  const keyPath = join(temp, "managed.managed.db.key");
  const pins = join(temp, "managed.managed.db.known");
  renameSync(join(temp, "identity"), keyPath);
  writeFileSync(pins, readFileSync(join(temp, "changed")));
  admin("managed-key", "managed", "db", "on");
  assert.equal((await fetch(url + "/managed.managed.db.key")).status, 404);
  const connectManaged = () =>
    a.evaluate(
      (token) =>
        new Promise((resolve, reject) => {
          const socket = new WebSocket("ws://" + location.host + "/session");
          const timer = setTimeout(() => {
            socket.close();
            reject(Error("Managed SSH timeout"));
          }, 15000);
          let output = "";
          let done = false;
          const finish = (status) => {
            if (done) return;
            done = true;
            clearTimeout(timer);
            socket.close();
            resolve(status);
          };
          socket.onopen = () =>
            socket.send(JSON.stringify({ account: "managed", token }));
          socket.onmessage = (event) => {
            const msg = JSON.parse(event.data);
            if (msg.account) {
              if (
                event.data.includes("managed_keys") ||
                event.data.includes(".key")
              )
                return finish("metadata");
              socket.send(
                JSON.stringify({
                  session: "managed",
                  epoch: 1,
                  action: { op: "start", target: "db", cols: 80, rows: 24 },
                }),
              );
            }
            if (msg.chunk) {
              const part = atob(msg.chunk);
              output += part;
              // Respond to the Windows console cursor query just as xterm does.
              if (part.includes("\x1b[6n"))
                socket.send(
                  JSON.stringify({
                    session: "managed",
                    epoch: 1,
                    action: { op: "input", text: "\x1b[1;1R" },
                  }),
                );
            }
            if (/password:|yes\/no|passphrase/i.test(output))
              return finish("interactive");
            if (output.includes("loopback shell ready"))
              return finish("authenticated");
            if (msg.ended !== undefined) finish("ended");
          };
          socket.onclose = () => finish("closed");
        }),
      managed,
    );
  assert.equal(await connectManaged(), "ended");
  writeFileSync(pins, readFileSync(join(temp, "known")));
  assert.equal(await connectManaged(), "authenticated");
  admin("managed-key", "managed", "db", "off");
  admin("managed-key", "managed", "db", "on");
  admin("revoke", "managed", "db");
  grant();
  assert.ok(
    !JSON.parse(readFileSync(join(temp, "account-managed.json"), "utf8"))
      .managed_keys,
  );
  const log = admin("audit");
  assert.ok(log.includes("terminal.managed"));
  assert.ok(!log.includes("managed.managed.db.key") && !log.includes(managed));
  for (const secret of [
    alice,
    bob,
    ted,
    vaultKey,
    password,
    secondPassword,
    "private-data-async",
    "example ticket",
    "operator reply",
    "personal first",
    privateKey,
    "second user",
    shared,
    "restricted",
    "browser SSH OK",
  ])
    assert.ok(!log.includes(secret));
  for (const event of [
    "login.denied",
    "share.control",
    "share.join",
    "vault.save",
    "team",
    "api.read",
  ])
    assert.ok(log.includes(event));
  assert.equal(await b.locator(".web-nav .endpoint").count(), 1);
  admin("rotate", "bob");
  await b.locator("form").waitFor();
  await login(b, "bob", bob);
  await b.locator("[role=alert]").waitFor();
  assert.deepEqual(errors, []);
  assert.equal(
    deniedLogins,
    2,
    "Wrong token and disabled account must each be denied",
  );
  console.log(
    "WASM, 23 locales, TOTP, trusted proxy, inventory, vault sync, conflicts, team ACL, shared SSH, pinned managed key, revocation and audit OK",
  );
} finally {
  clearTimeout(guard);
  await browser?.close();
  fixture.kill();
  secondFixture.kill();
  service?.kill();
  federated?.kill();
  model?.close();
}
