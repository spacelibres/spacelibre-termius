import { render } from "preact";
import { useState, useRef, useEffect, useLayoutEffect } from "preact/hooks";
import init, { Client } from "./pkg/spacelibre_web";
import { languages, tr, setLanguage, type Preference } from "../ui/i18n";
import { theme, names } from "../ui/theme";
import { Console, type Pane } from "../ui/terminal";
import { initial, id } from "../ui/model";
import { Btn, I, type SyncHost } from "../ui/controls";
import {
  Sun,
  Moon,
  LogOut,
  Server,
  ArrowRight,
  PanelLeft,
  Terminal,
  Search,
  Plus,
  X,
  LockKeyhole,
} from "lucide";
import { Assistant, type Model } from "./assistant";
import { Support } from "./support";
import { Workspace } from "./team";
import { Channel, type Teams } from "./channel";
import { send, focus } from "../ui/terminal";
import { words } from "./words";
import { Portal, Register, Links, Downloads, QuickSignIn } from "./portal";
import { portalWords } from "./portal-words";
import "../ui/style.css";
import "./style.css";
declare const __VERSION__: string;
function mark(palette: number, dark: boolean, compact = false) {
  return (
    "/" +
    (compact ? "icon" : "horizontal") +
    "-" +
    palette +
    "-" +
    (dark ? "dark" : "light") +
    ".svg"
  );
}
interface Target {
  id: string;
  name: string;
  user: string;
  port: number;
  address: string;
}
interface Access {
  admin: boolean;
  ai?: Model;
  agent: boolean;
  teams: Teams;
  account: string;
  targets: Target[];
}
type Tab = Pane & { target: string };
const endpoint = new URL("/session", location.href);
endpoint.protocol = location.protocol === "https:" ? "wss:" : "ws:";

function exportLog(text: string) {
  const url = URL.createObjectURL(new Blob([text], { type: "text/plain" }));
  const a = document.createElement("a");
  a.download = "session.ansi";
  a.href = url;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 2000);
}

