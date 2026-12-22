import {
  tr,
  format,
  currentLocale,
  languages,
  setLanguage,
  type Preference,
} from "./i18n";
import { Fragment, render, type ComponentChildren } from "preact";
import { useEffect, useLayoutEffect, useState, useRef } from "preact/hooks";
import {
  SquareTerminal,
  Maximize2,
  Minimize2,
  Save,
  CopyPlus,
  Languages,
  Server,
  RefreshCw,
  KeyRound,
  Network,
  FileCode2,
  History,
  PanelsTopLeft,
  Settings,
  Folder,
  PanelLeft,
  ShieldCheck,
  Fingerprint,
  ShieldAlert,
  Plus,
  ArrowRight,
  FolderPlus,
  Star,
  Search,
  List,
  LayoutGrid,
  ArrowDownAZ,
  Pencil,
  Trash2,
  X,
  Play,
  Import,
  Copy,
  Check,
  Columns2,
  Rows2,
  Radio,
  LockKeyhole,
  Monitor,
  Command,
  Terminal,
  ChevronRight,
  Sun,
  Moon,
  FolderSync,
  ScrollText,
  ArrowUpRight,
  FolderOpen,
  HardDrive,
  type IconNode,
} from "lucide";
import {
  initial,
  effective,
  id,
  quick,
  parseConfig,
  newHost,
  upsert,
  type Host,
  type Vault,
  type Launch,
  type Entry,
  type Snippet,
  type Workspace,
} from "./model";
import { Btn, I, Empty, Dialog, actions, formatDate } from "./controls";
import { Editor, type Edit } from "./edit";
import { Console, type Tab, type Pane, focus, send, insert } from "./terminal";
import { theme, mark, names, presets } from "./theme";
import { call, notify, report, errorText, windows, platform } from "./bridge";
import "./style.css";
import { Files } from "./files";
import { Divider } from "./divider";
import { Updates, useUpdateRestart } from "./updates";
import { Journal, Composer } from "./journal";
import { DeviceRows, Endpoint, type SyncHost, type SyncRow } from "./controls";
declare const __VERSION__: string;
interface KnownHost {
  host: string;
  algorithm: string;
  marker: "@revoked" | "@cert-authority" | null;
  fingerprint: string;
}
const getPages = () =>
  ({
    hosts: [tr("Hosts"), Server],
    files: ["SFTP", FolderSync],
    workspaces: [tr("Workspaces"), PanelsTopLeft],
    identities: [tr("Keys & identities"), KeyRound],
    rules: [tr("Port forwarding"), Network],
    snippets: [tr("Snippets"), FileCode2],
    known: [tr("Known hosts"), ShieldCheck],
    history: [tr("Connection history"), History],
    logs: [tr("Session logs"), ScrollText],
    devices: [tr("Device sync"), FolderSync],
    settings: [tr("Settings"), Settings],
  }) satisfies Record<string, [string, IconNode]>;
type Page = keyof ReturnType<typeof getPages>;
const getShells = (): Launch[] =>
  windows
    ? [
        { kind: "powershell", title: "PowerShell" },
        { kind: "cmd", title: tr("Command Prompt") },
        { kind: "wsl", title: "WSL" },
      ]
    : [{ kind: "shell", title: "Shell" }];
function launchFor(v: Vault, h: Host): Launch {
  return { kind: h.protocol, host: effective(v, h), title: h.name };
}
const contains = (s: string, q: string) =>
  s
    .toLocaleLowerCase(currentLocale())
    .includes(q.trim().toLocaleLowerCase(currentLocale()));

function Locked({
  unlock,
  palette = 0,
}: {
  unlock: () => void;
  palette?: number;
}) {
  const [error, fail] = useState("");
  const [busy, wait] = useState(false);
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const d = dialog.current!;
    d.showModal();
    return () => d.close();
  }, []);
  return (
    <dialog class="locked" ref={dialog} onCancel={(e) => e.preventDefault()}>
      <img src={mark(palette, true)} alt="spacelibre" />
      <h2>{tr("App locked")}</h2>
      <button
        class="primary"
        disabled={busy}
        onClick={() => {
          wait(true);
          call("verify")
            .then(unlock)
            .catch((e) => {
              fail(errorText(e));
              wait(false);
            });
        }}
      >
        <I icon={LockKeyhole} />
        {tr("Unlock with Windows Hello")}
      </button>
      {error && <div>{error}</div>}
    </dialog>
  );
}
type SyncProfile = { id: string; host: SyncHost };
type Linked = {
  account: string;
  rows: SyncRow[];
  all?: boolean;
  personal?: boolean;
  upload?: boolean;
  expired?: boolean;
};
function syncProfiles(v: Vault): SyncProfile[] {
  return v.hosts
    .filter((h) => h.protocol === "ssh")
    .map((h) => {
      const { name, address, user, port } = effective(v, h);
      return { id: h.id, host: { name, address, user, port } };
    });
}

