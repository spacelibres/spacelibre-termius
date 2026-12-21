import { readFileSync } from "node:fs";
const read = (path) => readFileSync(path, "utf8");
export const presets = JSON.parse(read("ui/vi/palette-tokens.json"));
export function brand(file, dark, colors = presets[0].colors) {
  return read("ui/vi/" + file + "-primary.svg")
    .replace(
      'stroke="#002044"',
      'stroke="' + (dark ? colors.planetOnDark : colors.planetOnLight) + '"',
    )
    .replaceAll(
      'fill="#007bff"',
      'fill="' + (dark ? colors.primaryOnDark : colors.primaryOnLight) + '"',
    )
    .replaceAll(
      'fill="#002044"',
      'fill="' + (dark ? colors.card : colors.ink) + '"',
    );
}
