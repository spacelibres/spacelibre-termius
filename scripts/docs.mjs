// The hook validates a Git tree, never an approximation made from unstaged files.
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync, existsSync, mkdirSync } from "node:fs";
import { posix } from "node:path";
import assert from "node:assert/strict";

const baseline = "997d8fb8fa457d12ef694b241075d9c68aeace69"; // last commit before the policy
const reference = "docs/reference.md";
const guide = "docs/maintenance.md";
const root = "README.md";
const changelog = "CHANGELOG.md";
const git = (...args) =>
  execFileSync("git", args, {
    encoding: "utf8",
    maxBuffer: 32 * 1024 * 1024,
  }).trimEnd();
const lines = (s) => s.split(/\r?\n/);
const normalize = (s) => s.replaceAll("\r\n", "\n");
const code = (s) => "\x60" + s + "\x60";
const required = (tree, p) => {
  assert(tree.has(p), "缺少文件 " + p);
  return tree.get(p);
};
const field = (s, re, label) => {
  const match = s.match(re);
  assert(match, "无法提取 " + label + "，请同步检查规则");
  return match[1];
};
function workingTree() {
  const tree = new Map();
  for (const p of git(
    "ls-files",
    "--cached",
    "--others",
    "--exclude-standard",
    "-z",
  ).split("\0")) {
    if (p && existsSync(p)) tree.set(p, normalize(readFileSync(p, "utf8")));
  }
  return tree;
}

// A single batch keeps pre-commit fast even on Windows. Parse lengths as bytes.
function snapshot(rev) {
  const files = git("ls-tree", "-rz", rev)
    .split("\0")
    .filter(Boolean)
    .map((line) => {
      const tab = line.indexOf("\t");
      const [mode, type, id] = line.slice(0, tab).split(" ");
      assert(
        type === "blob" && mode !== "120000",
        "不支持未审查的子模块或符号链接 " + line.slice(tab + 1),
      );
      return [line.slice(tab + 1), id];
    });
  const buf = execFileSync("git", ["cat-file", "--batch"], {
    input: files.map(([, id]) => id + "\n").join(""),
    maxBuffer: 64 * 1024 * 1024,
  });
  const tree = new Map();
  let start = 0;
  for (const [p, id] of files) {
    const eol = buf.indexOf(10, start);
    const [key, type, size] = buf.toString("ascii", start, eol).split(" ");
    assert(
      key === id && type === "blob" && Number.isSafeInteger(+size),
      "读取 Git 对象失败 " + p,
    );
    start = eol + 1;
    tree.set(p, normalize(buf.toString("utf8", start, start + Number(size))));
    start += Number(size) + 1;
  }
  return tree;
}

