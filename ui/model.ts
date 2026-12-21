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
  baud: number;
  credential?: string;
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
export interface Vault {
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
    name: address,
  };
}
export function upsert<T extends Entry>(rows: T[], item: T): T[] {
  return rows.some((r) => r.id === item.id)
    ? rows.map((r) => (r.id === item.id ? item : r))
    : [...rows, item];
}
export function parseConfig(text: string) {
  const hosts: Host[] = [];
  let current: Host[] = [];
  for (const line of text.split(/\r?\n/)) {
    const m = /^\s*(\w+)(?:\s*=\s*|\s+)(.+)$/.exec(line);
    if (!m) continue;
    const key = m[1].toLowerCase(),
      value = m[2]
        .replace(/\s+#.*$/, "")
        .trim()
        .replace(/^"|"$/g, "");
    if (key === "match") current = [];
    if (key === "host") {
      current = value
        .split(/\s+/)
        .filter((n) => /^[\w.][\w.-]*$/.test(n))
        .map((n) => ({ ...newHost(), name: n, address: n }));
      hosts.push(...current);
    }
    for (const h of current) {
      if (key === "hostname") h.address = value;
      if (key === "port" && /^\d+$/.test(value)) h.port = Number(value);
      if (key === "user") h.user = value;
      if (key === "identityfile") h.key = value;
      if (key === "certificatefile") h.cert = value;
      if (key === "proxyjump") h.jump = value;
    }
  }
  return hosts;
}