function bridge(socket: WebSocket, core: Client, channel: Channel) {
  window.ipc = {
    postMessage(raw) {
      const { rid, op, payload } = JSON.parse(raw);
      if (op === "log") {
        exportLog(payload.text);
        window.receive({ rid, result: true });
        return;
      }
      if (socket.readyState !== WebSocket.OPEN)
        throw Error(words().disconnected);
      const command = core.request(op, JSON.stringify(payload));
      if (command) socket.send(command);
      window.receive({ rid, result: null });
    },
  };
  socket.onmessage = (e) => {
    if (channel.receive(e.data)) return;
    const routed = core.event(e.data);
    if (routed) window.receive(JSON.parse(routed));
  };
}
function App() {
  const channel = useRef<Channel | undefined>(undefined);
  const [quick, showQuick] = useState(location.pathname === "/quick");
  const [checking, check] = useState(location.pathname === "/");
  const desired = useRef<SyncHost | undefined>(undefined);
  const [register, registration] = useState(false);
  const [archive, setArchive] = useState<{ title: string; body: string }>();
  const [access, setAccess] = useState<Access>();
  const [tabs, setTabs] = useState<Tab[]>([]);
  const [active, activate] = useState("");
  const socket = useRef<WebSocket | undefined>(undefined);
  const [busy, pending] = useState(false);
  const [error, fail] = useState<"invalid" | "disconnected">();
  const [filter, search] = useState("");
  const [collapsed, collapse] = useState(false);
  const [notice, tell] = useState("");
  const [v, set] = useState({
    ...initial,
    dark: matchMedia("(prefers-color-scheme: dark)").matches,
  });
  const w = words();
  async function session(op: string, fields?: Record<string, string>) {
    const r = await fetch("/api/v1/session", {
      method: "POST",
      credentials: "same-origin",
      cache: "no-store",
      redirect: "error",
      signal: AbortSignal.timeout(12000),
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ op, ...fields }),
    });
    if (!r.ok) throw Error();
    return r.json();
  }
  async function resume(allowSync: boolean) {
    check(true);
    try {
      const saved = await session("resume");
      if (saved.account) openSocket({ resume: true });
      else if (allowSync && saved.quick) {
        history.replaceState(null, "", "/quick");
        showQuick(true);
      }
    } catch {
      fail("disconnected");
    } finally {
      check(false);
    }
  }
  function webSSH(target?: SyncHost) {
    desired.current = target;
    history.replaceState(null, "", "/");
    showQuick(false);
    void resume(false);
  }
  useEffect(() => {
    if (location.pathname === "/") void resume(true);
    const restore = (ev: PageTransitionEvent) => {
      if (ev.persisted) location.reload();
    };
    window.addEventListener("pageshow", restore);
    return () => window.removeEventListener("pageshow", restore);
  }, []);
  const [sso, setSSO] = useState({ enabled: false, ready: false });
  useEffect(() => {
    if (quick || location.pathname === "/downloads") return;
    void fetch("/saml/status", { cache: "no-store" })
      .then((r) => r.json())
      .then(setSSO)
      .catch(() => {});
  }, [quick]);
  useLayoutEffect(
    () =>
      theme(
        v,
        "/icon-" + v.palette + "-" + (v.dark ? "dark" : "light") + ".png",
      ),
    [v],
  );
  useEffect(() => {
    let timer: number;
    const report = (e: Event) => {
      tell((e as CustomEvent).detail);
      clearTimeout(timer);
      timer = window.setTimeout(() => tell(""), 3000);
    };
    window.addEventListener("notice", report);
    const viewport = window.visualViewport;
    const sync = () => {
      if (viewport && viewport.scale === 1)
        document.documentElement.style.setProperty(
          "--view-height",
          viewport.height + "px",
        );
    };
    viewport?.addEventListener("resize", sync);
    sync();
    const leave = () => logout();
    window.addEventListener("pagehide", leave);
    return () => {
      window.removeEventListener("notice", report);
      viewport?.removeEventListener("resize", sync);
      window.removeEventListener("pagehide", leave);
    };
  }, []);
  function logout() {
    channel.current?.dispose();
    channel.current = undefined;
    setArchive(undefined);
    socket.current?.close();
    socket.current = undefined;
    window.ipc = undefined;
    setTabs([]);
    activate("");
    setAccess(undefined);
    search("");
    tell("");
    fail(undefined);
    pending(false);
    collapse(false);
  }
  async function signOut() {
    try {
      await session("logout");
      desired.current = undefined;
      logout();
    } catch {
      tell(tr("Failed"));
    }
  }
  async function login(form: HTMLFormElement) {
    if (busy) return;
    if (!window.isSecureContext) {
      fail("invalid");
      return;
    }
    const data = new FormData(form);
    let token = String(data.get("token") ?? "").trim();
    if (sso.ready) setSSO({ ...sso, ready: false });
    const account = String(data.get("account")).trim();
    let otp = String(data.get("otp") || "").trim();
    form.reset();
    pending(true);
    fail(undefined);
    if (!token) {
      openSocket({ account, token, otp });
      return;
    }
    try {
      await session("login", { account, token, otp });
      openSocket({ resume: true });
    } catch {
      pending(false);
      fail("invalid");
    } finally {
      token = "";
      otp = "";
    }
  }
  function openSocket(first: Record<string, unknown>) {
    pending(true);
    const connection = new WebSocket(endpoint);
    socket.current = connection;
    let core: Client | undefined;
    const timer = setTimeout(() => connection.close(), 12000);
    connection.onopen = () => {
      connection.send(JSON.stringify(first));
      first = {};
    };
    connection.onclose = () => {
      clearTimeout(timer);
      first = {};
      core?.free();
      if (socket.current === connection) {
        logout();
        fail(core ? "disconnected" : "invalid");
      }
    };
    connection.onmessage = (event) => {
      clearTimeout(timer);
      if (socket.current !== connection) return;
      try {
        const access = JSON.parse(event.data);
        core = new Client(
          JSON.stringify({ account: access.account, targets: access.targets }),
        );
        channel.current = new Channel(connection);
        bridge(connection, core, channel.current);
        setAccess(access);
        const selected = desired.current;
        desired.current = undefined;
        if (selected) {
          const allowed = (access.targets as Target[]).find(
            (t) =>
              t.address.toLowerCase() === selected.address.toLowerCase() &&
              t.port === selected.port &&
              t.user === selected.user,
          );
          if (allowed) connect(allowed);
          else
            window.dispatchEvent(
              new CustomEvent("notice", {
                detail: tr("Requires a host grant"),
              }),
            );
        }
        pending(false);
      } catch {
        connection.close();
      }
    };
  }
  function connect(t: Target) {
    const pane: Tab = { id: id(), kind: "ssh", title: t.name, target: t.id };
    setTabs((old) => [...old, pane]);
    activate(pane.id);
    if (innerWidth <= 720) collapse(true);
  }
  function close(pane: Tab) {
    if (!confirm(tr("Close this pane?"))) return;
    const rest = tabs.filter((x) => x.id !== pane.id);
    setTabs(rest);
    if (active === pane.id) activate(rest.at(-1)?.id || "");
    if (!rest.length) collapse(false);
  }
  const options = (
    <div class="web-options">
      <select
        name="language"
        aria-label={tr("Interface language")}
        value={v.language}
        onChange={async (e) => {
          const language = e.currentTarget.value as Preference;
          if (await setLanguage(language)) set((old) => ({ ...old, language }));
        }}
      >
        <option value="auto">{tr("System language")}</option>
        {Object.entries(languages).map(([code, name]) => (
          <option value={code}>{name}</option>
        ))}
      </select>
      <select
        aria-label={tr("Appearance")}
        value={v.palette}
        onChange={(e) => set({ ...v, palette: Number(e.currentTarget.value) })}
      >
        {names().map((x, i) => (
          <option value={i}>{x}</option>
        ))}
      </select>
      <Btn
        icon={v.dark ? Sun : Moon}
        title={tr("Switch theme")}
        onClick={() => set({ ...v, dark: !v.dark })}
      />
    </div>
  );
  const targets =
    access?.targets.filter((t) =>
      [t.name, t.user, t.address]
        .join(" ")
        .toLowerCase()
        .includes(filter.toLowerCase()),
    ) || [];
  const cards = targets.map((t) => (
    <button
      class="endpoint"
      disabled={tabs.length >= 8}
      onClick={() => connect(t)}
    >
      <I icon={Server} />
      <span class="grow">
        <b dir="auto">{t.name}</b>
        <code>
          {t.user}@{t.address}:{t.port}
        </code>
      </span>
      <I icon={Plus} size={16} />
    </button>
  ));
  return access ? (
    <div class="web-page">
      <div class="web-top">
        <Btn
          title={tr("Toggle sidebar")}
          icon={PanelLeft}
          onClick={() => collapse(!collapsed)}
        />
        <img alt="spacelibre" src={mark(v.palette, v.dark)} />
        <div class="grow" />
        {options}
        <Workspace
          channel={channel.current!}
          account={access.account}
          teams={access.teams}
          active={active}
          archive={archive}
          clear={() => setArchive(undefined)}
        />
        <code>{access.account}</code>
        <Btn title={w.logout} icon={LogOut} onClick={() => void signOut()} />
      </div>
      <div class="web-content">
        {!collapsed && (
          <section class="web-nav">
            <h2>{w.hosts}</h2>
            <div class="line filter">
              <I icon={Search} size={16} />
              <input
                placeholder={tr("Filter hosts")}
                value={filter}
                onInput={(e) => search(e.currentTarget.value)}
              />
            </div>
            {cards}
            {!cards.length && (
              <p>{filter ? tr("No matching hosts") : w.empty}</p>
            )}
            <div class="grow" />
            {access.ai && (
              <Assistant
                channel={channel.current!}
                model={access.ai}
                active={active}
              />
            )}
            <Portal
              channel={channel.current!}
              admin={access.admin}
              teams={access.teams}
              targets={access.targets}
              connect={
                tabs.length < 8
                  ? (grant) => {
                      const target = access.targets.find((t) => t.id === grant);
                      if (target) connect(target);
                    }
                  : undefined
              }
            />
            <Support
              channel={channel.current!}
              account={access.account}
              agent={access.agent}
            />
            <small>WASM · v{__VERSION__}</small>
          </section>
        )}
        <section class="web-stage">
          {tabs.length > 0 ? (
            <div class="web-tabs">
              {tabs.map((tab) => (
                <div class={"row " + (tab.id === active ? "selected" : "")}>
                  <button class="plain" onClick={() => activate(tab.id)}>
                    <I icon={Terminal} size={16} />
                    {tab.title}
                  </button>
                  <Btn
                    icon={X}
                    title={tr("Close tab")}
                    onClick={() => close(tab)}
                  />
                </div>
              ))}
            </div>
          ) : (
            <div class="web-start">
              <img src={mark(v.palette, v.dark, true)} alt="" />
              <h1>{tr("Connect")}</h1>
              <p>
                {tr(
                  "Verify the host fingerprint through a trusted channel before connecting.",
                )}
              </p>
              {collapsed && cards}
            </div>
          )}
          {tabs.map((pane) => (
            <div key={pane.id} class="panes" hidden={pane.id !== active}>
              <Console
                pane={pane}
                v={v}
                selected={pane.id === active}
                visible={pane.id === active}
                select={() => activate(pane.id)}
                close={() => close(pane)}
                siblings={[]}
                broadcast={false}
                archive={(body) =>
                  setArchive({
                    title: pane.title + " · " + new Date().toISOString(),
                    body,
                  })
                }
              />
            </div>
          ))}
          {active && (
            <div class="mobile-keys">
              {[
                ["Esc", "\x1b"],
                ["Tab", "\t"],
                ["Ctrl+C", "\x03"],
                ["↑", "\x1b[A"],
                ["↓", "\x1b[B"],
                ["←", "\x1b[D"],
                ["→", "\x1b[C"],
              ].map(([label, key]) => (
                <button
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => {
                    void send(active, key);
                    focus(active);
                  }}
                >
                  {label}
                </button>
              ))}
            </div>
          )}
        </section>
      </div>
      {notice && <output>{notice}</output>}
    </div>
  ) : (
    <div class="web-login">
      <div class="web-top">
        <div class="sync-brand">
          <img alt="spacelibre" src={mark(v.palette, v.dark)} />
          <b>SSH</b>
        </div>
        <Links />
        <div class="grow" />
        {options}
      </div>
      <div class="signin">
        <div class="brand-panel">
          <img alt="spacelibre" src={mark(v.palette, true)} />
          <div class="web-orbits"></div>
          <div class="product">
            <I icon={Terminal} size={30} />
            <b>SSH</b>
            <span>Web · WASM</span>
          </div>
          <code>v{__VERSION__} · MCP</code>
        </div>
        {checking ? (
          <section class="quick-loading">{tr("Connecting…")}</section>
        ) : quick ? (
          <QuickSignIn webSSH={webSSH} />
        ) : location.pathname === "/downloads" ? (
          <Downloads />
        ) : register ? (
          <Register close={() => registration(false)} />
        ) : (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              login(e.currentTarget);
            }}
          >
            <h1>{w.login}</h1>
            {desired.current && (
              <code dir="ltr">
                {desired.current.user}@{desired.current.address}:
                {desired.current.port}
              </code>
            )}
            <small>{tr("Stay signed in for up to 30 days")}</small>
            {sso.enabled && (
              <a class="saml-link" href="/saml/login">
                SAML SSO · {sso.ready ? "✓" : w.login}
              </a>
            )}
            <label>
              {w.account}
              <input
                dir="ltr"
                name="account"
                autoComplete="username"
                pattern={"[a-z0-9_\\-]{1,64}"}
                required
              />
            </label>
            {!sso.ready && (
              <label>
                {w.token}
                <input
                  dir="ltr"
                  name="token"
                  type="password"
                  autoComplete="current-password"
                />
              </label>
            )}
            <label>
              TOTP · 2FA
              <input
                name="otp"
                dir="ltr"
                inputMode="numeric"
                autoComplete="one-time-code"
                pattern="[0-9]{6}"
                maxLength={6}
                placeholder="000000"
              />
            </label>
            <button disabled={busy} class="primary">
              {busy ? tr("Connecting…") : w.login}
              <I icon={ArrowRight} />
            </button>
            {error && <span role="alert">{w[error]}</span>}
            <button
              class="quick-link"
              type="button"
              onClick={() => location.assign("/quick")}
            >
              {tr("Quick sign-in")}
            </button>
            <button
              class="portal-register"
              type="button"
              disabled={busy}
              onClick={() => registration(true)}
            >
              {portalWords().register} · {portalWords().invitation}
            </button>
            <div class="row">
              <I icon={LockKeyhole} size={14} />
              <code>{location.host}</code>
            </div>
          </form>
        )}
      </div>
    </div>
  );
}
const root = document.querySelector("#app")!;
Promise.all([init(), setLanguage("auto")])
  .then(() => render(<App />, root))
  .catch(() => {
    root.textContent = "WebAssembly · " + tr("Retry");
  });