const mappings = [
  [
    /^(updates\/|src\/activate\.rs|ui\/updates\.tsx|scripts\/(build-updates|publish-update|release-update|update-artifact|update-key)\.|tests\/update-channel\.|\.github\/workflows\/update\.)/,
    ["docs/updates.md"],
  ],
  [
    /^(scripts\/(windows-sign|installer|check-runtime)\.|tests\/windows-signing\.|packaging\/windows\.)/,
    ["docs/windows-signing.md", root],
  ],
  [/^(mobile\/|tests\/mobile)/, ["docs/web.md", "docs/features.md"]],
  [/^(web\/|tests\/web\.)/, ["docs/web.md"]],
  [
    /^(src\/|ui\/|build\.rs|index\.html|vite\.config\.ts|tsconfig\.json|scripts\/(brand|icon)\.)/,
    ["docs/features.md", root],
  ],
  [
    /^(\.githooks\/|\.github\/workflows\/docs\.|scripts\/(docs|history|version|verify|install-hooks)\.|tests\/docs\.)/,
    [guide, "AGENTS.md"],
  ],
  [
    /^(packaging\/|\.github\/|\.cargo\/|scripts\/|package(-lock)?\.json|Cargo\.)/,
    [root, guide],
  ],
  [/^tests\//, ["docs/features.md", root]],
];
function affected(p) {
  return mappings.find(([pattern]) => pattern.test(p))?.[1] ?? [root, guide];
}

function versionOf(tree) {
  const pkg = JSON.parse(required(tree, "package.json"));
  const v = pkg.version;
  assert(/^0\.0\.(0|[1-9]\d*)$/.test(v), "版本必须为 0.0.N");
  const lock = JSON.parse(required(tree, "package-lock.json"));
  assert(
    lock.version === v && lock.packages[""].version === v,
    "package-lock.json 版本不一致",
  );
  for (const dir of ["", "web/"]) {
    const manifest = required(tree, dir + "Cargo.toml");
    const name = field(manifest, /^name = "([^"]+)"/m, "Cargo package");
    assert.equal(
      field(manifest, /^version = "([^"]+)"/m, "Cargo version"),
      v,
      dir + "Cargo.toml 版本不一致",
    );
    assert(
      required(tree, dir + "Cargo.lock").includes(
        'name = "' + name + '"\nversion = "' + v + '"',
      ),
      dir + "Cargo.lock 版本不一致",
    );
  }
  return v;
}
function render(tree) {
  const read = (p) => required(tree, p);
  const pkg = JSON.parse(read("package.json"));
  const gateway = read("web/src/main.rs");
  const usage = field(gateway, /const USAGE: &str = "([^"]+)";/, "网关帮助");
  const routes = Array.from(
    gateway.matchAll(/\.route\(\s*"([^"]+)",\s*(\w+)\(([\w:]+)\)/g),
  );
  assert(
    routes.length > 0 && routes.length === gateway.match(/\.route\(/g)?.length,
    "请更新 HTTP 路由解析",
  );
  const locales = Object.keys(JSON.parse(read("ui/languages.json")));
  const colors = JSON.parse(read("ui/vi/palette-tokens.json"));
  const targets = Object.keys(JSON.parse(read("updates/files.json")));
  const legacy = Object.keys(JSON.parse(read("updates/windows-legacy.json")));
  const minutes = field(
    read("updates/mod.rs"),
    /const INTERVAL: u64 = (\d+) \* 60;/,
    "更新时间",
  );
  const configs = new Set();
  for (const [p, source] of tree) {
    if (!/^web\/src\/.*\.rs$/.test(p)) continue;
    const production = source.split("#[cfg(test)]")[0];
    for (const [, name] of production.matchAll(
      /"((?:SPACELIBRE|VANTA|STRIPE|DIGITALOCEAN|OPENAI)_[A-Z0-9_]+)"/g,
    ))
      configs.add(name);
  }
  return [
    "# 代码与命令速查",
    "",
    "源码版本 " +
      code(pkg.version) +
      "。此页由 " +
      code("npm run docs:sync") +
      " 生成。正式下载版本以 [GitHub Releases](https://github.com/spacelibres/spacelibre-termius/releases/latest) 为准。",
    "",
    "## 桌面端与更新",
    "",
    "- " +
      new Set(locales.map((tag) => tag.split("-")[0])).size +
      " 种语言，" +
      locales.length +
      " 个本地化选项，" +
      colors.length +
      " 套配色。",
    "- 语言代码为 " + locales.map(code).join("、") + "。",
    "- [更新通道](updates.md)支持 " +
      targets.map(code).join("、") +
      "，后台检查间隔约 " +
      minutes +
      " 分钟。",
    "- Windows 迁移工具识别的旧版本为 " +
      legacy.map(code).join("、") +
      "。发布前请检查[签名要求](windows-signing.md)。",
    "",
    "## 网关命令",
    "",
    "下列内容与 " +
      code("spacelibre-gateway --help") +
      " 一致。省略命令会启动交互菜单。" +
      code("DIR") +
      " 表示网关私有目录。操作步骤和权限边界见[网关指南](web.md)。",
    "",
    "\x60\x60\x60text",
    usage,
    "\x60\x60\x60",
    "",
    "## 网关路由",
    "",
    "来自 " +
      code("web/src/main.rs") +
      " 的显式路由。静态资源由默认处理函数提供。",
    "",
    "| HTTP 方法 | 路径 | Rust 处理函数 |",
    "| --- | --- | --- |",
    ...routes.map(
      ([, path, method, fn]) =>
        "| " +
        method.toUpperCase() +
        " | " +
        code(path) +
        " | " +
        code(fn) +
        " |",
    ),
    "",
    "## 网关服务配置",
    "",
    "以下变量按功能分别配置。仅列出名称，敏感值由部署环境提供。用途见[网关指南](web.md)。",
    "",
    ...[...configs].sort().map((name) => "- " + code(name)),
    "",
    "## npm 脚本",
    "",
    "以下命令来自 " +
      code("package.json") +
      "。执行前阅读[提交和验证规则](maintenance.md)。",
    "",
    "| 命令 | 执行内容 |",
    "| --- | --- |",
    ...Object.entries(pkg.scripts).map(
      ([name, body]) =>
        "| " +
        code("npm run " + name) +
        " | " +
        code(body.replaceAll("|", "\\|")) +
        " |",
    ),
    "",
  ].join("\n");
}

