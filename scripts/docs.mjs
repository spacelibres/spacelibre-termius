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
const chinese = (p) => p.replace(/\.md$/, ".zh-CN.md");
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
function render(tree, cn = false) {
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
  const count = new Set(locales.map((tag) => tag.split("-")[0])).size;
  const page = (file) => (cn ? chinese(file) : file);
  const list = (items) => items.map(code).join(cn ? "、" : ", ");
  const web = page("web.md");
  return [
    cn ? "# 代码与命令速查" : "# Command and API reference",
    "",
    cn
      ? "[English](reference.md) · **简体中文**"
      : "**English** · [简体中文](reference.zh-CN.md)",
    "",
    (cn ? "源码版本 " : "Source version ") +
      code(pkg.version) +
      (cn ? "。此页由 " : ". Generated by ") +
      code("npm run docs:sync") +
      (cn
        ? " 生成。正式下载版本以 [GitHub Releases](https://github.com/spacelibres/spacelibre-termius/releases/latest) 为准。"
        : ". See [GitHub Releases](https://github.com/spacelibres/spacelibre-termius/releases/latest) for published builds."),
    "",
    cn ? "## 桌面端与更新" : "## Desktop and updates",
    "",
    "- " +
      count +
      (cn ? " 种语言，" : " languages, ") +
      locales.length +
      (cn ? " 个本地化选项，" : " locales, ") +
      colors.length +
      (cn ? " 套配色。" : " palettes."),
    (cn ? "- 语言代码为 " : "- Locale codes include ") +
      list(locales) +
      (cn ? "。" : "."),
    (cn ? "- [更新通道](" : "- [Updates](") +
      page("updates.md") +
      (cn ? ")支持 " : ") support ") +
      list(targets) +
      (cn ? "，后台检查间隔约 " : ". Background checks run about every ") +
      minutes +
      (cn ? " 分钟。" : " minutes."),
    (cn
      ? "- Windows 迁移工具识别的旧版本为 "
      : "- The Windows migration helper recognizes ") +
      list(legacy) +
      (cn ? "。发布前请检查[签名要求](" : ". Review [signing requirements](") +
      page("windows-signing.md") +
      (cn ? ")。" : ") before release."),
    "",
    cn ? "## 网关命令" : "## Gateway commands",
    "",
    (cn ? "下列内容与 " : "The following text matches ") +
      code("spacelibre-gateway --help") +
      (cn
        ? " 一致。省略命令会启动交互菜单。"
        : ". Omit the command to open the interactive menu. ") +
      code("DIR") +
      (cn
        ? " 表示网关私有目录。操作步骤和权限边界见[网关指南]("
        : " is the private gateway directory. See the [gateway guide](") +
      web +
      (cn ? ")。" : ")."),
    "",
    "\x60\x60\x60text",
    usage,
    "\x60\x60\x60",
    "",
    cn ? "## 网关路由" : "## Gateway routes",
    "",
    (cn ? "来自 " : "Routes declared in ") +
      code("web/src/main.rs") +
      (cn
        ? " 的显式路由。静态资源由默认处理函数提供。"
        : ". The fallback handler serves static assets."),
    "",
    cn
      ? "| HTTP 方法 | 路径 | Rust 处理函数 |"
      : "| Method | Path | Rust handler |",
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
    cn ? "## 网关服务配置" : "## Gateway configuration",
    "",
    cn
      ? "以下变量按功能分别配置。仅列出名称，敏感值由部署环境提供。用途见[网关指南](web.zh-CN.md)。"
      : "Set only the variables needed by each service. Supply secrets at deployment time. See the [gateway guide](web.md).",
    "",
    ...[...configs].sort().map((name) => "- " + code(name)),
    "",
    cn ? "## npm 脚本" : "## npm scripts",
    "",
    cn
      ? "以下命令来自 " +
        code("package.json") +
        "。执行前阅读[提交和验证规则](maintenance.zh-CN.md)。"
      : "Scripts from " +
        code("package.json") +
        ". Read the [contributor guide](maintenance.md) first.",
    "",
    cn ? "| 命令 | 执行内容 |" : "| Command | Implementation |",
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
// Canonical pages drive validation, the wiki index and navigation in both languages.
const pages = [
  [root, "Desktop-guide", "Install and connect", "安装与连接"],
  ["docs/features.md", "Feature-coverage", "Features and limits", "功能与限制"],
  ["docs/troubleshooting.md", "Troubleshooting", "Troubleshooting", "常见问题"],
  ["docs/web.md", "Web-gateway", "Web and mobile", "网关与移动端"],
  ["docs/updates.md", "Updates", "In-app updates", "自动升级"],
  [
    "docs/windows-signing.md",
    "Windows-signing",
    "Windows signing",
    "Windows 签名",
  ],
  [reference, "Command-reference", "Commands and API", "命令与接口"],
  [guide, "Contributing", "Contributing", "贡献指南"],
  ["AGENTS.md", "Repository-rules", "Repository rules", "项目规则"],
  [changelog, "Changelog", "Changelog", "变更日志"],
];
const bilingual = (v) => Number(v.split(".")[2]) >= 37;
function checkPairs(tree) {
  for (const [p] of pages) {
    for (const [source, other] of [
      [p, chinese(p)],
      [chinese(p), p],
    ]) {
      const content = required(tree, source);
      assert(content.trim(), "文档为空 " + source);
      assert(
        content.includes("](" + posix.basename(other) + ")"),
        source + " 缺少语言切换链接 " + other,
      );
    }
  }
  const entries = (p) => required(tree, p).match(/^## .+$/gm);
  assert.deepEqual(
    entries(changelog),
    entries(chinese(changelog)),
    "中英文变更日志的版本、日期或原有记录不一致",
  );
}
function validate(tree, currentRules = true) {
  const version = versionOf(tree);
  const paired = bilingual(version);
  if (paired) checkPairs(tree);
  else
    for (const [p] of pages)
      if (p !== "docs/troubleshooting.md")
        assert(required(tree, p).trim(), "文档为空 " + p);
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
  if (!currentRules || !paired) {
    assert(
      tree
        .get(paired ? chinese(reference) : reference)
        .includes("源码版本 " + code(version)) &&
        (!paired ||
          tree.get(reference).includes("Source version " + code(version))),
      "旧速查版本不匹配",
    );
    return version;
  }
  for (const cn of [false, true]) validateGuide(tree, cn);
  for (const [p, body] of tree)
    if (p.endsWith(".md")) checkLinks(tree, p, body);
  return version;
}

function validateGuide(tree, cn) {
  const file = (p) => (cn ? chinese(p) : p);
  const generated = render(tree, cn);
  assert(
    tree.get(file(reference)) === generated,
    "命令速查与源码不一致。执行 npm run docs:sync 并暂存 " + file(reference),
  );
  const web = tree.get(file("docs/web.md"));
  const results = generated.match(
    cn ? /(\d+) 种语言，(\d+) 个本地化选项/ : /(\d+) languages, (\d+) locales/,
  );
  for (const doc of [root, "docs/features.md", "docs/web.md"]) {
    const body = tree.get(file(doc));
    assert(
      body.includes(results[1] + (cn ? " 种语言" : " languages")) &&
        body.includes(results[2] + (cn ? " 个" : " locales")),
      file(doc) + " 语言数量与代码不一致",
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
  for (const p of ["docs/web.md", "docs/updates.md"]) {
    const doc = tree.get(file(p));
    for (const [, name] of doc.matchAll(
      /\bspacelibre-gateway\s+([a-z\-][a-z\-]+)(?=[\s\x60])/g,
    )) {
      assert(commands.has(name), file(p) + " 网关命令不存在 " + name);
    }
  }
  const updates = tree.get(file("docs/updates.md"));
  for (const [, name] of generated.matchAll(
    /^- \x60([A-Z][A-Z0-9_]+)\x60$/gm,
  )) {
    assert(web.includes(name), file("docs/web.md") + " 未说明环境变量 " + name);
  }
  for (const [, flag] of generated.matchAll(
    /(--(?:check-update|update-status|auto-update-\w+))\b/g,
  )) {
    assert(updates.includes(flag), file("docs/updates.md") + " 缺少 " + flag);
  }
  const minutes = field(
    generated,
    cn ? /检查间隔约 (\d+) 分钟/ : /about every (\d+) minutes/,
    "更新检查间隔",
  );
  assert(
    updates.includes(minutes + (cn ? " 分钟" : " minutes")),
    file("docs/updates.md") + " 更新检查间隔不一致",
  );
  for (const old of Object.keys(
    JSON.parse(tree.get("updates/windows-legacy.json")),
  )) {
    assert(
      updates.includes("v" + old),
      file("docs/updates.md") + " 缺少迁移版本 " + old,
    );
  }
  for (const p of [root, "docs/web.md"]) {
    const doc = tree.get(file(p));
    for (const [, name] of doc.matchAll(/\bnpm run ([\w:-]+)/g)) {
      assert(
        Object.hasOwn(JSON.parse(tree.get("package.json")).scripts, name),
        file(p) + " 未定义的 npm 命令 " + name,
      );
    }
    const bindgen = field(
      tree.get("web/Cargo.toml"),
      /wasm-bindgen\s*=\s*"=([^"]+)"/,
      "wasm-bindgen",
    );
    assert(
      doc.includes("wasm-bindgen-cli --version " + bindgen),
      file(p) + " wasm-bindgen CLI 版本不匹配",
    );
  }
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
function checkLog(path, previous, log, english, migration = false) {
  const start = log.search(/^## /m);
  let end = log.indexOf("\n## ", start) + 1;
  if (previous) {
    const oldStart = previous.search(/^## /m);
    end = log.length - (previous.length - oldStart);
    assert(
      oldStart > 0 &&
        (migration || log.slice(0, start) === previous.slice(0, oldStart)) &&
        log.endsWith(previous.slice(oldStart)),
      path + " 必须保留原有记录",
    );
  }
  const added = log.slice(start, end);
  assert(
    (added.match(/^## /gm) ?? []).length === 1,
    path + " 必须在原有记录前新增且仅新增本次版本",
  );
  const [body, evidence] = added.split(
    english ? /^### Verification\s*$/m : /^### 验证\s*$/m,
  );
  assert(
    /^[-*] \S.+/m.test(body) &&
      evidence &&
      /^[-*] \S.+/m.test(evidence) &&
      !/^(?:[-*] )?(?:TODO|待补充|待验证|待填写)\s*$/im.test(added),
    path + " 必须写明具体变化和验证结果",
  );
}
function checkChange(before, after, currentRules = true) {
  const version = validate(after, currentRules);
  const old = versionOf(before);
  assert.equal(
    version,
    "0.0." + (Number(old.split(".")[2]) + 1),
    "每次提交补丁版本必须恰好 +1",
  );
  const previous = required(before, changelog);
  if (bilingual(version)) {
    const migration = !bilingual(old);
    const zh = chinese(changelog);
    checkLog(
      zh,
      migration ? previous : required(before, zh),
      after.get(zh),
      false,
      migration,
    );
    checkLog(
      changelog,
      migration ? null : previous,
      after.get(changelog),
      true,
    );
  } else {
    checkLog(changelog, previous, after.get(changelog), false);
  }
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
  if (bilingual(old)) {
    for (const [p] of pages) {
      if (p === reference || p === changelog) continue;
      assert.equal(
        changedDocumentation(before, after, p),
        changedDocumentation(before, after, chinese(p)),
        "请同步中英文文档 " + p + " 和 " + chinese(p),
      );
    }
  }
  assert(
    [...paths].some(
      (p) =>
        p.endsWith(".md") &&
        p !== reference &&
        p !== changelog &&
        p !== chinese(reference) &&
        p !== chinese(changelog) &&
        (changedDocumentation(before, after, p) || !after.has(p)),
    ),
    "请更新实际说明文档，不能只改版本、速查和变更日志",
  );
  return version;
}

const repoUrl = "https://github.com/spacelibres/spacelibre-termius";
const wikiUrl = repoUrl + "/wiki/";
function rewriteLinks(tree, file, destination) {
  return tree
    .get(file)
    .replace(/(\[[^\]\n]*\]\()([^)\s]+)(\))/g, (match, open, href, close) => {
      const path = href.replace(repoUrl + "/blob/main/", "/");
      if (/^[a-z]+:/i.test(path) || path.startsWith("#")) return match;
      const [name, hash] = path.split("#");
      const target = name.startsWith("/")
        ? name.slice(1)
        : posix.join(posix.dirname(file), name);
      return open + destination(target, hash ? "#" + hash : "") + close;
    });
}

// Keep the signed v1 bundle layout stable. Each manual contains both languages.
function packageGuides(tree) {
  const v = validate(tree);
  const docs = [root, changelog, "docs/features.md", "docs/web.md"];
  const output = "output/manual";
  mkdirSync(output, { recursive: true });
  const manual = (file) =>
    rewriteLinks(tree, file, (target, hash) => {
      const base = target.replace(/\.zh-CN\.md$/, ".md");
      if (docs.includes(base)) {
        return (
          posix.basename(base) + (hash || (target !== base ? "#简体中文" : ""))
        );
      }
      return repoUrl + "/blob/v" + v + "/" + target + hash;
    });
  for (const file of docs) {
    const text =
      manual(file).trimEnd() +
      "\n\n---\n\n## 简体中文\n\n" +
      manual(chinese(file));
    writeFileSync(posix.join(output, posix.basename(file)), text);
  }
  console.log("已生成安装包说明 v" + v);
}

function wiki(tree) {
  const version = validate(tree);
  const output = "output/wiki-pages";
  mkdirSync(output, { recursive: true });
  const write = (slug, body) =>
    writeFileSync(posix.join(output, slug + ".md"), body.trimEnd() + "\n");
  const slug = (name, cn) => name + (cn ? "-zh-CN" : "");
  const routes = new Map();
  for (const [p, name] of pages) {
    routes.set(p, name);
    routes.set(chinese(p), slug(name, true));
  }
  for (const [path, name] of routes) {
    write(
      name,
      rewriteLinks(
        tree,
        path,
        (target, hash) =>
          (routes.has(target)
            ? wikiUrl + routes.get(target)
            : repoUrl + "/blob/main/" + target) + hash,
      ),
    );
  }
  const link = (name, title, cn) =>
    "[" + title + "](" + wikiUrl + slug(name, cn) + ")";
  const menu = [["", "Home", "Home", "首页"], ...pages];
  for (const cn of [false, true]) {
    const list = pages.map(
      ([, name, en, zh]) => "- " + link(name, cn ? zh : en, cn),
    );
    write(
      slug("Home", cn),
      [
        cn ? "# spacelibre SSH 使用指南" : "# spacelibre SSH documentation",
        cn
          ? link("Home", "English", false) + " · **简体中文**"
          : "**English** · " + link("Home", "简体中文", true),
        cn
          ? "在 Windows、macOS 或 Linux 上连接 SSH、使用分屏终端并通过 SFTP 传输文件。自托管网关还支持在浏览器中共享会话。"
          : "Connect over SSH, split terminals into panes and transfer files with SFTP on Windows, macOS and Linux. A self-hosted gateway also supports shared sessions in a browser.",
        cn ? "## 快速开始" : "## Quick start",
        (cn ? "1. [下载最新正式版](" : "1. [Download the latest release](") +
          repoUrl +
          "/releases/latest)" +
          (cn
            ? "。Windows 首次安装请选择 x64 安装包 EXE 或完整解压便携 ZIP。Linux 请选择 DEB，macOS 请选择 PKG。`.update` 文件供应用内升级使用。"
            : ". On Windows, choose the x64 setup EXE or extract the portable ZIP. Choose the DEB on Linux or PKG on macOS. Leave `.update` files to the built-in updater.") +
          "\n" +
          (cn
            ? "2. 打开快速连接，输入 `user@host:22`。向服务器管理员独立核实主机指纹后再接受。"
            : "2. Enter `user@host:22` in Quick Connect. Confirm the host fingerprint independently with the server administrator before accepting it.") +
          "\n" +
          (cn
            ? "3. 通过 SFTP 面板传输文件。要从浏览器访问，请先部署 HTTPS 网关。"
            : "3. Open the SFTP panel to transfer files. For browser access, set up the HTTPS gateway first."),
        cn
          ? "Windows 下载文件目前没有 Authenticode 发布者签名。请保留 SmartScreen 防护。macOS 安装包尚未公证。Android 为预览版，iOS 压缩包仅供 Apple Silicon 模拟器使用。"
          : "Windows downloads currently lack an Authenticode publisher signature. Keep SmartScreen enabled. The macOS package is not notarized. Android is a preview and the iOS archive targets the Apple Silicon simulator only.",
        cn ? "## 文档目录" : "## Guides",
        list.join("\n"),
        (cn ? "对应源码 " : "Source ") +
          "[v" +
          version +
          "](" +
          repoUrl +
          "/tree/v" +
          version +
          ") · " +
          (cn ? "[反馈问题](" : "[Report an issue](") +
          repoUrl +
          "/issues)" +
          (cn
            ? "。请附上系统和版本，移除主机地址、凭据和私人日志。"
            : ". Include the OS and version. Remove host details, credentials and private logs."),
      ].join("\n\n"),
    );
  }
  write(
    "_Sidebar",
    [
      "| English | 简体中文 |",
      "| --- | --- |",
      ...menu.map(
        ([, name, en, zh]) =>
          "| " + link(name, en, false) + " | " + link(name, zh, true) + " |",
      ),
    ].join("\n"),
  );
  write(
    "_Footer",
    link("Home", "English", false) +
      " · " +
      link("Home", "简体中文", true) +
      " · [Downloads / 下载](" +
      repoUrl +
      "/releases/latest) · [Issues / 反馈](" +
      repoUrl +
      "/issues)",
  );
  console.log("Wiki v" + version + " → " + output);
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
  if (mode === "--wiki") return wiki(workingTree());
  if (mode === "--package") return packageGuides(workingTree());
  assert(
    ["--check", "--pending", "--staged", "--write"].includes(mode),
    "未知文档检查参数",
  );
  const tree =
    mode === "--staged" ? snapshot(git("write-tree")) : workingTree();
  if (mode === "--write") {
    writeFileSync(reference, render(tree));
    writeFileSync(chinese(reference), render(tree, true));
    console.log("已更新中英文命令速查。请核对受影响模块的说明并一起暂存。");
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
