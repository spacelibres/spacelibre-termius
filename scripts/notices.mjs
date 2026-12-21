import { execFileSync } from "node:child_process";
import {
  readFileSync,
  writeFileSync,
  readdirSync,
  mkdirSync,
  statSync,
} from "node:fs";
import { dirname, join } from "node:path";
execFileSync(process.execPath, ["scripts/docs.mjs", "--package"], { stdio: "inherit" });
const host =
  process.env.RUST_TARGET ||
  execFileSync("rustc", ["-vV"], { encoding: "utf8" })
    .match(/^host: (.+)$/m)[1]
    .trim();
const packages = new Map();
for (const [manifest, target] of [
  ["Cargo.toml", host],
  ["web/Cargo.toml", host],
  ["web/Cargo.toml", "wasm32-unknown-unknown"],
]) {
  const metadata = JSON.parse(
    execFileSync(
      "cargo",
      [
        "metadata",
        "--format-version",
        "1",
        "--locked",
        "--manifest-path",
        manifest,
        "--filter-platform",
        target,
      ],
      { maxBuffer: 16 * 1024 * 1024 },
    ),
  );
  for (const pkg of metadata.packages)
    if (pkg.source) packages.set(pkg.id, pkg);
}
const index = [];
const texts = new Map();
function add(pkg, dir, url) {
  const ids = [];
  const files = readdirSync(dir).filter((n) =>
    /^(license|licence|copyright|notice|copying|unlicense)([-.].*)?$/i.test(n),
  );
  if (!files.length && pkg.name.startsWith("@xterm/"))
    files.push("../xterm/LICENSE");
  for (const name of files) {
    const path = join(dir, name);
    if (!statSync(path).isFile()) continue;
    const body = readFileSync(path, "utf8").trim().replaceAll("\r\n", "\n");
    if (!texts.has(body)) texts.set(body, texts.size + 1);
    ids.push("[" + texts.get(body) + "]");
  }
  index.push(
    [pkg.name, pkg.version, pkg.license || "", ids.join(" "), url].join("  "),
  );
}
for (const pkg of packages.values())
  add(
    pkg,
    dirname(pkg.manifest_path),
    "https://crates.io/crates/" + pkg.name + "/" + pkg.version,
  );
for (const name of Object.keys(
  JSON.parse(readFileSync("package.json")).dependencies,
)) {
  const dir = join("node_modules", name);
  add(
    JSON.parse(readFileSync(join(dir, "package.json"))),
    dir,
    "https://www.npmjs.com/package/" + name,
  );
}
mkdirSync("output", { recursive: true });
writeFileSync(
  "output/THIRD-PARTY-NOTICES.txt",
  [
    "spacelibre visual identity 1.5.34 — https://github.com/spacelibres/vi",
    "Dependency inventory including build and test tools. License files from the corresponding packages follow.",
    ...index.sort(),
    ...Array.from(texts, ([text, id]) => "\n[" + id + "]\n" + text),
  ].join("\n"),
);
