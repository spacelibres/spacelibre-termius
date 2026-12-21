import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, chmodSync } from "node:fs";
import { resolve } from "node:path";

// Only configure this checkout. Do not replace a developer's existing hooks.
function install() {
  if (!existsSync(".git")) return;
  const git = (...args) =>
    execFileSync("git", args, { encoding: "utf8" }).trim();
  if (resolve(git("rev-parse", "--show-toplevel")) !== process.cwd())
    throw Error("请在仓库根目录启用 Git 钩子");
  const config = spawnSync("git", ["config", "--get", "core.hooksPath"], {
    encoding: "utf8",
  });
  if (config.status !== 0 && config.status !== 1)
    throw Error("无法读取 Git hooksPath");
  const active = config.stdout.trim();
  const hooks = ["pre-commit", "pre-push"];
  if (
    (config.status === 0 && active !== ".githooks") ||
    (config.status === 1 &&
      hooks.some((h) =>
        existsSync(git("rev-parse", "--git-path", "hooks/" + h)),
      ))
  ) {
    throw Error(
      "已有自定义 Git 钩子。请按 docs/maintenance.md 将本仓库检查接入现有钩子，未覆盖原配置。",
    );
  }
  for (const h of hooks) {
    const path = ".githooks/" + h;
    if (!existsSync(path)) throw Error("缺少 " + path);
    if (process.platform !== "win32") chmodSync(path, 0o755);
  }
  git("config", "--local", "core.hooksPath", ".githooks");
  console.log("已启用本仓库提交前与推送前检查。");
}
install();
