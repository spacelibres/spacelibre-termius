import { readFileSync, writeFileSync } from "node:fs";
const read = (p) => readFileSync(p, "utf8");
const pkg = JSON.parse(read("package.json"));
const lock = JSON.parse(read("package-lock.json"));
const manifest = read("Cargo.toml");
const web = read("web/Cargo.toml");
const old = pkg.version;
const next = "0.0." + (Number(old.split(".")[2]) + 1);
const bump = process.argv.includes("--bump");
const version = bump ? next : old;
const heading = "## [" + version + "] - ";
if (
  !/^0\.0\.\d+$/.test(old) ||
  lock.version !== old ||
  lock.packages[""].version !== old ||
  !web.includes('version = "' + old + '"') ||
  !manifest.includes('version = "' + old + '"') ||
  !read("CHANGELOG.md")
    .split("\n")
    .find((l) => l.startsWith("## "))
    ?.startsWith(heading)
)
  throw Error("核对版本或先补齐 CHANGELOG.md " + version);
if (bump) {
  writeFileSync(
    "web/Cargo.toml",
    web.replace('version = "' + old + '"', 'version = "' + next + '"'),
  );
  pkg.version = lock.version = lock.packages[""].version = next;
  writeFileSync("package.json", JSON.stringify(pkg, null, 2) + "\n");
  writeFileSync("package-lock.json", JSON.stringify(lock, null, 2) + "\n");
  writeFileSync(
    "Cargo.toml",
    manifest.replace('version = "' + old + '"', 'version = "' + next + '"'),
  );
} else if (
  !read("web/Cargo.lock").includes(
    'name = "spacelibre-web"\nversion = "' + version + '"',
  ) ||
  !read("Cargo.lock").includes(
    'name = "' + pkg.name + '"\nversion = "' + version + '"',
  )
)
  throw Error("Cargo.lock 未同步");
console.log(version);
