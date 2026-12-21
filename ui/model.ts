import { tr } from "./i18n";
export type Protocol = "ssh" | "telnet" | "serial" | "mosh";
export type Kind =
  Protocol | "shell" | "powershell" | "cmd" | "wsl" | "forward" | "keygen";
export interface Entry {
  id: string;
  name: string;
}
export interface Identity extends Entry {
  user: string;
  key: string;
  cert: string;
}
export interface Group extends Entry {
  proxyType?: string;
  proxyHost?: string;
  proxyPort?: number;
  identity: string;
  jump: string;
  port: number;
  parent: string;
}
export interface Host extends Identity {
  address: string;
  port: number;
  protocol: Protocol;
  identity: string;
  group: string;
  tags: string;
  favorite: boolean;
  keepAlive: number;
  agent: boolean;
  x11: boolean;
  jump: string;
  env: string;
  startup: string;
  commandOnly?: boolean;
  baud: number;
  credential?: string;
  configAlias?: string;
  hostKeyAlias?: string;
  strictHostKey?: boolean;
  extraKeys?: string[];
  useConfigPort?: boolean;
  skipped?: string[];
  proxyType?: string;
  proxyHost?: string;
  proxyPort?: number;
}
export interface Rule extends Entry {
  hostId: string;
  mode: "local" | "remote" | "dynamic";
  listen: number;
  target: string;
  destination: number;
}
export interface Snippet extends Entry {
  body: string;
  folder: string;
}
export interface Workspace extends Entry {
  // Additional local: entries contain only a shell kind.
  ids: string[];
  vertical: boolean;
  sizes?: number[];
  focus?: boolean;
  selected?: number;
}
export interface Launch {
  kind: Kind;
  host?: Host;
  rule?: Rule;
  title: string;
}
export interface History extends Entry {
  date: number;
  kind: Kind;
  hostId?: string;
}
export interface PendingFiles {
  primary: string;
  peer: string;
  paths: [string, string];
  server: boolean;
  verify: boolean;
  items: { name: string; size: number; dir: boolean; link: boolean }[];
}
export interface Vault {
  pendingFiles?: PendingFiles;
  language: import("./i18n").Preference;
  hello: boolean;
  commands: string[];
  logs: RecordEntry[];
  schema: 1;
  hosts: Host[];
  groups: Group[];
  identities: Identity[];
  rules: Rule[];
  snippets: Snippet[];
  history: History[];
  workspaces: Workspace[];
  palette: number;
  dark: boolean;
  font: number;
  cursor: "block" | "bar" | "underline";
  scrollback: number;
  list: boolean;
  sort: boolean;
}
export const initial: Vault = {
  language: "auto",
  hello: false,
  commands: [],
  logs: [],
  schema: 1,
  hosts: [],
  groups: [],
  identities: [],
  rules: [],
  snippets: [],
  history: [],
  workspaces: [],
  palette: 0,
  dark: false,
  font: 15,
  cursor: "block",
  scrollback: 5000,
  list: false,
  sort: false,
};
export const id = () => crypto.randomUUID();
export interface RecordEntry extends Entry {
  host: string;
  date: number;
  body: string;
  star: boolean;
}
export const newHost = (): Host => ({
  id: id(),
  name: "",
  address: "",
  port: 22,
  protocol: "ssh",
  user: "",
  key: "",
  cert: "",
  group: "",
  identity: "",
  tags: "",
  favorite: false,
  keepAlive: 30,
  agent: false,
  x11: false,
  jump: "",
  env: "",
  startup: "",
  baud: 115200,
});
export function effective(v: Vault, h: Host) {
  const groups: Group[] = [];
  let parent = h.group;
  while (parent) {
    const g = v.groups.find((g) => g.id === parent);
    if (!g || groups.includes(g)) break;
    groups.push(g);
    parent = g.parent;
  }
  const identity = v.identities.find(
    (i) => i.id === (h.identity || groups.find((g) => g.identity)?.identity),
  );
  const proxy =
    h.protocol === "ssh"
      ? h.proxyType
        ? h
        : groups.find((g) => g.proxyType)
      : undefined;
  const enabled = proxy?.proxyType && proxy.proxyType !== "direct";
  return {
    ...h,
    proxyType: enabled ? proxy?.proxyType : "",
    proxyHost: enabled ? proxy?.proxyHost : "",
    proxyPort: enabled ? proxy?.proxyPort : 0,
    user: h.user || identity?.user || "",
    key: h.key || identity?.key || "",
    cert: h.cert || identity?.cert || "",
    jump: h.jump || groups.find((g) => g.jump)?.jump || "",
    port: h.port || groups.find((g) => g.port)?.port || 22,
    useConfigPort: h.useConfigPort && !(!h.port && groups.some((g) => g.port)),
  };
}
export function quick(value: string): Host {
  const m =
    /^(?:(ssh|sftp|telnet|mosh):\/\/)?(?:([^@\s]+)@)?(\[[a-f0-9:]+\]|[^:\s/]+)(?::(\d+))?$/i.exec(
      value.trim(),
    );
  if (!m) throw Error(tr("Example: user@host:22 or user@[::1]:22"));
  const protocol = (m[1]?.toLowerCase() || "ssh") as Protocol | "sftp";
  const port = m[4] ? Number(m[4]) : protocol === "telnet" ? 23 : 22;
  if (port < 1 || port > 65535) throw Error(tr("Port range: 1–65535"));
  const address = m[3].replace(/[\[\]]/g, "");
  return {
    ...newHost(),
    protocol: protocol === "sftp" ? "ssh" : protocol,
    address,
    port,
    user: m[2] || "",
    useConfigPort: !m[4] && (protocol === "ssh" || protocol === "sftp"),
    name: address,
  };
}
export function upsert<T extends Entry>(rows: T[], item: T): T[] {
  return rows.some((r) => r.id === item.id)
    ? rows.map((r) => (r.id === item.id ? item : r))
    : [...rows, item];
}
// Read only literal host blocks. No Match exec, Include, command substitution
// or configuration expansion runs while previewing an import.
export function parseConfig(text: string) {
  const hosts = new Map<string, Host>();
  const seen = new Map<Host, Set<string>>();
  let current: Host[] = [];
  const skipped = new Set<string>();
  for (const line of text.split(/\r?\n/)) {
    const m = /^\s*(\w+)(?:\s*=\s*|\s+)(.+)$/.exec(line);
    if (!m) continue;
    const key = m[1].toLowerCase();
    const raw = m[2].trim();
    const value =
      /^"([^"]*)"\s*(?:#.*)?$/.exec(raw)?.[1] ??
      raw.replace(/\s+#.*$/, "").trim();
    if (key === "match") {
      current = [];
      skipped.add(key);
      continue;
    }
    if (key === "host") {
      current = [];
      const names = value.split(/\s+/);
      if (names.some((n) => n.startsWith("!"))) {
        skipped.add("host");
        continue;
      }
      for (const name of names) {
        if (!/^[\w.][\w.-]*$/.test(name)) {
          skipped.add("host");
          continue;
        }
        const alias = name.toLowerCase();
        let h = hosts.get(alias);
        if (!h) {
          h = {
            ...newHost(),
            name,
            address: name,
            configAlias: name,
            useConfigPort: true,
          };
          hosts.set(alias, h);
          seen.set(h, new Set());
        }
        if (!current.includes(h)) current.push(h);
      }
      continue;
    }
    if (!current.length) {
      skipped.add(key);
      continue;
    }
    for (const h of current) {
      const fields = seen.get(h)!;
      const skip = () => {
        h.skipped = [...new Set([...(h.skipped || []), key])];
      };
      if (
        !value ||
        value.includes('"') ||
        value.includes("%") ||
        value.includes("$" + "{")
      ) {
        skip();
        continue;
      }
      if (fields.has(key) && key !== "identityfile") {
        skip();
        continue;
      }
      switch (key) {
        case "hostname":
          h.address = value;
          break;
        case "port": {
          if (!/^\d+$/.test(value) || +value < 1 || +value > 65535) {
            skip();
            continue;
          }
          h.port = Number(value);
          h.useConfigPort = false;
          break;
        }
        case "user":
          h.user = value;
          break;
        case "identityfile": {
          if (!h.key) h.key = value;
          else if (h.key !== value && !h.extraKeys?.includes(value))
            h.extraKeys = [...(h.extraKeys || []), value];
          break;
        }
        case "certificatefile":
          h.cert = value;
          break;
        case "hostkeyalias":
          h.hostKeyAlias = value;
          break;
        case "stricthostkeychecking":
          if (/^(yes|true)$/i.test(value)) h.strictHostKey = true;
          else if (value !== "ask") skip();
          break;
        case "proxyjump":
          if (value !== "none") h.jump = value;
          break;
        default:
          skip();
          continue;
      }
      fields.add(key);
    }
  }
  return [...hosts.values()].map((h) => ({
    ...h,
    skipped: [...new Set([...(h.skipped || []), ...skipped])],
  }));
}