function App({ vault }: { vault: Vault }) {
  const [linked, link] = useState<Linked>();
  const [selected, selectDevices] = useState<SyncProfile[]>([]);
  const [approved, approve] = useState<SyncProfile[]>([]);
  const [syncError, setSyncError] = useState(false);
  const [syncing, setSyncing] = useState(false);
  const working = useRef(false);
  const [lastSync, setLastSync] = useState(0);
  const [locked, lock] = useState(false);
  const [v, set] = useState(vault);
  const ref = useRef(vault);
  const pages = getPages(),
    shells = getShells();
  const createTitle: Partial<Record<Page, string>> = {
    identities: tr("New identity"),
    rules: tr("New port forwarding"),
    workspaces: tr("New workspace"),
    snippets: tr("New command snippet"),
  };
  const emptyTitle: Partial<Record<Page, string>> = {
    identities: tr("No identities"),
    rules: tr("No forwarding rules"),
    workspaces: tr("No workspaces"),
    snippets: tr("No snippets"),
  };
  const [engine, setEngine] = useState<string>();
  const [error, setError] = useState("");
  const [notice, tell] = useState("");
  const [page, setPage] = useState<Page>("hosts");
  const [group, selectGroup] = useState("");
  const [saved, favorites] = useState(false);
  const [query, search] = useState("");
  const [edit, form] = useState<Edit>();
  const [tabs, setTabs] = useState<Tab[]>([]);
  const [current, activate] = useState("");
  const [collapsed, collapse] = useState(false);
  const [broadcast, cast] = useState(false);
  const [connect, showConnect] = useState(false);
  const [split, showSplit] = useState(false);
  const [snippet, choose] = useState<Snippet>();
  const [known, keys] = useState<KnownHost[]>([]);
  const [imports, preview] = useState<Host[]>();
  const [browser, browse] = useState<Host>();
  const [address, setAddress] = useState("");
  const [compose, showComposer] = useState(false);
  const active = tabs.find((t) => t.id === current);
  const pane =
    active?.panes.find((p) => p.id === active.selected) || active?.panes[0];
  const home = !active;
  useUpdateRestart(
    Boolean(
      locked ||
      error ||
      tabs.length ||
      edit ||
      browser ||
      imports ||
      compose ||
      connect ||
      snippet ||
      address ||
      query,
    ),
  );
  const openPanes = tabs
    .flatMap((t) => t.panes)
    .filter((p) => !["forward", "keygen"].includes(p.kind));
  useLayoutEffect(() => {
    theme(v);
  }, [v.palette, v.dark]);
  useEffect(() => {
    let timer: number;
    function fn(e: Event) {
      tell((e as CustomEvent).detail);
      clearTimeout(timer);
      timer = window.setTimeout(() => tell(""), 3500);
    }
    window.addEventListener("notice", fn);
    return () => window.removeEventListener("notice", fn);
  }, []);
  function update(part: Partial<Vault>) {
    const next = { ...ref.current, ...part };
    ref.current = next;
    set(next);
    call("save", next)
      .then(() => setError(""))
      .catch((e) => setError(errorText(e)));
  }
  const [syncLogin, showLogin] = useState("");
  const [imported, setImported] = useState<number>();
  const [loginCopied, copiedLogin] = useState(false);
  useEffect(() => {
    if (!syncLogin) return;
    if (locked || page !== "devices") {
      showLogin("");
      return;
    }
    const timer = setTimeout(() => showLogin(""), 60000);
    return () => clearTimeout(timer);
  }, [locked, page, syncLogin]);
  const [password, setPassword] = useState("");
  const [quickPassword, showPassword] = useState("");
  const [copied, markCopied] = useState(false);
  const [openFailed, markFailed] = useState(false);
  const queuedQuick = useRef(false);
  useEffect(() => {
    if (!quickPassword) return;
    const timer = window.setTimeout(() => showPassword(""), 300000);
    return () => clearTimeout(timer);
  }, [quickPassword]);
  const [peer, setPeer] = useState<{ ip: string; os: string }>();
  async function syncDevices(
    intent:
      | "quick"
      | "personal"
      | "personal_login"
      | "personal_code"
      | "personal_remove"
      | "restore"
      | "all"
      | "begin"
      | "poll"
      | "cancel"
      | "resume"
      | "refresh"
      | "select"
      | "stop",
    recovery?: string,
  ) {
    if (locked) return;
    if (working.current) {
      if (intent === "quick") queuedQuick.current = true;
      return;
    }
    working.current = true;
    setSyncing(true);
    const current = ref.current;
    try {
      const data = await call<
        | (Linked & {
            code?: string;
            login?: string;
            recovered?: { host: SyncHost; credential?: string | null }[];
            quick?: string;
            approved: SyncProfile[];
            peer?: { ip: string; os: string };
          })
        | null
      >("desktopLink", {
        profiles: syncProfiles(current),
        recovery,
        intent,
        selected: intent === "select" ? selected : [],
        history: current.history
          .filter((r) => r.kind === "ssh" && r.hostId)
          .map(({ id, date, hostId }) => ({ id, date, hostId })),
      });
      if (data?.login) {
        showLogin(data.login);
        copiedLogin(false);
        delete data.login;
        if (intent === "personal_code") {
          setSyncError(false);
          return;
        }
      } else if (intent !== "resume" && intent !== "refresh") showLogin("");
      if (data?.recovered) {
        const currentProfiles = syncProfiles(ref.current);
        const additions = data.recovered
          .filter(
            ({ host }) =>
              !currentProfiles.some(
                (p) =>
                  p.host.user === host.user &&
                  p.host.port === host.port &&
                  p.host.address.toLowerCase() === host.address.toLowerCase(),
              ),
          )
          .map(({ host, credential }) => ({
            ...newHost(),
            ...host,
            credential: credential ?? "",
          }));
        delete data.recovered;
        if (additions.length)
          update({ hosts: [...ref.current.hosts, ...additions] });
        setImported(additions.length);
        showPassword("");
      } else if (intent === "stop" || intent === "personal_remove")
        setImported(undefined);
      setPassword(data?.code || "");
      if (data?.quick) {
        const oneTime = data.quick;
        delete data.quick;
        showPassword(oneTime);
        markCopied(false);
        markFailed(false);
        try {
          await navigator.clipboard.writeText(oneTime);
          markCopied(true);
        } catch {
          /* The password stays selectable even if clipboard access is denied. */
        }
        try {
          await call("openQuick");
        } catch {
          markFailed(true);
        }
      } else if (!data || intent === "restore") showPassword("");
      if (data?.peer) setPeer(data.peer);
      if (data && !data.code) {
        link(data);
        approve(data.approved);
        if (
          intent !== "refresh" ||
          (data.all && JSON.stringify(selected) === JSON.stringify(approved))
        )
          selectDevices(data.approved);
        setLastSync(Date.now());
      } else if (!data) {
        link(undefined);
        selectDevices([]);
        approve([]);
      }
      setSyncError(false);
    } catch {
      if (
        !linked?.personal &&
        (intent === "stop" || intent === "refresh" || intent === "cancel")
      ) {
        link(undefined);
        selectDevices([]);
        approve([]);
      }
      setPassword("");
      showPassword("");
      setSyncError(true);
    } finally {
      working.current = false;
      setSyncing(false);
      if (queuedQuick.current) {
        queuedQuick.current = false;
        if (intent !== "quick") void syncDevices("quick");
      }
    }
  }
  useEffect(() => {
    if (window.ipc) void syncDevices("resume");
  }, []);
  useEffect(() => {
    if ((!linked && !password) || linked?.expired || locked || syncError)
      return;
    const timer = window.setInterval(
      () => void syncDevices(password ? "poll" : "refresh"),
      password ? 3000 : 15000,
    );
    return () => window.clearInterval(timer);
  }, [linked, locked, syncError, password]);
  useEffect(() => {
    const available = syncProfiles(v).map((p) => JSON.stringify(p));
    const keep = (p: SyncProfile) => available.includes(JSON.stringify(p));
    selectDevices((prev) => prev.filter(keep));
    approve((prev) => prev.filter(keep));
  }, [v.hosts, v.groups, v.identities]);
  const reloadKnown = () =>
    call<KnownHost[]>("known")
      .then(keys)
      .catch((e) => {
        keys([]);
        report(e);
      });
  function languagePicker(compact = false) {
    return (
      <label class={compact ? "language compact-picker" : "language"}>
        {compact ? (
          <>
            <I icon={Languages} size={17} />
            <span dir="auto">{languages[currentLocale()]}</span>
          </>
        ) : (
          tr("Interface language")
        )}
        <select
          aria-label={tr("Interface language")}
          name="language"
          value={v.language}
          onChange={(e) => {
            const language = e.currentTarget.value as Preference;
            void setLanguage(language)
              .then((resolved) => {
                if (!resolved) return;
                if (window.ipc) void call("language", resolved).catch(report);
                update({ language });
              })
              .catch(report);
          }}
        >
          <option value="auto">{tr("System language")}</option>
          {Object.entries(languages).map(([key, label]) => (
            <option value={key} lang={key} dir="auto">
              {label}
            </option>
          ))}
        </select>
      </label>
    );
  }
  async function toggleHello() {
    try {
      if (
        !v.hello &&
        !confirm(
          tr(
            "Windows Hello will be required at startup and after locking. Make sure your PIN or biometrics will remain available.",
          ),
        )
      )
        return;
      await call("verify");
      const next = { ...ref.current, hello: !v.hello };
      await call("save", next);
      ref.current = next;
      set(next);
    } catch (e) {
      report(e);
    }
  }
  function go(p: Page) {
    activate("");
    cast(false);
    setPage(p);
    search("");
    selectGroup("");
    favorites(false);
    if (p === "known") reloadKnown();
    if (p === "devices" && !password && !locked) {
      if (linked) {
        void syncDevices("refresh");
        if (!linked.personal)
          void call("openQuick").catch(() => markFailed(true));
      }
    }
  }
  function switchTab(t?: Tab) {
    cast(false);
    activate(t?.id || "");
    if (t) focus(t.selected || t.panes[0].id);
  }
  function selectPane(tab: Tab, chosen: Pane) {
    if (tab.id !== current || tab.selected === chosen.id) return;
    setTabs((all) =>
      all.map((t) => (t.id === tab.id ? { ...t, selected: chosen.id } : t)),
    );
  }
  function maximize() {
    if (!active || active.panes.length < 2) return;
    setTabs(upsertTab(tabs, { ...active, focus: !active.focus }));
    if (pane) focus(pane.id);
  }
  function resize(t: Tab, index: number, left: number, right: number) {
    setTabs((all) =>
      all.map((item) => {
        if (item.id !== t.id || item.panes.length !== t.panes.length)
          return item;
        const sizes = item.panes.map((_, i) => item.sizes?.[i] ?? 1);
        sizes.splice(index, 2, left, right);
        return { ...item, sizes };
      }),
    );
  }
  function workspaceId(p: Pane) {
    if (shells.some((l) => l.kind === p.kind)) return "local:" + p.kind;
    if (
      p.host &&
      p.kind === p.host.protocol &&
      v.hosts.some((h) => h.id === p.host!.id)
    )
      return p.host.id;
    return "";
  }
  function saveWorkspace(t: Tab) {
    const ids = t.panes.map(workspaceId);
    if (!ids.every(Boolean)) return;
    const name = prompt(
      tr("Save workspace"),
      t.panes.map((p) => p.title).join(" · "),
    )?.trim();
    if (name)
      update({
        workspaces: [
          ...v.workspaces,
          {
            id: id(),
            name,
            ids,
            vertical: t.vertical,
            sizes: t.sizes,
            focus: t.focus,
            selected: Math.max(
              0,
              t.panes.findIndex((p) => p.id === t.selected),
            ),
          },
        ],
      });
  }
  function templateItems(w: Workspace): Launch[] {
    return w.ids.flatMap((key) => {
      const local = shells.find((s) => "local:" + s.kind === key);
      if (local) return [local];
      const h = byId(key);
      return h ? [launchFor(v, h)] : [];
    });
  }
  const canDuplicate =
    pane && !["keygen", "forward", "serial"].includes(pane.kind);
  function duplicate(into = false) {
    if (!pane || !canDuplicate) return;
    launch(
      [
        {
          kind: pane.kind,
          title: pane.title,
          host: pane.host ? { ...pane.host, startup: "" } : undefined,
        },
      ],
      active?.vertical,
      into,
    );
  }
  function launch(
    items: Launch[],
    vertical = false,
    into = false,
    template?: Workspace,
  ) {
    if (!items.length) return;
    const panes = items.map((l) => ({ ...l, id: id() }));
    const tab: Tab =
      into && active
        ? {
            ...active,
            vertical,
            panes: [...active.panes, ...panes],
            focus: false,
            selected: panes[0].id,
          }
        : {
            id: id(),
            panes,
            vertical,
            sizes: template?.sizes,
            focus: !!template?.focus && panes.length > 1,
            selected: (panes[template?.selected ?? 0] ?? panes[0]).id,
          };
    setTabs(upsertTab(tabs, tab));
    activate(tab.id);
    cast(false);
    showConnect(false);
    const history = items
      .filter((l) => l.kind !== "keygen")
      .map((l) => ({
        id: id(),
        name: l.title,
        kind: l.kind,
        hostId: l.host?.id,
        date: Date.now(),
      }));
    if (history.length)
      update({ history: [...history, ...v.history].slice(0, 300) });
  }
  function closeTab(t: Tab, which?: Pane) {
    if (
      !confirm(
        which
          ? tr("Close this pane?")
          : tr("Close all connections in this tab?"),
      )
    )
      return;
    const rest = t.panes.filter((p) => which && which.id !== p.id);
    const remaining = rest.length
      ? {
          ...t,
          panes: rest,
          sizes: t.sizes?.filter((_, i) => t.panes[i]?.id !== which?.id),
          focus: rest.length > 1 && t.focus,
          selected: rest.find((p) => p.id === t.selected)?.id ?? rest[0].id,
        }
      : undefined;
    const next = remaining
      ? upsertTab(tabs, remaining)
      : tabs.filter((x) => x !== t);
    setTabs(next);
    cast(false);
    if (t === active) switchTab(remaining || next.at(-1));
  }
  function newConnection(isSplit = false) {
    showSplit(isSplit);
    showConnect(true);
  }
  useLayoutEffect(() => {
    const workspaceKeys = (e: KeyboardEvent) => {
      if (e.isComposing || document.querySelector("dialog[open]")) return;
      if (e.ctrlKey && ["PageUp", "PageDown"].includes(e.code) && tabs.length) {
        const sign = e.code === "PageUp" ? -1 : 1;
        switchTab(
          tabs[
            active
              ? (tabs.indexOf(active) + sign + tabs.length) % tabs.length
              : sign > 0
                ? 0
                : tabs.length - 1
          ],
        );
      } else if (!active || !pane) return;
      else if (
        e.ctrlKey &&
        e.altKey &&
        ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(e.code)
      ) {
        const step = ["ArrowLeft", "ArrowUp"].includes(e.code) ? -1 : 1;
        const p =
          active.panes[
            (active.panes.indexOf(pane) + step + active.panes.length) %
              active.panes.length
          ];
        selectPane(active, p);
        focus(p.id);
      } else if (e.ctrlKey && e.shiftKey && e.code === "Enter") maximize();
      else if (e.shiftKey && (e.ctrlKey || e.altKey) && e.code === "KeyD")
        duplicate(e.altKey);
      else return;
      e.preventDefault();
      e.stopPropagation();
    };
    const fn = (e: KeyboardEvent) => {
      if (document.querySelector("dialog[open]") || !e.ctrlKey) return;
      if (e.shiftKey && e.code === "KeyP" && pane && !broadcast) {
        e.preventDefault();
        showComposer(true);
      }
      if (e.key.toLowerCase() === "k") {
        e.preventDefault();
        newConnection();
      }
      if (e.key.toLowerCase() === "t") {
        e.preventDefault();
        launch([shells[0]]);
      }
      if (e.key.toLowerCase() === "w" && active) {
        e.preventDefault();
        closeTab(active);
      }
    };
    window.addEventListener("keydown", workspaceKeys, true);
    window.addEventListener("keydown", fn);
    return () => {
      window.removeEventListener("keydown", fn);
      window.removeEventListener("keydown", workspaceKeys, true);
    };
  });
  const remove = (
    section:
      "hosts" | "groups" | "identities" | "rules" | "snippets" | "workspaces",
    r: Entry,
  ) => {
    if (section === "hosts" && v.rules.some((f) => f.hostId === r.id))
      return notify(
        tr("Remove the forwarding rules that use this host first."),
      );
    if (
      section === "identities" &&
      [...v.hosts, ...v.groups].some((h) => h.identity === r.id)
    )
      return notify(tr("Remove this identity from hosts and groups first."));
    if (
      section === "groups" &&
      (v.hosts.some((h) => h.group === r.id) ||
        v.groups.some((g) => g.parent === r.id))
    )
      return notify(
        tr("Move the hosts and subgroups out of this group first."),
      );
    if (confirm(format("Delete “{name}”?", { name: r.name }))) {
      const change: Partial<Vault> = {
        [section]: v[section].filter((x) => x.id !== r.id),
      };
      if (section === "hosts")
        change.workspaces = v.workspaces.map((w) => ({
          ...w,
          ids: w.ids.filter((i) => i !== r.id),
          sizes: w.sizes?.filter((_, i) => w.ids[i] !== r.id),
          selected: w.ids.includes(r.id) ? 0 : w.selected,
        }));
      update(change);
    }
  };
  function connectQuick(raw: string) {
    try {
      const h = quick(raw);
      if (/^sftp:\/\//i.test(raw.trim())) {
        browse(h);
        showConnect(false);
        setAddress("");
        return;
      }
      launch([launchFor(v, h)], !!active?.vertical, split && connect);
      setAddress("");
    } catch (e) {
      if (connect) alert(errorText(e));
      else report(e);
    }
  }
  const importConfig = () =>
    call<string>("import")
      .then((raw) => {
        if (raw) {
          const hosts = parseConfig(raw);
          if (hosts.length) preview(hosts);
          else notify(tr("No individual hosts to import"));
        }
      })
      .catch(report);
  const groupName = v.groups.find((g) => g.id === group)?.name;
  const groups = v.groups.filter(
    (g) => !saved && (query ? contains(g.name, query) : g.parent === group),
  );
  const hosts = v.hosts.filter(
    (h) =>
      (saved ? h.favorite : query || !group || h.group === group) &&
      contains(
        [h.name, h.address, h.tags, h.user, h.protocol].join(" "),
        query,
      ),
  );
  if (v.sort)
    hosts.sort((a, b) => a.name.localeCompare(b.name, currentLocale()));
  const hostForm = () => form({ type: "host", group });
  const byId = (key: string | undefined) => v.hosts.find((h) => h.id === key);
  const connectHost = (h: Host) => launch([launchFor(v, h)]);
  const [title, icon] = pages[page];
  const collection = <T extends Entry>(
    rows: T[],
    detail: string,
    create: () => void,
    content: (r: T) => ComponentChildren,
    modify: (r: T) => void,
    erase: (r: T) => void,
    extra?: ComponentChildren,
  ) => (
    <>
      <div class="row">
        <button class="primary" onClick={create}>
          <I icon={Plus} />
          {createTitle[page]}
        </button>
        {extra}
      </div>
      {!rows.length ? (
        <Empty icon={icon} title={emptyTitle[page] || title} detail={detail} />
      ) : (
        <section class="rows">
          {rows.map((r) => (
            <article key={r.id}>
              <div class="tile">
                <I icon={icon} />
              </div>
              <div class="grow">
                <b>{r.name}</b>
              </div>
              {content(r)}
              <Btn icon={Pencil} title={tr("Edit")} onClick={() => modify(r)} />
              <Btn
                icon={Trash2}
                title={tr("Delete")}
                onClick={() => erase(r)}
              />
            </article>
          ))}
        </section>
      )}
    </>
  );
  function homeView() {
    switch (page) {
      case "files":
        return (
          <>
            <form
              class="line"
              onSubmit={(e) => {
                e.preventDefault();
                connectQuick("sftp://" + address.replace(/^sftp:\/\//i, ""));
              }}
            >
              <input
                placeholder="user@hostname:22"
                value={address}
                required
                onInput={(e) => setAddress(e.currentTarget.value)}
              />
              <button class="primary">{tr("Connect via SFTP")}</button>
            </form>
            <section class="rows">
              {v.hosts
                .filter((h) => h.protocol === "ssh")
                .map((h) => (
                  <article>
                    <I icon={FolderOpen} />
                    <b class="grow">{h.name}</b>
                    <code>{h.address}</code>
                    <button onClick={() => browse(effective(v, h))}>
                      {tr("Browse files")}
                    </button>
                  </article>
                ))}
            </section>
            {!v.hosts.some((h) => h.protocol === "ssh") && (
              <Empty
                icon={FolderSync}
                title={tr("Connect to a file server")}
                detail={tr(
                  "Enter an address above or choose a saved SSH host.",
                )}
              >
                <button onClick={hostForm}>{tr("New host")}</button>
              </Empty>
            )}
          </>
        );
      case "hosts":
        return (
          <>
            <section class="quick">
              <svg
                class="orbit"
                viewBox="0 0 1000 180"
                preserveAspectRatio="xMidYMid slice"
                aria-hidden="true"
              >
                <defs>
                  <linearGradient id="arc">
                    <stop stop-color="var(--primary)" stop-opacity="0" />
                    <stop offset=".7" stop-color="var(--primary)" />
                    <stop offset="1" stop-color="var(--secondary)" />
                  </linearGradient>
                </defs>
                {[0, 1, 2, 3, 4].map((i) => (
                  <ellipse
                    cx="734"
                    cy="110"
                    rx={355 + i * 13}
                    ry={81 + i * 13}
                    fill="none"
                    stroke="url(#arc)"
                    stroke-width={i === 1 ? 2 : 1}
                    transform="rotate(-22 734 110)"
                    opacity={0.54 - i * 0.075}
                  />
                ))}
                <circle cx="858" cy="141" r="5" fill="var(--secondary)" />
                <circle cx="552" cy="31" r="4" fill="var(--accent)" />
              </svg>
              <form
                class="connect line"
                onSubmit={(e) => {
                  e.preventDefault();
                  connectQuick(address);
                }}
              >
                <I icon={SquareTerminal} size={21} />
                <input
                  value={address}
                  onInput={(e) => setAddress(e.currentTarget.value)}
                  required
                  placeholder={tr("Quick connect") + "　user@hostname:22"}
                  aria-label={tr("Quick connect")}
                  spellcheck={false}
                />
                <button class="primary">
                  {tr("Connect")}
                  <I icon={ArrowRight} size={16} />
                </button>
              </form>
              <div class="shells">
                <span>{tr("Local terminal")}</span>
                {shells.map((l, i) => (
                  <button data-shell={l.kind} onClick={() => launch([l])}>
                    <I icon={[Terminal, Command, Monitor][i]} size={16} />
                    {l.title}
                  </button>
                ))}
              </div>
            </section>
            <div class="row toolbar">
              <button class="primary" onClick={hostForm}>
                <I icon={Plus} />
                {tr("New host")}
              </button>
              <button onClick={() => form({ type: "group", parent: group })}>
                <I icon={FolderPlus} />
                {tr("New group")}
              </button>
              <div class="grow" />
              <div class="line filter">
                <I icon={Search} size={16} />
                <input
                  aria-label={tr("Filter hosts")}
                  value={query}
                  onInput={(e) => search(e.currentTarget.value)}
                  placeholder={tr("Search hosts or tags")}
                />
              </div>
              <Btn
                icon={Star}
                title={tr("Favorites only")}
                active={saved}
                onClick={() => favorites(!saved)}
              />
              <Btn
                icon={ArrowDownAZ}
                title={tr("Sort by name")}
                active={v.sort}
                onClick={() => update({ sort: !v.sort })}
              />
              <Btn
                icon={v.list ? LayoutGrid : List}
                title={v.list ? tr("Grid view") : tr("List view")}
                onClick={() => update({ list: !v.list })}
              />
            </div>
            {groupName && (
              <div class="row">
                <button onClick={() => selectGroup("")}>
                  {tr("All hosts")}
                </button>
                <I icon={ChevronRight} />
                {groupName}
              </div>
            )}
            {groups.length > 0 && (
              <>
                <h3>
                  {tr("Groups")} <small>{groups.length}</small>
                </h3>
                <div class="grid">
                  {groups.map((g) => (
                    <article key={g.id}>
                      <button
                        class="plain grow"
                        onClick={() => {
                          selectGroup(g.id);
                          search("");
                        }}
                      >
                        <I icon={Folder} />
                        {g.name}
                      </button>
                      <Btn
                        icon={Pencil}
                        title={tr("Edit group")}
                        onClick={() => form({ type: "group", item: g })}
                      />
                      <Btn
                        icon={Trash2}
                        title={tr("Delete group")}
                        onClick={() => remove("groups", g)}
                      />
                    </article>
                  ))}
                </div>
              </>
            )}
            <div class="row">
              <h3>
                {saved
                  ? tr("Favorite hosts")
                  : groupName
                    ? tr("Hosts in group")
                    : tr("All hosts")}{" "}
                <small>{hosts.length}</small>
              </h3>
              <div class="grow" />
              <button class="link" onClick={importConfig}>
                <I icon={Import} size={16} />
                {tr("Import SSH config")}
              </button>
            </div>
            {hosts.length === 0 ? (
              <Empty
                icon={Server}
                title={
                  query || saved
                    ? tr("No matching hosts")
                    : tr("Manage your connections")
                }
                detail={
                  query || saved
                    ? tr(
                        "Try a different search or disable the favorites filter.",
                      )
                    : tr(
                        "Save servers, jump hosts and serial ports for quick access.",
                      )
                }
              >
                {!query && !saved && (
                  <button onClick={hostForm}>
                    <I icon={Plus} />
                    {tr("Add host")}
                  </button>
                )}
              </Empty>
            ) : (
              <section class={v.list ? "rows" : "grid"}>
                {hosts.map((h) => {
                  const info = effective(v, h);
                  return (
                    <article key={h.id} class="host">
                      <button
                        class="plain grow"
                        onClick={() => connectHost(h)}
                        title={tr("Connect to host")}
                      >
                        <div class="tile">
                          <I icon={HardDrive} />
                        </div>
                        <div class="grow">
                          <b>{h.name}</b>
                          <code>
                            {info.user && info.user + "@"}
                            {h.address}
                            {h.protocol !== "serial" && ":" + info.port}
                          </code>
                        </div>
                      </button>
                      <div class="row">
                        <small>{h.protocol.toUpperCase()}</small>
                        <span class="grow tags">{h.tags}</span>
                        {h.protocol === "ssh" && (
                          <Btn
                            title={tr("Browse SFTP")}
                            icon={FolderOpen}
                            onClick={() => browse(info)}
                          />
                        )}
                        <Btn
                          title={tr("Favorite")}
                          active={h.favorite}
                          icon={Star}
                          onClick={() =>
                            update({
                              hosts: upsert(v.hosts, {
                                ...h,
                                favorite: !h.favorite,
                              }),
                            })
                          }
                        />
                        <Btn
                          title={tr("Duplicate host")}
                          icon={Copy}
                          onClick={() =>
                            form({
                              type: "host",
                              item: {
                                ...h,
                                credential: "",
                                id: id(),
                                name: format("Copy of {name}", {
                                  name: h.name,
                                }),
                              },
                            })
                          }
                        />
                        <Btn
                          title={tr("Edit host")}
                          icon={Pencil}
                          onClick={() => form({ type: "host", item: h })}
                        />
                        <Btn
                          title={tr("Delete host")}
                          icon={Trash2}
                          onClick={() => remove("hosts", h)}
                        />
                      </div>
                    </article>
                  );
                })}
              </section>
            )}
          </>
        );
      case "identities":
        return collection(
          v.identities,
          tr(
            "Reuse a username, private key path and SSH certificate across hosts.",
          ),
          () => form({ type: "identity" }),
          (r) => (
            <code>
              {r.user}　{r.key || "SSH Agent"}
            </code>
          ),
          (item) => form({ type: "identity", item }),
          (r) => remove("identities", r),
          <button onClick={() => form({ type: "keygen" })}>
            <I icon={KeyRound} />
            {tr("Generate key")}
          </button>,
        );
      case "snippets":
        return collection(
          v.snippets,
          tr(
            "Save commands with parameters and send them to multiple sessions.",
          ),
          () => form({ type: "snippet" }),
          (r) => (
            <>
              <code>
                {r.folder}　{r.body}
              </code>
              <Btn
                title={tr("Copy command")}
                icon={Copy}
                onClick={() =>
                  navigator.clipboard
                    .writeText(r.body)
                    .then(() => notify(tr("Copied")))
                    .catch(report)
                }
              />
              <Btn
                title={tr("Send to sessions")}
                icon={Play}
                onClick={() => choose(r)}
              />
            </>
          ),
          (item) => form({ type: "snippet", item }),
          (r) => remove("snippets", r),
        );
      case "rules":
        return collection(
          v.rules,
          tr("Use a saved SSH host for local, remote or dynamic forwarding."),
          () => form({ type: "rule" }),
          (r) => {
            const h = byId(r.hostId);
            return (
              <>
                <code>
                  {h?.name} ·{" "}
                  {
                    {
                      local: tr("Local forwarding"),
                      remote: tr("Remote forwarding"),
                      dynamic: tr("Dynamic SOCKS"),
                    }[r.mode]
                  }{" "}
                  · {r.listen}
                  {r.mode !== "dynamic" &&
                    " → " + r.target + ":" + r.destination}
                </code>
                <button
                  disabled={!h || h.protocol !== "ssh"}
                  onClick={() =>
                    h &&
                    launch([
                      {
                        kind: "forward",
                        host: effective(v, h),
                        rule: r,
                        title: r.name,
                      },
                    ])
                  }
                >
                  <I icon={Play} />
                  {tr("Start")}
                </button>
              </>
            );
          },
          (item) => form({ type: "rule", item }),
          (r) => remove("rules", r),
        );
      case "workspaces":
        return collection(
          v.workspaces,
          tr("Save hosts and the split direction to open them together."),
          () => form({ type: "workspace" }),
          (w) => (
            <>
              <span>
                {tr("Workspaces")} · {w.ids.length}
              </span>
              <button
                disabled={
                  !w.ids.length || templateItems(w).length !== w.ids.length
                }
                onClick={() => launch(templateItems(w), w.vertical, false, w)}
              >
                <I icon={ArrowUpRight} />
                {tr("Open")}
              </button>
            </>
          ),
          (item) => form({ type: "workspace", item }),
          (r) => remove("workspaces", r),
        );
      case "logs":
        return <Journal v={v} update={update} />;
      case "history":
        return v.history.length ? (
          <>
            <div class="row">
              <button
                onClick={() =>
                  confirm(tr("Delete connection history?")) &&
                  update({ history: [] })
                }
              >
                {tr("Clear history")}
              </button>
              <span class="hint">
                {tr(
                  "Only connection requests are recorded. Keystrokes are not recorded.",
                )}
              </span>
            </div>
            <section class="rows">
              {v.history.map((r) => {
                const h = byId(r.hostId),
                  local = shells.find((s) => s.kind === r.kind);
                return (
                  <article>
                    <I icon={History} />
                    <b class="grow">{r.name}</b>
                    <small>{r.kind}</small>
                    <code>{formatDate(r.date)}</code>
                    {(local || (h && r.kind !== "forward")) && (
                      <Btn
                        title={tr("Reopen")}
                        icon={Play}
                        onClick={() => launch([local || launchFor(v, h!)])}
                      />
                    )}
                  </article>
                );
              })}
            </section>
          </>
        ) : (
          <Empty
            icon={icon}
            title={tr("No connection history")}
            detail={tr("The last 300 connection requests are stored.")}
          />
        );
      case "known": {
        const matches = known.filter(
          (k) =>
            contains([k.host, k.algorithm, k.marker].join(" "), query) ||
            k.fingerprint.includes(query.trim()),
        );
        const prompt = tr("Search hosts, algorithms or fingerprints");
        return (
          <>
            <div class="toolbar row known-tools">
              <div class="line filter">
                <I icon={Search} />
                <input
                  type="search"
                  aria-label={prompt}
                  placeholder={prompt}
                  value={query}
                  onInput={(event) => search(event.currentTarget.value)}
                />
              </div>
              <button onClick={reloadKnown}>
                <I icon={RefreshCw} />
                {tr("Refresh")}
              </button>
              <span class="hint">
                {tr("OpenSSH known_hosts for this user")} · {matches.length}/
                {known.length}
              </span>
            </div>
            {matches.length ? (
              <section class="rows fingerprints">
                {matches.map(({ host, algorithm, marker, fingerprint }) => (
                  <article class={marker === "@revoked" ? "revoked" : ""}>
                    <I
                      icon={marker === "@revoked" ? ShieldAlert : Fingerprint}
                      size={22}
                    />
                    <div class="grow">
                      <div class="row">
                        <code>{host}</code>
                        <small dir="ltr">{algorithm}</small>
                        {marker && <strong dir="ltr">{marker}</strong>}
                      </div>
                      <code>{fingerprint}</code>
                    </div>
                    <Btn
                      title={tr("Copy fingerprint")}
                      icon={Copy}
                      onClick={() =>
                        navigator.clipboard
                          .writeText(fingerprint)
                          .then(() => notify(tr("Copied")))
                          .catch(report)
                      }
                    />
                  </article>
                ))}
              </section>
            ) : (
              <Empty
                icon={icon}
                title={query ? tr("No matching hosts") : tr("No known hosts")}
                detail={tr(
                  "Verify the host fingerprint through a trusted channel before connecting.",
                )}
              />
            )}
          </>
        );
      }
      case "devices": {
        const profiles = syncProfiles(v);
        return (
          <section class="sync-view">
            {(!linked || linked.account === "PC") && !password && (
              <section class="sync-list personal-sync">
                <div class="sync-actions">
                  <button
                    class="primary"
                    disabled={
                      syncing || profiles.length > 100 || linked?.expired
                    }
                    onClick={() => {
                      if (
                        confirm(
                          tr(
                            "Sync current and future SSH hosts and saved passwords? Passwords are encrypted on this device. Public hosts become available in Web SSH.",
                          ) +
                            "\n" +
                            tr(
                              "The gateway can read host details and SSH request times. Private and team hosts need approval.",
                            ),
                        )
                      )
                        void syncDevices("personal");
                    }}
                  >
                    <I icon={linked?.upload ? Check : FolderSync} />
                    {tr("Personal sync")} · {profiles.length}
                  </button>
                  {linked?.personal && (
                    <>
                      <button
                        disabled={syncing}
                        onClick={() => void syncDevices("personal_code")}
                      >
                        {tr("Sync login")}
                      </button>
                      <button
                        disabled={syncing}
                        onClick={() => void syncDevices("personal_login")}
                      >
                        {tr("Restore on this device")}
                      </button>
                      <button
                        disabled={syncing}
                        onClick={() => {
                          if (
                            confirm(
                              tr(
                                "Delete encrypted backup and disable personal Web SSH?",
                              ),
                            )
                          )
                            void syncDevices("personal_remove");
                        }}
                      >
                        {tr("Delete")} · {tr("Encrypted backup")}
                      </button>
                    </>
                  )}
                </div>
                {!linked?.upload && (
                  <small>
                    {tr(
                      "Sync current and future SSH hosts and saved passwords? Passwords are encrypted on this device. Public hosts become available in Web SSH.",
                    )}
                  </small>
                )}
                {syncLogin && (
                  <div class="sync-list">
                    <strong>
                      {tr(
                        "Save username.password privately. Paste it on your other computer to restore.",
                      )}
                    </strong>
                    <div class="sync-actions">
                      <input
                        name="personalLogin"
                        type="password"
                        dir="ltr"
                        readOnly
                        autoComplete="off"
                        aria-label={tr("Sync login")}
                        value={syncLogin}
                      />
                      <button
                        onClick={() =>
                          void navigator.clipboard
                            .writeText(syncLogin)
                            .then(() => copiedLogin(true))
                            .catch(report)
                        }
                      >
                        {loginCopied ? tr("Copied") : tr("Copy login")}
                      </button>
                      <button onClick={() => showLogin("")}>
                        {tr("Close")}
                      </button>
                    </div>
                  </div>
                )}
                {!linked?.personal && !linked?.all && !approved.length && (
                  <form
                    class="sync-actions"
                    autoComplete="off"
                    onSubmit={(e) => {
                      e.preventDefault();
                      const code = String(
                        new FormData(e.currentTarget).get("personal") ?? "",
                      ).trim();
                      e.currentTarget.reset();
                      if (code) void syncDevices("personal_login", code);
                    }}
                  >
                    <input
                      name="personal"
                      autoComplete="off"
                      required
                      dir="ltr"
                      type="password"
                      placeholder={tr("Sync login")}
                      aria-label={tr("Sync login")}
                    />
                    <button type="submit" disabled={syncing}>
                      {tr("Restore on this device")}
                    </button>
                  </form>
                )}
                {imported !== undefined && (
                  <span role="status">
                    {tr("Import hosts")} · {imported}
                  </span>
                )}
              </section>
            )}
            <div class="sync-actions">
              <code dir="ltr">termius.spacelibre.cn</code>
              {!password && (
                <button
                  class="primary"
                  disabled={syncing}
                  onClick={() => void syncDevices("quick")}
                >
                  <I icon={ArrowUpRight} />
                  {tr("Quick sign-in")}
                </button>
              )}
              {linked && (
                <>
                  <strong dir="ltr">{linked.account}</strong>
                  <small>{formatDate(lastSync)}</small>
                  <button
                    disabled={syncing}
                    onClick={() => void syncDevices("refresh")}
                  >
                    {tr("Refresh")}
                  </button>
                  <button
                    disabled={syncing}
                    onClick={() => {
                      if (
                        linked.account === "PC" &&
                        (linked.rows.length || linked.personal) &&
                        !confirm(
                          linked.personal
                            ? tr(
                                "Save username.password privately. Paste it on your other computer to restore.",
                              ) +
                                " " +
                                tr("Stop sync") +
                                "?"
                            : tr(
                                "Save a recovery code before stopping. Without it, you may lose these records. Stop sync?",
                              ),
                        )
                      )
                        return;
                      void syncDevices("stop");
                    }}
                  >
                    {tr("Stop sync")}
                  </button>
                </>
              )}
            </div>
            {(!linked ||
              (linked.account === "PC" &&
                !linked.personal &&
                !linked.rows.length &&
                !linked.all)) &&
              !password && (
                <details class="sync-list">
                  <summary>{tr("Recovery code")}</summary>
                  <form
                    class="sync-actions"
                    autoComplete="off"
                    onSubmit={(e) => {
                      e.preventDefault();
                      const form = e.currentTarget;
                      const code = String(
                        new FormData(form).get("recovery") ?? "",
                      ).trim();
                      form.reset();
                      if (code) void syncDevices("restore", code);
                    }}
                  >
                    <input
                      name="recovery"
                      dir="ltr"
                      type="password"
                      required
                      autoComplete="off"
                      aria-label={tr("Recovery code")}
                    />
                    <button disabled={syncing} type="submit">
                      {tr("Import hosts")}
                    </button>
                  </form>
                </details>
              )}
            {openFailed && !quickPassword && (
              <span role="alert">https://termius.spacelibre.cn/quick</span>
            )}
            {quickPassword && (
              <section class="sync-list">
                <small>{tr("Stay signed in for up to 30 days")}</small>
                <div class="sync-actions">
                  <details open={!copied}>
                    <summary>{tr("One-time password")} · 5 min</summary>
                    <input
                      name="pair"
                      readOnly
                      autoComplete="off"
                      dir="ltr"
                      aria-label={tr("One-time password")}
                      value={quickPassword}
                      onFocus={(e) => e.currentTarget.select()}
                    />
                  </details>
                  {copied && <span role="status">{tr("Copied")}</span>}
                  <code dir="ltr">
                    {peer?.os} · IP {peer?.ip}
                  </code>
                </div>
                <code dir="ltr" style={{ userSelect: "text" }}>
                  https://termius.spacelibre.cn/quick
                </code>
                {openFailed && (
                  <span role="alert">
                    {tr("Failed")} · {tr("Quick sign-in")}
                  </span>
                )}
              </section>
            )}
            {syncError && (
              <span role="alert">
                {tr("Sync failed. Retry or pair again.")}
              </span>
            )}
            {!linked ? (
              <details class="sync-list" open={!!password || syncError}>
                <summary>{tr("Pair desktop")}</summary>
                <small>
                  {tr(
                    "Pairing replaces the previous desktop and lasts up to 30 days.",
                  )}
                </small>
                <p>
                  {tr(
                    "Paste the desktop password on the website under Device sync within 5 minutes.",
                  )}
                </p>
                {password ? (
                  <div class="sync-actions">
                    <label>
                      {tr("One-time password")} ·{" "}
                      <bdi dir="ltr">
                        {peer?.os} · IP {peer?.ip}
                      </bdi>
                      <input
                        name="pair"
                        readOnly
                        dir="ltr"
                        autoComplete="off"
                        value={password}
                        onFocus={(e) => e.currentTarget.select()}
                      />
                    </label>
                    <button
                      disabled={syncing}
                      onClick={() => void syncDevices("cancel")}
                    >
                      {tr("Cancel")}
                    </button>
                  </div>
                ) : (
                  <div class="sync-actions">
                    <button
                      class="primary"
                      disabled={syncing}
                      onClick={() => void syncDevices("begin")}
                    >
                      {tr("Generate password")}
                    </button>
                    {syncError && (
                      <button
                        disabled={syncing}
                        onClick={() => void syncDevices("resume")}
                      >
                        {tr("Retry")}
                      </button>
                    )}
                  </div>
                )}
              </details>
            ) : (
              <>
                {(profiles.length > 0 || linked.all) && (
                  <details class="sync-list" open={!linked.personal}>
                    <summary>{tr("Host details and history only")}</summary>
                    <small>
                      {tr(
                        "The gateway can read selected names, addresses, users, ports and SSH request times. No keys or passwords.",
                      )}
                    </small>
                    <div class="sync-actions">
                      <strong>{tr("Local vault")} · SSH</strong>
                      <button
                        class="primary"
                        disabled={syncing || profiles.length > 100}
                        onClick={() => void syncDevices("all")}
                      >
                        {linked.all && !linked.upload && <I icon={Check} />}
                        {tr("Sync all SSH hosts automatically")} ·{" "}
                        {profiles.length}
                      </button>
                      <button
                        disabled={syncing || selected.length > 100}
                        onClick={() => void syncDevices("select")}
                      >
                        {tr("Sync selected")} · {selected.length}
                      </button>
                    </div>
                    {profiles.map((p) => (
                      <label class="sync-actions sync-option" key={p.id}>
                        <input
                          type="checkbox"
                          disabled={syncing}
                          aria-label={p.host.name}
                          checked={selected.some((x) => x.id === p.id)}
                          onChange={(e) =>
                            selectDevices(
                              e.currentTarget.checked
                                ? [...selected, p]
                                : selected.filter((x) => x.id !== p.id),
                            )
                          }
                        />
                        <Endpoint host={p.host} />
                        {approved.some((x) => x.id === p.id) && (
                          <I icon={Check} />
                        )}
                      </label>
                    ))}
                  </details>
                )}
                <DeviceRows
                  rows={linked.rows}
                  action={({ host, matched }) => {
                    const existing = v.hosts.find((h) =>
                      profiles.some(
                        (p) =>
                          p.id === h.id &&
                          (!matched || p.id === matched) &&
                          p.host.user === host.user &&
                          p.host.address.toLowerCase() ===
                            host.address.toLowerCase() &&
                          p.host.port === host.port,
                      ),
                    );
                    return existing ? (
                      <button onClick={() => launch([launchFor(v, existing)])}>
                        {tr("Connect")}
                      </button>
                    ) : (
                      <button
                        disabled={syncing}
                        onClick={() => {
                          if (
                            !confirm(
                              tr("Add host") +
                                " · " +
                                host.name +
                                " · " +
                                host.user +
                                "@" +
                                host.address +
                                ":" +
                                host.port +
                                "?",
                            )
                          )
                            return;
                          const saved = { ...newHost(), ...host };
                          update({ hosts: [...ref.current.hosts, saved] });
                          void syncDevices("refresh");
                        }}
                      >
                        {tr("Add host")}
                      </button>
                    );
                  }}
                />
              </>
            )}
          </section>
        );
      }
      case "settings":
        return (
          <section class="settings">
            {languagePicker()}
            <Updates version={__VERSION__} />
            <div>
              <button
                onClick={() =>
                  engine
                    ? setEngine(undefined)
                    : void call<object>("engine")
                        .then((r) => setEngine(JSON.stringify(r, null, 2)))
                        .catch(report)
                }
              >
                {tr("SSH engine diagnostics")}
              </button>
              {engine && (
                <pre
                  dir="ltr"
                  style={{
                    maxHeight: "35vh",
                    overflow: "auto",
                    whiteSpace: "pre-wrap",
                    overflowWrap: "anywhere",
                    userSelect: "text",
                  }}
                >
                  {engine}
                </pre>
              )}
            </div>
            <h3>{tr("Appearance")}</h3>
            <div class="palette">
              {presets.map(({ colors: c }, i) => (
                <button
                  class={v.palette === i ? "active" : ""}
                  onClick={() => update({ palette: i })}
                >
                  <span
                    style={{ background: c.primary, borderColor: c.secondary }}
                  />
                  {names()[i]}
                  {i === v.palette && <I icon={Check} size={15} />}
                </button>
              ))}
            </div>
            <button onClick={() => update({ dark: !v.dark })}>
              <I icon={v.dark ? Sun : Moon} />
              {v.dark ? tr("Use light mode") : tr("Use dark mode")}
            </button>
            <h3>{tr("Terminal")}</h3>
            <div class="fields">
              <label>
                {tr("Font size")}
                <select
                  value={v.font}
                  onChange={(e) => update({ font: +e.currentTarget.value })}
                >
                  {[12, 13, 14, 15, 16, 18, 20, 22, 24, 28, 32].map((n) => (
                    <option>{n}</option>
                  ))}
                </select>
              </label>
              <label>
                {tr("Cursor")}
                <select
                  value={v.cursor}
                  onChange={(e) =>
                    update({ cursor: e.currentTarget.value as Vault["cursor"] })
                  }
                >
                  <option value="block">{tr("Block")}</option>
                  <option value="bar">{tr("Bar")}</option>
                  <option value="underline">{tr("Underline")}</option>
                </select>
              </label>
              <label>
                {tr("Scrollback lines")}
                <select
                  value={v.scrollback}
                  onChange={(e) =>
                    update({ scrollback: +e.currentTarget.value })
                  }
                >
                  {[1000, 5000, 10000, 50000].map((n) => (
                    <option>{n}</option>
                  ))}
                </select>
              </label>
            </div>
            <h3>{tr("Keyboard shortcuts")}</h3>
            <p>
              <kbd>Ctrl + K</kbd> {tr("Quick connect")} <kbd>Ctrl + T</kbd>{" "}
              {shells[0].title} <kbd>Ctrl + W</kbd> {tr("Close tab")}
            </p>
            <p>
              <kbd>Ctrl + Shift + F</kbd> {tr("Find")}{" "}
              <kbd>Ctrl + Shift + C / V</kbd> {tr("Copy or paste")}
            </p>
            <p>
              <kbd>Ctrl + Shift + P</kbd> {tr("Command history and completion")}
            </p>
            <p>
              <kbd>Ctrl + PageUp / PageDown</kbd> {tr("Switch tab")}{" "}
              <kbd>Ctrl + Alt + ← / →</kbd> {tr("Switch pane")}
            </p>
            <p>
              <kbd>Ctrl + Shift + Enter</kbd> {tr("Focus pane")}{" "}
              <kbd>Ctrl + Shift + D</kbd> {tr("Duplicate session")}{" "}
              <kbd>Alt + Shift + D</kbd> {tr("Split")}
            </p>
            <p>
              <kbd>Ctrl + Shift + M</kbd> {tr("Mark line")}{" "}
              <kbd>Ctrl + Shift + ↑ / ↓</kbd> {tr("Previous prompt")} /{" "}
              {tr("Next prompt")}
            </p>
            <h3>{tr("Local data")}</h3>
            {windows ? (
              <>
                <button onClick={toggleHello}>
                  <I icon={LockKeyhole} />
                  {v.hello
                    ? tr("Disable Windows Hello lock")
                    : tr("Enable Windows Hello lock")}
                </button>
                <p>
                  {tr(
                    "Verification is required at startup and after locking. Active connections stay open while locked.",
                  )}
                </p>
                <p>
                  {tr(
                    "The vault is encrypted for the current Windows user. Private keys stay in their original files. Exported logs are plain text.",
                  )}
                </p>
              </>
            ) : (
              <p>
                {tr("Local vault")} ·{" "}
                {platform === "macos" ? "macOS Keychain" : "Secret Service"} ·
                XChaCha20-Poly1305
              </p>
            )}
          </section>
        );
    }
  }

  const variables = Array.from(
    new Set(
      [...(snippet?.body.matchAll(/\{\{([^{}]+)}}/g) || [])].map((m) => m[1]),
    ),
  );
  return (
    <div class={"layout " + (collapsed ? "compact" : "")}>
      <aside>
        <div class="brand">
          <img class="word" src={mark(v.palette, true)} alt="spacelibre" />
          <img
            class="symbol"
            src={mark(v.palette, true, true)}
            alt="spacelibre"
          />
        </div>
        <div class="vault">
          <I icon={LockKeyhole} size={16} />
          <span>{tr("Local vault")}</span>
        </div>
        <nav>
          {(Object.keys(pages) as Page[]).map((k) => (
            <button
              title={pages[k][0]}
              class={home && page === k ? "here" : ""}
              onClick={() => go(k)}
            >
              <I icon={pages[k][1]} />
              <span>{pages[k][0]}</span>
              {k === "hosts" && <em>{v.hosts.length}</em>}
            </button>
          ))}
        </nav>
        <div class="version">
          <span>SSH　/　v{__VERSION__}</span>
          {v.hello && (
            <Btn
              icon={LockKeyhole}
              title={tr("Lock app")}
              onClick={() =>
                call("lock")
                  .then(() => {
                    cast(false);
                    lock(true);
                  })
                  .catch(report)
              }
            />
          )}
          <Btn
            icon={v.dark ? Sun : Moon}
            title={tr("Switch theme")}
            onClick={() => update({ dark: !v.dark })}
          />
        </div>
      </aside>
      <main>
        <div class="tabs">
          <Btn
            icon={PanelLeft}
            title={tr("Toggle sidebar")}
            onClick={() => collapse(!collapsed)}
          />
          <div class="tablist">
            <button
              class={home ? "tab selected" : "tab"}
              onClick={() => switchTab()}
            >
              <I icon={icon} size={16} />
              {title}
            </button>
            {tabs.map((t) => (
              <div key={t.id} class={t === active ? "tab selected" : "tab"}>
                <button class="plain" onClick={() => switchTab(t)}>
                  <I icon={SquareTerminal} size={16} />
                  {t.panes[0].title}
                  {t.panes.length > 1 ? " +" + (t.panes.length - 1) : ""}
                </button>
                <Btn
                  icon={X}
                  title={tr("Close tab")}
                  onClick={() => closeTab(t)}
                />
              </div>
            ))}
          </div>
          <Btn
            icon={Plus}
            title={tr("New connection")}
            onClick={() => newConnection()}
          />
          <div class="grow" />
          {languagePicker(true)}
          <button class="plain local" onClick={() => launch([shells[0]])}>
            <I icon={SquareTerminal} size={17} />
            {tr("Local terminal")}
            <kbd>Ctrl T</kbd>
          </button>
        </div>
        {error && (
          <div class="error">
            {tr("Save failed")} {error}{" "}
            <button onClick={() => update({})}>{tr("Retry")}</button>
          </div>
        )}
        {home && (
          <section class="content" key={page}>
            <div class="body">
              <header>
                <h1>{title}</h1>
                {page === "hosts" && (
                  <button class="plain hint" onClick={() => newConnection()}>
                    <I icon={Search} size={16} />
                    {tr("Quick connect")} <kbd>Ctrl K</kbd>
                  </button>
                )}
              </header>
              {homeView()}
            </div>
          </section>
        )}
        {active && (
          <div class="row sessionbar">
            <Btn
              icon={Command}
              title={tr("Command input")}
              disabled={broadcast}
              onClick={() => showComposer(true)}
            />
            <button
              onClick={() => {
                showSplit(true);
                showConnect(true);
              }}
            >
              <I icon={Columns2} />
              {tr("Split")}
            </button>
            {canDuplicate && (
              <Btn
                icon={CopyPlus}
                title={tr("Duplicate session")}
                onClick={() => duplicate()}
              />
            )}
            {active.panes.every(workspaceId) && (
              <Btn
                icon={Save}
                title={tr("Save workspace")}
                onClick={() => saveWorkspace(active)}
              />
            )}
            {active.panes.length > 1 && (
              <>
                <Btn
                  icon={active.focus ? Minimize2 : Maximize2}
                  title={active.focus ? tr("Show all panes") : tr("Focus pane")}
                  active={active.focus}
                  onClick={maximize}
                />
                <select
                  class="pane-picker"
                  aria-label={tr("Switch pane")}
                  value={pane?.id}
                  onChange={(e) => {
                    const p = active.panes.find(
                      (p) => p.id === e.currentTarget.value,
                    );
                    if (p) {
                      selectPane(active, p);
                      focus(p.id);
                    }
                  }}
                >
                  {active.panes.map((p, i) => (
                    <option value={p.id}>
                      {i + 1} · {p.title}
                    </option>
                  ))}
                </select>
                <Btn
                  icon={active.vertical ? Columns2 : Rows2}
                  title={tr("Change orientation")}
                  onClick={() =>
                    setTabs(
                      upsertTab(tabs, {
                        ...active,
                        vertical: !active.vertical,
                      }),
                    )
                  }
                />
                <button
                  class={broadcast ? "danger" : ""}
                  onClick={() => {
                    if (
                      broadcast ||
                      confirm(
                        tr(
                          "All sessions in this group will receive everything you type, including passwords. Enable broadcasting?",
                        ),
                      )
                    )
                      cast(!broadcast);
                  }}
                >
                  <I icon={Radio} />
                  {broadcast ? tr("Broadcasting") : tr("Broadcast input")}
                </button>
              </>
            )}
            <div class="grow" />
            {pane?.kind === "ssh" && pane.host && (
              <button onClick={() => browse(pane.host)}>
                <I icon={FolderOpen} />
                SFTP
              </button>
            )}
            <select
              class="snippet"
              value=""
              aria-label={tr("Send snippet")}
              onChange={(e) => {
                choose(v.snippets.find((s) => s.id === e.currentTarget.value));
                e.currentTarget.value = "";
              }}
            >
              <option value="">{tr("Send a command snippet")}</option>
              {v.snippets.map((s) => (
                <option value={s.id}>{s.name}</option>
              ))}
            </select>
            <Btn
              title={tr("New snippet")}
              icon={Plus}
              onClick={() => form({ type: "snippet" })}
            />
          </div>
        )}
        {tabs.map((t) => (
          <section
            key={t.id}
            class={"panes " + (t.vertical ? "vertical" : "")}
            hidden={t !== active}
          >
            {t.panes.map((p, i) => (
              <Fragment key={p.id}>
                <Console
                  key={p.id}
                  v={v}
                  pane={p}
                  hidden={!!t.focus && p.id !== t.selected}
                  size={t.sizes?.[i] ?? 1}
                  visible={t === active && (!t.focus || p === pane)}
                  selected={p === pane}
                  select={() => selectPane(t, p)}
                  close={() => closeTab(t, p)}
                  siblings={t.panes}
                  broadcast={broadcast && t === active}
                  archive={(body) => {
                    if (!body)
                      return notify(tr("No terminal content to archive"));
                    if (
                      v.logs.reduce((n, l) => n + l.body.length, body.length) >
                      3000000
                    )
                      return notify(
                        tr(
                          "Logs exceed 3 million characters. Export or remove some logs first.",
                        ),
                      );
                    const name = prompt(
                      tr(
                        "Terminal output may contain sensitive data. Name the encrypted local log.",
                      ),
                      p.title,
                    );
                    if (name)
                      update({
                        logs: [
                          {
                            id: id(),
                            date: Date.now(),
                            name,
                            host: p.title,
                            body,
                            star: false,
                          },
                          ...v.logs,
                        ],
                      });
                  }}
                />
                {!t.focus && i < t.panes.length - 1 && (
                  <Divider
                    vertical={t.vertical}
                    first={t.sizes?.[i] ?? 1}
                    second={t.sizes?.[i + 1] ?? 1}
                    resize={(a, b) => resize(t, i, a, b)}
                  />
                )}
              </Fragment>
            ))}
          </section>
        ))}
      </main>
      {compose && pane && (
        <Composer
          v={v}
          update={update}
          dest={pane.id}
          close={() => showComposer(false)}
        />
      )}
      {locked && <Locked palette={v.palette} unlock={() => lock(false)} />}
      {notice && <div class="toast">{notice}</div>}
      {edit && (
        <Editor
          shells={shells}
          v={v}
          edit={edit}
          update={update}
          close={() => form(undefined)}
          launch={(l) => launch([l])}
        />
      )}
      {connect && (
        <Dialog
          title={split ? tr("Add pane") : tr("New connection")}
          close={() => showConnect(false)}
        >
          <form
            class="line"
            onSubmit={(e) => {
              e.preventDefault();
              connectQuick(address);
            }}
          >
            <input
              autoFocus
              placeholder="user@hostname:22"
              value={address}
              onInput={(e) => setAddress(e.currentTarget.value)}
              required
            />
            <button class="primary">{tr("Connect")}</button>
          </form>
          <section class="choices">
            {[...shells, ...v.hosts.map((h) => launchFor(v, h))].map((l) => (
              <button onClick={() => launch([l], !!active?.vertical, split)}>
                <I icon={l.host ? Server : Terminal} />
                {l.title}
              </button>
            ))}
          </section>
        </Dialog>
      )}
      {imports && (
        <Dialog title={tr("Import hosts")} close={() => preview(undefined)}>
          <form
            onSubmit={(e) => {
              e.preventDefault();
              const data = new FormData(e.currentTarget);
              update({
                hosts: [...v.hosts, ...imports.filter((h) => data.has(h.id))],
              });
              preview(undefined);
            }}
          >
            <p>
              {tr(
                "Only basic fields of individual hosts are imported. Wildcards, Include and executable directives are skipped.",
              )}
            </p>
            {imports.map((h) => (
              <label class="check">
                <input type="checkbox" name={h.id} defaultChecked />
                <span style={{ overflowWrap: "anywhere" }}>
                  {h.name} · {h.user && h.user + "@"}
                  {h.address}:{h.useConfigPort ? "ssh_config" : h.port}
                  {h.hostKeyAlias && <div>HostKeyAlias · {h.hostKeyAlias}</div>}
                  {h.strictHostKey && <div>StrictHostKeyChecking=yes</div>}
                  {[h.key, ...(h.extraKeys || [])]
                    .filter(Boolean)
                    .map((path) => (
                      <div>IdentityFile · {path}</div>
                    ))}
                  {h.skipped?.length ? (
                    <div>
                      ⚠ {tr("Skipped")} · {h.skipped.join(", ")}
                    </div>
                  ) : null}
                </span>
              </label>
            ))}
            {actions(() => preview(undefined), tr("Import selected"))}
          </form>
        </Dialog>
      )}
      {browser && (
        <Files
          host={browser}
          savedQueue={v.pendingFiles}
          remember={(pendingFiles) => update({ pendingFiles })}
          hosts={v.hosts
            .filter((h) => h.protocol === "ssh")
            .map((h) => effective(v, h))}
          close={() => browse(undefined)}
        />
      )}
      {snippet && (
        <Dialog title={snippet.name} close={() => choose(undefined)}>
          <form
            onSubmit={(e) => {
              e.preventDefault();
              const f = new FormData(e.currentTarget);
              const text = snippet.body.replace(/\{\{([^{}]+)}}/g, (_, k) =>
                String(f.get("var." + k) || ""),
              );
              const ids = f.getAll("dest").map(String);
              if (!ids.length) {
                alert(tr("Select a running session first."));
                return;
              }
              if (
                !confirm(
                  format("Send the following to {count} sessions?", {
                    count: ids.length,
                  }) +
                    "\n\n" +
                    text,
                )
              )
                return;
              for (const dest of ids) {
                if (f.has("run"))
                  send(dest, text.replace(/\r?\n/g, "\r") + "\r");
                else insert(dest, text);
              }
              choose(undefined);
            }}
          >
            <pre>{snippet.body}</pre>
            {variables.map((k) => (
              <label>
                {k}
                <input name={"var." + k} required />
              </label>
            ))}
            {openPanes.length === 0 && (
              <p>{tr("Open a terminal session first.")}</p>
            )}
            {openPanes.map((p) => (
              <label class="check">
                <input
                  type="checkbox"
                  name="dest"
                  value={p.id}
                  defaultChecked={p === pane}
                />
                {p.title}
              </label>
            ))}
            <label class="check">
              <input type="checkbox" name="run" />
              {tr("Press Enter after sending")}
            </label>
            {actions(() => choose(undefined), tr("Send"))}
          </form>
        </Dialog>
      )}
    </div>
  );
}
function upsertTab(tabs: Tab[], t: Tab) {
  return tabs.some((x) => x.id === t.id)
    ? tabs.map((x) => (x.id === t.id ? t : x))
    : [...tabs, t];
}
const root = document.querySelector("#app")!;
async function boot() {
  try {
    const pref = window.ipc ? await call<Preference>("language") : "auto";
    const resolved = await setLanguage(pref || "auto");
    if (window.ipc) await call("language", resolved);
    if (window.ipc && (await call<boolean>("locked"))) {
      theme(initial);
      render(<Locked unlock={() => void boot()} />, root);
      return;
    }
    const vault = window.ipc ? await call<Vault | null>("load") : null;
    if (vault && vault.schema !== 1)
      throw Error(tr("Incompatible vault version"));
    theme(vault || initial);
    render(<App vault={{ ...initial, ...vault }} />, root);
  } catch (e) {
    root.textContent =
      tr("Cannot open the local vault. The original file was preserved.") +
      errorText(e);
  }
}
void boot();
