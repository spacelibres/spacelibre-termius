import { download_catalog } from "./pkg/spacelibre_web";
import { useEffect, useState, useRef } from "preact/hooks";
import {
  DeviceRows,
  formatDate,
  type SyncHost,
  type SyncRow,
  Dialog,
  I,
} from "../ui/controls";
import { currentLocale, tr } from "../ui/i18n";
import {
  Users,
  Server,
  History,
  RefreshCw,
  Search,
  LogOut,
  BookOpen,
  Laptop,
  Monitor,
  Archive,
  Terminal,
  Smartphone,
  Tablet,
  Download,
  ArrowRight,
  CircleCheck,
  KeyRound,
} from "lucide";
import { words } from "./words";
import { portalWords, hostWords } from "./portal-words";
import { labelsForTeam } from "./team-words";
import type { Channel, Teams } from "./channel";
const home = "https://github.com/spacelibres/spacelibre-termius";
export const docs = () =>
  home +
  "/wiki/Web-gateway" +
  (currentLocale().startsWith("zh") ? "-zh-CN" : "");
export function Links() {
  const p = portalWords();
  return (
    <nav class="portal-links">
      <a href={docs()} target="_blank" rel="noopener noreferrer">
        <I icon={BookOpen} size={16} />
        {p.guide}
      </a>
      <a
        href={
          location.pathname === "/downloads"
            ? "/"
            : "https://termius.spacelibre.cn/downloads"
        }
        target="_blank"
        rel="noopener noreferrer"
      >
        <I
          icon={location.pathname === "/downloads" ? ArrowRight : Download}
          size={16}
        />
        {location.pathname === "/downloads" ? words().login : tr("Download")}
      </a>
    </nav>
  );
}
const unsigned: Record<string, string> = {
  en: "Windows packages have no publisher signature.",
  "zh-CN": "Windows 安装包和便携包尚无发布者签名。",
  "zh-TW": "Windows 安裝檔與可攜版尚無發行者簽章。",
  ja: "Windows 版には発行元の署名がありません。",
  ko: "Windows 패키지에 게시자 서명이 없습니다.",
  es: "Los paquetes de Windows no tienen firma del editor.",
  pt: "Os pacotes do Windows não têm assinatura do fornecedor.",
  fr: "Les paquets Windows ne portent pas la signature de l’éditeur.",
  de: "Die Windows-Pakete haben keine Herausgebersignatur.",
  it: "I pacchetti Windows non hanno la firma dell’editore.",
  ru: "У пакетов Windows нет подписи издателя.",
  ar: "حزم Windows غير موقعة من الناشر.",
  hi: "Windows पैकेज पर प्रकाशक के हस्ताक्षर नहीं हैं।",
  id: "Paket Windows tidak memiliki tanda tangan penerbit.",
  vi: "Các gói Windows chưa có chữ ký nhà phát hành.",
  th: "แพ็กเกจ Windows ไม่มีลายเซ็นของผู้เผยแพร่",
  tr: "Windows paketlerinde yayıncı imzası yok.",
  nl: "De Windows-pakketten hebben geen uitgevershandtekening.",
  pl: "Pakiety Windows nie mają podpisu wydawcy.",
  fa: "بسته‌های Windows امضای ناشر ندارند.",
  uk: "Пакети Windows не мають підпису видавця.",
  he: "לחבילות Windows אין חתימת מפרסם.",
  sv: "Windows-paketen saknar utgivarsignatur.",
};
const packages = [
  ["Windows", "x64 · Setup EXE", Monitor],
  ["Windows", "x64 · ZIP", Archive],
  ["Linux", "amd64 · DEB", Terminal],
  ["macOS", "Intel + Apple Silicon · PKG", Laptop],
  ["Android", "Preview · APK", Smartphone],
  ["iOS", "Simulator · ARM64 ZIP", Tablet],
] as const;
type Catalog = {
  version: string;
  unsigned: boolean;
  files: { href: string; bytes: number; sha: string }[];
};
export function Downloads() {
  const [release, set] = useState<Catalog | null>();
  useEffect(() => {
    const controller = new AbortController();
    void fetch("/releases/spacelibre-update-v1.json", {
      cache: "no-store",
      signal: controller.signal,
    })
      .then(async (r) => {
        if (!r.ok) throw Error();
        const { payload } = await r.json();
        if (typeof payload !== "string" || payload.length > 32768)
          throw Error();
        const parsed = download_catalog(atob(payload));
        if (!parsed) throw Error();
        set(JSON.parse(parsed));
      })
      .catch(() => {
        if (!controller.signal.aborted) set(null);
      });
    return () => controller.abort();
  }, []);
  return (
    <section class="downloads">
      <div class="download-heading">
        <h1>{tr("Download")}</h1>
        {release && <code dir="ltr">v{release.version}</code>}
      </div>
      {release === undefined ? (
        <span role="status">{tr("Checking for updates…")}</span>
      ) : !release ? (
        <>
          <span role="alert">{tr("Update failed. Try again later.")}</span>
          <a class="saml-link" href="/downloads">
            {tr("Retry")}
          </a>
        </>
      ) : (
        <>
          <div class="download-rows">
            {release.files.map(({ href, bytes, sha }, i) => {
              const [name, format, icon] = packages[i];
              return (
                <div class="download-item" key={href}>
                  <a
                    href={href}
                    download={href.slice(href.lastIndexOf("/") + 1)}
                  >
                    <I icon={icon} size={21} />
                    <span>
                      <b>{name}</b>
                      <small dir="ltr">{format}</small>
                    </span>
                    <small dir="ltr">
                      {bytes >= 1048576
                        ? (bytes / 1048576).toFixed(1) + " MiB"
                        : Math.ceil(bytes / 1024) + " KiB"}
                    </small>
                    <I icon={Download} size={18} />
                  </a>
                  <details>
                    <summary>SHA-256</summary>
                    <code dir="ltr">{sha}</code>
                  </details>
                </div>
              );
            })}
          </div>
          {release.unsigned && <small>{unsigned[currentLocale()]}</small>}
        </>
      )}
      <div class="download-bottom">
        <a href="/">{words().login}</a>
        <a href={home + "/releases/latest"} rel="noopener noreferrer">
          GitHub Releases ↗
        </a>
      </div>
    </section>
  );
}

