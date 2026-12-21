import "../mobile/prepare.mjs";
import { readFileSync, mkdirSync } from "node:fs";
import assert from "node:assert/strict";
import { chromium } from "playwright";
const languages = JSON.parse(readFileSync("mobile/messages.json"));
const html = readFileSync("output/mobile/start.html", "utf8");
const browser = await chromium.launch({
  channel: process.env.BROWSER_CHANNEL || "chrome",
});
try {
  mkdirSync("output/playwright", { recursive: true });
  for (const [locale, [title]] of Object.entries(languages)) {
    const page = await browser.newPage({
      locale,
      viewport: { width: 360, height: 720 },
      isMobile: true,
      hasTouch: true,
      colorScheme: locale === "ar" ? "dark" : "light",
    });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.setContent(html);
    assert.equal(await page.locator("label").textContent(), title);
    assert.ok(
      await page.evaluate(
        () =>
          document.documentElement.scrollWidth <= innerWidth &&
          document.querySelector("img").naturalWidth > 0,
      ),
    );
    if (["zh-CN", "ar"].includes(locale))
      await page.screenshot({
        path: "output/playwright/launcher-" + locale + ".png",
      });
    if (locale === "en") {
      const field = page.locator("input"),
        go = page.locator("button");
      assert.equal(await field.inputValue(), "https://termius.spacelibre.cn");
      for (const bad of [
        "http://ssh.test",
        "https://a@ssh.test",
        "https://ssh.test/a",
        "https://ssh.test?token=1",
        "https://ssh.test#1",
        "https://ssh.test:65536",
        "javascript:alert(1)",
        "https://0177.1",
        "https://ssh.test\\@evil.test",
        "https://.test",
        "https://ssh.test:0",
        "file:///data",
      ]) {
        await field.fill(bad);
        await go.tap();
        assert.equal(await field.getAttribute("aria-invalid"), "true", bad);
      }
      await page.setViewportSize({ width: 600, height: 310 });
      const url = "https://ssh.test:8443/";
      await page.route("**/*", (route) =>
        route.fulfill({ contentType: "text/plain", body: "gateway" }),
      );
      await field.fill(url);
      await go.tap();
      await page.waitForURL(url, { timeout: 4000 });
    }
    assert.deepEqual(errors, []);
    await page.close();
  }
  console.log(
    "Mobile launcher passed for every locale, HTTPS validation and touch navigation.",
  );
} finally {
  await browser.close();
}
