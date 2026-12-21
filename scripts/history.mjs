import { execFileSync } from "node:child_process";
import { strict as assert } from "node:assert";
import { readFileSync } from "node:fs";
const git = (...args) => execFileSync("git", args, { encoding: "utf8" }).trim();
const commits = git("rev-list", "--first-parent", "--reverse", "HEAD").split(
  /\r?\n/,
);
for (const [index, commit] of commits.entries()) {
  const version = "0.0." + (index + 1),
    tag = "v" + version;
  const read = (file) => git("show", commit + ":" + file);
  const pkg = JSON.parse(read("package.json"));
  assert.equal(pkg.version, version, commit);
  const lock = JSON.parse(read("package-lock.json"));
  assert.equal(lock.version, version, commit);
  assert.equal(lock.packages[""].version, version, commit);
  assert.equal(
    read("Cargo.toml").match(/^version = "([^"]+)"$/m)?.[1],
    version,
    commit,
  );
  assert.ok(
    read("Cargo.lock").includes(
      'name = "' + pkg.name + '"\nversion = "' + version + '"',
    ),
    commit,
  );
  if (index >= 16) {
    assert.ok(
      read("web/Cargo.toml").includes('version = "' + version + '"'),
      commit,
    );
    assert.ok(
      read("web/Cargo.lock").includes(
        'name = "spacelibre-web"\nversion = "' + version + '"',
      ),
      commit,
    );
  }
  const entries = Array.from(
    read("CHANGELOG.md").matchAll(
      /^## \[(\d+\.\d+\.\d+)\] - \d{4}-\d\d-\d\d$/gm,
    ),
    (m) => m[1],
  );
  assert.deepEqual(
    entries,
    Array.from({ length: index + 1 }, (_, i) => "0.0." + (index + 1 - i)),
    commit,
  );
  assert.equal(git("cat-file", "-t", tag), "tag", tag);
  assert.equal(git("rev-parse", tag + "^{}"), commit, tag);
}
const current = JSON.parse(
  process.argv.includes("--committed")
    ? git("show", "HEAD:package.json")
    : readFileSync("package.json"),
).version;
const expected =
  "0.0." + (commits.length + Number(process.argv.includes("--pending")));
assert.equal(current, expected);
console.log(
  "Checked " +
    commits.length +
    " commits with annotated tags. Current " +
    current,
);
