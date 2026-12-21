import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import assert from "node:assert/strict";
import { Resvg } from "@resvg/resvg-js";
const read = (path) => readFileSync(path, "utf8");
const json = (path) => JSON.parse(read(path));
const out = "output/mobile/";
mkdirSync(out, { recursive: true });
const { version } = json("package.json");
import { brand, presets } from "../scripts/brand.mjs";
const { colors } = presets[0];
const colorsCSS = Object.entries(colors)
  .map(([key, value]) => "--" + key + ":" + value + ";")
  .join("");
const logo = (dark) =>
  "data:image/svg+xml;base64," +
  Buffer.from(brand("horizontal", dark)).toString("base64");
const messages = json("mobile/messages.json");
assert.deepEqual(Object.keys(messages), Object.keys(json("ui/languages.json")));
for (const [lang, strings] of Object.entries(messages)) {
  const dict = json("ui/locales/" + lang + ".json");
  strings.push(dict.Connect, dict.Retry);
  assert.ok(
    strings.length === 4 && strings.every((x) => x && !x.includes("<")),
  );
}
writeFileSync(
  out + "start.html",
  read("mobile/launcher.html")
    .replace("LOGO_DARK", logo(true))
    .replace("LOGO_LIGHT", logo(false))
    .replace("/* PALETTE */", colorsCSS)
    .replace("LOCALE_MESSAGES", JSON.stringify(messages))
    .replace("VERSION_NUMBER", version),
);
for (const width of [120, 180, 192]) {
  writeFileSync(
    out + "icon" + width + ".png",
    new Resvg(brand("icon", false), {
      fitTo: { mode: "width", value: width },
      background: colors.card,
    })
      .render()
      .asPng(),
  );
}
console.log(
  "Mobile resources",
  version,
  Object.keys(messages).length,
  "locales",
);