function Secret({ value, title }: { value: string; title: string }) {
  return (
    <label class="portal-token">
      <span>
        <I icon={KeyRound} size={15} /> {title}
      </span>
      <input
        name="issued"
        autoComplete="off"
        dir="ltr"
        readOnly
        value={value}
        onFocus={(e) => e.currentTarget.select()}
      />
      <small>{portalWords().once}</small>
    </label>
  );
}
type Review = {
  id: string;
  host: SyncHost;
  state: "pending" | "approved" | "declined" | "revoked";
  time: number;
};
export type ReviewAccess = {
  binding: string;
  operator: boolean;
  canRequest: boolean;
  reviews: Review[];
};
type QuickView = ReviewAccess & {
  pc?: string;
  account: string;
  peer: { os: string; ip: string };
  rows: SyncRow[];
};
function address(host: SyncHost) {
  return host.user + "@" + host.address + ":" + host.port;
}

export function GrantControl({
  access,
  host,
  updated,
  granted = false,
  disabled = false,
}: {
  access: ReviewAccess;
  host: SyncHost;
  updated: (view: QuickView, connect: boolean) => void;
  granted?: boolean;
  disabled?: boolean;
}) {
  const h = hostWords(),
    p = portalWords();
  const [waiting, wait] = useState(false);
  const [failed, fail] = useState(false);
  const review = access.reviews.find(
    (r) =>
      r.host.address.toLowerCase() === host.address.toLowerCase() &&
      r.host.port === host.port &&
      r.host.user === host.user,
  );
  if (!access.canRequest || (granted && !review))
    return <span>{granted ? h.approved : tr("Requires a host grant")}</span>;
  const pending = review?.state === "pending";
  const approved = review?.state === "approved";
  const cancel = approved || (pending && !access.operator);
  const direct = !cancel && access.operator;
  const label = approved
    ? p.revoke
    : cancel
      ? tr("Cancel")
      : direct
        ? h.connect
        : h.request;
  async function perform() {
    if (
      !confirm(
        [label + "?", address(host), direct ? h.verify : ""]
          .filter(Boolean)
          .join("\n"),
      )
    )
      return;
    wait(true);
    fail(false);
    try {
      const body = cancel
        ? { op: "host_cancel", id: review?.id }
        : { op: direct ? "host_allow" : "host_request", host };
      const response = await fetch("/api/v1/quick", {
        method: "POST",
        credentials: "same-origin",
        cache: "no-store",
        redirect: "error",
        headers: {
          "Content-Type": "application/json",
          "X-Sync-View": access.binding,
        },
        body: JSON.stringify(body),
        signal: AbortSignal.timeout(12000),
      });
      if (!response.ok) throw Error();
      updated(await response.json(), direct);
    } catch {
      fail(true);
    } finally {
      wait(false);
    }
  }
  return (
    <span class="host-approval">
      {review && (
        <span role="status" data-state={review.state}>
          {h[review.state]}
        </span>
      )}
      <button
        type="button"
        class={cancel ? "grant-cancel" : "grant-request"}
        disabled={disabled || waiting}
        onClick={() => void perform()}
      >
        {!cancel && <I icon={KeyRound} size={14} />}
        {label}
      </button>
      {failed && <span role="alert">{tr("Failed")}</span>}
    </span>
  );
}

