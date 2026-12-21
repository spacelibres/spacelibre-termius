import { useEffect, useState } from "preact/hooks";
import { RefreshCw, CircleCheck } from "lucide";
import { I } from "./controls";
import { call } from "./bridge";
import { tr } from "./i18n";

type Status = {
  auto: boolean;
  version: string;
  stage: "" | "checking" | "downloading" | "current" | "ready" | "error";
};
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
      set(await call<Status>("updates", op));
    } catch {
      set((prev) => prev && { ...prev, stage: "error" });
    } finally {
      wait(false);
    }
  }
  const progress = {
    "": "",
    checking: tr("Checking for updates…"),
    downloading: tr("Downloading and verifying…"),
    current: tr("Up to date"),
    ready: tr("Ready for the next launch"),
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
