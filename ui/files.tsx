import { tr, format, currentLocale } from "./i18n";
import { useEffect, useMemo, useRef, useState } from "preact/hooks";
import {
  ArrowUp,
  ArrowLeft,
  ArrowRight,
  RefreshCw,
  File,
  Folder,
  FolderPlus,
  Pencil,
  Trash2,
  FilePenLine,
  ShieldCheck,
  Pause,
  Play,
  StepForward,
  Square,
} from "lucide";
import { call, errorText, windows } from "./bridge";
import { I, Btn, Dialog } from "./controls";
import { id, type Host, type PendingFiles } from "./model";
interface Row {
  name: string;
  size: number;
  dir: boolean;
  link: boolean;
  mode?: string;
}
interface Listing {
  path: string;
  parent?: string;
  rows: Row[];
}
function sorted(list: Listing, locale: string) {
  const byName = new Intl.Collator(locale);
  const rows = [...list.rows].sort(
    (a, b) =>
      Number(!!b.dir) - Number(!!a.dir) || byName.compare(a.name, b.name),
  );
  const files = rows.filter((r) => !r.link && !r.dir);
  return { rows, files, sizes: new Map(files.map((r) => [r.name, r.size])) };
}
interface Batch {
  paths: [string, string];
  staged: boolean;
  server: boolean;
  offset?: number;
  rows: Row[];
  results: (number | string)[];
  bytes: number;
  paused: boolean;
  canceled: boolean;
  finished: boolean;
}
const side = (server: boolean) => (server ? "remote" : "local");
const empty: Listing = { path: "", rows: [] };
function bytes(n: number) {
  if (!Number.isSafeInteger(n) || n < 0) return "—";
  const units = ["B", "KiB", "MiB", "GiB", "TiB"];
  let unit = 0;
  while (n >= 1024 && unit < units.length - 1) {
    n /= 1024;
    unit++;
  }
  return (
    n.toLocaleString(currentLocale(), { maximumFractionDigits: 1 }) +
    " " +
    units[unit]
  );
}
export function Files({
  host,
  hosts,
  savedQueue,
  remember,
  close,
}: {
  host: Host;
  hosts: Host[];
  savedQueue?: PendingFiles;
  remember: (snapshot?: PendingFiles) => void;
  close: () => void;
}) {
  const endpointId = (h?: Host) =>
    h
      ? JSON.stringify([
          h.id,
          h.address,
          h.user,
          h.port,
          h.useConfigPort,
          h.configAlias,
          h.hostKeyAlias,
          h.jump,
          h.proxyType,
          h.proxyHost,
          h.proxyPort,
        ])
      : "";
  const [merge, setMerge] = useState(false);
  const [persist, keep] = useState(false);
  const [peer, setPeer] = useState<Host>();
  const actionName = (server: boolean) =>
    peer
      ? format("Copy to {host}", { host: server ? peer.name : host.name })
      : server
        ? tr("Download")
        : tr("Upload");
  function changePeer(peer?: Host) {
    if (busy) return;
    endDrag();
    void run(
      tr("Connecting. Verify the host fingerprint or enter a passphrase…"),
      async () => {
        const list = await request<Listing>("peer", { peer: peer ?? null });
        setQueue(undefined);
        page((p) => ({ ...p, local: 0 }));
        setPeer(peer);
        left(list);
        select({ local: new Set(), remote: new Set() });
      },
    );
  }
  const [session] = useState(id);
  const [local, left] = useState(empty);
  const [remote, right] = useState(empty);
  const locale = currentLocale();
  const localView = useMemo(() => sorted(local, locale), [local, locale]);
  const remoteView = useMemo(() => sorted(remote, locale), [remote, locale]);
  const [pages, page] = useState({ remote: 0, local: 0 });
  const [verify, setVerify] = useState(false);
  const [selected, select] = useState({
    local: new Set<string>(),
    remote: new Set<string>(),
  });
  const [queue, setQueue] = useState<Batch>();
  // Only accept a drag initiated by this browser, never an external path.
  const drag = useRef<
    | {
        server: boolean;
        rows: Row[];
        from: string;
        to: string;
      }
    | undefined
  >(undefined);
  const [over, highlight] = useState<boolean>();
  const endDrag = () => {
    drag.current = undefined;
    highlight(undefined);
  };
  const batchId = useRef(0);
  const stop = useRef(false);
  const [busy, pending] = useState(tr("Connecting…"));
  const [status, info] = useState("");
  const [error, fail] = useState("");
  const [edit, editor] = useState<{
    name: string;
    original: string;
    text: string;
  }>();
  const live = useRef(false);
  function request<T>(
    action: string,
    extra: object = {},
    progress?: (bytes: number) => void,
  ) {
    return call<T>(
      "files",
      {
        id: session,
        local: local.path,
        remote: remote.path,
        action,
        ...extra,
      },
      progress,
    );
  }
  function refresh(server: boolean, path = server ? remote.path : local.path) {
    return (
      server
        ? request<Listing>("list", { remote: path })
        : request<Listing>(peer ? "peerList" : "local", { local: path })
    ).then((list) => {
      page((p) => ({ ...p, [side(server)]: 0 }));
      (server ? right : left)(list);
      select((cur) => ({ ...cur, [side(server)]: new Set<string>() }));
    });
  }
  async function run(title: string, fn: () => Promise<void>) {
    pending(title);
    fail("");
    info("");
    try {
      await fn();
    } catch (e) {
      fail(errorText(e));
    } finally {
      pending("");
    }
  }
  useEffect(() => {
    live.current = true;
    void run(
      tr("Connecting. Verify the host fingerprint or enter a passphrase…"),
      async () => {
        await request("open", { host });
        if (live.current) await Promise.all([refresh(false), refresh(true)]);
      },
    );
    return () => {
      live.current = false;
      void request("close");
    };
  }, []);
  function exit() {
    if (busy && remote.path) {
      alert(tr("Please wait for the file operation to finish."));
      return;
    }
    if (
      !edit ||
      edit.text === edit.original ||
      confirm(tr("Discard unsaved changes?"))
    )
      close();
  }
  function transfer(
    server: boolean,
    rows: Row[],
    resumeAt?: number,
    staged = false,
    recover = false,
  ) {
    if (!rows.length || busy || !local.path || !remote.path) return;
    const action = actionName(server);
    if (rows.some((r) => r.dir) || recover) {
      const label = [
        action,
        rows
          .map((r) => r.name)
          .slice(0, 5)
          .join(", "),
        server ? remote.path : local.path,
        "→ " + (server ? local.path : remote.path),
      ];
      if (rows.some((r) => r.dir)) label.push(tr("Include all subfolders"));
      if (merge || recover)
        label.push(tr("Merge folders and verify existing files"));
      if (!confirm(label.join("\n"))) return;
    }
    const retain = persist || recover;
    if (
      retain &&
      savedQueue &&
      !recover &&
      !confirm(tr("Discard unsaved changes?") + " · " + tr("Transfer queue"))
    )
      return;
    const snapshot = (items: Row[]): PendingFiles => ({
      primary: endpointId(host),
      peer: endpointId(peer),
      server,
      paths: [local.path, remote.path],
      items: items.map(({ name, dir, size }) => ({
        name,
        dir: !!dir,
        size,
        link: false,
      })),
      verify,
    });
    if (resumeAt !== undefined) {
      const item = rows[0];
      const details = [
        tr("Resume transfer") + " · " + action,
        "\u2068" + item.name + (staged ? ".spacelibre-part" : "") + "\u2069",
        bytes(resumeAt) + " / " + bytes(item.size),
        tr("Verify existing data and append the rest?"),
      ];
      if (!confirm(details.join("\n"))) return;
    }
    if (retain) remember(snapshot(rows));
    const batch = ++batchId.current;
    stop.current = false;
    setQueue({
      server,
      paths: [local.path, remote.path],
      staged,
      offset: resumeAt,
      rows,
      results: [],
      bytes: 0,
      paused: false,
      canceled: false,
      finished: false,
    });
    select((cur) => ({ ...cur, [side(server)]: new Set<string>() }));
    void run(action, async () => {
      let done = 0,
        total = 0;
      const left = new Set(rows);
      for (const row of rows) {
        const { name, size, dir } = row;
        if (stop.current || !live.current) break;
        let result: number | string;
        try {
          result = await request<number>(
            peer ? "copy" : server ? "download" : "upload",
            {
              name,
              batch,
              resumeAt,
              staged,
              expectedSize: size,
              verify: verify || recover,
              folder: !!dir,
              merge,
              recover,
              toPeer: peer ? server : undefined,
            },
            (bytes) => {
              setQueue((q) => q && { ...q, bytes });
            },
          );
          done++;
          left.delete(row);
          total += result;
        } catch (e) {
          if (stop.current) break;
          result = errorText(e);
        }
        setQueue(
          (q) => q && { ...q, results: [...q.results, result], bytes: 0 },
        );
      }
      if (!live.current) return;
      if (retain) remember(left.size ? snapshot([...left]) : undefined);
      setQueue((q) => q && { ...q, finished: true });
      info(
        (stop.current && done < rows.length
          ? tr("Transfer canceled")
          : done === rows.length
            ? peer
              ? tr("Completed")
              : server
                ? tr("Download complete")
                : tr("Upload complete")
            : tr("Failed")) +
          " · " +
          done +
          "/" +
          rows.length +
          " · " +
          bytes(total),
      );
      await refresh(!server);
    });
  }
  function control(action: "pause" | "resume" | "cancel") {
    const batch = batchId.current;
    stop.current = action === "cancel";
    setQueue(
      (q) => q && { ...q, paused: action === "pause", canceled: stop.current },
    );
    void request(action, { batch }).catch((e) => {
      if (batch !== batchId.current) return;
      fail(errorText(e));
      setQueue((q) => q && { ...q, paused: false });
    });
  }
  function transfers(q: Batch) {
    const i = q.results.length;
    const current = q.rows[i];
    const action =
      q.offset !== undefined ? tr("Resume transfer") : actionName(q.server);
    const failures = q.results.filter(
      (result) => typeof result === "string",
    ).length;
    return (
      <section class="transfers" aria-label={tr("Transfer queue")}>
        {!q.finished && current && (
          <div class="row">
            <b>
              {action} · {i + 1}/{q.rows.length}
            </b>
            <bdi class="grow" title={current.name}>
              {current.name}
            </bdi>
            <code>
              {bytes(q.bytes)} / {bytes(current.size)}
            </code>
            <progress
              aria-label={action}
              max={current.dir ? undefined : Math.max(current.size, 1)}
              value={current.dir ? undefined : q.bytes}
            />
            <Btn
              title={q.paused ? tr("Resume") : tr("Pause")}
              icon={q.paused ? Play : Pause}
              disabled={q.canceled}
              onClick={() => control(q.paused ? "resume" : "pause")}
            />
            <Btn
              title={tr("Cancel")}
              icon={Square}
              disabled={q.canceled}
              onClick={() => control("cancel")}
            />
          </div>
        )}
        {q.finished &&
          !busy &&
          (failures > 0 || q.canceled) &&
          q.paths[0] === local.path &&
          q.paths[1] === remote.path && (
            <button
              onClick={() => {
                const pending = q.rows.filter(
                  (_, n) => typeof q.results[n] !== "number",
                );
                if (pending.length)
                  transfer(q.server, pending, q.offset, q.staged);
              }}
            >
              {tr("Retry")}
            </button>
          )}
        <details key={batchId.current} open={failures > 0}>
          <summary>
            {tr("Transfer queue")} · {tr("Completed")} {i - failures}/
            {q.rows.length}
            {failures > 0 && (
              <strong>
                {" "}
                · {tr("Failed")} {failures}
              </strong>
            )}
          </summary>
          <div class="queue-list">
            {q.rows.map((row, n) => {
              const result = q.results[n];
              return (
                <div class="row" key={row.name}>
                  <bdi class="grow" title={row.name}>
                    {row.name}
                  </bdi>
                  {typeof result === "number" ? (
                    <code>{bytes(result)} ✓</code>
                  ) : typeof result === "string" ? (
                    <strong>{result}</strong>
                  ) : q.canceled ? (
                    tr("Transfer canceled")
                  ) : i === n && !q.paused ? (
                    action
                  ) : (
                    tr("Waiting")
                  )}
                </div>
              );
            })}
          </div>
        </details>
      </section>
    );
  }
  function modify(action: string, name: string, value?: string) {
    if (
      action === "remove" &&
      !confirm(
        format("Delete “{name}” on the server? This cannot be undone.", {
          name,
        }),
      )
    )
      return;
    let extra = {};
    if (action !== "remove") {
      const input = prompt(
        {
          rename: tr("New file name"),
          mkdir: tr("New remote folder"),
          chmod: tr("Octal permissions"),
        }[action] || "",
        value || "",
      );
      if (!input) return;
      if (action === "mkdir") name = input;
      else extra = action === "rename" ? { to: input } : { mode: input };
    }
    void run(tr("Updating remote folder…"), async () => {
      await request(action, { name, ...extra });
      await refresh(true);
    });
  }
  function panel(server: boolean, listing: Listing) {
    const cd = (path: string) =>
      void run(tr("Reading folder…"), () => refresh(server, path));
    const { rows, files } = server ? remoteView : localView;
    const { sizes } = server ? localView : remoteView;
    const count = Math.ceil(rows.length / 200);
    const current = Math.max(0, Math.min(pages[side(server)], count - 1));
    const move = (n: number) =>
      page((p) => ({ ...p, [side(server)]: current + n }));
    const checked = selected[side(server)];
    const choose = (items: Set<string>) =>
      select((cur) => ({ ...cur, [side(server)]: items }));
    const ready = !!remote.path && !!local.path && !busy;
    const node = server ? host : peer;
    const endpoint = node
      ? (node.user ? node.user + "@" : "") +
        (node.address.includes(":") ? "[" + node.address + "]" : node.address) +
        ":" +
        node.port
      : "";
    const all = files.length > 0 && files.length === checked.size;
    return (
      <section
        class={"filepanel" + (over === server ? " drop-target" : "")}
        onDragOver={(e) => {
          if (!ready || !drag.current || drag.current.server === server) return;
          e.preventDefault();
          if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
          highlight(server);
        }}
        onDragLeave={(e) => {
          if (!(
            e.relatedTarget instanceof Node &&
            e.currentTarget.contains(e.relatedTarget)
          ))
            highlight(undefined);
        }}
        onDrop={(e) => {
          e.preventDefault();
          const d = drag.current;
          endDrag();
          if (
            !ready ||
            !d ||
            d.server === server ||
            listing.path !== d.to ||
            (server ? local : remote).path !== d.from
          )
            return;
          transfer(d.server, d.rows);
        }}
      >
        <div class="row file-actions">
          <input
            type="checkbox"
            aria-label={tr("Select all files")}
            title={tr("Select all files")}
            disabled={!ready || !files.length}
            checked={all}
            ref={(el) => {
              if (el) el.indeterminate = !!checked.size && !all;
            }}
            onChange={() =>
              choose(new Set(all ? [] : files.map((r) => r.name)))
            }
          />
          {server || !hosts.length ? (
            <h3>{server ? tr("Remote") : tr("Local")}</h3>
          ) : (
            <select
              class="sftp-peer"
              aria-label={tr("Left panel")}
              disabled={!ready}
              value={peer?.id ?? ""}
              onChange={(e) => {
                const target = hosts.find(
                  (h) => h.id === e.currentTarget.value,
                );
                e.currentTarget.value = peer?.id ?? "";
                changePeer(target);
              }}
            >
              <option value="">{tr("Local")}</option>
              {hosts.map((h) => (
                <option value={h.id}>SFTP · {h.name}</option>
              ))}
            </select>
          )}
          <small>{rows.length}</small>
          <div class="grow" />
          {checked.size > 0 && (
            <button
              class="primary"
              disabled={!ready}
              onClick={() =>
                transfer(
                  server,
                  files.filter((r) => checked.has(r.name)),
                )
              }
            >
              {actionName(server)} · {checked.size}
            </button>
          )}
          {server && (
            <Btn
              icon={FolderPlus}
              disabled={!!busy || !listing.path}
              title={tr("New remote folder")}
              onClick={() => modify("mkdir", "")}
            />
          )}
          <Btn
            icon={RefreshCw}
            disabled={!!busy}
            title={tr("Refresh folder")}
            onClick={() => cd(listing.path)}
          />
        </div>
        {peer && (
          <code class="file-endpoint" dir="ltr" title={endpoint}>
            {endpoint}
          </code>
        )}
        <form
          class="line"
          onSubmit={(e) => {
            e.preventDefault();
            cd(String(new FormData(e.currentTarget).get("path")));
          }}
        >
          <Btn
            title={tr("Parent folder")}
            icon={ArrowUp}
            disabled={!!busy || !listing.parent}
            onClick={() => cd(listing.parent!)}
          />
          <input
            name="path"
            aria-label={
              server
                ? tr("Remote path")
                : peer
                  ? tr("Left panel") + " · " + tr("Remote path")
                  : tr("Local path")
            }
            key={listing.path}
            defaultValue={listing.path}
            spellcheck={false}
            disabled={!!busy}
          />
        </form>
        {count > 1 && (
          <div class="row" dir="ltr">
            <button disabled={current === 0} onClick={() => move(-1)}>
              ← {current || ""}
            </button>
            <span>
              {current + 1} / {count} · {rows.length}
            </span>
            <button disabled={current + 1 >= count} onClick={() => move(1)}>
              {current + 1 < count ? current + 2 : ""} →
            </button>
          </div>
        )}
        <div class="filelist" key={listing.path + "-" + current}>
          {rows.slice(current * 200, current * 200 + 200).map((row) => {
            const { name, dir, link, mode } = row;
            const staged =
              !sizes.has(name) && sizes.has(name + ".spacelibre-part");
            const offset =
              sizes.get(staged ? name + ".spacelibre-part" : name) ?? 0;
            const path =
              listing.path.replace(/[\\/]$/, "") +
              (server || peer || !windows ? "/" : "\\") +
              name;
            return (
              <div class="file" key={name}>
                {!dir && !link ? (
                  <input
                    type="checkbox"
                    aria-label={name}
                    checked={checked.has(name)}
                    disabled={!ready}
                    onChange={() => {
                      const items = new Set(checked);
                      if (!items.delete(name)) items.add(name);
                      choose(items);
                    }}
                  />
                ) : (
                  <span class="file-spacer" />
                )}
                <button
                  class="plain grow"
                  title={name}
                  draggable={ready && !dir && !link}
                  onDragStart={(e) => {
                    if (!ready || dir || link || !e.dataTransfer) {
                      e.preventDefault();
                      return;
                    }
                    e.dataTransfer.effectAllowed = "copy";
                    e.dataTransfer.setData(
                      "application/x-spacelibre-sftp",
                      "files",
                    );
                    drag.current = {
                      server,
                      from: listing.path,
                      to: (server ? local : remote).path,
                      rows: checked.has(name)
                        ? files.filter((f) => checked.has(f.name))
                        : [row],
                    };
                  }}
                  onDragEnd={endDrag}
                  disabled={!!busy || link || (!dir && !ready)}
                  onClick={() => (dir ? cd(path) : transfer(server, [row]))}
                >
                  <I icon={dir ? Folder : File} size={16} />
                  <span dir="auto">{name}</span>
                </button>
                {!dir && <code>{bytes(row.size)}</code>}
                {link ? (
                  <small>{tr("Link")}</small>
                ) : (
                  <>
                    {server && (
                      <div class="filetools">
                        {!dir && (
                          <Btn
                            icon={FilePenLine}
                            title={tr("Edit text")}
                            disabled={!!busy}
                            onClick={() =>
                              void run(tr("Reading file…"), async () => {
                                const text = await request<string>("read", {
                                  name,
                                });
                                editor({ name, original: text, text });
                              })
                            }
                          />
                        )}
                        <Btn
                          icon={ShieldCheck}
                          title={tr("Permissions") + " " + mode}
                          disabled={!!busy}
                          onClick={() => modify("chmod", name, mode)}
                        />
                        <Btn
                          icon={Pencil}
                          title={tr("Rename")}
                          disabled={!!busy}
                          onClick={() => modify("rename", name, name)}
                        />
                        <Btn
                          icon={Trash2}
                          title={tr("Delete")}
                          disabled={!!busy}
                          onClick={() => modify("remove", name)}
                        />
                      </div>
                    )}
                    {!dir &&
                      (staged
                        ? offset <= row.size
                        : offset > 0 && offset < row.size) && (
                        <Btn
                          title={tr("Resume transfer")}
                          icon={StepForward}
                          disabled={!ready}
                          onClick={() =>
                            transfer(server, [row], offset, staged)
                          }
                        />
                      )}
                    {!link && (
                      <Btn
                        icon={server ? ArrowLeft : ArrowRight}
                        title={
                          dir
                            ? actionName(server) +
                              " · " +
                              tr("Include all subfolders")
                            : actionName(server)
                        }
                        disabled={!!busy || !remote.path || !local.path}
                        onClick={() => transfer(server, [row])}
                      />
                    )}
                  </>
                )}
              </div>
            );
          })}
        </div>
      </section>
    );
  }
  return (
    <Dialog title={"SFTP　/　" + host.name} close={exit} wide>
      {edit ? (
        <>
          <h3>{edit.name}</h3>
          <textarea
            class="fileeditor"
            spellcheck={false}
            value={edit.text}
            onInput={(e) => editor({ ...edit, text: e.currentTarget.value })}
          />
          <div class="row">
            <button
              disabled={!!busy}
              onClick={() => {
                if (
                  edit.original === edit.text ||
                  confirm(tr("Discard changes?"))
                )
                  editor(undefined);
              }}
            >
              {tr("Back")}
            </button>
            <button
              disabled={!!busy || edit.original === edit.text}
              class="primary"
              onClick={() =>
                void run(tr("Saving file…"), async () => {
                  await request("write", edit);
                  editor(undefined);
                  await refresh(true);
                  info(tr("File saved"));
                })
              }
            >
              {tr("Save to server")}
            </button>
            <p>
              {tr(
                "Atomic replacement creates a new file. Ownership, ACLs and hard links may change.",
              )}
            </p>
          </div>
        </>
      ) : (
        <div class="files">
          {panel(false, local)}
          {panel(true, remote)}
        </div>
      )}
      {!edit && savedQueue && (
        <div class="row">
          <bdi class="grow" style={{ overflowWrap: "anywhere" }}>
            {tr("Transfer queue")} · {savedQueue.items.length} ·{" "}
            {savedQueue.paths.join(savedQueue.server ? " ← " : " → ")}
          </bdi>
          <button
            disabled={
              !!busy ||
              endpointId(host) !== savedQueue.primary ||
              endpointId(peer) !== savedQueue.peer ||
              savedQueue.paths[0] !== local.path ||
              savedQueue.paths[1] !== remote.path
            }
            onClick={() =>
              transfer(
                savedQueue.server,
                savedQueue.items,
                undefined,
                false,
                true,
              )
            }
          >
            {tr("Resume transfer")}
          </button>
          <Btn
            icon={Trash2}
            title={tr("Delete")}
            disabled={!!busy}
            onClick={() => {
              if (confirm(tr("Discard changes?"))) remember(undefined);
            }}
          />
        </div>
      )}
      {!edit && (
        <div class="row" style={{ flexWrap: "wrap" }}>
          <label class="check">
            <input
              type="checkbox"
              disabled={!!busy}
              checked={merge}
              onChange={(e) => setMerge(e.currentTarget.checked)}
            />
            {tr("Merge folders and verify existing files")}
          </label>
          <label class="check">
            <input
              type="checkbox"
              disabled={!!busy}
              checked={persist}
              onChange={(e) => keep(e.currentTarget.checked)}
            />
            {tr("Keep unfinished queue in vault")}
          </label>
          <label class="check">
            <input
              type="checkbox"
              disabled={!!busy}
              checked={verify}
              onChange={(e) => setVerify(e.currentTarget.checked)}
            />{" "}
            {tr("Verify each byte before publishing")}
          </label>
        </div>
      )}
      {queue && !edit && transfers(queue)}
      {(!queue || queue.finished || error) && (
        <p role="status" class={"filemessage " + (error ? "error" : "")}>
          {error ||
            busy ||
            status ||
            tr(
              "Click a file to transfer it or a folder to open it. Existing files are kept.",
            )}
        </p>
      )}
    </Dialog>
  );
}