export function QuickSignIn({
  webSSH,
}: {
  webSSH: (host?: SyncHost, authenticated?: boolean) => void;
}) {
  const w = words();
  const [view, setView] = useState<QuickView>();
  const [bad, fail] = useState(false);
  const [busy, wait] = useState(true);
  const [query, filter] = useState("");
  const [code, showCode] = useState("");
  const [historyView, timeline] = useState(false);
  const sending = useRef(false);
  const input = useRef<HTMLInputElement>(null);
  async function request(
    op: "login" | "records" | "logout" | "recovery" | "clear" | "resume",
    password?: string,
    initial = false,
  ) {
    if (sending.current) return;
    sending.current = true;
    if (op !== "records") wait(true);
    try {
      const r = await fetch("/api/v1/quick", {
        method: "POST",
        cache: "no-store",
        credentials: "same-origin",
        redirect: "error",
        headers: {
          "Content-Type": "application/json",
          ...(view ? { "X-Sync-View": view.binding } : {}),
        },
        body: JSON.stringify({ op, password }),
        signal: AbortSignal.timeout(12000),
      });
      if (!r.ok) {
        if (r.status === 409) {
          location.reload();
          return;
        }
        if (r.status === 403 && op === "records") {
          setView(undefined);
          showCode("");
          filter("");
        }
        throw Error();
      }
      if (op === "logout" || op === "clear") {
        setView(undefined);
        showCode("");
        filter("");
      } else {
        const data = await r.json();
        if (!data) return;
        const { recovery, ...info } = data;
        if (recovery) showCode(recovery);
        setView(info);
      }
      fail(false);
    } catch {
      fail(!initial);
    } finally {
      sending.current = false;
      wait(false);
    }
  }
  useEffect(() => {
    void request("resume", undefined, true);
  }, []);
  useEffect(() => {
    if (!code) return;
    const timer = setTimeout(() => showCode(""), 60000);
    return () => clearTimeout(timer);
  }, [code]);
  useEffect(() => {
    if (!view) {
      if (!busy) input.current?.focus();
      return;
    }
    const refresh = () => void request("records");
    const timer = setInterval(refresh, 10000);
    window.addEventListener("focus", refresh);
    return () => {
      window.removeEventListener("focus", refresh);
      clearInterval(timer);
    };
  }, [!!view, busy]);
  function login() {
    const field = input.current;
    const value = field?.value.trim();
    if (!field || !value || sending.current) return;
    field.value = "";
    if (
      !/^(?:[A-Za-z0-9_-]{16}|[A-Za-z0-9_-]{43}\.[A-Za-z0-9_-]{43})$/.test(
        value,
      )
    ) {
      fail(true);
      return;
    }
    void request("login", value);
  }
  if (!view)
    return (
      <form
        class="quick-login"
        autoComplete="off"
        onSubmit={(e) => {
          e.preventDefault();
          login();
        }}
      >
        <h1>{tr("Quick sign-in")}</h1>
        <div>{tr("Paste the one-time password here within 5 minutes.")}</div>
        <label>
          {tr("One-time password")} / {tr("Recovery code")}
          <input
            ref={input}
            type="password"
            name="quickPassword"
            autoComplete="off"
            required
            dir="ltr"
            disabled={busy}
            onInput={(e) => {
              if ([16, 87].includes(e.currentTarget.value.trim().length))
                login();
            }}
          />
        </label>
        {bad && <span role="alert">{w.invalid}</span>}
        <button class="primary" disabled={busy}>
          {busy ? tr("Connecting…") : w.login}
          <I icon={ArrowRight} />
        </button>
        <small>{tr("Stay signed in for up to 30 days")}</small>
        <button type="button" onClick={() => webSSH()}>
          Web SSH · {w.login}
        </button>
      </form>
    );
  const rows = view.rows.filter((r) =>
    [r.host.name, r.host.user, r.host.address]
      .join(" ")
      .toLowerCase()
      .includes(query.trim().toLowerCase()),
  );
  const visits = rows
    .flatMap((row) => row.visits.map((event) => ({ row, event })))
    .sort((a, b) => b.event.date - a.event.date);
  const items = historyView
    ? visits
    : rows.map((row) => ({ row, event: undefined }));
  const headline = (
    <div class="sync-heading">
      <div class="device-title">
        <h1>{tr("Device sync")}</h1>
        <span class="device-meta">
          <I icon={Monitor} size={16} />
          <bdi dir="ltr">
            {view.account} · {view.peer.os}
          </bdi>
          <code dir="ltr">IP {view.peer.ip}</code>
        </span>
      </div>
      <div class="sync-actions">
        {view.account === "PC" && (
          <button
            class="recovery"
            disabled={busy}
            onClick={() => {
              if (
                confirm(
                  tr("Replace the recovery code? Save the new code privately."),
                )
              )
                void request("recovery");
            }}
          >
            <I icon={KeyRound} size={16} />
            {tr("Recovery code")}
          </button>
        )}
        <button
          class="primary"
          disabled={busy}
          onClick={() => webSSH(undefined, true)}
        >
          <I icon={Terminal} />
          Web SSH
        </button>
        <button
          class="sync-logout"
          title={w.logout}
          aria-label={w.logout}
          disabled={busy}
          onClick={() => void request("logout")}
        >
          <I icon={LogOut} size={17} />
          <span>{w.logout}</span>
        </button>
      </div>
    </div>
  );
  return (
    <main class="quick-workspace">
      {headline}
      {view.account === "PC" && view.rows.some((r) => !r.grant) && (
        <small>
          {tr(
            "Enable Personal sync in the desktop app to use public hosts without approval. Private and team hosts still need approval.",
          )}
        </small>
      )}
      {code && (
        <label class="recovery-copy">
          {tr("Recovery code")}
          <input
            dir="ltr"
            autoComplete="off"
            name="recovery"
            readOnly
            value={code}
            onFocus={(e) => e.currentTarget.select()}
          />
        </label>
      )}
      {bad && <span role="alert">{tr("Failed")}</span>}
      <div class="host-tools">
        <div class="host-switch">
          <button aria-pressed={!historyView} onClick={() => timeline(false)}>
            <I icon={Server} size={17} />
            {tr("Hosts")}
            <b>{rows.length}</b>
          </button>
          <button aria-pressed={historyView} onClick={() => timeline(true)}>
            <I icon={History} size={17} />
            {tr("Connection history")}
            <b>{visits.length}</b>
          </button>
        </div>
        <div class="host-search">
          <label>
            <I icon={Search} size={16} />
            <input
              type="search"
              aria-label={tr("Filter hosts")}
              placeholder={tr("Filter hosts")}
              value={query}
              onInput={(e) => filter(e.currentTarget.value)}
            />
          </label>
          <button
            class="sync-refresh"
            title={tr("Refresh")}
            aria-label={tr("Refresh")}
            disabled={busy}
            onClick={() => void request("records")}
          >
            <I icon={RefreshCw} size={17} />
          </button>
        </div>
      </div>
      <div
        class="host-grid"
        key={historyView ? "history" : "hosts"}
        tabIndex={0}
      >
        <div class="host-columns">
          <span>{tr("Hosts")}</span>
          <span>{tr("Host address")}</span>
          <span>{tr("Connection history")}</span>
          <span>SSH</span>
          <span />
        </div>
        {!items.length ? (
          <div class="sync-empty">
            <I icon={historyView ? History : Server} size={34} />
            <p>
              {view.rows.length === 0
                ? tr(
                    "Select hosts in the desktop app and choose Sync selected.",
                  )
                : rows.length
                  ? tr("No connection history")
                  : tr("No matching hosts")}
            </p>
          </div>
        ) : (
          items.map(({ row: { host, grant, visits }, event }, n) => (
            <article
              class="sync-row"
              key={JSON.stringify([
                host.address,
                host.port,
                host.user,
                event?.date,
                event ? n : null,
              ])}
            >
              <div class="host-label">
                <span>
                  <I
                    icon={event ? (event.web ? Tablet : Monitor) : Server}
                    size={18}
                  />
                </span>
                <b dir="auto">{host.name}</b>
              </div>
              <code class="host-addr" dir="ltr">
                {host.user && host.user + "@"}
                {host.address.includes(":")
                  ? "[" + host.address + "]"
                  : host.address}
                :{host.port}
              </code>
              <div class="host-log">
                {event ? (
                  <span>
                    {formatDate(event.date)} · {event.web ? "Web" : "PC"}
                  </span>
                ) : visits.length ? (
                  <details>
                    <summary>
                      <span>{formatDate(visits[0].date)}</span>{" "}
                      <b>{visits.length}</b>
                    </summary>
                    <div>
                      {visits.map((e) => (
                        <div>
                          {formatDate(e.date)} · {e.web ? "Web" : "PC"}
                        </div>
                      ))}
                    </div>
                  </details>
                ) : (
                  <span>{tr("No connection history")}</span>
                )}
              </div>
              <span class={"host-scope" + (grant ? " granted" : "")}>
                {grant && <I icon={CircleCheck} size={14} />}
                <GrantControl
                  access={view}
                  host={host}
                  granted={!!grant}
                  disabled={busy}
                  updated={(next, connect) => {
                    setView(next);
                    if (connect) webSSH(host, true);
                  }}
                />
              </span>
              <button
                class="host-open"
                title="Web SSH"
                disabled={busy}
                onClick={() => webSSH(host, true)}
              >
                <I icon={Terminal} size={16} />
                {grant ? tr("Connect") : "Web SSH"}
              </button>
            </article>
          ))
        )}
      </div>
      <footer class="sync-foot">
        <span>
          <I icon={KeyRound} size={14} />
          {tr("Stay signed in for up to 30 days")}
        </span>
        {view.canRequest && (
          <a
            class="operator-link"
            href="/?account"
            target="_blank"
            rel="noopener noreferrer"
          >
            {hostWords().operator}
          </a>
        )}
        {view.account === "PC" && (
          <button
            class="clear-sync"
            disabled={busy}
            onClick={() => {
              if (confirm(tr("Clear synced data") + "?")) void request("clear");
            }}
          >
            {tr("Clear synced data")}
          </button>
        )}
      </footer>
    </main>
  );
}

