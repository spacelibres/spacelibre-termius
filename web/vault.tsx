import { useEffect, useState, useRef } from "preact/hooks";
import { tr } from "../ui/i18n";
import { labelsForTeam } from "./team-words";
import type { Channel, Teams } from "./channel";
import { ShieldCheck, Trash2, Plus, RefreshCw } from "lucide";
import { Btn, I } from "../ui/controls";
type RecordItem = { title: string; body: string };
type Sealed = { revision: number; data: string; conflict?: boolean };
const encode = (bytes: Uint8Array) =>
  btoa(Array.from(bytes, (b) => String.fromCharCode(b)).join(""));
const decode = (s: string) => Uint8Array.from(atob(s), (v) => v.charCodeAt(0));
const utf = new TextEncoder();
function params(iv: Uint8Array<ArrayBuffer>, scope: string, revision: number) {
  return {
    name: "AES-GCM",
    iv,
    additionalData: utf.encode(
      JSON.stringify(["spacelibre-v1", scope, revision]),
    ),
  };
}
async function decrypt(
  blob: Sealed,
  k: CryptoKey,
  scope: string,
): Promise<RecordItem[]> {
  const packed = decode(blob.data);
  const bytes = await crypto.subtle.decrypt(
    params(packed.slice(0, 12), scope, blob.revision),
    k,
    packed.slice(12),
  );
  const result = JSON.parse(new TextDecoder().decode(bytes));
  if (
    !Array.isArray(result) ||
    result.some(
      (x) => typeof x?.title !== "string" || typeof x?.body !== "string",
    )
  )
    throw Error();
  return result;
}
export function VaultPanel({
  channel,
  teams,
  account,
  archive,
}: {
  channel: Channel;
  teams: Teams;
  account: string;
  archive?: RecordItem;
}) {
  const [team, select] = useState("");
  const w = labelsForTeam();
  return (
    <>
      <select
        name="vault-scope"
        aria-label={w.vault}
        value={team}
        onChange={(e) => select(e.currentTarget.value)}
      >
        <option value="">{w.personal}</option>
        {Object.keys(teams).map((t) => (
          <option value={t}>
            {t}
            {teams[t] === "read" ? " · " + w.read : ""}
          </option>
        ))}
      </select>
      <Safe
        key={team}
        account={account}
        channel={channel}
        team={team}
        writable={!team || teams[team] === "write"}
        archive={archive}
      />
    </>
  );
}
function Safe({
  channel,
  team,
  account,
  writable,
  archive,
}: {
  channel: Channel;
  team: string;
  account: string;
  writable: boolean;
  archive?: RecordItem;
}) {
  const w = labelsForTeam();
  const scope = team ? "team-" + team : "user-" + account;
  const [error, fail] = useState("");
  const [blob, setBlob] = useState<Sealed>();
  const [items, update] = useState<RecordItem[]>();
  const [index, select] = useState(0);
  const [keyText, type] = useState("");
  const [key, unlock] = useState<CryptoKey>();
  const [busy, wait] = useState(false);
  const [saved, confirm] = useState(false);
  const [dirty, change] = useState(false);
  const [imported, mark] = useState(false);
  const item = items?.[index];
  const fresh = blob?.revision === 0;
  const stale = useRef(0);
  useEffect(() => {
    if (!blob?.revision || !key || dirty || busy) return;
    let live = true,
      reading = false;
    const version = stale.current;
    const timer = window.setInterval(async () => {
      if (reading || version !== stale.current) return;
      reading = true;
      try {
        const remote = await channel.call<Sealed | null>("sync", {
          team,
          revision: blob.revision,
        });
        if (!remote) return;
        if (remote.revision <= blob.revision) throw Error();
        const records = await decrypt(remote, key, scope);
        if (!live || version !== stale.current) return;
        setBlob(remote);
        update(records);
        select(0);
        fail("");
      } catch {
        if (live && version === stale.current) fail(w.wrong);
      } finally {
        reading = false;
      }
    }, 5000);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [blob, key, dirty, busy]);
  function edit(next: RecordItem[]) {
    stale.current++;
    update(next);
    change(true);
  }
  async function load() {
    stale.current++;
    fail("");
    wait(true);
    try {
      const next = await channel.call<Sealed>("load", { team });
      setBlob(next);
      update(undefined);
      unlock(undefined);
      change(false);
      confirm(false);
      select(0);
      type(
        next.revision === 0 && writable
          ? encode(crypto.getRandomValues(new Uint8Array(32)))
          : "",
      );
    } catch {
      fail(tr("Failed"));
    } finally {
      wait(false);
    }
  }
  useEffect(() => {
    void load();
  }, []);
  async function open() {
    if (!blob) return;
    fail("");
    wait(true);
    try {
      const bytes = decode(keyText.trim());
      if (bytes.length !== 32) throw Error();
      const k = await crypto.subtle.importKey("raw", bytes, "AES-GCM", false, [
        "encrypt",
        "decrypt",
      ]);
      const next = blob.revision ? await decrypt(blob, k, scope) : [];
      if (archive && writable && !imported) {
        next.unshift(archive);
        change(true);
        mark(true);
      }
      if (writable && !next.length) next.push({ title: "", body: "" });
      unlock(k);
      type("");
      update(next);
    } catch {
      fail(w.wrong);
    } finally {
      wait(false);
    }
  }
  async function save() {
    stale.current++;
    if (!blob || !items || !key || !writable) return;
    const clear = utf.encode(JSON.stringify(items));
    fail("");
    if (clear.length > 60 * 1024) {
      fail(w.size);
      return;
    }
    wait(true);
    try {
      const iv = crypto.getRandomValues(new Uint8Array(12));
      const sealed = await crypto.subtle.encrypt(
        params(iv, scope, blob.revision + 1),
        key,
        clear,
      );
      const packed = new Uint8Array(12 + sealed.byteLength);
      packed.set(iv);
      packed.set(new Uint8Array(sealed), 12);
      const next = await channel.call<Sealed>("save", {
        team,
        revision: blob.revision,
        data: encode(packed),
      });
      if (next.conflict) {
        fail(w.conflict);
        return;
      }
      setBlob(next);
      change(false);
    } catch {
      fail(tr("Save failed"));
    } finally {
      wait(false);
    }
  }
  return (
    <>
      <div class="team-row">
        <I icon={ShieldCheck} />
        <code>
          AES-256-GCM · v{blob?.revision ?? "–"} {dirty ? "*" : ""}
        </code>
        <div class="grow" />
        <Btn
          icon={RefreshCw}
          title={tr("Refresh")}
          disabled={busy}
          onClick={() => {
            if (!dirty || window.confirm(w.conflict)) void load();
          }}
        />
      </div>
      {blob &&
        !items &&
        (!writable && fresh ? (
          <p>{w.read} · ∅</p>
        ) : (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              void open();
            }}
          >
            <label>
              {w.key}
              {fresh ? (
                <input
                  name="vault-key"
                  type="text"
                  dir="ltr"
                  readOnly
                  value={keyText}
                  onFocus={(e) => e.currentTarget.select()}
                />
              ) : (
                <input
                  required
                  dir="ltr"
                  autoComplete="off"
                  name="vault-key"
                  type="password"
                  value={keyText}
                  onInput={(e) => type(e.currentTarget.value)}
                />
              )}
            </label>
            {fresh && (
              <label class="team-row">
                <input
                  type="checkbox"
                  required
                  checked={saved}
                  onChange={(e) => confirm(e.currentTarget.checked)}
                />
                {w.backup}
              </label>
            )}
            <button
              class="primary"
              disabled={busy || !keyText || (fresh && !saved)}
            >
              {tr("Connect")}
            </button>
          </form>
        ))}
      {items && (
        <>
          <div class="team-row">
            <select
              name="entry"
              class="grow"
              aria-label={tr("Name")}
              value={String(index)}
              onChange={(e) => select(Number(e.currentTarget.value))}
            >
              {items.map((x, i) => (
                <option value={i}>{x.title || "#" + (i + 1)}</option>
              ))}
            </select>
            {writable && (
              <>
                <Btn
                  title={tr("New snippet")}
                  icon={Plus}
                  disabled={busy}
                  onClick={() => {
                    select(items.length);
                    edit([...items, { title: "", body: "" }]);
                  }}
                />
                {item && (
                  <Btn
                    title={tr("Delete")}
                    icon={Trash2}
                    disabled={busy}
                    onClick={() => {
                      if (window.confirm(tr("Delete") + "?")) {
                        edit(items.filter((_, i) => i !== index));
                        select(0);
                      }
                    }}
                  />
                )}
              </>
            )}
          </div>
          {item && (
            <>
              <input
                name="entry-name"
                maxLength={128}
                value={item.title}
                placeholder={tr("Name")}
                readOnly={!writable || busy}
                onInput={(e) => {
                  const title = e.currentTarget.value;
                  edit(
                    items.map((x, i) => (i === index ? { ...x, title } : x)),
                  );
                }}
              />
              <textarea
                name="entry-text"
                value={item.body}
                spellcheck={false}
                dir="auto"
                readOnly={!writable || busy}
                onInput={(e) => {
                  const body = e.currentTarget.value;
                  edit(items.map((x, i) => (i === index ? { ...x, body } : x)));
                }}
              />
            </>
          )}
          {writable ? (
            <button class="primary" disabled={!dirty || busy} onClick={save}>
              {tr("Save")}
            </button>
          ) : (
            <strong>{w.read}</strong>
          )}
        </>
      )}
      {error && <div role="alert">{error}</div>}
    </>
  );
}
