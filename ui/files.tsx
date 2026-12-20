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
  const [busy, pending] = useState("连接中…");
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
    void run("正在连接，请核对主机指纹或输入口令…", async () => {
      await request("open", { host });
      if (live.current) await Promise.all([refresh(false), refresh(true)]);
    });
    return () => {
      live.current = false;
      void request("close");
    };
  }, []);
  function exit() {
    if (busy && remote.path) {
      alert("正在执行文件操作，请等待完成");
      return;
    }
    if (!edit || edit.text === edit.original || confirm("放弃尚未保存的内容？"))
      close();
  }
  function transfer(server: boolean, row: Row) {
    const action = server ? "下载" : "上传";
    void run(action + " " + row.name, async () => {
      const count = await request<number>(server ? "download" : "upload", {
        name: row.name,
      });
      await refresh(!server);
      info(action + "完成 · " + row.name + " · " + bytes(count));
    });
  }
  function modify(action: string, name: string, value?: string) {
    if (
      action === "remove" &&
      !confirm("删除远端的「" + name + "」？此操作无法撤销。")
    )
      return;
    let extra = {};
    if (action !== "remove") {
      const input = prompt(
        { rename: "新文件名", mkdir: "新建远程目录", chmod: "八进制权限" }[
          action
        ] || "",
        value || "",
      );
      if (!input) return;
      if (action === "mkdir") name = input;
      else extra = action === "rename" ? { to: input } : { mode: input };
    }
    void run("更新远程目录…", async () => {
      await request(action, { name, ...extra });
      await refresh(true);
    });
  }
  function panel(server: boolean, listing: Listing) {
    const cd = (path: string) =>
      void run("读取目录…", () => refresh(server, path));
    const rows = [...listing.rows].sort(
      (a, b) => Number(b.dir) - Number(a.dir) || a.name.localeCompare(b.name),
    );
    return (
      <section class="filepanel">
        <div class="row">
          <h3>{server ? "远程" : "本地"}</h3>
          <small>{rows.length}</small>
          <div class="grow" />
          {server && (
            <Btn
              icon={FolderPlus}
              disabled={!!busy || !listing.path}
              title="新建远程目录"
              onClick={() => modify("mkdir", "")}
            />
          )}
          <Btn
            icon={RefreshCw}
            disabled={!!busy}
            title="刷新目录"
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
            title="上一级"
            icon={ArrowUp}
            disabled={!!busy || !listing.parent}
            onClick={() => cd(listing.parent!)}
          />
          <input
            name="path"
            aria-label={server ? "远程路径" : "本地路径"}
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
                  <small>链接</small>
                ) : (
                  <>
                    {server && (
                      <div class="filetools">
                        {!dir && (
                          <Btn
                            icon={FilePenLine}
                            title="编辑文本"
                            disabled={!!busy}
                            onClick={() =>
                              void run("读取文件…", async () => {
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
                          title={"权限 " + mode}
                          disabled={!!busy}
                          onClick={() => modify("chmod", name, mode)}
                        />
                        <Btn
                          icon={Pencil}
                          title="重命名"
                          disabled={!!busy}
                          onClick={() => modify("rename", name, name)}
                        />
                        <Btn
                          icon={Trash2}
                          title="删除"
                          disabled={!!busy}
                          onClick={() => modify("remove", name)}
                        />
                      </div>
                    )}
                    {!dir && (
                      <Btn
                        icon={server ? ArrowLeft : ArrowRight}
                        title={server ? "下载" : "上传"}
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
                if (edit.original === edit.text || confirm("放弃修改？"))
                  editor(undefined);
              }}
            >
              返回
            </button>
            <button
              disabled={!!busy || edit.original === edit.text}
              class="primary"
              onClick={() =>
                void run("保存文件…", async () => {
                  await request("write", edit);
                  editor(undefined);
                  await refresh(true);
                  info("文件已保存");
                })
              }
            >
              保存到远端
            </button>
            <p>原子替换会创建新文件，所有者、ACL 和硬链接可能变化。</p>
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
          "单击文件名传输，单击目录进入。已存在的同名文件将保留。"}
      </p>
    </Dialog>
  );
}
