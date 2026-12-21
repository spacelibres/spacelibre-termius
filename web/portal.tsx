import { useState } from "preact/hooks";
import { Dialog, I } from "../ui/controls";
import { currentLocale, tr } from "../ui/i18n";
import {
  Users,
  BookOpen,
  Download,
  ArrowRight,
  CircleCheck,
  KeyRound,
} from "lucide";
import { words } from "./words";
import { portalWords } from "./portal-words";
import { labelsForTeam } from "./team-words";
import type { Channel, Teams } from "./channel";
const home = "https://github.com/spacelibres/spacelibre-termius";
const docs = () =>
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
        href={home + "/releases/latest"}
        target="_blank"
        rel="noopener noreferrer"
      >
        <I icon={Download} size={16} />
        {tr("Download")}
      </a>
    </nav>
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
export function Portal({
  channel,
  admin,
  teams,
  targets,
}: {
  channel: Channel;
  admin: boolean;
  teams: Teams;
  targets: { id: string; name: string }[];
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
          title={mode === "users" ? p.manage : "MCP"}
          close={() => {
            if (!busy) {
              reset();
              open("");
              list(undefined);
              choose("");
              select("invite");
            }
          }}
        >
          <section class="portal-content">
            {mode === "mcp" ? (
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
                        <input required name="label" maxLength={128} />
                      </label>
                      <label>
                        {tr("Host address")}
                        <input
                          required
                          name="address"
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
                          defaultValue={22}
                        />
                      </label>
                      <label>
                        {tr("Username")}
                        <input
                          required
                          name="user"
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