export function Register({ close }: { close: () => void }) {
  const w = words(),
    p = portalWords();
  const [token, save] = useState(""),
    [busy, wait] = useState(false),
    [bad, fail] = useState(false);
  return (
    <form
      class="registration"
      onSubmit={async (e) => {
        e.preventDefault();
        if (busy || token) return;
        const data = new FormData(e.currentTarget);
        wait(true);
        fail(false);
        try {
          if (!window.isSecureContext) throw Error();
          const r = await fetch("/api/v1/register", {
            method: "POST",
            cache: "no-store",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify(Object.fromEntries(data)),
          });
          if (!r.ok) throw Error();
          save((await r.json()).token);
        } catch {
          fail(true);
        } finally {
          wait(false);
        }
      }}
    >
      <h1>{p.register}</h1>
      {token ? (
        <Secret title={w.token} value={token} />
      ) : (
        <>
          <label>
            {w.account}
            <input
              name="account"
              dir="ltr"
              autoComplete="username"
              required
              pattern={"[a-z0-9_\\-]{1,64}"}
            />
          </label>
          <label>
            {p.invitation}
            <input
              name="invitation"
              type="password"
              dir="ltr"
              required
              minLength={43}
              maxLength={43}
              autoComplete="off"
            />
          </label>
          <button class="primary" disabled={busy}>
            {p.register}
            <I icon={ArrowRight} />
          </button>
          {bad && <span role="alert">{tr("Failed")}</span>}
        </>
      )}
      <button type="button" disabled={busy} onClick={close}>
        {w.login}
      </button>
    </form>
  );
}
type User = {
  account: string;
  enabled: boolean;
  admin: boolean;
  hosts: number;
  teams: number;
};
type Directory = { users: User[]; total: number };
type InboxRow = {
  review: Review;
  pc: string;
  account?: string;
  peer: { os: string; ip: string };
};
type Inbox = { rows: InboxRow[]; total: number; page: number };

