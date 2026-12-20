import { tr, format, currentLocale } from "./i18n";
import { useEffect, useRef, useState } from "preact/hooks";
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
} from "lucide";
import { call, errorText } from "./bridge";
import { I, Btn, Dialog } from "./controls";
import { id, type Host } from "./model";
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
const empty: Listing = { path: "", rows: [] };
function bytes(n: number) {
  return n < 1024
    ? n + " B"
    : n < 1048576
      ? (n / 1024).toFixed(1) + " KiB"
      : (n / 1048576).toFixed(1) + " MiB";
}
export function Files({ host, close }: { host: Host; close: () => void }) {
  const [session] = useState(id);
  const [local, left] = useState(empty);
  const [remote, right] = useState(empty);
  const [busy, pending] = useState(tr("Connecting…"));
  const [status, info] = useState("");
  const [error, fail] = useState("");
  const [edit, editor] = useState<{
    name: string;
    original: string;
    text: string;
  }>();
  const live = useRef(false);
  function request<T>(action: string, extra: object = {}) {
    return call<T>("files", {
      id: session,
      local: local.path,
      remote: remote.path,
      action,
      ...extra,
    });
  }
  function refresh(server: boolean, path = server ? remote.path : local.path) {
    return (
      server
        ? request<Listing>("list", { remote: path })
        : request<Listing>("local", { local: path })
    ).then(server ? right : left);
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
  function transfer(server: boolean, row: Row) {
    const action = server ? tr("Download") : tr("Upload");
    void run(action + " " + row.name, async () => {
      const count = await request<number>(server ? "download" : "upload", {
        name: row.name,
      });
      await refresh(!server);
      info(
        (server ? tr("Download complete") : tr("Upload complete")) +
          " · " +
          row.name +
          " · " +
          bytes(count),
      );
    });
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
    const rows = [...listing.rows].sort(
      (a, b) =>
        Number(b.dir) - Number(a.dir) ||
        a.name.localeCompare(b.name, currentLocale()),
    );
    return (
      <section class="filepanel">
        <div class="row">
          <h3>{server ? tr("Remote") : tr("Local")}</h3>
          <small>{rows.length}</small>
          <div class="grow" />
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
            aria-label={server ? tr("Remote path") : tr("Local path")}
            key={listing.path}
            defaultValue={listing.path}
            spellcheck={false}
            disabled={!!busy}
          />
        </form>
        <div class="filelist">
          {rows.map((row) => {
            const { name, dir, link, mode } = row;
            const path =
              listing.path.replace(/[\\/]$/, "") + (server ? "/" : "\\") + name;
            return (
              <div class="file" key={name}>
                <button
                  class="plain grow"
                  title={name}
                  disabled={!!busy || link}
                  onClick={() => (dir ? cd(path) : transfer(server, row))}
                >
                  <I icon={dir ? Folder : File} size={16} />
                  <span>{name}</span>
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
                    {!dir && (
                      <Btn
                        icon={server ? ArrowLeft : ArrowRight}
                        title={server ? tr("Download") : tr("Upload")}
                        disabled={!!busy || !remote.path || !local.path}
                        onClick={() => transfer(server, row)}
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
      <p class={"filemessage " + (error ? "error" : "")}>
        {error ||
          busy ||
          status ||
          tr(
            "Click a file to transfer it or a folder to open it. Existing files are kept.",
          )}
      </p>
    </Dialog>
  );
}
