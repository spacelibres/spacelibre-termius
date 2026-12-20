import languages from "./languages.json";
import type english from "./locales/en.json";
export { languages };
export type Locale = keyof typeof languages;
export type Preference = Locale | "auto";
type Key = keyof typeof english;
const dictionaries = import.meta.glob<Record<string, string>>(
  "./locales/*.json",
  { import: "default" },
);
function resolve(tag: string): Locale | undefined {
  const name = tag.toLowerCase().replaceAll("_", "-");
  const code = name.split("-")[0];
  if (code === "zh")
    return /-(tw|hk|mo|hant)(-|$)/.test(name) ? "zh-TW" : "zh-CN";
  if (code === "iw") return "he";
  if (code === "in") return "id";
  if (Object.hasOwn(languages, code)) return code as Locale;
}
let locale: Locale = "en";
let messages: Record<string, string> = {};
let generation = 0;
export function currentLocale() {
  return locale;
}
export async function setLanguage(pref: Preference) {
  const id = ++generation;
  const next =
    resolve(pref) ||
    navigator.languages.map(resolve).find(Boolean) ||
    resolve(navigator.language) ||
    "en";
  const dict = await dictionaries["./locales/" + next + ".json"]();
  if (id !== generation) return;
  locale = next;
  messages = dict;
  const root = document.documentElement;
  root.lang = locale;
  root.dir = ["ar", "he", "fa"].includes(locale) ? "rtl" : "ltr";
  return locale;
}
export function tr(key: Key): string {
  return messages[key] ?? key;
}
export function format(
  key: Key,
  values: Record<string, string | number>,
): string {
  return tr(key).replace(/\{(\w+)\}/g, (_, k) => {
    const value = values[k];
    const text =
      typeof value === "number" ? value.toLocaleString(locale) : value;
    return document.documentElement.dir === "rtl"
      ? "\u2068" + text + "\u2069"
      : text;
  });
}
