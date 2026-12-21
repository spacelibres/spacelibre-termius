import { useState, useRef, useEffect } from "preact/hooks";
import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { Users, ShieldCheck, X, Eye, Keyboard, Radio } from "lucide";
import { Btn, I } from "../ui/controls";
import { tr } from "../ui/i18n";
import { labelsForTeam } from "./team-words";
import { terminalClipboard } from "../ui/terminal";
import { VaultPanel } from "./vault";
import { type Channel, type Room, type Teams } from "./channel";

function Guest({
  room,
  channel,
  leave,
  connected,
}: {
  room: Room;
  channel: Channel;
  leave: () => void;
  connected: () => void;
}) {
  const box = useRef<HTMLDivElement>(null);
  const w = labelsForTeam();
  useEffect(() => {
    const term = new Terminal({
      disableStdin: !room.control,
      fontFamily: "Consolas, monospace",
      fontSize: 14,
      scrollback: 2000,
    });
    const fit = new FitAddon();
    term.loadAddon(fit);
    let writable = false;
    const removeClipboard = terminalClipboard(
      box.current!,
      term,
      () => writable,
    );
    term.open(box.current!);
    fit.fit();
    const resize = new ResizeObserver(() => fit.fit());
    resize.observe(box.current!);
    let disposed = false;
    channel.listener = (id, data, closed) => {
      if (id !== room.id) return;
      if (closed) {
        leave();
        return;
      }
      if (data) term.write(Uint8Array.from(atob(data), (v) => v.charCodeAt(0)));
    };
    channel
      .call<boolean>("join", { room: room.id })
      .then((write) => {
        if (disposed) return;
        connected();
        writable = write && room.control;
        if (writable)
          term.onData((text) => {
            channel.call("type", { room: room.id, text }).catch(leave);
          });
        term.focus();
      })
      .catch(leave);
    return () => {
      disposed = true;
      removeClipboard();
      channel.listener = undefined;
      void channel.call("leave", { room: room.id }).catch(() => {});
      resize.disconnect();
      term.dispose();
    };
  }, [room.id]);
  return (
    <>
      <strong>
        {room.owner} · {room.target} · {room.control ? w.control : w.read}
      </strong>
      <div dir="ltr" class="team-terminal" ref={box} />
    </>
  );
}

export function Workspace({
  channel,
  account,
  teams,
  active,
  archive,
  clear,
}: {
  channel: Channel;
  account: string;
  teams: Teams;
  active: string;
  archive?: { title: string; body: string };
  clear: () => void;
}) {
  const [panel, show] = useState<"vault" | "rooms">();
  const [rooms, setRooms] = useState<Room[]>([]);
  const [guest, join] = useState<Room>();
  const joined = useRef("");
  const [control, allow] = useState(false);
  const [error, fail] = useState("");
  const [busy, pending] = useState(false);
  const writable = Object.keys(teams).filter((k) => teams[k] === "write");
  const [team, choose] = useState(writable[0] || "");
  const dialog = useRef<HTMLDialogElement>(null);
  const w = labelsForTeam();
  const mine = rooms.filter((r) => r.mine);
  const shared = mine.find((r) => r.session === active);
  async function refresh() {
    const polling = joined.current;
    const list = await channel.call<Room[]>("list");
    if (polling !== joined.current) return;
    setRooms(list);
    const current = joined.current;
    if (current && !list.some((r) => r.id === current && r.joined)) {
      joined.current = "";
      join(undefined);
      fail(tr("Closed"));
    }
  }
  useEffect(() => {
    if (!Object.keys(teams).length) return;
    const tick = () => {
      void refresh().catch(() => {
        joined.current = "";
        join(undefined);
        fail(tr("Failed"));
      });
    };
    tick();
    const timer = setInterval(tick, 2500);
    return () => clearInterval(timer);
  }, [channel]);
  useEffect(() => {
    if (archive) show("vault");
  }, [archive]);
  useEffect(() => {
    if (panel) {
      dialog.current?.showModal();
      fail("");
    }
  }, [panel]);
  function close() {
    show(undefined);
    joined.current = "";
    join(undefined);
    allow(false);
    clear();
  }
  async function toggle(room?: Room) {
    pending(true);
    fail("");
    try {
      if (room) await channel.call("unshare", { room: room.id });
      else await channel.call("share", { team, session: active, control });
      await refresh();
      allow(false);
    } catch {
      fail(tr("Failed"));
    } finally {
      pending(false);
    }
  }
  return (
    <>
      <Btn title={w.vault} icon={ShieldCheck} onClick={() => show("vault")} />
      {Object.keys(teams).length > 0 && (
        <button
          class={"icon team-button" + (mine.length ? " live" : "")}
          title={w.team}
          aria-label={w.team}
          onClick={() => show("rooms")}
        >
          <I icon={mine.length ? Radio : Users} />
          {rooms.length || ""}
        </button>
      )}
      {panel && (
        <dialog
          class={"team-panel" + (guest ? " watching" : "")}
          ref={dialog}
          onCancel={(e) => {
            e.preventDefault();
            close();
          }}
        >
          <div class="team-row">
            <h2 class="grow">{panel === "vault" ? w.vault : w.team}</h2>
            <Btn title={tr("Close")} icon={X} onClick={close} />
          </div>
          {panel === "vault" ? (
            <VaultPanel
              channel={channel}
              account={account}
              teams={teams}
              archive={archive}
            />
          ) : guest ? (
            <Guest
              room={guest}
              channel={channel}
              connected={() => {
                joined.current = guest.id;
              }}
              leave={() => {
                joined.current = "";
                join(undefined);
              }}
            />
          ) : (
            <>
              {active && team && !shared && (
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    void toggle();
                  }}
                >
                  <select
                    aria-label={w.team}
                    value={team}
                    onChange={(e) => choose(e.currentTarget.value)}
                  >
                    {writable.map((t) => (
                      <option value={t}>{t}</option>
                    ))}
                  </select>
                  <p>{w.warning}</p>
                  <label class="team-row">
                    <input
                      type="checkbox"
                      name="control"
                      checked={control}
                      onChange={(e) => allow(e.currentTarget.checked)}
                    />
                    {w.control}
                  </label>
                  <button class="primary" disabled={busy}>
                    {w.share}
                  </button>
                </form>
              )}
              {rooms.map((r) => (
                <div class="team-row room" key={r.id}>
                  <I icon={r.control ? Keyboard : Eye} />
                  <div class="grow">
                    <b>{r.target}</b>
                    <small>
                      {r.team} · {r.owner} · {r.control ? w.control : w.watch}
                    </small>
                    {r.viewers.length > 0 && (
                      <small>{r.viewers.join(", ")}</small>
                    )}
                  </div>
                  <button
                    disabled={busy}
                    onClick={() => (r.mine ? toggle(r) : join(r))}
                  >
                    {r.mine ? w.stop : w.join}
                  </button>
                </div>
              ))}
              {!rooms.length && !active && <p>{tr("Connect to host")}</p>}
              {error && <p role="alert">{error}</p>}
            </>
          )}
        </dialog>
      )}
    </>
  );
}