function checkLinks(tree, p, text) {
  const body = text.replace(/^\x60{3}[^\n]*\n[\s\S]*?^\x60{3}\s*$/gm, "");
  for (const [, href] of body.matchAll(/\[[^\]\n]*\]\(([^)\s]+)\)/g)) {
    const internal = href.replace(
      /^https:\/\/github\.com\/spacelibres\/spacelibre-termius\/blob\/main\//,
      "/",
    );
    if (/^[a-z]+:/i.test(internal)) continue;
    const [name, anchor] = decodeURIComponent(internal).split("#");
    const file = !name
      ? p
      : name.startsWith("/")
        ? name.slice(1)
        : posix.join(posix.dirname(p), name);
    assert(tree.has(file), p + " 链接目标不存在 " + href);
    if (anchor && file.endsWith(".md")) {
      const headings = Array.from(
        tree.get(file).matchAll(/^#{1,6}\s+(.+)$/gm),
        (m) =>
          m[1]
            .toLowerCase()
            .replace(/[^\p{L}\p{N}\s_-]/gu, "")
            .trim()
            .replace(/\s/g, "-"),
      );
      assert(headings.includes(anchor), p + " 标题链接不存在 " + href);
    }
  }
}
const documents = [
  root,
  "AGENTS.md",
  guide,
  "docs/features.md",
  "docs/web.md",
  "docs/updates.md",
  "docs/windows-signing.md",
  reference,
  changelog,
];
function validate(tree, currentRules = true) {
  const version = versionOf(tree);
  for (const p of documents) assert(required(tree, p).trim(), "文档为空 " + p);
  const history = required(tree, changelog);
  const top = field(history, /^## (.+)$/m, "Changelog 首条");
  assert(top.startsWith("[" + version + "] - "), "CHANGELOG.md 首条版本不匹配");
  const date = top.slice(version.length + 5);
  assert(
    /^\d{4}-\d\d-\d\d$/.test(date) &&
      new Date(date).toISOString().slice(0, 10) === date,
    "CHANGELOG 日期无效",
  );
  // Generator formats evolve. Don't reinterpret a previous generator's output
  // with a different template, or run historical code on the signing host.
  if (!currentRules) {
    assert(
      tree.get(reference).includes("源码版本 " + code(version)),
      "旧速查版本不匹配",
    );
    return version;
  }
  const generated = render(tree);
  assert(
    tree.get(reference) === generated,
    "命令速查与源码不一致。执行 npm run docs:sync 并暂存 " + reference,
  );
  for (const [p, body] of tree)
    if (p.endsWith(".md")) checkLinks(tree, p, body);
  const web = tree.get("docs/web.md");
  const results = generated.match(/(\d+) 种语言，(\d+) 个本地化选项/);
  for (const doc of [root, "docs/features.md", "docs/web.md"]) {
    const body = tree.get(doc);
    assert(
      body.includes(results[1] + " 种语言") &&
        body.includes(results[2] + " 个"),
      doc + " 语言数量与代码不一致",
    );
  }
  const commandLine = field(
    generated,
    /\x60{3}text\n([\s\S]*?)\n\x60{3}/,
    "网关帮助",
  );
  const commands = new Set(
    lines(commandLine)
      .slice(1)
      .flatMap((l) => l.trim().split(/\s+/)[0].split("|")),
  );
  for (const [, name] of commandLine.matchAll(/(--[a-z][a-z-]+)/g))
    commands.add(name);
  for (const doc of [web, tree.get("docs/updates.md")]) {
    for (const [, name] of doc.matchAll(
      /\bspacelibre-gateway\s+([a-z\-][a-z\-]+)(?=[\s\x60])/g,
    )) {
      assert(commands.has(name), "文档中的网关命令不存在 " + name);
    }
  }
  const updates = tree.get("docs/updates.md");
  for (const [, name] of generated.matchAll(
    /^- \x60([A-Z][A-Z0-9_]+)\x60$/gm,
  )) {
    assert(web.includes(name), "docs/web.md 未说明环境变量 " + name);
  }
  for (const [, flag] of generated.matchAll(
    /(--(?:check-update|update-status|auto-update-\w+))\b/g,
  )) {
    assert(updates.includes(flag), "docs/updates.md 缺少 " + flag);
  }
  const minutes = field(generated, /检查间隔约 (\d+) 分钟/, "更新检查间隔");
  assert(
    updates.includes(minutes + " 分钟"),
    "docs/updates.md 更新检查间隔不一致",
  );
  for (const old of Object.keys(
    JSON.parse(tree.get("updates/windows-legacy.json")),
  )) {
    assert(updates.includes("v" + old), "docs/updates.md 缺少迁移版本 " + old);
  }
  for (const p of [root, "docs/web.md"]) {
    const doc = tree.get(p);
    for (const [, name] of doc.matchAll(/\bnpm run ([\w:-]+)/g)) {
      assert(
        Object.hasOwn(JSON.parse(tree.get("package.json")).scripts, name),
        p + " 未定义的 npm 命令 " + name,
      );
    }
    const bindgen = field(
      tree.get("web/Cargo.toml"),
      /wasm-bindgen\s*=\s*"=([^"]+)"/,
      "wasm-bindgen",
    );
    assert(
      doc.includes("wasm-bindgen-cli --version " + bindgen),
      p + " wasm-bindgen CLI 版本不匹配",
    );
  }
  return version;
}

