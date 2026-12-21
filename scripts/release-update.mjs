// Run on the maintainer's Windows signing host. No release secrets travel to CI.
import assert from "node:assert/strict";
import { execFile, execFileSync } from "node:child_process";
import { promisify } from "node:util";
import { createHash } from "node:crypto";
import { channelArtifacts, readArtifact } from "./update-artifact.mjs";
import { mkdirSync, readFileSync, writeFileSync, copyFileSync } from "node:fs";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";

const publish = process.argv[2] === "--publish";
assert.equal(process.argv.length, publish ? 3 : 2);
const repo = "spacelibres/spacelibre-termius";
const version = JSON.parse(readFileSync("package.json")).version;
assert.match(version, /^0\.0\.[1-9]\d*$/);
const tag = "v" + version;
const dir = "output/channel-" + version;
const prefix = "spacelibre-ssh-" + version + "-";
const options = { windowsHide: true, maxBuffer: 128 * 1024 * 1024 };
const run = (exe, ...args) =>
  execFileSync(exe, args, options).toString().trim();
const git = (...args) => run("git", ...args);
const gh = (...args) => run("gh", ...args, "-R", "github.com/" + repo);
const apiArgs = (path) => [
  "api",
  "--hostname",
  "github.com",
  "repos/" + repo + "/" + path,
];
const api = (path) => JSON.parse(run("gh", ...apiArgs(path)));
const node = (...args) =>
  execFileSync(process.execPath, args, { ...options, stdio: "inherit" });
const sha = git("rev-parse", "HEAD");
function checkSource() {
  assert.equal(git("status", "--porcelain"), "", "Commit all changes first");
  assert.equal(git("rev-parse", "HEAD"), sha);
  assert.equal(git("rev-parse", tag + "^{commit}"), sha);
  assert.equal(api("git/ref/tags/" + tag).object.sha, git("rev-parse", tag));
  assert.equal(
    api("git/ref/heads/main").object.sha,
    sha,
    "Remote main has changed",
  );
  const latest = api("releases/latest").tag_name;
  assert.match(latest, /^v0\.0\.[1-9]\d*$/);
  assert(+latest.slice(5) < +tag.slice(5), "Latest must advance");
}
checkSource();
node("scripts/docs.mjs", "--history");
node("scripts/history.mjs", "--committed");
const deadline = Date.now() + 60 * 60 * 1000;
let build;
do {
  const { workflow_runs } = api(
    "actions/workflows/desktop.yml/runs?event=push&head_sha=" + sha,
  );
  build = workflow_runs.find(
    (r) =>
      r.head_branch === tag &&
      r.head_sha === sha &&
      r.path === ".github/workflows/desktop.yml",
  );
  if (build?.status === "completed") break;
  console.log("等待标签构建", tag, build?.html_url ?? "");
  await delay(30000);
} while (Date.now() < deadline);
assert.equal(build?.conclusion, "success", "No successful build for this tag");
const { artifacts } = api("actions/runs/" + build.id + "/artifacts");
mkdirSync(dir, { recursive: true });
const distribution = "windows-unsigned";
const packages = channelArtifacts(distribution);
const downloads = Object.values(packages)
  .flat()
  .map((suffix) => join(dir, prefix + suffix));