function HostInbox({
  call,
}: {
  call: (action: string, params?: object) => Promise<Inbox>;
}) {
  const h = hostWords(),
    p = portalWords();
  const [offset, skip] = useState(0);
  const [data, show] = useState<Inbox>();
  const [busy, wait] = useState(false);
  const [bad, fail] = useState(false);
  async function load(start = 0, decision?: { action: string; id: string }) {
    if (busy) return;
    wait(true);
    fail(false);
    try {
      if (decision) await call(decision.action, { resource: decision.id });
      const next = await call("host_inbox", { offset: start });
      skip(start);
      show(next);
    } catch {
      fail(true);
    } finally {
      wait(false);
    }
  }
  useEffect(() => {
    void load();
  }, []);
  useEffect(() => {
    if (busy || !data) return;
    let live = true,
      reading = false;
    const refresh = async () => {
      if (reading || document.hidden) return;
      reading = true;
      try {
        const next = await call("host_inbox", { offset });
        if (live) show(next);
      } catch {
        if (live) fail(true);
      } finally {
        reading = false;
      }
    };
    const timer = setInterval(refresh, 5000);
    window.addEventListener("focus", refresh);
    return () => {
      live = false;
      clearInterval(timer);
      window.removeEventListener("focus", refresh);
    };
  }, [busy, offset, !!data]);
  function decide(row: InboxRow, action: string, label: string) {
    const { review, account, pc } = row;
    if (
      confirm(
        [
          label + "?",
          account || "PC",
          pc,
          address(review.host),
          action === "host_approve" ? h.verify : "",
        ]
          .filter(Boolean)
          .join("\n"),
      )
    )
      void load(0, { action, id: review.id });
  }
  return (
    <>
      <div class="inbox-head">
        <strong>
          {h.title} · {data?.total ?? "…"}
        </strong>
        <button disabled={busy} onClick={() => void load(offset)}>
          <I icon={RefreshCw} size={16} />
          {tr("Refresh")}
        </button>
      </div>
      <small>{h.verify}</small>
      {bad && <span role="alert">{tr("Failed")}</span>}
      {data && !data.rows.length && <p>{h.empty}</p>}
      {data?.rows.map((row) => {
        const { review: r, peer, account, pc } = row;
        return (
          <article class="grant-row" key={r.id}>
            <div class="inbox-head">
              <b dir="auto">{r.host.name}</b>
              <small>{h[r.state]}</small>
            </div>
            <code dir="ltr">{address(r.host)}</code>
            <span dir="ltr">
              {account || "PC"} · {peer.os} · {peer.ip}
            </span>
            <code dir="ltr">ID · {pc}</code>
            <small>{new Date(r.time * 1000).toLocaleString()}</small>
            <div class="portal-actions">
              {r.state === "pending" ? (
                <>
                  <button
                    disabled={busy}
                    class="grant-deny"
                    onClick={() => decide(row, "host_decline", h.decline)}
                  >
                    {h.decline}
                  </button>
                  <button
                    disabled={busy}
                    class="primary grant-allow"
                    onClick={() => decide(row, "host_approve", p.allow)}
                  >
                    {p.allow}
                  </button>
                </>
              ) : (
                <button
                  disabled={busy}
                  class="grant-revoke"
                  onClick={() => decide(row, "host_revoke", p.revoke)}
                >
                  {p.revoke}
                </button>
              )}
            </div>
          </article>
        );
      })}
      {data && (offset > 0 || data.total > data.page) && (
        <div class="portal-actions">
          <button
            disabled={busy || !offset}
            onClick={() => void load(Math.max(0, offset - data.page))}
          >
            ‹
          </button>
          <span>
            {offset + 1}–{offset + data.rows.length} / {data.total}
          </span>
          <button
            disabled={busy || offset + data.page >= data.total}
            onClick={() => void load(offset + data.page)}
          >
            ›
          </button>
        </div>
      )}
    </>
  );
}

