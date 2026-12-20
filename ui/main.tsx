import { render, type ComponentChildren } from "preact";
import { useEffect, useState, useRef } from "preact/hooks";
import {
  SquareTerminal,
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
  upsert,
  type Host,
  type Vault,
  type Launch,
  type Entry,
  type Snippet,
} from "./model";
import { Btn, I, Empty, Dialog, actions, formatDate } from "./controls";
import { Editor, type Edit } from "./edit";
import { Console, type Tab, type Pane, focus, send, insert } from "./terminal";
import { theme, mark, names, presets } from "./theme";
import { call, notify, report, errorText } from "./bridge";
import "./style.css";
import { Files } from "./files";
import { Journal, Composer } from "./journal";
declare const __VERSION__: string;
const pages = {
  hosts: ["主机", Server],
  files: ["SFTP", FolderSync],
  workspaces: ["工作区", PanelsTopLeft],
  identities: ["密钥与身份", KeyRound],
  rules: ["端口转发", Network],
  snippets: ["命令片段", FileCode2],
  known: ["已知主机", ShieldCheck],
  history: ["连接历史", History],
  logs: ["会话日志", ScrollText],
  settings: ["设置", Settings],
} satisfies Record<string, [string, IconNode]>;
type Page = keyof typeof pages;
const shells: Launch[] = [
  { kind: "powershell", title: "PowerShell" },
  { kind: "cmd", title: "命令提示符" },
  { kind: "wsl", title: "WSL" },
];
function launchFor(v: Vault, h: Host): Launch {
  return { kind: h.protocol, host: effective(v, h), title: h.name };
}
const contains = (s: string, q: string) =>
  s.toLowerCase().includes(q.trim().toLowerCase());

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
      <h2>应用已锁定</h2>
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
        使用 Windows Hello 解锁
      </button>
      {error && <div>{error}</div>}
    </dialog>
  );
}
function App({ vault }: { vault: Vault }) {
  const [locked, lock] = useState(false);
  const [v, set] = useState(vault);
  const ref = useRef(vault);
  const [error, setError] = useState("");
  const [notice, tell] = useState("");
  const [page, setPage] = useState<Page>("hosts");
  const [group, selectGroup] = useState("");
  const [saved, favorites] = useState(false);
  const [query, search] = useState("");
  const [edit, form] = useState<Edit>();
  const [tabs, setTabs] = useState<Tab[]>([]);
  const [current, activate] = useState("");
  const [selected, select] = useState("");
  const [collapsed, collapse] = useState(false);
  const [broadcast, cast] = useState(false);
  const [connect, showConnect] = useState(false);
  const [split, showSplit] = useState(false);
  const [snippet, choose] = useState<Snippet>();
  const [known, keys] = useState<string[][]>([]);
  const [imports, preview] = useState<Host[]>();
  const [browser, browse] = useState<Host>();
  const [address, setAddress] = useState("");
  const [compose, showComposer] = useState(false);
  const active = tabs.find((t) => t.id === current);
  const pane = active?.panes.find((p) => p.id === selected) || active?.panes[0];
  const home = !active;
  const openPanes = tabs
    .flatMap((t) => t.panes)
    .filter((p) => !["forward", "keygen"].includes(p.kind));
  useEffect(() => {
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
  const reloadKnown = () => call<string[][]>("known").then(keys).catch(report);
  async function toggleHello() {
    try {
      if (
        !v.hello &&
        !confirm(
          "启动和手动锁定后将要求 Windows Hello 验证。请确认可持续使用当前 Windows 账户的 PIN 或生物识别。",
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
  }
  function switchTab(t?: Tab) {
    cast(false);
    activate(t?.id || "");
    if (t) {
      select(t.panes[0].id);
      focus(t.panes[0].id);
    }
  }
  function launch(items: Launch[], vertical = false, into = false) {
    if (!items.length) return;
    const panes = items.map((l) => ({ ...l, id: id() }));
    const tab =
      into && active
        ? { ...active, vertical, panes: [...active.panes, ...panes] }
        : { id: id(), panes, vertical };
    setTabs(upsertTab(tabs, tab));
    activate(tab.id);
    select(panes[0].id);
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
    if (!confirm(which ? "关闭此窗格？" : "关闭该标签内的所有连接？")) return;
    const rest = t.panes.filter((p) => which && which.id !== p.id);
    const next = rest.length
      ? upsertTab(tabs, { ...t, panes: rest })
      : tabs.filter((x) => x !== t);
    setTabs(next);
    cast(false);
    if (t === active)
      switchTab(rest.length ? { ...t, panes: rest } : next.at(-1));
  }
  function newConnection(isSplit = false) {
    showSplit(isSplit);
    showConnect(true);
  }
  useEffect(() => {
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
    window.addEventListener("keydown", fn);
    return () => window.removeEventListener("keydown", fn);
  });
  const remove = (
    section:
      "hosts" | "groups" | "identities" | "rules" | "snippets" | "workspaces",
    r: Entry,
  ) => {
    if (section === "hosts" && v.rules.some((f) => f.hostId === r.id))
      return notify("请先删除引用该主机的转发规则");
    if (
      section === "identities" &&
      [...v.hosts, ...v.groups].some((h) => h.identity === r.id)
    )
      return notify("请先解除主机或分组对该身份的引用");
    if (
      section === "groups" &&
      (v.hosts.some((h) => h.group === r.id) ||
        v.groups.some((g) => g.parent === r.id))
    )
      return notify("请先移走组内的主机和子组");
    if (confirm("删除「" + r.name + "」？")) {
      const change: Partial<Vault> = {
        [section]: v[section].filter((x) => x.id !== r.id),
      };
      if (section === "hosts")
        change.workspaces = v.workspaces.map((w) => ({
          ...w,
          ids: w.ids.filter((i) => i !== r.id),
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
          else notify("没有可导入的具体 Host 条目");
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
  if (v.sort) hosts.sort((a, b) => a.name.localeCompare(b.name));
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
          新建{title === "密钥与身份" ? "身份" : title}
        </button>
        {extra}
      </div>
      {!rows.length ? (
        <Empty icon={icon} title={"暂无" + title} detail={detail} />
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
              <Btn icon={Pencil} title="编辑" onClick={() => modify(r)} />
              <Btn icon={Trash2} title="删除" onClick={() => erase(r)} />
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
              <button class="primary">连接 SFTP</button>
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
                      浏览文件
                    </button>
                  </article>
                ))}
            </section>
            {!v.hosts.some((h) => h.protocol === "ssh") && (
              <Empty
                icon={FolderSync}
                title="连接到文件服务器"
                detail="在上方输入地址，或从主机库选择已保存的 SSH 主机。"
              >
                <button onClick={hostForm}>新建主机</button>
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
                  placeholder="快速连接　user@hostname:22"
                  aria-label="快速连接"
                  spellcheck={false}
                />
                <button class="primary">
                  连接
                  <I icon={ArrowRight} size={16} />
                </button>
              </form>
              <div class="shells">
                <span>本地终端</span>
                {shells.map((l, i) => (
                  <button onClick={() => launch([l])}>
                    <I icon={[Terminal, Command, Monitor][i]} size={16} />
                    {l.title}
                  </button>
                ))}
              </div>
            </section>
            <div class="row toolbar">
              <button class="primary" onClick={hostForm}>
                <I icon={Plus} />
                新建主机
              </button>
              <button onClick={() => form({ type: "group", parent: group })}>
                <I icon={FolderPlus} />
                新建分组
              </button>
              <div class="grow" />
              <div class="line filter">
                <I icon={Search} size={16} />
                <input
                  aria-label="筛选主机"
                  value={query}
                  onInput={(e) => search(e.currentTarget.value)}
                  placeholder="搜索主机、标签"
                />
              </div>
              <Btn
                icon={Star}
                title="仅收藏"
                active={saved}
                onClick={() => favorites(!saved)}
              />
              <Btn
                icon={ArrowDownAZ}
                title="名称排序"
                active={v.sort}
                onClick={() => update({ sort: !v.sort })}
              />
              <Btn
                icon={v.list ? LayoutGrid : List}
                title={v.list ? "网格视图" : "列表视图"}
                onClick={() => update({ list: !v.list })}
              />
            </div>
            {groupName && (
              <div class="row">
                <button onClick={() => selectGroup("")}>全部主机</button>
                <I icon={ChevronRight} />
                {groupName}
              </div>
            )}
            {groups.length > 0 && (
              <>
                <h3>
                  分组 <small>{groups.length}</small>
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
                        title="编辑分组"
                        onClick={() => form({ type: "group", item: g })}
                      />
                      <Btn
                        icon={Trash2}
                        title="删除分组"
                        onClick={() => remove("groups", g)}
                      />
                    </article>
                  ))}
                </div>
              </>
            )}
            <div class="row">
              <h3>
                {saved ? "收藏的主机" : groupName ? "组内主机" : "全部主机"}{" "}
                <small>{hosts.length}</small>
              </h3>
              <div class="grow" />
              <button class="link" onClick={importConfig}>
                <I icon={Import} size={16} />
                导入 SSH 配置
              </button>
            </div>
            {hosts.length === 0 ? (
              <Empty
                icon={Server}
                title={
                  query || saved ? "未找到匹配的主机" : "在这里管理你的连接"
                }
                detail={
                  query || saved
                    ? "试试其他关键词或取消收藏筛选。"
                    : "保存常用的服务器、跳板机和串口，随后一键连接。"
                }
              >
                {!query && !saved && (
                  <button onClick={hostForm}>
                    <I icon={Plus} />
                    添加主机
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
                        title="连接主机"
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
                            title="浏览 SFTP"
                            icon={FolderOpen}
                            onClick={() => browse(info)}
                          />
                        )}
                        <Btn
                          title="收藏"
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
                          title="复制主机"
                          icon={Copy}
                          onClick={() =>
                            form({
                              type: "host",
                              item: {
                                ...h,
                                credential: "",
                                id: id(),
                                name: h.name + " 副本",
                              },
                            })
                          }
                        />
                        <Btn
                          title="编辑主机"
                          icon={Pencil}
                          onClick={() => form({ type: "host", item: h })}
                        />
                        <Btn
                          title="删除主机"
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
          "为多台主机复用用户名、私钥路径与 SSH 证书。",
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
            生成密钥
          </button>,
        );
      case "snippets":
        return collection(
          v.snippets,
          "将常用命令保存为片段，可填入参数并发送到多个会话。",
          () => form({ type: "snippet" }),
          (r) => (
            <>
              <code>
                {r.folder}　{r.body}
              </code>
              <Btn
                title="复制命令"
                icon={Copy}
                onClick={() =>
                  navigator.clipboard
                    .writeText(r.body)
                    .then(() => notify("已复制"))
                    .catch(report)
                }
              />
              <Btn title="发送到会话" icon={Play} onClick={() => choose(r)} />
            </>
          ),
          (item) => form({ type: "snippet", item }),
          (r) => remove("snippets", r),
        );
      case "rules":
        return collection(
          v.rules,
          "通过已保存的 SSH 主机建立本地、远程或动态转发。",
          () => form({ type: "rule" }),
          (r) => {
            const h = byId(r.hostId);
            return (
              <>
                <code>
                  {h?.name} · {r.mode} · {r.listen}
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
                  启动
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
          "保存多台主机和分屏方向，下次一起打开。",
          () => form({ type: "workspace" }),
          (w) => (
            <>
              <span>{w.ids.length} 台主机</span>
              <button
                disabled={!w.ids.length}
                onClick={() =>
                  launch(
                    w.ids.flatMap((i) => {
                      const h = byId(i);
                      return h ? [launchFor(v, h)] : [];
                    }),
                    w.vertical,
                  )
                }
              >
                <I icon={ArrowUpRight} />
                打开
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
                  confirm("清空连接历史？") && update({ history: [] })
                }
              >
                清空记录
              </button>
              <span class="hint">仅记录连接请求，不记录键盘输入</span>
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
                        title="重新打开"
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
            title="暂无连接记录"
            detail="记录最近 300 次会话请求。"
          />
        );
      case "known":
        return (
          <>
            <div class="row">
              <button onClick={reloadKnown}>
                <I icon={RefreshCw} />
                刷新
              </button>
              <span class="hint">当前用户的 OpenSSH known_hosts</span>
            </div>
            {known.length ? (
              <section class="rows">
                {known.map(([name, algorithm]) => (
                  <article>
                    <I icon={ShieldCheck} />
                    <code class="grow">{name}</code>
                    <small>{algorithm}</small>
                  </article>
                ))}
              </section>
            ) : (
              <Empty
                icon={icon}
                title="暂无已知主机"
                detail="首次连接时，请通过可信渠道核对主机指纹。"
              />
            )}
          </>
        );
      case "settings":
        return (
          <section class="settings">
            <h3>外观</h3>
            <div class="palette">
              {presets.map(({ colors: c }, i) => (
                <button
                  class={v.palette === i ? "active" : ""}
                  onClick={() => update({ palette: i })}
                >
                  <span
                    style={{ background: c.primary, borderColor: c.secondary }}
                  />
                  {names[i]}
                  {i === v.palette && <I icon={Check} size={15} />}
                </button>
              ))}
            </div>
            <button onClick={() => update({ dark: !v.dark })}>
              <I icon={v.dark ? Sun : Moon} />
              {v.dark ? "切换浅色" : "切换深色"}
            </button>
            <h3>终端</h3>
            <div class="fields">
              <label>
                字号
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
                光标
                <select
                  value={v.cursor}
                  onChange={(e) =>
                    update({ cursor: e.currentTarget.value as Vault["cursor"] })
                  }
                >
                  <option value="block">方块</option>
                  <option value="bar">竖线</option>
                  <option value="underline">下划线</option>
                </select>
              </label>
              <label>
                回滚行数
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
            <h3>快捷键</h3>
            <p>
              Ctrl + K　快速连接　　 Ctrl + T　PowerShell　　 Ctrl + W　关闭标签
            </p>
            <p>Ctrl + Shift + F　查找　　 Ctrl + Shift + C / V　复制或粘贴</p>
            <p>Ctrl + Shift + P　命令输入与历史补全</p>
            <h3>本地数据</h3>
            <button onClick={toggleHello}>
              <I icon={LockKeyhole} />
              {v.hello
                ? "停用 Windows Hello 应用锁"
                : "启用 Windows Hello 应用锁"}
            </button>
            <p>
              启用后，启动或手动锁定时需要系统验证。锁定期间已有连接继续运行。
            </p>
            <p>
              保险库由 Windows
              当前用户加密。私钥保留在所选文件中。导出的终端记录为明文。
            </p>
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
          <span>本地保险库</span>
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
              title="锁定应用"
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
            title="切换外观"
            onClick={() => update({ dark: !v.dark })}
          />
        </div>
      </aside>
      <main>
        <div class="tabs">
          <Btn
            icon={PanelLeft}
            title="折叠侧栏"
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
              <div class={t === active ? "tab selected" : "tab"}>
                <button class="plain" onClick={() => switchTab(t)}>
                  <I icon={SquareTerminal} size={16} />
                  {t.panes[0].title}
                  {t.panes.length > 1 ? " +" + (t.panes.length - 1) : ""}
                </button>
                <Btn icon={X} title="关闭标签" onClick={() => closeTab(t)} />
              </div>
            ))}
          </div>
          <Btn
            icon={Plus}
            title="新建连接 (Ctrl+K)"
            onClick={() => newConnection()}
          />
          <div class="grow" />
          <button class="plain local" onClick={() => launch([shells[0]])}>
            <I icon={SquareTerminal} size={17} />
            本地终端<kbd>Ctrl T</kbd>
          </button>
        </div>
        {error && (
          <div class="error">
            未能保存　{error} <button onClick={() => update({})}>重试</button>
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
                    快速连接 <kbd>Ctrl K</kbd>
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
              title="命令输入"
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
              分屏
            </button>
            {active.panes.length > 1 && (
              <>
                <Btn
                  icon={active.vertical ? Columns2 : Rows2}
                  title="切换方向"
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
                        "后续输入会发到本组的全部会话，包括口令。确认启用？",
                      )
                    )
                      cast(!broadcast);
                  }}
                >
                  <I icon={Radio} />
                  {broadcast ? "正在广播" : "广播输入"}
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
              aria-label="发送片段"
              onChange={(e) => {
                choose(v.snippets.find((s) => s.id === e.currentTarget.value));
                e.currentTarget.value = "";
              }}
            >
              <option value="">发送命令片段</option>
              {v.snippets.map((s) => (
                <option value={s.id}>{s.name}</option>
              ))}
            </select>
            <Btn
              title="新建片段"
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
            {t.panes.map((p) => (
              <Console
                key={p.id}
                v={v}
                pane={p}
                visible={t === active}
                selected={p === pane}
                select={() => {
                  if (t === active) select(p.id);
                }}
                close={() => closeTab(t, p)}
                siblings={t.panes}
                broadcast={broadcast && t === active}
                archive={(body) => {
                  if (!body) return notify("当前终端没有可存档的内容");
                  if (
                    v.logs.reduce((n, l) => n + l.body.length, body.length) >
                    3000000
                  )
                    return notify("日志超过 300 万字符，请先导出或清理");
                  const name = prompt(
                    "终端内容可能包含敏感信息。为本地加密日志命名",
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
          v={v}
          edit={edit}
          update={update}
          close={() => form(undefined)}
          launch={(l) => launch([l])}
        />
      )}
      {connect && (
        <Dialog
          title={split ? "添加分屏" : "新建连接"}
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
            <button class="primary">连接</button>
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
        <Dialog title="导入主机" close={() => preview(undefined)}>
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
            <p>仅导入具体主机的基础字段，跳过通配符、Include 和执行指令。</p>
            {imports.map((h) => (
              <label class="check">
                <input type="checkbox" name={h.id} defaultChecked />
                {h.name} · {h.address}
              </label>
            ))}
            {actions(() => preview(undefined), "导入所选")}
          </form>
        </Dialog>
      )}
      {browser && <Files host={browser} close={() => browse(undefined)} />}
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
                alert("请先选择一个运行中的会话");
                return;
              }
              if (
                !confirm(
                  "向 " + ids.length + " 个会话发送以下内容？\n\n" + text,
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
            {openPanes.length === 0 && <p>请先打开终端会话。</p>}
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
              追加回车并执行
            </label>
            {actions(() => choose(undefined), "发送")}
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
    if (window.ipc && (await call<boolean>("locked"))) {
      theme(initial);
      render(<Locked unlock={() => void boot()} />, root);
      return;
    }
    const vault = window.ipc ? await call<Vault | null>("load") : null;
    if (vault && vault.schema !== 1) throw Error("保险库版本不兼容");
    theme(vault || initial);
    render(<App vault={{ ...initial, ...vault }} />, root);
  } catch (e) {
    root.textContent = "无法打开本地保险库，原文件已保留。" + errorText(e);
  }
}
void boot();