const fetchArchive = promisify(execFile);
await Promise.all(
  Object.entries(packages).map(async ([name, suffixes]) => {
    const choices = artifacts.filter(
      (a) => a.name === name && !a.expired && a.workflow_run?.head_sha === sha,
    );
    assert.equal(choices.length, 1, name);
    const [artifact] = choices;
    for (const suffix of suffixes) {
      const file = prefix + suffix;
      const path = join(dir, file);
      const contents = await readArtifact(
        join(dir, name + ".zip"),
        artifact.digest,
        file,
        async () => {
          const { stdout } = await fetchArchive(
            "gh",
            apiArgs("actions/artifacts/" + artifact.id + "/zip"),
            { ...options, encoding: "buffer", timeout: 900000 },
          );
          return stdout;
        },
      );
      writeFileSync(path, contents);
    }
    console.log("已核对构建产物", name, artifact.digest);
  }),
);
checkSource();
node("scripts/build-updates.mjs", "--" + distribution);
const sealed = join(dir, prefix + "update.signed");
const index = join(dir, "spacelibre-update-v1.json");
copyFileSync(sealed, index);
const targets = Object.keys(JSON.parse(readFileSync("updates/files.json")));
const files = [
  ...downloads,
  ...targets.map((t) => join(dir, prefix + t + ".update")),
  sealed,
  index,
];
const notes = join(dir, "notes.md");
const changes = (cn) => {
  const entry = readFileSync(cn ? "CHANGELOG.zh-CN.md" : "CHANGELOG.md", "utf8")
    .split(/^## /m)[1]
    .split(/^### (?:Verification|验证)\s*$/m)[0]
    .trim();
  assert(entry.startsWith("[" + version + "] - "));
  return "## " + entry.replace(/\]\((?!https?:)([^)]+)\)/g, "](" + url + "$1)");
};
const url = "https://github.com/" + repo + "/blob/" + tag + "/";
const windowsLinks = packages["desktop-Windows"].map((suffix) => {
  const file = prefix + suffix;
  const label = suffix.endsWith(".exe")
    ? "Windows x64 installer / 安装包 (.exe)"
    : "Windows x64 portable / 便携版 (.zip)";
  const hash = createHash("sha256")
    .update(readFileSync(join(dir, file)))
    .digest("hex");
  return (
    "- [" +
    label +
    "](https://github.com/" +
    repo +
    "/releases/download/" +
    tag +
    "/" +
    file +
    ")  \n  SHA-256 `" +
    hash +
    "`"
  );
});
const project = "https://github.com/" + repo;
const downloadsByPlatform = [
  ["desktop-Linux", "Linux amd64 DEB"],
  ["desktop-macOS", "macOS universal PKG / 通用安装包"],
  ["mobile-android", "Android preview / 预览版 APK"],
  ["mobile-ios", "iOS simulator only / 仅模拟器 ZIP"],
].map(([platform, label]) => {
  const name = prefix + packages[platform][0];
  return (
    "- [" +
    label +
    "](" +
    project +
    "/releases/download/" +
    tag +
    "/" +
    name +
    ")"
  );
});
writeFileSync(
  notes,
  [
    "## Windows downloads / Windows 下载",
    "For a first installation, choose the setup EXE. Extract the entire ZIP for portable use. Both lack an Authenticode publisher signature. Keep SmartScreen enabled. If a verified publisher is required, wait for a signed release.",
    "首次安装请选择安装包。便携版请完整解压。两者均未取得 Windows Authenticode 发布者签名，系统可能提示“发布者未知”。请保留 SmartScreen 防护，设备要求受信任签名时请等待签名版。",
    windowsLinks.join("\n"),
    "## Other platforms / 其他平台",
    downloadsByPlatform.join("\n"),
    "The macOS package is not notarized. The iOS archive requires an Apple Silicon simulator. / macOS 安装包尚未公证。iOS 压缩包仅供 Apple Silicon 模拟器使用。",
    "## In-app updates",
    "From v0.0.29, use **Settings → Software updates**. Desktop versions from v0.0.34 restart when idle after all tabs and dialogs close. Earlier versions need a manual restart. For the gateway, run `spacelibre-gateway --check-update` and restart during a maintenance window.",
    "The updater verifies an Ed25519-signed manifest including both Windows download digests and sizes. Leave `.update`, `.signed` and `.json` files to the updater. [Update guide](" +
      url +
      "docs/updates.md) · [Wiki](" +
      project +
      "/wiki)",
    changes(false),
    "[Full changelog](" +
      url +
      "CHANGELOG.md) · [Build](" +
      build.html_url +
      ")",
    "## 应用内更新",
    "已运行 v0.0.29 或更高版本的用户可在 **设置 → 软件更新** 检查更新。运行 v0.0.34 及以上版本时，关闭所有标签和对话框后会在空闲时自动重启。更早版本需退出再打开一次。网关可运行 `spacelibre-gateway --check-update` 后在维护窗口重启。",
    "应用内更新使用 Ed25519 签名清单，清单也覆盖上述两个 Windows 下载文件的大小和摘要。`.update`、`.signed`、`.json` 供更新程序使用，无需手动打开。[更新指南](" +
      url +
      "docs/updates.zh-CN.md) · [中文 Wiki](" +
      project +
      "/wiki/Home-zh-CN)",
    changes(true),
    "[完整变更记录](" +
      url +
      "CHANGELOG.zh-CN.md) · [构建记录](" +
      build.html_url +
      ")",
  ].join("\n\n") + "\n",
);
if (!publish) {
  console.log("已在本地准备更新，未上传。", dir);
} else {
  gh(
    "release",
    "create",
    tag,
    "--draft",
    "--verify-tag",
    "--title",
    "spacelibre SSH " + tag + " · Downloads and updates / 安装包与更新",
    "--notes-file",
    notes,
    ...files,
  );
  const { databaseId } = JSON.parse(
    gh("release", "view", tag, "--json", "databaseId"),
  );
  const info = join(dir, "draft.json");
  writeFileSync(info, JSON.stringify(api("releases/" + databaseId)));
  node("scripts/publish-update.mjs", info, sealed, "--check-draft");
  checkSource();
  gh("release", "edit", tag, "--draft=false", "--latest");
  const latest = api("releases/latest");
  assert.equal(latest.id, databaseId);
  console.log("已发布", latest.html_url);
}
