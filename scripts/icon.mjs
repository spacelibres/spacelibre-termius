import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { Resvg } from "@resvg/resvg-js";
import pngToIco from "png-to-ico";
const [blue] = JSON.parse(readFileSync("ui/vi/palette-tokens.json"));
const svg = readFileSync("ui/vi/icon-primary.svg", "utf8")
  .replace('stroke="#002044"', 'stroke="' + blue.colors.planetOnLight + '"')
  .replace('fill="#007bff"', 'fill="' + blue.colors.primaryOnLight + '"');
mkdirSync("dist", { recursive: true });
const frames = [16, 24, 32, 48, 64, 128, 256].map((value) =>
  new Resvg(svg, { fitTo: { mode: "width", value } }).render(),
);
writeFileSync("dist/app.png", frames[5].asPng());
writeFileSync("dist/app.ico", await pngToIco(frames.map((x) => x.asPng())));
writeFileSync("dist/icon.rgba", frames[4].pixels);
