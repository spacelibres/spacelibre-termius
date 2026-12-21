import { useEffect, useState } from "preact/hooks";
import { RefreshCw, CircleCheck } from "lucide";
import { I } from "./controls";
import { call, hasPending, report } from "./bridge";
import { tr } from "./i18n";

type Status = {
  auto: boolean;
  failure?: {
    phase: string;
    kind: string;
    os?: number;
    direct?: string;
    at?: number;
  };
  version: string;
  stage: "" | "checking" | "downloading" | "current" | "ready" | "error";
};
let manualVersion = "";
export function useUpdateRestart(blocked: boolean) {
  useEffect(() => {
    if (blocked || !window.desktopUpdates) return;
    let live = true,
      checking = false,
      attempted = "";
    let activity = performance.now();
    const changed = () => {
      activity = performance.now();
    };
    const events = [
      "keydown",
      "pointerdown",
      "input",
      "paste",
      "drop",
      "wheel",
    ];
    const idle = () =>
      live &&
      !hasPending() &&
      !document.querySelector("dialog[open]") &&
      performance.now() - activity >= 3000;
    async function tick() {
      if (checking || !idle()) return;
      checking = true;
      try {
        const s = await call<Status>("updates", "status");
        if (
          s?.stage !== "ready" ||
          !s.version ||
          (!s.auto && s.version !== manualVersion) ||
          s.version === attempted ||
          !idle()
        )
          return;
        document.body.inert = true;
        attempted = s.version;
        try {
          // A successful transition closes this window without returning.
          await call("restart", s.version);
          attempted = "";
        } catch (error) {
          report(error);
        } finally {
          document.body.inert = false;
        }
      } catch {
        // Updates may be disabled for the entire process.
      } finally {
        checking = false;
      }
    }
    events.forEach((name) => window.addEventListener(name, changed, true));
    const timer = window.setInterval(tick, 2000);
    return () => {
      live = false;
      clearInterval(timer);
      events.forEach((name) => window.removeEventListener(name, changed, true));
    };
  }, [blocked]);
}

export function Updates({ version }: { version: string }) {
  const [info, set] = useState<Status | null>();
  const [pending, wait] = useState(false);
  const busy = info?.stage === "checking" || info?.stage === "downloading";
  useEffect(() => {
    let active = true;
    const sync = () =>
      call<Status>("updates", "status")
        .then((s) => {
          if (active && s) set(s);
        })
        .catch(() => {
          if (active) set(null);
        });
    sync();
    const timer = window.setInterval(sync, busy || pending ? 1000 : 15000);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, [busy, pending]);
  async function change(op: "on" | "off" | "check") {
    wait(true);
    try {
      const result = await call<Status>("updates", op);
      manualVersion =
        op === "check" && result.stage === "ready" ? result.version : "";
      set(result);
    } catch {
      const status = await call<Status>("updates", "status").catch(
        () => undefined,
      );
      set((prev) =>
        status?.stage === "error"
          ? status
          : prev && { ...prev, stage: "error", failure: undefined },
      );
    } finally {
      wait(false);
    }
  }
  const progress = {
    "": "",
    checking: tr("Checking for updates…"),
    downloading: tr("Downloading and verifying…"),
    current: tr("Up to date"),
    ready: tr("Ready. Restarts automatically when idle."),
    error: tr("Update failed. Try again later."),
  };
  return (
    <>
      <h3>{tr("Software updates")}</h3>
      <div class="update-controls">
        <div class="grow">
          <label class="check">
            <input
              type="checkbox"
              checked={!!info?.auto}
              disabled={!info || pending || busy}
              onChange={(e) => change(e.currentTarget.checked ? "on" : "off")}
            />
            {tr("Automatically download verified updates")}
          </label>
          <div role="status" class="update-state" data-stage={info?.stage}>
            <bdi dir="ltr">v{version}</bdi>
            {info?.stage === "ready" && <bdi dir="ltr">→ v{info.version}</bdi>}
            {info?.stage === "current" && <I icon={CircleCheck} size={15} />}
            {info === null
              ? tr("Update failed. Try again later.")
              : info && progress[info.stage]}
            {info?.stage === "error" && info.failure && (
              <code
                dir="ltr"
                title={
                  info.failure.at
                    ? new Date(info.failure.at * 1000).toLocaleString()
                    : ""
                }
              >
                {[
                  info.version,
                  info.failure.phase,
                  info.failure.kind,
                  info.failure.os,
                  info.failure.direct && "GitHub · " + info.failure.direct,
                ]
                  .filter(Boolean)
                  .join(" · ")}
              </code>
            )}
          </div>
        </div>
        <button
          disabled={pending || busy || !info}
          onClick={() => change("check")}
        >
          <I icon={RefreshCw} size={16} />
          {tr("Check for updates")}
        </button>
      </div>
    </>
  );
}
