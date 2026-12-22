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
import {
  Portal,
  Register,
  Links,
  Downloads,
  QuickSignIn,
  GrantControl,
  type ReviewAccess,
  docs,
} from "./portal";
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
  quick?: ReviewAccess & { pc: string | null; blocked: SyncHost[] };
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

function bridge(
  socket: WebSocket,
  core: Client,
  channel: Channel,
  update: (view: Access) => void,
) {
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
    if (channel.receive(e.data, update)) return;
    const routed = core.event(e.data);
    if (routed) {
      const output = JSON.parse(routed);
      if (output.ended === "Revoked") output.ended = tr("Revoked");
      window.receive(output);
    }
  };
}
function App() {
  const channel = useRef<Channel | undefined>(undefined);
  const [quick, showQuick] = useState(location.pathname === "/quick");
  const [checking, check] = useState(
    location.pathname === "/" || (quick && location.hash === "#ssh"),
  );
  const desired = useRef<SyncHost | undefined>(undefined);
  const [register, registration] = useState(false);
  const [archive, setArchive] = useState<{ title: string; body: string }>();
  const [access, setAccess] = useState<Access>();
  const [direct, setDirect] = useState<{ id: string; binding: string }>();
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
  async function session(
    op: string,
    fields?: Record<string, string>,
    sync = false,
  ) {
    const r = await fetch(sync ? "/api/v1/quick" : "/api/v1/session", {
      method: "POST",
      credentials: "same-origin",
      cache: "no-store",
      redirect: "error",
      signal: AbortSignal.timeout(12000),
      headers: {
        "Content-Type": "application/json",
        ...(sync && access?.quick
          ? { "X-Sync-View": access.quick.binding }
          : {}),
      },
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
  function webSSH(target?: SyncHost, authenticated = false) {
    if (busy) return;
    desired.current = target;
    if (authenticated) {
      history.replaceState(null, "", "/quick#ssh");
      check(true);
      openSocket({ quick: true, live: true });
      return;
    }
    logout();
    history.replaceState(null, "", "/");
    showQuick(false);
    void resume(false);
  }
  useEffect(() => {
    if (location.pathname === "/")
      void resume(!new URLSearchParams(location.search).has("account"));
    else if (quick && location.hash === "#ssh") webSSH(undefined, true);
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
    setDirect(undefined);
    search("");
    tell("");
    fail(undefined);
    pending(false);
    collapse(false);
  }
  function backToSync() {
    if (tabs.length && !confirm(tr("Close all connections in this tab?")))
      return;
    logout();
    history.replaceState(null, "", "/quick");
  }
  async function signOut() {
    try {
      await session("logout", undefined, !!access?.quick);
      if (access?.quick) history.replaceState(null, "", "/quick");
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
        if (location.pathname === "/quick")
          history.replaceState(null, "", "/quick");
        check(false);
        desired.current = undefined;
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
        bridge(connection, core, channel.current, (next) => {
          if (socket.current !== connection) return;
          try {
            if (
              !access.quick ||
              !next.quick ||
              next.quick.binding !== access.quick.binding
            )
              throw Error();
            core!.update_access(
              JSON.stringify({ account: next.account, targets: next.targets }),
            );
            setAccess((current) =>
              current?.quick && current.quick.binding === next.quick?.binding
                ? {
                    ...current,
                    targets: next.targets,
                    quick: { ...next.quick, operator: current.quick.operator },
                  }
                : current,
            );
          } catch {
            connection.close();
          }
        });
        if (!access.quick && location.pathname === "/quick") {
          history.replaceState(null, "", "/");
          showQuick(false);
        }
        check(false);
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
  // A separate tab can sign the operator in or out after the socket opened.
  useEffect(() => {
    const binding = access?.quick?.binding;
    if (!binding || !access?.quick?.canRequest || !access.quick.blocked.length)
      return;
    let sequence = 0;
    async function refreshRole() {
      if (document.hidden) return;
      const turn = ++sequence;
      const role = await session("host_role", undefined, true).catch(
        () => null,
      );
      if (turn !== sequence) return;
      const operator = role?.binding === binding && role?.operator === true;
      setAccess((current) =>
        current?.quick &&
        current.quick.binding === binding &&
        current.quick.operator !== operator
          ? { ...current, quick: { ...current.quick, operator } }
          : current,
      );
    }
    void refreshRole();
    const timer = setInterval(refreshRole, 15000);
    window.addEventListener("focus", refreshRole);
    document.addEventListener("visibilitychange", refreshRole);
    return () => {
      sequence++;
      clearInterval(timer);
      window.removeEventListener("focus", refreshRole);
      document.removeEventListener("visibilitychange", refreshRole);
    };
  }, [
    access?.quick?.binding,
    access?.quick?.canRequest,
    !!access?.quick?.blocked.length,
  ]);

  // Only an explicit "Approve and connect" in this view can start a terminal.
  // The WebSocket's grant update may arrive before or after the HTTP response.
  useEffect(() => {
    if (!direct || direct.binding !== access?.quick?.binding) return;
    const target = access.targets.find((t) => t.id === direct.id);
    if (target) {
      setDirect(undefined);
      if (tabs.length < 8) connect(target);
    }
  }, [direct, access]);
  useEffect(() => {
    if (!direct) return;
    const timer = setTimeout(() => {
      setDirect(undefined);
      tell(tr("Failed"));
    }, 12000);
    return () => clearTimeout(timer);
  }, [direct]);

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
  const matches = (t: SyncHost) =>
    [t.name, t.user, t.address]
      .join(" ")
      .toLowerCase()
      .includes(filter.toLowerCase());
  const targets = access?.targets.filter(matches) ?? [];
  const blocked = access?.quick?.blocked.filter(matches) ?? [];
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
        {access.quick ? (
          <Btn title={tr("Device sync")} icon={Server} onClick={backToSync} />
        ) : (
          <Workspace
            channel={channel.current!}
            account={access.account}
            teams={access.teams}
            active={active}
            archive={archive}
            clear={() => setArchive(undefined)}
          />
        )}
        <code>{access.quick?.pc ? "PC" : access.account}</code>
        <Btn title={w.logout} icon={LogOut} onClick={() => void signOut()} />
      </div>
      <div class="web-content">
        {!collapsed && (
          <section class="web-nav">
            <h2>{access.quick ? tr("Hosts") : w.hosts}</h2>
            <div class="line filter">
              <I icon={Search} size={16} />
              <input
                placeholder={tr("Filter hosts")}
                value={filter}
                onInput={(e) => search(e.currentTarget.value)}
              />
            </div>
            {cards}
            {blocked.map((t) => (
              <div
                class="endpoint locked-host"
                key={JSON.stringify([t.user, t.address, t.port])}
              >
                <I icon={LockKeyhole} size={16} />
                <span class="grow">
                  <b dir="auto">{t.name}</b>
                  <code dir="ltr">
                    {t.user}@{t.address}:{t.port}
                  </code>
                  <GrantControl
                    access={access.quick!}
                    host={t}
                    disabled={
                      !!direct || (access.quick!.operator && tabs.length >= 8)
                    }
                    updated={(view, connect) => {
                      if (view.binding !== access.quick?.binding) return;
                      setAccess((current) =>
                        current?.quick?.binding === view.binding
                          ? {
                              ...current,
                              quick: {
                                ...current.quick,
                                reviews: view.reviews,
                              },
                            }
                          : current,
                      );
                      if (connect) {
                        const entry = view.reviews.find(
                          (r) =>
                            r.state === "approved" &&
                            r.host.user === t.user &&
                            r.host.port === t.port &&
                            r.host.address.toLowerCase() ===
                              t.address.toLowerCase(),
                        );
                        if (entry)
                          setDirect({ id: entry.id, binding: view.binding });
                      }
                    }}
                  />
                </span>
              </div>
            ))}
            {!cards.length && !blocked.length && (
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
            {access.quick ? (
              <div class="quick-tools">
                {access.quick.pc && access.quick.blocked.length > 0 && (
                  <small>
                    {tr(
                      "Enable Personal sync in the desktop app to use public hosts without approval. Private and team hosts still need approval.",
                    )}
                  </small>
                )}
                {access.quick.pc && (
                  <div dir="ltr">
                    PC ID<code class="pc-id">{access.quick.pc}</code>
                  </div>
                )}
                <button onClick={() => webSSH()} disabled={!!tabs.length}>
                  {w.account} <I icon={ArrowRight} size={14} />
                </button>
              </div>
            ) : (
              <>
                <Portal
                  channel={channel.current!}
                  admin={access.admin}
                  teams={access.teams}
                  targets={access.targets}
                  connect={
                    tabs.length < 8
                      ? (grant) => {
                          const target = access.targets.find(
                            (t) => t.id === grant,
                          );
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
              </>
            )}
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
              <h1>
                {access.quick && !access.targets.length
                  ? "Web SSH"
                  : tr("Connect")}
              </h1>
              {access.quick && !access.targets.length ? (
                <p>
                  {access.quick.blocked.length
                    ? tr("Requires a host grant")
                    : w.empty}
                </p>
              ) : (
                <p>
                  {tr(
                    "Verify the host fingerprint through a trusted channel before connecting.",
                  )}
                </p>
              )}
              {!!access.quick?.blocked.length && !access.targets.length && (
                <a href={docs()} target="_blank" rel="noopener noreferrer">
                  {portalWords().guide}
                </a>
              )}
              {access.quick && (
                <button class="back-sync" onClick={backToSync}>
                  {tr("Device sync")}
                </button>
              )}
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
