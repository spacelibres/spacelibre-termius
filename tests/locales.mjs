import { strict as assert } from "node:assert";
import { readFileSync } from "node:fs";
const json = (p) => JSON.parse(readFileSync(p, "utf8"));
const codes = Object.keys(json("ui/languages.json"));
const english = json("ui/locales/en.json");
assert.equal(codes.length, 23);
assert.equal(
  new Set(codes.map((code) => new Intl.Locale(code).language)).size,
  22,
);
const params = (s) => s.match(/(?<!\{)\{\w+\}(?!\})/g)?.sort() || [];
for (const lang of codes) {
  const dict = json("ui/locales/" + lang + ".json");
  assert.deepEqual(Object.keys(dict).sort(), Object.keys(english).sort(), lang);
  for (const [a, b] of [
    ["Enable Windows Hello lock", "Disable Windows Hello lock"],
    ["Upload", "Download"],
    ["Upload complete", "Download complete"],
    ["Remote path", "Local path"],
    ["Save", "Cancel"],
    ["Local forwarding", "Remote forwarding"],
    ["Keep encrypted password", "Remove saved password"],
    ["Pause", "Resume"],
  ])
    assert.notEqual(dict[a].trim(), dict[b].trim(), lang + " " + a + " / " + b);
  const disable = dict["Disable Windows Hello lock"];
  assert.match(disable, /Windows Hello/, lang);
  if (lang === "fa" || lang === "ru")
    assert.doesNotMatch(disable, /دانلود|скачать/i);
  if (lang === "de") {
    for (const [name, text] of Object.entries(dict)) {
      if (/host|port/i.test(name))
        assert.doesNotMatch(text, /Hafen|Gastgeber/i, name);
    }
  }
  for (const [k, v] of Object.entries(dict)) {
    assert.ok(typeof v === "string" && v.trim().length > 0, lang + " " + k);
    assert.deepEqual(params(k), params(v), lang + " " + k);
    assert.ok(!v.includes("\ufffd"), lang + " " + k);
  }
}
export async function checkLanguages(page, shot) {
  const picker = page.locator(".tabs select[name=language]");
  assert.equal(await picker.locator("option").count(), codes.length + 1);
  const overflow = [];
  async function check(lang, label) {
    const clipped = await page.evaluate(() =>
      [
        ...document.querySelectorAll(
          ".tabs,nav,nav button,.quick,.toolbar,.shells,.body,.content,dialog[open],.settings,.palette,main",
        ),
      ]
        .filter((e) => e.clientWidth && e.scrollWidth > e.clientWidth + 2)
        .map((e) => [e.className || e.tagName, e.scrollWidth - e.clientWidth]),
    );
    if (clipped.length) overflow.push({ lang, label, clipped });
  }
  for (const lang of codes) {
    const dict = json("ui/locales/" + lang + ".json");
    await page.setViewportSize({ width: 1280, height: 820 });
    await picker.selectOption(lang);
    await page.waitForFunction(
      (code) => document.documentElement.lang === code,
      lang,
    );
    assert.equal(
      await page.locator("html").getAttribute("dir"),
      ["fa", "ar", "he"].includes(lang) ? "rtl" : "ltr",
      lang,
    );
    assert.equal(await page.locator("h1").textContent(), dict.Hosts, lang);
    assert.equal(
      await page.locator("nav button").last().getAttribute("title"),
      dict.Settings,
      lang,
    );
    await check(lang, "hosts");
    if (["en", "ar", "de"].includes(lang)) await shot(lang);
    await page.locator(".toolbar button").first().click();
    await page.locator("dialog[open]").waitFor();
    assert.equal(
      await page.locator("dialog h2").innerText(),
      dict["New host"],
      lang,
    );
    assert.equal(
      await page.locator("dialog button[type=submit]").innerText(),
      dict.Save,
      lang,
    );
    await check(lang, "dialog");
    await page.keyboard.press("Escape");
    await page.locator("dialog").waitFor({ state: "detached" });
    await page.locator("nav button").last().click();
    assert.equal(
      await page.locator(".settings select[name=language]").inputValue(),
      lang,
    );
    await check(lang, "settings");
    await page.setViewportSize({ width: 800, height: 540 });
    await check(lang, "compact settings");
    await page.locator("nav button").first().click();
    await check(lang, "compact hosts");
    await page.reload();
    await page.locator("h1").waitFor();
    assert.equal(await page.locator("html").getAttribute("lang"), lang, lang);
    assert.equal(
      await page.locator(".host b").first().textContent(),
      "本地测试机",
    );
  }
  assert.deepEqual(overflow, []);
  await picker.selectOption("auto");
  await page.waitForFunction(() => document.documentElement.lang === "zh-CN");
  console.log(
    "22 offline languages (23 locales), " +
      Object.keys(english).length +
      " strings, RTL, reload and layout OK",
  );
}