function changedDocumentation(before, after, p) {
  // Ignore formatting, comment-only edits and substitutions of a version string.
  const clean = (s) =>
    s
      .replace(/<!--[\s\S]*?-->/g, "")
      .replace(/\bv?\d+\.\d+\.\d+\b/g, "")
      .replace(/[^\p{L}\p{N}]+/gu, "");
  return after.has(p) && clean(before.get(p) ?? "") !== clean(after.get(p));
}
function checkChange(before, after, currentRules = true) {
  const version = validate(after, currentRules);
  const old = versionOf(before);
  assert.equal(
    version,
    "0.0." + (Number(old.split(".")[2]) + 1),
    "每次提交补丁版本必须恰好 +1",
  );
  const log = after.get(changelog);
  const previous = required(before, changelog);
  const oldStart = previous.search(/^## /m);
  const added = log.slice(oldStart, log.length - (previous.length - oldStart));
  assert(
    oldStart > 0 &&
      log.startsWith(previous.slice(0, oldStart)) &&
      log.endsWith(previous.slice(oldStart)) &&
      (added.match(/^## /gm) ?? []).length === 1,
    "CHANGELOG.md 必须在原有记录前新增且仅新增本次版本",
  );
  const [body, evidence] = added.split(/^### 验证\s*$/m);
  assert(
    /^[-*] \S.+/m.test(body) &&
      evidence &&
      /^[-*] \S.+/m.test(evidence) &&
      !/^(?:[-*] )?(?:TODO|待补充|待验证|待填写)\s*$/im.test(added),
    "CHANGELOG.md 必须写明具体变化和 ### 验证 下的验证结果",
  );
  const paths = new Set([...before.keys(), ...after.keys()]);
  const gaps = [];
  for (const p of paths) {
    if (p.endsWith(".md")) continue;
    const prev = before.get(p),
      current = after.get(p);
    if (prev === current) continue;
    if (
      /^(web\/Cargo\.(toml|lock)|Cargo\.(toml|lock)|package(-lock)?\.json)$/.test(
        p,
      ) &&
      prev?.replaceAll('"' + old + '"', '"' + version + '"') === current
    )
      continue;
    const candidates = affected(p);
    if (!candidates.some((doc) => changedDocumentation(before, after, doc))) {
      gaps.push(p + " → " + candidates.join(" 或 "));
    }
  }
  assert(
    !gaps.length,
    "缺少与代码变更对应的说明，请同步并一起暂存\n" + gaps.join("\n"),
  );
  assert(
    [...paths].some(
      (p) =>
        p.endsWith(".md") &&
        p !== reference &&
        p !== changelog &&
        (changedDocumentation(before, after, p) || !after.has(p)),
    ),
    "请更新实际说明文档，不能只改版本、速查和变更日志",
  );
  return version;
}

// All four shipped guides live beside each other, including in signed macOS bundles.
// Resolve repository links before packaging without changing the v1 update layout.
function packageGuides(tree) {
  const v = validate(tree);
  const docs = [root, changelog, "docs/features.md", "docs/web.md"];
  const output = "output/manual";
  mkdirSync(output, { recursive: true });
  for (const file of docs) {
    const text = tree
      .get(file)
      .replace(/(\[[^\]\n]*\]\()([^)\s]+)(\))/g, (match, open, href, close) => {
        const path = href.replace(
          /^https:\/\/github\.com\/spacelibres\/spacelibre-termius\/blob\/main\//,
          "/",
        );
        if (/^[a-z]+:/i.test(path) || path.startsWith("#")) return match;
        const [name, hash] = path.split("#");
        const target = name.startsWith("/")
          ? name.slice(1)
          : posix.join(posix.dirname(file), name);
        const dest = docs.includes(target)
          ? posix.basename(target)
          : "https://github.com/spacelibres/spacelibre-termius/blob/v" +
            v +
            "/" +
            target;
        return open + dest + (hash ? "#" + hash : "") + close;
      });
    writeFileSync(posix.join(output, posix.basename(file)), text);
  }
  console.log("已生成安装包说明 v" + v);
}
function run() {
  const mode = process.argv[2] ?? "--check";
  if (mode === "--history") {
    const head = git(
      "rev-parse",
      "--verify",
      (process.argv[3] ?? "HEAD") + "^{commit}",
    );
    git("merge-base", "--is-ancestor", baseline, head);
    const revs = lines(
      git("rev-list", "--first-parent", "--reverse", baseline + ".." + head),
    ).filter(Boolean);
    let before = snapshot(baseline);
    const rules = snapshot(head).get("scripts/docs.mjs");
    for (const rev of revs) {
      try {
        const after = snapshot(rev);
        checkChange(before, after, after.get("scripts/docs.mjs") === rules);
        before = after;
      } catch (error) {
        throw Error(rev + " " + error.message);
      }
    }
    console.log("已逐次核对文档与代码，共 " + revs.length + " 次提交。");
    return;
  }
  if (mode === "--package") return packageGuides(workingTree());
  assert(
    ["--check", "--pending", "--staged", "--write"].includes(mode),
    "未知文档检查参数",
  );
  const tree =
    mode === "--staged" ? snapshot(git("write-tree")) : workingTree();
  if (mode === "--write") {
    writeFileSync(reference, render(tree));
    console.log("已更新 " + reference + "。请核对受影响模块的说明并一起暂存。");
    return;
  }
  const version =
    mode === "--check" ? validate(tree) : checkChange(snapshot("HEAD"), tree);
  console.log(mode + " 文档、版本和接口检查通过 v" + version);
}
try {
  run();
} catch (error) {
  console.error("文档检查失败\n" + error.message);
  process.exitCode = 1;
}
