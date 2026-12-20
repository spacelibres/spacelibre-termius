import { writeFileSync, readFileSync } from "node:fs";
import { Resvg } from "@resvg/resvg-js";
const { colors } = JSON.parse(readFileSync("ui/vi/palette-tokens.json"))[0];
const svg = readFileSync("ui/vi/icon-primary.svg", "utf8")
  .replace('stroke="#002044"', 'stroke="' + colors.planetOnLight + '"')
  .replaceAll('fill="#007bff"', 'fill="' + colors.primaryOnLight + '"');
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
