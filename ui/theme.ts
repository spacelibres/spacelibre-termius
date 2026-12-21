import { tr } from "./i18n";
import presets from "./vi/palette-tokens.json";
import horizontal from "./vi/horizontal-primary.svg?raw";
import icon from "./vi/icon-primary.svg?raw";
import type { Vault } from "./model";
export const names = () => [
  tr("Electric Orbit"),
  tr("Aurora Transition"),
  tr("Nebula Spectrum"),
  tr("Solar Storm"),
  tr("Deep Space Oasis"),
  tr("Acid Future"),
];
export { presets };
export function mark(index: number, dark: boolean, compact = false) {
  const c = presets[index].colors;
  const svg = (compact ? icon : horizontal)
    .replace(
      'stroke="#002044"',
      'stroke="' + (dark ? c.planetOnDark : c.planetOnLight) + '"',
    )
    .replaceAll(
      'fill="#007bff"',
      'fill="' + (dark ? c.primaryOnDark : c.primaryOnLight) + '"',
    )
    .replaceAll('fill="#002044"', 'fill="' + (dark ? c.card : c.ink) + '"');
  return "data:image/svg+xml;charset=utf-8," + encodeURIComponent(svg);
}
export function theme(v: Vault, favicon?: string) {
  const root = document.documentElement;
  root.dataset.mode = v.dark ? "dark" : "light";
  Object.entries(presets[v.palette].colors).forEach(([k, color]) =>
    root.style.setProperty("--" + k, color),
  );
  document.querySelector<HTMLLinkElement>("#favicon")!.href =
    favicon ?? mark(v.palette, v.dark, true);
}
