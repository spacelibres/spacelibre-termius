// Run the real hooks in a disposable repository. Never change the user's index.
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import {
  copyFileSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  writeFileSync,
  rmSync,
  readdirSync,
  existsSync,
} from "node:fs";
import { dirname, join } from "node:path";
import { tmpdir } from "node:os";

const dir = mkdtempSync(join(tmpdir(), "spacelibre-docs-"));
const env = { ...process.env };
for (const key of Object.keys(env)) if (key.startsWith("GIT_")) delete env[key];
const options = { cwd: dir, encoding: "utf8", env, windowsHide: true };
const git = (...args) => execFileSync("git", args, options).trim();
const node = (...args) => execFileSync(process.execPath, args, options);
const read = (path) =>
  readFileSync(join(dir, path), "utf8").replaceAll("\r\n", "\n");
const write = (path, text) => writeFileSync(join(dir, path), text);
const rejected = (pattern) => {
  const result = spawnSync(
    "git",
    ["commit", "-qm", "invalid fixture"],
    options,
  );
  assert.notEqual(result.status, 0, "A bad commit passed the hook");
  assert.match(result.stderr + result.stdout, pattern);
};
try {
  const files = execFileSync(
    "git",
    ["ls-files", "--cached", "--others", "--exclude-standard", "-z"],
    { encoding: "utf8" },
  ).split("\0");
  for (const file of files) {
    if (!file || !existsSync(file)) continue;
    const dest = join(dir, file);
    mkdirSync(dirname(dest), { recursive: true });
    copyFileSync(file, dest);
  }
  // Checking out a tag event by ref can write the peeled commit over the tag.
  for (const workflow of ["docs", "desktop", "update"]) {
    const source = read(".github/workflows/" + workflow + ".yml");
    const job = source.split("node scripts/history.mjs --committed")[0];
    assert(job.length < source.length, workflow + " must check annotated tags");
    const checkout = job
      .split("uses: actions/checkout@")
      .at(-1)
      .split(/\n      - /)[0];
    assert.match(checkout, /^ +fetch-depth: 0$/m);
    assert.match(
      checkout,
      /ref: \$\{\{ (?:github\.event\.pull_request\.head\.sha \|\| )?github\.sha \}\}/,
    );
  }
  git("init", "--quiet");
  git("config", "user.name", "Documentation test");
  git("config", "user.email", "test@example.invalid");
  git("config", "commit.gpgsign", "false");
  git("config", "core.autocrlf", "false");
  git("add", "-A");
  git("commit", "-qm", "baseline fixture");
  node("scripts/install-hooks.mjs");
  assert.equal(
    git("config", "--local", "--get", "core.hooksPath"),
    ".githooks",
  );
  node("scripts/docs.mjs", "--package");
  const pkg = JSON.parse(read("package.json"));
  const v = pkg.version;
  assert(read("output/manual/README.md").includes("](web.md#移动客户端)"));
  assert(
    read("output/manual/features.md").includes("/blob/v" + v + "/src/main.rs"),
  );
  for (const name of ["README", "CHANGELOG", "features", "web"]) {
    const manual = read("output/manual/" + name + ".md");
    assert(manual.includes("## 简体中文\n"));
    assert(manual.includes("](" + name + ".md#简体中文)"));
  }
  node("scripts/docs.mjs", "--wiki");
  const pages = readdirSync(join(dir, "output/wiki-pages"));
  assert.equal(pages.length, 24);
  for (const page of pages) {
    const body = read("output/wiki-pages/" + page);
    for (const [, slug] of body.matchAll(
      /github\.com\/spacelibres\/spacelibre-termius\/wiki\/([^)\s#]+)/g,
    )) {
      assert(
        pages.includes(slug + ".md"),
        page + " links to missing page " + slug,
      );
    }
    if (!page.startsWith("_")) {
      const other = page.endsWith("-zh-CN.md")
        ? page.slice(0, -9)
        : page.slice(0, -3) + "-zh-CN";
      assert(
        body.includes("/wiki/" + other + ")"),
        page + " must link to its translation",
      );
    }
  }
  const next = "0.0." + (Number(v.split(".")[2]) + 1);
  const previous = read("CHANGELOG.md");
  const heading = "## [" + next + "] - 2026-12-21\n\n- 增加网关命令示例。\n\n";
  const log = (description) =>
    previous.replace(/^## /m, heading + description + "## ");
  write("CHANGELOG.md", log(""));
  const zhLog = read("CHANGELOG.zh-CN.md").replace(
    /^## /m,
    heading + "### 验证\n\n- 核对了命令输出。\n\n## ",
  );
  write("CHANGELOG.zh-CN.md", zhLog);
  node("scripts/version.mjs", "--bump");
  for (const p of ["Cargo.lock", "web/Cargo.lock"]) {
    write(
      p,
      read(p).replaceAll('version = "' + v + '"', 'version = "' + next + '"'),
    );
  }
  write("web/src/main.rs", read("web/src/main.rs") + "\n// changed\n");
  git("add", "-A");
  rejected(/速查与源码不一致/);
  node("scripts/docs.mjs", "--write");
  git("add", "docs/reference.md", "docs/reference.zh-CN.md");
  rejected(/验证结果/);
  const valid = log("### Verification\n\n- Compared command output.\n\n");
  write("CHANGELOG.md", valid);
  git("add", "CHANGELOG.md");
  const web = read("docs/web.md");
  write("docs/web.md", web + "\n补充使用方法与权限说明。\n");
  rejected(/web\/src\/main.rs.*docs\/web.md/); // unstaged
  write("docs/web.md", web + "\n<!-- formatting only -->\n");
  git("add", "docs/web.md");
  rejected(/缺少与代码变更对应的说明/);
  write("docs/web.md", web + "\n[说明](missing.md)\n");
  git("add", "docs/web.md");
  rejected(/链接目标不存在/);
  write("docs/web.md", web + "\n[说明](web.md#不存在)\n");
  git("add", "docs/web.md");
  rejected(/标题链接不存在/);
  write(
    "docs/web.md",
    web + "\n执行 spacelibre-gateway missing-op 进行测试。\n",
  );
  git("add", "docs/web.md");
  rejected(/网关命令不存在/);
  write("docs/web.md", web + "\n补充使用方法与权限说明。\n");
  git("add", "docs/web.md");
  rejected(/请同步中英文文档/);
  const zhWeb = read("docs/web.zh-CN.md");
  write("docs/web.zh-CN.md", zhWeb.replace("](web.md)", "](README.md)"));
  git("add", "docs/web.zh-CN.md");
  rejected(/缺少语言切换链接/);
  write("docs/web.zh-CN.md", zhWeb + "\n补充使用方法与权限说明。\n");
  git("add", "docs/web.zh-CN.md");
  write("CHANGELOG.zh-CN.md", zhLog.replace("2026-12-21", "2026-12-20"));
  git("add", "CHANGELOG.zh-CN.md");
  rejected(/版本、日期/);
  write("CHANGELOG.zh-CN.md", zhLog);
  git("add", "CHANGELOG.zh-CN.md");
  write("CHANGELOG.md", valid.replace("## [" + v + "]", "## [0.0.0]"));
  git("add", "CHANGELOG.md");
  rejected(/原有记录/);
  write("CHANGELOG.md", valid);
  git("add", "CHANGELOG.md");
  const backup = [
    "package.json",
    "package-lock.json",
    "Cargo.toml",
    "web/Cargo.toml",
    "Cargo.lock",
    "web/Cargo.lock",
    "CHANGELOG.md",
    "CHANGELOG.zh-CN.md",
    "docs/reference.md",
    "docs/reference.zh-CN.md",
  ];
  const saved = backup.map(read);
  const jump = "0.0." + (Number(v.split(".")[2]) + 2);
  for (const [i, path] of backup.entries())
    write(path, saved[i].replaceAll(next, jump));
  git("add", "-A");
  rejected(/恰好/);
  for (const [i, path] of backup.entries()) write(path, saved[i]);
  git("add", "-A");
  // The working copy is intentionally stale. The staged documents are correct.
  write("docs/web.md", web);
  write("scripts/docs.mjs", 'throw Error("unstaged validator");');
  git("commit", "-qm", "valid fixture");
  assert(git("show", "HEAD:docs/web.md").includes("补充使用方法"));
  console.log(
    "Git hook verified. Staged docs, history, versions, links, CLI and bundled guides OK.",
  );
} finally {
  rmSync(dir, { recursive: true, force: true });
}
