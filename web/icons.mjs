import { writeFileSync, readFileSync } from "node:fs";
import { Resvg } from "@resvg/resvg-js";
const presets = JSON.parse(readFileSync("ui/vi/palette-tokens.json"));
const master = readFileSync("ui/vi/icon-primary.svg", "utf8");
function mark(colors, dark) {
  return master
    .replace(
      'stroke="#002044"',
      'stroke="' + (dark ? colors.planetOnDark : colors.planetOnLight) + '"',
    )
    .replaceAll(
      'fill="#007bff"',
      'fill="' + (dark ? colors.primaryOnDark : colors.primaryOnLight) + '"',
    );
}
presets.forEach(({ colors }, i) => {
  for (const dark of [false, true]) {
    const image = new Resvg(mark(colors, dark), {
      fitTo: { mode: "width", value: 64 },
      background: dark ? colors.deep : colors.card,
    });
    writeFileSync(
      "web/dist/icon-" + i + "-" + (dark ? "dark" : "light") + ".png",
      image.render().asPng(),
    );
  }
});
const { colors } = presets[0];
const svg = mark(colors, false);
const icons = [192, 512].map((width) => {
  const src = "/app-" + width + ".png";
  writeFileSync(
    "web/dist" + src,
    new Resvg(svg, {
      fitTo: { mode: "width", value: width },
      background: colors.card,
    })
      .render()
      .asPng(),
  );
  return { src, sizes: width + "x" + width, type: "image/png" };
});
writeFileSync(
  "web/dist/app.webmanifest",
  JSON.stringify({
    name: "spacelibre SSH Web",
    short_name: "spacelibre SSH",
    id: "/",
    start_url: "/",
    display: "standalone",
    theme_color: colors.deep,
    background_color: colors.surface,
    icons,
  }),
);
