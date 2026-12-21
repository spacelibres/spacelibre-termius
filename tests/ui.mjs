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
page.setDefaultTimeout(4000);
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
        if (op === "start") {
          window.lastSession = payload;
          queueMicrotask(() =>
            window.receive({
              session: payload.session,
              chunk: btoa("example output"),
            }),
          );
        }
        let result =
          op === "load"
            ? JSON.parse(localStorage.vault || "null")
            : op === "known"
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
        if (op === "locked") result = window.locked;
        if (op === "language")
          result = JSON.parse(localStorage.vault || "{}").language || "auto";
        if (op === "files") {
          if (payload.action === "local")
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
  await btn("新建分组").click();
  await input("name").fill("开发环境");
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
  await checkLanguages(page, shot);
  await page.setViewportSize({ width: 1280, height: 820 });
  await btn("浏览 SFTP").click();
  await page.locator(".file button[title='sample.txt']").click();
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
  await btn("关闭").click();
  await btn("编辑主机").click();
  assert.equal(await input("address").inputValue(), "127.0.0.1");
  await btn("取消").click();
  await page.locator(".host .plain").click();
  await page.locator(".xterm").waitFor();
  assert.equal(await page.evaluate(() => window.lastSession.host.port), 2202);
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
            color,
          ),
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