export function Portal({
  channel,
  admin,
  teams,
  targets,
  connect,
}: {
  channel: Channel;
  admin: boolean;
  teams: Teams;
  targets: { id: string; name: string }[];
  connect?: (grant: string) => void;
}) {
  const w = words(),
    p = portalWords(),
    t = labelsForTeam();
  const [mode, open] = useState(""),
    [users, list] = useState<Directory>(),
    [name, choose] = useState(""),
    [skip, offset] = useState(0),
    [action, select] = useState("invite"),
    [busy, wait] = useState(false),
    [status, show] = useState(""),
    [token, save] = useState("");
  const [draft, prefill] = useState<SyncHost>();
  const [rows, showRows] = useState<SyncRow[]>([]);
  type Peer = { ip: string; os: string };
  const [peer, setPeer] = useState<Peer>();
  useEffect(() => {
    if (mode !== "devices" || busy) return;
    let live = true,
      reading = false;
    const load = async () => {
      if (reading) return;
      reading = true;
      try {
        const data = await channel.call<{ rows: SyncRow[]; peer?: Peer }>(
          "portal",
          {
            change: { action: "records" },
          },
        );
        if (live) {
          showRows(data.rows);
          setPeer(data.peer);
        }
      } catch {
        if (live) show("error");
      } finally {
        reading = false;
      }
    };
    void load();
    const timer = setInterval(load, 10000);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [channel, mode, busy]);
  const call = (action: string, params = {}) =>
    channel.call<any>("portal", { change: { action, ...params } });
  const read = async (where: number) => {
    offset(where);
    list(await call("directory", { offset: where }));
  };
  const reset = () => {
    show("");
    save("");
    describe(undefined);
  };
  const change = async (fn: () => Promise<void>) => {
    if (busy) return;
    reset();
    wait(true);
    try {
      await fn();
    } catch {
      show("error");
    } finally {
      wait(false);
    }
  };
  const actions: Record<string, string> = {
    invite: p.invite,
    inspect: w.hosts + " · " + t.team,
    new_host: tr("New host"),
    new_team: tr("New group") + " · " + t.team,
    remove_host: tr("Delete host"),
    uninvite: p.revoke + " · " + p.invitation,
    grant: p.allow + " · " + tr("Hosts"),
    revoke: p.revoke + " · " + tr("Hosts"),
    read: t.team + " · " + t.read,
    write: t.team + " · " + p.write,
    remove: t.team + " · " + p.revoke,
    disable: p.disable,
  };
  const own = ["new_host", "new_team", "remove_host"].includes(action);
  const host =
    action === "grant" || action === "revoke" || action === "remove_host";
  const [scope, describe] = useState<{ targets: string[]; teams: Teams }>();
  const team = ["read", "write", "remove"].includes(action);
  return (
    <div class="portal-launch">
      <button
        class="portal-device"
        onClick={() => {
          reset();
          open("devices");
        }}
      >
        <I icon={Laptop} size={16} />
        {tr("Device sync")}
      </button>
      {admin && (
        <button
          class="portal-admin"
          onClick={() => {
            open("users");
            void change(() => read(0));
          }}
        >
          <I icon={Users} size={16} />
          {p.manage}
        </button>
      )}
      {admin && (
        <button
          class="portal-grants"
          onClick={() => {
            reset();
            open("grants");
          }}
        >
          <I icon={KeyRound} size={16} />
          {hostWords().title}
        </button>
      )}
      <button
        class="portal-mcp"
        onClick={() => {
          reset();
          open("mcp");
        }}
      >
        MCP
      </button>
      {mode && (
        <Dialog
          title={
            mode === "devices"
              ? tr("Device sync")
              : mode === "grants"
                ? hostWords().title
                : mode === "users"
                  ? p.manage
                  : "MCP"
          }
          close={() => {
            if (!busy) {
              reset();
              open("");
              list(undefined);
              prefill(undefined);
              showRows([]);
              setPeer(undefined);
              choose("");
              select("invite");
            }
          }}
        >
          <section class="portal-content">
            {mode === "grants" ? (
              <HostInbox call={call} />
            ) : mode === "devices" ? (
              <>
                <small>
                  {tr(
                    "The gateway can read selected names, addresses, users, ports and SSH request times. No keys or passwords.",
                  )}
                </small>
                <small>
                  {tr(
                    "Pairing replaces the previous desktop and lasts up to 30 days.",
                  )}
                </small>
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    const field = e.currentTarget.elements.namedItem(
                      "pair",
                    ) as HTMLInputElement;
                    const resource = field.value.trim();
                    field.value = "";
                    void change(async () => {
                      const info: Peer = await call("pair_preview", {
                        resource,
                      });
                      if (
                        !confirm(
                          [
                            tr("Pair desktop"),
                            info.os + " · IP " + info.ip,
                            tr(
                              "Pairing replaces the previous desktop and lasts up to 30 days.",
                            ),
                          ].join("\n"),
                        )
                      )
                        return;
                      await call("pair_approve", { resource });
                      show("ok");
                    });
                  }}
                >
                  <label>
                    {tr("One-time password")} · PC
                    <input
                      name="pair"
                      type="password"
                      dir="ltr"
                      autoComplete="off"
                      required
                      minLength={16}
                      maxLength={16}
                      pattern={"[A-Za-z0-9_\\-]{16}"}
                    />
                  </label>
                  <button class="primary" disabled={busy}>
                    {tr("Pair desktop")}
                  </button>
                </form>
                {peer && (
                  <code dir="ltr" class="device-peer">
                    {peer.os} · IP {peer.ip}
                  </code>
                )}
                <div class="sync-actions">
                  <button
                    disabled={busy}
                    onClick={() =>
                      void change(async () => {
                        showRows((await call("records")).rows);
                      })
                    }
                  >
                    {tr("Refresh")}
                  </button>
                  {(["pair_revoke", "records_clear"] as const).map((op) => {
                    const label =
                      op === "pair_revoke"
                        ? tr("Stop sync")
                        : tr("Clear synced data");
                    return (
                      <button
                        disabled={busy}
                        onClick={() => {
                          if (confirm(label + "?"))
                            void change(async () => {
                              await call(op);
                              show("ok");
                            });
                        }}
                      >
                        {label}
                      </button>
                    );
                  })}
                </div>
                <DeviceRows
                  rows={rows}
                  action={({ grant, host }) =>
                    grant ? (
                      <button
                        disabled={!connect || busy}
                        onClick={() => {
                          open("");
                          reset();
                          connect?.(grant);
                        }}
                      >
                        {tr("Connect")}
                      </button>
                    ) : (
                      admin && (
                        <button
                          disabled={busy}
                          onClick={() => {
                            prefill(host);
                            select("new_host");
                            open("users");
                            void change(() => read(0));
                          }}
                        >
                          {tr("Add host")}
                        </button>
                      )
                    )
                  }
                />
              </>
            ) : mode === "mcp" ? (
              <>
                <code dir="ltr">{location.origin}/mcp</code>
                <small>Bearer · {w.hosts} · 60 min</small>
                <div class="portal-actions">
                  {["mcp_issue", "mcp_revoke"].map((op) => (
                    <button
                      type="button"
                      disabled={busy}
                      class={op === "mcp_issue" ? "primary" : ""}
                      onClick={() => {
                        if (
                          confirm("MCP · " + p.revoke + " · " + w.token + "?")
                        )
                          void change(async () => {
                            const r = await call(op);
                            if (r?.token) save(r.token);
                            show("ok");
                          });
                      }}
                    >
                      {op === "mcp_issue" ? p.issue : p.revoke}
                    </button>
                  ))}
                </div>
              </>
            ) : (
              <>
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    const data = new FormData(e.currentTarget);
                    const resource = String(data.get("resource") || "");
                    const target =
                      action === "new_host"
                        ? {
                            id: resource,
                            name: data.get("label"),
                            address: data.get("address"),
                            port: Number(data.get("port")),
                            user: data.get("user"),
                          }
                        : undefined;
                    if (
                      !confirm(
                        [
                          actions[action],
                          own ? w.disconnected : name,
                          resource,
                          target &&
                            target.user +
                              "@" +
                              target.address +
                              ":" +
                              target.port,
                        ]
                          .filter(Boolean)
                          .join(" · ") + "?",
                      )
                    )
                      return;
                    void change(async () => {
                      const r = await call(action, {
                        account: own ? "" : name,
                        resource,
                        target,
                      });
                      if (r?.signin) {
                        location.reload();
                        return;
                      }
                      if (action === "inspect") describe(r);
                      if (r?.token) save(r.token);
                      show("ok");
                      await read(skip);
                    });
                  }}
                >
                  {!own && (
                    <label>
                      {w.account}
                      <input
                        autoComplete="off"
                        name="account"
                        dir="ltr"
                        value={name}
                        required
                        pattern={"[a-z0-9_\\-]{1,64}"}
                        onInput={(e) => {
                          choose(e.currentTarget.value);
                          reset();
                        }}
                      />
                    </label>
                  )}
                  <select
                    name="change"
                    aria-label={p.manage}
                    value={action}
                    onChange={(e) => {
                      prefill(undefined);
                      select(e.currentTarget.value);
                      reset();
                    }}
                  >
                    {Object.entries(actions).map(([id, label]) => (
                      <option value={id}>{label}</option>
                    ))}
                  </select>
                  {(action === "new_host" || action === "new_team") && (
                    <label>
                      {action === "new_team" ? t.team : tr("Hosts")} · ID
                      <input
                        required
                        name="resource"
                        autoComplete="off"
                        dir="ltr"
                        pattern={"[a-z0-9_\\-]{1,64}"}
                      />
                    </label>
                  )}
                  {action === "new_host" && (
                    <>
                      <label>
                        {tr("Name")}
                        <input
                          required
                          name="label"
                          defaultValue={draft?.name}
                          maxLength={128}
                        />
                      </label>
                      <label>
                        {tr("Host address")}
                        <input
                          required
                          name="address"
                          defaultValue={draft?.address}
                          dir="ltr"
                          autoComplete="off"
                          maxLength={255}
                        />
                      </label>
                      <label>
                        {tr("Port")}
                        <input
                          required
                          name="port"
                          type="number"
                          min={1}
                          max={65535}
                          defaultValue={draft?.port ?? 22}
                        />
                      </label>
                      <label>
                        {tr("Username")}
                        <input
                          required
                          name="user"
                          defaultValue={draft?.user}
                          dir="ltr"
                          autoComplete="off"
                          maxLength={255}
                        />
                      </label>
                    </>
                  )}
                  {team && (
                    <select required name="resource" aria-label={t.team}>
                      <option value="">{t.team}</option>
                      {Object.keys(teams)
                        .filter((id) => teams[id] === "write")
                        .map((id) => (
                          <option value={id}>{id}</option>
                        ))}
                    </select>
                  )}
                  {host &&
                    (action !== "revoke" ? (
                      <select required name="resource" aria-label={w.hosts}>
                        <option value="">{w.hosts}</option>
                        {targets.map((v) => (
                          <option value={v.id}>
                            {v.name} · {v.id}
                          </option>
                        ))}
                      </select>
                    ) : (
                      <input
                        required
                        dir="ltr"
                        name="resource"
                        aria-label={w.hosts}
                        placeholder={tr("Hosts") + " · ID"}
                      />
                    ))}
                  {scope && (
                    <div class="portal-scope">
                      <b>{w.hosts}</b>
                      <p dir="ltr">{scope.targets.join(", ") || "—"}</p>
                      <b>{t.team}</b>
                      <p>
                        {Object.entries(scope.teams)
                          .map(
                            ([id, role]) =>
                              id +
                              " · " +
                              (role === "write" ? p.write : t.read),
                          )
                          .join(", ") || "—"}
                      </p>
                    </div>
                  )}
                  <button class="primary" disabled={busy}>
                    {actions[action]}
                  </button>
                </form>
              </>
            )}
            {token && (
              <Secret
                title={mode === "users" ? p.invitation + " · 15 min" : w.token}
                value={token}
              />
            )}
            {status === "error" ? (
              <span role="alert">{tr("Failed")}</span>
            ) : (
              status === "ok" && (
                <span role="status">
                  <I icon={CircleCheck} /> {tr("Save")} ✓
                </span>
              )
            )}
            {mode === "users" && users && (
              <>
                <div class="portal-actions">
                  <button
                    disabled={busy || !skip}
                    onClick={() => void change(() => read(skip - 25))}
                  >
                    ‹
                  </button>
                  <span>
                    {skip + 1}–{skip + users.users.length} / {users.total}
                  </span>
                  <button
                    disabled={busy || skip + 25 >= users.total}
                    onClick={() => void change(() => read(skip + 25))}
                  >
                    ›
                  </button>
                </div>
                {users.users.map((a) => (
                  <button
                    class="portal-user"
                    disabled={a.admin || busy}
                    onClick={() => {
                      choose(a.account);
                      select("inspect");
                      reset();
                    }}
                  >
                    <b dir="ltr">{a.account}</b>
                    <small>
                      {a.enabled ? "●" : "○"} · {tr("Hosts")} {a.hosts} ·{" "}
                      {t.team} {a.teams}
                    </small>
                  </button>
                ))}
              </>
            )}
            <Links />
          </section>
        </Dialog>
      )}
    </div>
  );
}
