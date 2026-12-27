import { chromium } from "playwright";
import { preview } from "vite";
import { checkLanguages } from "./locales.mjs";
import { strict as assert } from "node:assert";
import { mkdirSync, readFileSync } from "node:fs";
const server = await preview({ preview: { host: "127.0.0.1", port: 45195 } });
const browser = await chromium.launch({
  channel: process.env.BROWSER_CHANNEL || "chrome",
});
const page = await browser.newPage({
  locale: "zh-CN",
  viewport: { width: 1280, height: 820 },
});
const errors = [];
page.on("pageerror", (e) => errors.push(String(e)));
page.setDefaultTimeout(process.env.CI ? 20000 : 4000);
const btn = (name) => page.getByRole("button", { name, exact: true });
const nav = (title) =>
  page
    .locator("nav")
    .locator('[title="' + title + '"]')
    .click();
const input = (name) => page.locator('dialog [name="' + name + '"]');
const shot = (name) =>
  page.screenshot({ path: "output/playwright/" + name + ".png" });
mkdirSync("output/playwright", { recursive: true });
try {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "clipboard", {
      value: {
        readText: async () => window.copied,
        writeText: async (value) => {
          window.copied = value;
        },
      },
    });
    window.desktopUpdates = true;
    window.restartRequests = [];
    window.ipc = {
      postMessage(raw) {
        const { op, rid, payload } = JSON.parse(raw);
        if (op === "restart") window.restartRequests.push(payload);
        if (op === "save") localStorage.vault = JSON.stringify(payload);
        if (op === "lock") window.locked = true;
        if (op === "verify") window.locked = false;
        if (op === "input") (window.terminalInputs ??= []).push(payload.text);
        if (op === "stop") window.stopCount = (window.stopCount ?? 0) + 1;
        if (op === "start") {
          window.startCount = (window.startCount ?? 0) + 1;
          window.lastSession = payload;
          queueMicrotask(() =>
            window.receive({
              session: payload.session,
              chunk: btoa("example output"),
            }),
          );
        }
        if (["startup", "language", "ready", "load", "locked"].includes(op))
          (window.bootCalls ??= []).push(op);
        let result =
          op === "known"
            ? [
                {
                  host: "[example.test]:2222",
                  algorithm: "ssh-ed25519",
                  marker: null,
                  fingerprint: "SHA256:aBc" + "A".repeat(40),
                },
                {
                  host: "old.example.test",
                  algorithm: "ssh-rsa",
                  marker: "@revoked",
                  fingerprint: "SHA256:" + "b".repeat(43),
                },
                {
                  host: "*.example.test",
                  algorithm: "ssh-ed25519",
                  marker: "@cert-authority",
                  fingerprint: "SHA256:" + "c".repeat(43),
                },
              ]
            : null;
        if (op === "openQuick") {
          window.quickOpen = { payload, copied: window.copied };
        }
        if (op === "desktopLink") {
          if (payload.intent === "personal") {
            window.personalSent = payload.profiles;
            result = {
              account: "PC",
              rows: [],
              approved: payload.profiles,
              personal: true,
              upload: true,
              all: true,
              login: "fixture.account",
            };
          }
          if (payload.intent === "personal_login") {
            window.restoredLogin = payload.recovery;
            result = {
              account: "PC",
              rows: [],
              approved: [],
              personal: true,
              upload: false,
              recovered: [
                {
                  host: {
                    name: "Restored",
                    address: "sync.invalid",
                    user: "guest",
                    port: 2222,
                  },
                  credential: "os-protected",
                },
              ],
            };
          }
          if (payload.intent === "quick")
            result = {
              account: "PC",
              quick: "quick-0000000000",
              opened: !window.blockLaunch,
              peer: { os: "Windows", ip: "192.0.2.1" },
              rows: [],
              approved: [],
            };
          if (payload.intent === "all") {
            window.sentAll = payload.profiles;
            result = {
              account: "PC",
              approved: payload.profiles,
              rows: [],
              all: true,
            };
          }
          if (payload.intent === "begin")
            result = {
              code: "demo-00000000000",
              peer: { os: "Windows", ip: "192.0.2.1" },
            };
          if (["poll", "refresh", "select"].includes(payload.intent)) {
            if (payload.intent === "select")
              window.sentProfiles = payload.selected;
            result = {
              account: "alice",
              approved: window.sentProfiles || [],
              rows: [
                {
                  grant: "web",
                  local: false,
                  host: {
                    name: "Web",
                    user: "user",
                    address: "server.invalid",
                    port: 22,
                  },
                  visits: [{ date: 1700000000000, web: true }],
                },
              ],
            };
          }
        }
        if (op === "updates") {
          window.updateState ??= { auto: true, stage: "current", version: "" };
          if (payload === "on" || payload === "off")
            window.updateState.auto = payload === "on";
          if (payload === "check")
            Object.assign(window.updateState, {
              stage: "ready",
              version: "0.1.0",
            });
          result = { ...window.updateState };
        }
        if (op === "startup") {
          const vault = JSON.parse(localStorage.vault || "null");
          window.locked ??= vault?.hello === true;
          result = {
            language: vault?.language || "auto",
            locked: !!window.locked,
            vault: window.locked ? null : vault,
          };
        }
        if (op === "language")
          result = JSON.parse(localStorage.vault || "{}").language || "auto";
        if (op === "files") {
          if (payload.action === "open") window.fileHost = payload.host;
          if (
            (payload.action === "peer" && payload.peer) ||
            payload.action === "peerList"
          )
            result = {
              path: "/srv/backups",
              parent: "/",
              rows: [{ name: "backup.txt", size: 71 }],
            };
          if (payload.action === "copy") {
            (window.peerCopies ??= []).push(payload);
            result = 71;
          }
          if (
            payload.action === "local" ||
            (payload.action === "peer" && !payload.peer)
          )
            result = {
              path: "C:\\demo",
              rows: [
                { name: "sample.txt", size: 1225 },
                { name: "another.txt", size: 900 },
                { name: "shortcut", link: true, size: 0 },
                { name: "data", dir: true, size: 0 },
              ],
            };
          if (payload.action === "list")
            result = {
              path: "/home/test",
              parent: "/home",
              rows: [
                { name: "work", dir: true },
                { name: "readme.md", size: 219 },
                { name: "another.txt", size: 45 },
              ],
            };
          if (payload.action === "read") result = "Example content";
          if (["upload", "download"].includes(payload.action)) {
            window.transfers ??= [];
            window.transfers.push(payload);
            if (window.hold) {
              window.waiting = rid;
              queueMicrotask(() => window.receive({ rid, progress: 100 }));
              return;
            }
            result = 1225;
          }
          if (payload.action === "resume" || payload.action === "cancel") {
            window.hold = false;
            const error =
              payload.action === "resume" ? "already exists" : "canceled";
            queueMicrotask(() =>
              window.receive({ rid: window.waiting, error }),
            );
          }
        }
        queueMicrotask(() => window.receive({ rid, result }));
      },
    };
  });
  await page.goto(server.resolvedUrls.local[0]);
  await page.waitForFunction(() => window.bootCalls?.includes("ready"));
  assert.deepEqual(
    await page.evaluate(() =>
      window.bootCalls.slice(0, window.bootCalls.indexOf("ready") + 1),
    ),
    ["startup", "language", "ready"],
  );
  await btn("新建分组").click();
  await input("name").fill("网络");
  await input("proxyType").selectOption("socks5");
  await input("proxyHost").fill("proxy.example.test");
  await input("proxyPort").fill("1080");
  await btn("保存").click();
  await btn("新建分组").click();
  await input("name").fill("开发环境");
  await input("parent").selectOption({ label: "网络" });
  await input("port").fill("2202");
  await btn("保存").click();
  await btn("新建主机").click();
  await input("name").fill("本地测试机");
  await input("address").fill("127.0.0.1");
  await input("user").fill("dev");
  await input("port").fill("");
  await input("group").selectOption({ label: "开发环境" });
  await btn("保存").click();
  await page.reload();
  await page.getByText("dev@127.0.0.1:2202").waitFor();
  await shot("hosts");
  await nav("设备同步");
  await btn("个人同步 · 1").waitFor();
  assert.equal(await page.evaluate(() => window.quickOpen), undefined);
  page.once("dialog", (d) => d.dismiss());
  await btn("个人同步 · 1").click();
  assert.equal(await page.evaluate(() => window.personalSent), undefined);
  page.once("dialog", (d) => d.accept());
  await btn("个人同步 · 1").click();
  await btn("复制登录信息").waitFor();
  assert.equal(
    await page.locator("[name=personalLogin]").getAttribute("type"),
    "password",
  );
  await btn("复制登录信息").click();
  await page.waitForFunction(() => window.copied === "fixture.account");
  await shot("personal-sync");
  page.once("dialog", (d) => d.accept());
  await btn("停止同步").click();
  await page.locator("[name=personal]").waitFor();
  await page.evaluate(() => {
    window.copied = "unchanged";
  });
  await btn("快捷登录").click();
  const manual = page.locator("details input[name=pair]");
  await manual.waitFor({ state: "attached" });
  assert.equal(await manual.isVisible(), false);
  assert.equal(await page.evaluate(() => window.quickOpen), undefined);
  assert.equal(await page.evaluate(() => window.copied), "unchanged");
  await page.evaluate(() => {
    window.blockLaunch = true;
  });
  await btn("快捷登录").click();
  await manual.waitFor();
  assert.equal(await manual.inputValue(), "quick-0000000000");
  assert.equal(await page.evaluate(() => window.copied), "unchanged");
  await page.locator(".sync-option input").waitFor();
  assert.equal(await page.locator(".sync-option input").isChecked(), false);
  await btn("自动同步全部 SSH 主机 · 1").click();
  await page.waitForFunction(() => window.sentAll?.length === 1);
  assert.deepEqual(
    await page.evaluate(() => Object.keys(window.sentAll[0].host).sort()),
    ["address", "name", "port", "user"],
  );
  await page.locator(".sync-option input:checked").waitFor();
  await page.evaluate(() => {
    window.quickOpen = undefined;
    window.copied = "unchanged";
  });
  await nav("主机");
  await nav("设备同步");
  await page.waitForFunction(() => window.quickOpen);
  assert.equal(await page.evaluate(() => window.quickOpen.copied), "unchanged");
  await btn("停止同步").click();
  await page.getByText("配对桌面端", { exact: true }).click();
  await btn("生成密码").click();
  await page.getByText(/Windows · IP 192.0.2.1/).waitFor();
  await page.locator(".sync-option input").waitFor({ timeout: 10000 });
  await page.locator(".sync-option input").check();
  await btn("同步所选主机 · 1").click();
  await page.waitForFunction(() => window.sentProfiles?.length === 1);
  assert.deepEqual(await page.evaluate(() => window.sentProfiles[0].host), {
    name: "本地测试机",
    user: "dev",
    address: "127.0.0.1",
    port: 2202,
  });
  await page.getByText("user@server.invalid:22").waitFor();
  await shot("sync-desktop");
  await btn("停止同步").click();
  await page.locator("[name=personal]").waitFor();
  await nav("主机");
  await checkLanguages(page, shot);
  await page.setViewportSize({ width: 1280, height: 820 });
  await btn("浏览 SFTP").click();
  await page.locator(".file button[title='sample.txt']").waitFor();
  assert.equal(await page.evaluate(() => window.fileHost.proxyType), "socks5");
  assert.equal(await page.evaluate(() => window.fileHost.proxyPort), 1080);
  await page
    .locator(".file button[title='sample.txt']")
    .dragTo(page.locator(".filepanel").last());
  await page.getByText(/上传完成/).waitFor();
  const all = page.getByRole("checkbox", { name: "全选文件" });
  await all.first().check();
  await page.evaluate(() => {
    window.hold = true;
  });
  await btn("上传 · 2").click();
  await page.locator("progress[value='100']").waitFor();
  await btn("暂停").click();
  await btn("继续").waitFor();
  assert.equal(await page.evaluate(() => window.transfers.length), 2);
  await shot("transfer");
  await page.setViewportSize({ width: 800, height: 540 });
  assert.ok(
    await page.evaluate(() =>
      [
        ...document.querySelectorAll("dialog,.files,.filepanel,.transfers"),
      ].every((el) => el.scrollWidth <= el.clientWidth + 2),
    ),
  );
  await page.setViewportSize({ width: 1280, height: 820 });
  await btn("继续").click();
  await page
    .locator(".queue-list strong")
    .filter({ hasText: "already exists" })
    .waitFor();
  await page.locator(".filemessage").filter({ hasText: "1/2" }).waitFor();
  assert.deepEqual(
    await page.evaluate(() => window.transfers.map((x) => x.name)),
    ["sample.txt", "another.txt", "sample.txt"],
  );
  await all.last().check();
  await page.evaluate(() => {
    window.hold = true;
  });
  await btn("下载 · 2").click();
  await btn("暂停").click();
  await btn("取消").click();
  await page
    .locator(".filemessage")
    .filter({ hasText: "传输已取消" })
    .waitFor();
  assert.equal(await page.evaluate(() => window.transfers.length), 4);
  await all.last().check();
  await btn("下载 · 2").click();
  await page.getByText(/下载完成/).waitFor();
  assert.equal(await page.evaluate(() => window.transfers.length), 6);
  assert.equal(await btn("断点续传").count(), 1);
  page.once("dialog", (d) => d.dismiss());
  await btn("断点续传").click();
  assert.equal(await page.evaluate(() => window.transfers.length), 6);
  page.once("dialog", (d) => {
    assert.match(d.message(), /another\.txt/);
    assert.match(d.message(), /45 B \/ 900 B/);
    return d.accept();
  });
  await btn("断点续传").click();
  await page.locator(".filemessage").filter({ hasText: "上传完成" }).waitFor();
  assert.equal(await page.evaluate(() => window.transfers.at(-1).resumeAt), 45);
  assert.equal(
    await page.evaluate(() => window.transfers[0].resumeAt),
    undefined,
  );
  const file = page.locator(".file").filter({ hasText: "readme.md" });
  await file.hover();
  await file.getByRole("button", { name: "编辑文本" }).click();
  assert.equal(
    await page.locator(".fileeditor").inputValue(),
    "Example content",
  );
  await btn("返回").click();
  const peerSelect = page.getByLabel("左侧面板", { exact: true });
  await peerSelect.selectOption({ index: 1 });
  await page.getByTitle("backup.txt").waitFor();
  await page.getByTitle("backup.txt").dragTo(page.locator(".filepanel").last());
  await page.waitForFunction(() => window.peerCopies?.length === 1);
  await page.getByTitle("readme.md").click();
  await page.waitForFunction(() => window.peerCopies?.length === 2);
  assert.deepEqual(
    await page.evaluate(() =>
      window.peerCopies.map(({ toPeer, local, remote, name }) => [
        toPeer,
        local,
        remote,
        name,
      ]),
    ),
    [
      [false, "/srv/backups", "/home/test", "backup.txt"],
      [true, "/srv/backups", "/home/test", "readme.md"],
    ],
  );
  await shot("sftp-peer");
  const endpointColors = await page.evaluate(() => {
    const root = document.documentElement;
    const mode = root.dataset.mode;
    root.dataset.mode = "dark";
    const colors = [
      getComputedStyle(root).color,
      ...Array.from(
        document.querySelectorAll(".file-endpoint"),
        (el) => getComputedStyle(el).color,
      ),
    ];
    if (mode) root.dataset.mode = mode;
    else delete root.dataset.mode;
    return colors;
  });
  assert.equal(endpointColors.length, 3);
  assert.equal(new Set(endpointColors).size, 1);
  await peerSelect.selectOption("");
  await page.getByTitle("sample.txt").waitFor();
  await page.getByLabel("在保险库中保留未完成队列").check();
  await page.evaluate(() => {
    window.hold = true;
  });
  page.once("dialog", (d) => d.accept());
  await btn("上传 · 包含所有子目录").click();
  await btn("暂停").waitFor();
  await btn("取消").click();
  await page
    .locator(".filemessage")
    .filter({ hasText: "传输已取消" })
    .waitFor();
  assert.equal(
    await page.evaluate(
      () => JSON.parse(localStorage.vault).pendingFiles.items[0].name,
    ),
    "data",
  );
  await btn("关闭").click();
  await btn("浏览 SFTP").click();
  page.once("dialog", (d) => d.accept());
  await page
    .locator("button:not(.icon)")
    .filter({ hasText: "断点续传" })
    .first()
    .click();
  await page.locator(".filemessage").filter({ hasText: "上传完成" }).waitFor();
  assert.equal(
    await page.evaluate(() => window.transfers.at(-1).recover),
    true,
  );
  assert.equal(
    await page.evaluate(() => JSON.parse(localStorage.vault).pendingFiles),
    undefined,
  );
  await btn("关闭").click();
  await btn("编辑主机").click();
  assert.equal(await input("address").inputValue(), "127.0.0.1");
  assert.equal(await input("port").inputValue(), "");
  assert.equal(
    await input("group").evaluate((e) => e.selectedOptions[0].textContent),
    "开发环境",
  );
  await input("proxyType").selectOption("direct");
  await btn("保存").click();
  await btn("浏览 SFTP").click();
  await page.locator(".filepanel").first().waitFor();
  assert.equal(await page.evaluate(() => window.fileHost.proxyType), "");
  await btn("关闭").click();
  await btn("编辑主机").click();
  assert.equal(await input("proxyType").inputValue(), "direct");
  await input("proxyType").selectOption("");
  await btn("保存").click();
  await page.locator(".host .plain").click();
  await page.locator(".xterm").waitFor();
  assert.equal(await page.evaluate(() => window.lastSession.host.port), 2202);
  assert.equal(
    await page.evaluate(() => window.lastSession.host.proxyHost),
    "proxy.example.test",
  );
  page.once("dialog", async (d) => {
    assert.match(d.message(), /多行/);
    await d.dismiss();
  });
  await page
    .locator(".xterm-helper-textarea")
    .first()
    .evaluate((el) => {
      const data = new DataTransfer();
      data.setData("text/plain", "test1\ntest2");
      el.dispatchEvent(
        new ClipboardEvent("paste", {
          clipboardData: data,
          cancelable: true,
          bubbles: true,
        }),
      );
    });
  assert.deepEqual(await page.evaluate(() => window.terminalInputs ?? []), []);
  await page.evaluate(() => {
    const chunk = btoa(
      "\r\n\x1b]133;A\x07prompt-one> abcCase CASE Case\r\n" +
        "scroll line\r\n".repeat(110) +
        "last-line",
    );
    window.receive({ session: window.lastSession.session, chunk });
  });
  await page.waitForFunction(() =>
    document.querySelector(".xterm-rows")?.textContent.includes("last-line"),
  );
  await btn("查找").click();
  await btn("上一个提示符").click();
  await page.waitForFunction(() =>
    document.querySelector(".xterm-rows")?.textContent.includes("prompt-one"),
  );
  await btn("下一个提示符").click();
  await page.waitForFunction(() =>
    document.querySelector(".xterm-rows")?.textContent.includes("last-line"),
  );
  await btn("区分大小写").click();
  await btn("全字匹配").click();
  await page.getByPlaceholder("查找终端内容").fill("Case");
  await btn("复制选区").click();
  assert.equal(await page.evaluate(() => window.copied), "Case");
  const surface = page.locator(".xterm-screen").first();
  await page.evaluate(() => {
    window.copied = "unchanged";
  });
  await surface.click({ button: "right" });
  await page.waitForFunction(() => window.copied === "Case");
  assert.deepEqual(await page.evaluate(() => window.terminalInputs ?? []), []);
  await surface.click({ button: "right" });
  await page.waitForFunction(() => window.terminalInputs?.length === 1);
  assert.deepEqual(await page.evaluate(() => window.terminalInputs), ["Case"]);
  await page.evaluate(() => {
    window.copied = "first\nsecond";
  });
  const prompt = page.waitForEvent("dialog");
  const click = surface.click({ button: "right" });
  const dialog = await prompt;
  assert.match(dialog.message(), /多行/);
  await dialog.dismiss();
  await click;
  assert.deepEqual(await page.evaluate(() => window.terminalInputs), ["Case"]);
  await btn("退出查找").click();
  await btn("命令输入").click();
  await page.getByPlaceholder("搜索历史和片段，按 Tab 补全").fill("echo demo");
  await page.getByLabel("将此命令加入本地历史").check();
  await btn("插入").click();
  await btn("命令输入").click();
  await page.getByPlaceholder("搜索历史和片段，按 Tab 补全").fill("ec");
  await page.getByPlaceholder("搜索历史和片段，按 Tab 补全").press("Tab");
  assert.equal(
    await page.getByPlaceholder("搜索历史和片段，按 Tab 补全").inputValue(),
    "echo demo",
  );
  await btn("关闭").click();
  page.once("dialog", (d) => d.accept("archive test"));
  await btn("存档到保险库").click();
  await nav("会话日志");
  await btn("切换书签").click();
  await btn("archive test").click();
  assert.match(await page.locator(".logview").textContent(), /example output/);
  await btn("关闭").click();
  await page.locator(".tab .plain").first().click();
  await btn("分屏").click();
  await page.locator("dialog button").filter({ hasText: "PowerShell" }).click();
  await page.locator(".xterm").nth(1).waitFor();
  const divider = page.getByRole("separator");
  await divider.press("ArrowRight");
  assert.equal(await divider.getAttribute("aria-valuenow"), "55");
  const bar = await divider.boundingBox();
  await page.mouse.move(bar.x + 3, bar.y + 30);
  await page.mouse.down();
  await page.mouse.move(bar.x + 54, bar.y + 30, { steps: 6 });
  await page.mouse.up();
  assert(+(await divider.getAttribute("aria-valuenow")) > 55);
  await btn("聚焦窗格").click();
  assert.equal(await page.locator(".console:visible").count(), 1);
  assert.equal(await page.locator(".xterm").count(), 2);
  await page.keyboard.press("Control+Alt+ArrowLeft");
  await page
    .locator(".console:visible strong")
    .filter({ hasText: "本地测试机" })
    .waitFor();
  await shot("workspace-focus");
  page.once("dialog", (d) => d.accept("日常运维"));
  await btn("保存工作区").click();
  const workspace = await page.evaluate(
    () => JSON.parse(localStorage.vault).workspaces[0],
  );
  assert.equal(workspace.focus, true);
  assert.equal(workspace.selected, 0);
  assert.equal(workspace.ids[1], "local:powershell");
  assert(!JSON.stringify(workspace).includes("proxy.example.test"));
  await page.keyboard.press("Control+Shift+Enter");
  await divider.waitFor();
  assert.deepEqual(
    await page.evaluate(() => [window.startCount, window.stopCount ?? 0]),
    [2, 0],
  );
  await shot("workspace-split");
  await page.keyboard.press("Control+Shift+d");
  await page.locator(".xterm").nth(2).waitFor();
  assert.equal(await page.evaluate(() => window.lastSession.host.startup), "");
  await page.keyboard.press("Control+PageUp");
  await divider.waitFor();
  await page.keyboard.press("Control+PageDown");
  await divider.waitFor({ state: "hidden" });
  page.once("dialog", (d) => d.accept());
  await page.keyboard.press("Control+w");
  await divider.waitFor();
  await nav("工作区");
  await btn("打开").click();
  await page.locator(".xterm").nth(3).waitFor({ state: "attached" });
  assert.equal(await page.locator(".console:visible").count(), 1);
  await btn("显示全部窗格").click();
  assert.equal(
    await page.locator(".divider:visible").getAttribute("aria-valuenow"),
    String(Math.round(workspace.sizes[0] * 50)),
  );
  page.once("dialog", (d) => d.accept());
  await page.keyboard.press("Control+w");
  await divider.waitFor();
  const picker = page.locator(".tabs select[name=language]");
  const terminals = await page.locator(".xterm").elementHandles();
  await picker.selectOption("ar");
  await page.waitForFunction(() => document.dir === "rtl");
  for (const terminal of terminals) {
    assert.ok(
      await terminal.evaluate(
        (e) => e.isConnected && getComputedStyle(e).direction === "ltr",
      ),
    );
  }
  await picker.selectOption("auto");
  await page.waitForFunction(() => document.documentElement.lang === "zh-CN");
  await btn("切换方向").click();
  await nav("命令片段");
  await btn("新建命令片段").click();
  await input("name").fill("检查目录");
  await input("body").fill("ls {{path}}");
  await btn("保存").click();
  await btn("发送到会话").click();
  assert.equal(await input("dest").count(), 2);
  await btn("取消").click();
  await nav("已知主机");
  const known = page.locator(".fingerprints article");
  await known.nth(2).waitFor();
  await page.locator(".revoked").getByText("@revoked").waitFor();
  const filter = page.getByLabel("搜索主机、算法或指纹");
  await page.setViewportSize({ width: 800, height: 540 });
  await shot("fingerprints");
  assert.ok(
    await page.evaluate(() =>
      [
        ...document.querySelectorAll(".fingerprints article,.known-tools"),
      ].every((e) => e.scrollWidth <= e.clientWidth + 2),
    ),
  );
  await filter.fill("ssh-ed25519");
  assert.equal(await known.count(), 2);
  await filter.fill("SHA256:AbC");
  assert.equal(await known.count(), 0);
  await filter.fill("SHA256:aBc");
  await btn("复制指纹").click();
  assert.equal(
    await page.evaluate(() => window.copied),
    "SHA256:aBc" + "A".repeat(40),
  );
  await filter.fill("2222");
  assert.equal(await known.count(), 1);
  await page.setViewportSize({ width: 1280, height: 820 });
  await nav("设备同步");
  await page.locator("[name=personal]").fill("fixture.account");
  await btn("在本机恢复").click();
  await page.waitForFunction(() => window.restoredLogin === "fixture.account");
  await page
    .locator(".personal-sync [role=status]")
    .filter({ hasText: /1/ })
    .waitFor();
  await nav("主机");
  await page.getByText("guest@sync.invalid:2222").waitFor();
  await page.reload();
  await page.getByText("guest@sync.invalid:2222").waitFor();
  for (const title of [
    "工作区",
    "密钥与身份",
    "端口转发",
    "已知主机",
    "连接历史",
    "设置",
  ])
    await nav(title);
  const autoUpdate = page.getByLabel("自动下载并校验新版本");
  await page.getByText("已是最新版本").waitFor();
  assert(await autoUpdate.isChecked());
  await autoUpdate.uncheck();
  await nav("已知主机");
  await nav("设置");
  await page.getByText("已是最新版本").waitFor();
  assert(!(await autoUpdate.isChecked()));
  await autoUpdate.check();
  await btn("检查更新").click();
  await page.getByText("更新已就绪，空闲时自动重启。").waitFor();
  await shot("updates");
  const palettes = JSON.parse(readFileSync("ui/vi/palette-tokens.json"));
  page.once("dialog", (d) => d.accept());
  await btn("启用 Windows Hello 应用锁").click();
  await page.waitForFunction(() => JSON.parse(localStorage.vault).hello);
  await page.reload();
  await btn("使用 Windows Hello 解锁").waitFor();
  assert.equal(await page.locator("nav").count(), 0);
  assert.deepEqual(await page.evaluate(() => window.bootCalls), [
    "startup",
    "language",
    "ready",
  ]);
  await btn("使用 Windows Hello 解锁").click();
  await nav("设置");
  await btn("锁定应用").click();
  await page.keyboard.press("Escape");
  await btn("使用 Windows Hello 解锁").click();
  await btn("停用 Windows Hello 应用锁").click();
  for (let i = 0; i < palettes.length; i++) {
    await page.locator(".palette button").nth(i).click();
    await page.waitForFunction(
      (color) =>
        decodeURIComponent(document.querySelector(".brand .word").src).includes(
          'stroke="' + color + '"',
        ),
      palettes[i].colors.planetOnDark,
    );
    assert.ok(
      await page.evaluate(
        (color) =>
          decodeURIComponent(document.querySelector("#favicon").href).includes(
            'stroke="' + color + '"',
          ) &&
          document.documentElement.style.getPropertyValue("--planetOnLight") ===
            color,
        palettes[i].colors.planetOnLight,
      ),
    );
  }
  await page.locator(".palette button").nth(1).click();
  await btn("切换深色").click();
  await nav("主机");
  await page.setViewportSize({ width: 800, height: 540 });
  await page.waitForTimeout(250);
  await shot("compact");
  assert.ok(
    await page.evaluate(() =>
      [
        ...document.querySelectorAll(
          ".layout,main,.content,.toolbar,.quick,.tabs",
        ),
      ].every((e) => e.scrollWidth <= e.clientWidth + 1),
    ),
  );
  assert.deepEqual(await page.evaluate(() => window.restartRequests), []);
  await page.reload();
  await page.locator(".tabs").waitFor();
  await page.keyboard.press("Control+k");
  await page.locator("dialog[open]").waitFor();
  await page.evaluate(() => {
    window.updateState = { auto: true, stage: "ready", version: "0.0.99" };
  });
  await page.waitForTimeout(4400);
  assert.deepEqual(await page.evaluate(() => window.restartRequests), []);
  await page.keyboard.press("Escape");
  await page.waitForFunction(() => window.restartRequests.length, null, {
    timeout: 8500,
  });
  assert.deepEqual(await page.evaluate(() => window.restartRequests), [
    "0.0.99",
  ]);
  assert.deepEqual(errors, []);
  console.log(
    "UI OK: saved vault, inherited port, tabs, split, snippets, six logo palettes, 800x540",
  );
} finally {
  await browser.close();
  await server.close();
}
