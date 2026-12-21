import { windows, platform } from "./bridge";
import { tr } from "./i18n";
import { useRef, useState } from "preact/hooks";
import type { ComponentChildren, TargetedSubmitEvent } from "preact";
import { Dialog, Field, PathField, actions } from "./controls";
import {
  type Vault,
  type Host,
  type Group,
  type Identity,
  type Rule,
  type Snippet,
  type Workspace,
  type Launch,
  type Protocol,
  id,
  newHost,
  effective,
  upsert,
} from "./model";
import { report, call } from "./bridge";

function Choice({
  name,
  defaultValue,
  required,
  children,
}: {
  name: string;
  defaultValue?: string;
  required?: boolean;
  children: ComponentChildren;
}) {
  const [value, setValue] = useState(defaultValue ?? "");
  return (
    <select
      name={name}
      value={value}
      required={required}
      onChange={(e) => setValue(e.currentTarget.value)}
    >
      {children}
    </select>
  );
}
export type Edit =
  | { type: "host"; item?: Host; group?: string }
  | { type: "group"; item?: Group; parent?: string }
  | { type: "identity"; item?: Identity }
  | { type: "rule"; item?: Rule }
  | { type: "snippet"; item?: Snippet }
  | { type: "workspace"; item?: Workspace }
  | { type: "keygen" };

export function Editor({
  edit,
  shells,
  v,
  update,
  close,
  launch,
}: {
  edit: Edit;
  shells: Launch[];
  v: Vault;
  update: (value: Partial<Vault>) => void;
  close: () => void;
  launch: (l: Launch) => void;
}) {
  const item = "item" in edit ? edit.item : undefined;
  const newTitle = {
    host: tr("New host"),
    group: tr("New group"),
    rule: tr("New forwarding rule"),
    identity: tr("New identity"),
    snippet: tr("New command snippet"),
    workspace: tr("New workspace"),
    keygen: tr("Generate key"),
  };
  const editTitle = {
    host: tr("Edit host"),
    group: tr("Edit group"),
    rule: tr("Edit forwarding rule"),
    identity: tr("Edit identity"),
    snippet: tr("Edit snippet"),
    workspace: tr("Edit workspace"),
    keygen: tr("Generate key"),
  };
  const host = edit.type === "host" ? edit.item : undefined;
  const group = edit.type === "group" ? edit.item : undefined;
  const rule = edit.type === "rule" ? edit.item : undefined;
  const [certificate, showCertificate] = useState("");
  const inspection = useRef(0);
  const [proto, setProto] = useState<Protocol>(host?.protocol || "ssh");
  const [mode, setMode] = useState(rule?.mode || "local");
  const identity = edit.type === "identity" ? edit.item : host;
  const names = (rows: { name: string; id: string }[]) =>
    rows.map((r) => <option value={r.id}>{r.name}</option>);
  const hosts = v.hosts.filter((h) => h.protocol === "ssh");
  async function submit(e: TargetedSubmitEvent<HTMLFormElement>) {
    e.preventDefault();
    const f = new FormData(e.currentTarget);
    const val = (k: string) => String(f.get(k) || "").trim();
    const base = { id: item?.id || id(), name: val("name") || val("address") };
    const proxy = {
      proxyType: val("proxyType"),
      proxyHost: val("proxyHost"),
      proxyPort: Number(val("proxyPort")),
    };
    const auth = { user: val("user"), key: val("key"), cert: val("cert") };
    try {
      if (edit.type !== "keygen" && !base.name)
        throw Error(tr("Enter a name."));
      if (
        proxy.proxyType &&
        proxy.proxyType !== "direct" &&
        (!proxy.proxyHost ||
          !Number.isInteger(proxy.proxyPort) ||
          proxy.proxyPort < 1 ||
          proxy.proxyPort > 65535 ||
          val("jump"))
      ) {
        throw Error(tr("Enter the proxy host and port and remove jump hosts."));
      }
      switch (edit.type) {
        case "host": {
          const item: Host = {
            ...newHost(),
            ...host,
            ...base,
            ...auth,
            address: val("address"),
            protocol: proto,
            port: Number(val("port")),
            group: val("group"),
            identity: val("identity"),
            tags: val("tags"),
            jump: val("jump"),
            keepAlive: Number(val("keepAlive")),
            agent: f.has("agent"),
            strictHostKey: f.has("strictHostKey"),
            configAlias: val("configAlias"),
            hostKeyAlias: val("hostKeyAlias"),
            extraKeys: val("extraKeys")
              .split(/\r?\n/)
              .map((k) => k.trim())
              .filter(Boolean),
            useConfigPort:
              !!host?.useConfigPort && proto === "ssh" && !val("port"),
            x11: f.has("x11"),
            startup: val("startup"),
            commandOnly: f.has("commandOnly"),
            env: val("env"),
            baud: Number(val("baud")) || 115200,
            credential: val("password") === "keep" ? host?.credential : "",
            ...proxy,
          };
          if (!item.address) throw Error(tr("Enter a host address."));
          const connection = effective(v, item);
          if (connection.proxyType && connection.jump)
            throw Error(
              tr("Enter the proxy host and port and remove jump hosts."),
            );
          if (val("password") === "save")
            item.credential = await call<string>("password", connection);
          update({ hosts: upsert(v.hosts, item) });
          break;
        }
        case "group": {
          let p = val("parent");
          while (p) {
            if (p === base.id)
              throw Error(tr("A group cannot contain itself."));
            p = v.groups.find((g) => g.id === p)?.parent || "";
          }
          const groups = upsert(v.groups, {
            ...base,
            ...proxy,
            parent: val("parent"),
            port: Number(val("port")),
            jump: val("jump"),
            identity: val("identity"),
          });
          const next = { ...v, groups };
          for (const host of v.hosts) {
            const connection = effective(next, host);
            if (connection.proxyType && connection.jump)
              throw Error(
                tr("Enter the proxy host and port and remove jump hosts."),
              );
          }
          update({ groups });
          break;
        }
        case "identity":
          update({ identities: upsert(v.identities, { ...base, ...auth }) });
          break;
        case "rule":
          update({
            rules: upsert(v.rules, {
              ...base,
              mode,
              hostId: val("hostId"),
              listen: Number(val("listen")),
              target: val("target"),
              destination: Number(val("destination")),
            }),
          });
          break;
        case "snippet":
          update({
            snippets: upsert(v.snippets, {
              ...base,
              body: val("body"),
              folder: val("folder"),
            }),
          });
          break;
        case "workspace": {
          const ids = f.getAll("ids").map(String);
          if (!ids.length) throw Error(tr("Select at least one host."));
          const prev = edit.item;
          const same =
            prev &&
            ids.every((id) => prev.ids.includes(id)) &&
            prev.ids.every((id) => ids.includes(id));
          update({
            workspaces: upsert(v.workspaces, {
              ...(same ? prev : {}),
              ...base,
              ids: same ? prev.ids : ids,
              vertical: f.has("vertical"),
            }),
          });
          break;
        }
        case "keygen":
          launch({
            kind: "keygen",
            title: tr("Generate key"),
            host: { ...newHost(), address: val("algorithm"), key: val("key") },
          });
          break;
      }
      close();
    } catch (error) {
      report(error);
      window.alert(String(error));
    }
  }
  const keygen = edit.type === "keygen";
  return (
    <Dialog
      title={item ? editTitle[edit.type] : newTitle[edit.type]}
      close={close}
    >
      <form onSubmit={submit}>
        <div class="fields">
          {!keygen && (
            <Field
              full
              name="name"
              label={tr("Name")}
              required={edit.type !== "host"}
              value={item?.name}
              placeholder={
                edit.type === "host" ? tr("Defaults to the host address") : ""
              }
            />
          )}
          {edit.type === "host" && (
            <>
              <label>
                {tr("Protocol")}
                <select
                  value={proto}
                  onChange={(e) => setProto(e.currentTarget.value as Protocol)}
                >
                  <option value="ssh">SSH</option>
                  <option value="telnet">Telnet</option>
                  <option value="serial">Serial</option>
                  <option value="mosh">Mosh</option>
                </select>
              </label>
              {proto === "serial" ? (
                <Field
                  label={tr("Baud rate · 8N1")}
                  type="number"
                  name="baud"
                  max={4000000}
                  required
                  value={host?.baud || 115200}
                />
              ) : (
                <Field
                  key={proto}
                  label={tr("Port")}
                  name="port"
                  type="number"
                  value={
                    host?.protocol === proto
                      ? host.useConfigPort
                        ? ""
                        : host.port || ""
                      : proto === "telnet"
                        ? 23
                        : 22
                  }
                  placeholder={tr("Inherit from group")}
                />
              )}
              <Field
                full
                label={
                  proto === "serial" ? tr("Serial port") : tr("Host address")
                }
                placeholder={
                  proto === "serial"
                    ? windows
                      ? "COM3"
                      : platform === "macos"
                        ? "/dev/cu.usbserial"
                        : "/dev/ttyUSB0"
                    : tr("Domain or IP address")
                }
                name="address"
                value={host?.address}
                required
              />
              <label>
                {tr("Groups")}
                <Choice name="group" defaultValue={host?.group || edit.group}>
                  <option value="">{tr("Ungrouped")}</option>
                  {names(v.groups)}
                </Choice>
              </label>
              <Field
                name="tags"
                label={tr("Tags")}
                placeholder={tr("Separate with commas")}
                value={host?.tags}
              />
              {proto === "telnet" && (
                <p class="full warning">
                  {tr(
                    "Telnet sends plain text. Use it only on trusted networks.",
                  )}
                </p>
              )}
              {proto === "mosh" && (
                <p class="full">
                  {tr(
                    "The local PATH must include mosh.exe. The remote host needs mosh-server.",
                  ).replaceAll("mosh.exe", windows ? "mosh.exe" : "mosh")}
                </p>
              )}
            </>
          )}
          {edit.type === "group" && (
            <>
              <label>
                {tr("Parent group")}
                <Choice
                  name="parent"
                  defaultValue={group?.parent || edit.parent}
                >
                  <option value="">{tr("Top level")}</option>
                  {names(v.groups.filter((g) => g.id !== group?.id))}
                </Choice>
              </label>
              <Field
                name="port"
                label={tr("Default port")}
                type="number"
                placeholder="22"
                value={group?.port || ""}
              />
            </>
          )}
          {(edit.type === "group" ||
            (edit.type === "host" && proto === "ssh")) && (
            <>
              <label class="full">
                {tr("Identity")}
                <Choice
                  name="identity"
                  defaultValue={host?.identity || group?.identity}
                >
                  <option value="">{tr("Inherit or enter manually")}</option>
                  {names(v.identities)}
                </Choice>
              </label>
              <label class="full">
                {tr("Proxy type")}
                <Choice
                  name="proxyType"
                  defaultValue={host?.proxyType || group?.proxyType || ""}
                >
                  <option value="">{tr("Inherit from group")}</option>
                  <option value="direct">{tr("None")}</option>
                  <option value="http">HTTP CONNECT</option>
                  <option value="socks5">SOCKS5</option>
                </Choice>
              </label>
              <Field
                label={tr("Proxy host")}
                name="proxyHost"
                value={host?.proxyHost || group?.proxyHost}
              />
              <Field
                type="number"
                label={tr("Proxy port")}
                name="proxyPort"
                value={host?.proxyPort || group?.proxyPort || ""}
              />
              <Field
                full
                label={tr("Jump hosts")}
                name="jump"
                placeholder="user@jump:22,second"
                value={host?.jump || group?.jump}
              />
            </>
          )}
          {(edit.type === "identity" ||
            (edit.type === "host" && ["ssh", "mosh"].includes(proto))) && (
            <Field
              full
              label={tr("Username")}
              name="user"
              value={identity?.user}
            />
          )}
          {(edit.type === "identity" ||
            (edit.type === "host" && proto === "ssh")) && (
            <>
              <PathField
                label={tr("Private key file")}
                name="key"
                value={identity?.key}
              />
              <PathField
                label={tr("SSH certificate")}
                name="cert"
                value={identity?.cert}
                onEdit={() => {
                  inspection.current++;
                  showCertificate("");
                }}
              />
              <button
                type="button"
                onClick={(e) => {
                  const path = String(
                    new FormData(e.currentTarget.form!).get("cert") || "",
                  );
                  showCertificate("");
                  const request = ++inspection.current;
                  call<string>("certificate", path)
                    .then((text) => {
                      if (inspection.current === request) showCertificate(text);
                    })
                    .catch((e) => {
                      if (inspection.current === request) report(e);
                    });
                }}
              >
                {tr("Inspect certificate")}
              </button>
              {certificate && (
                <pre
                  dir="ltr"
                  class="full"
                  style={{
                    whiteSpace: "pre-wrap",
                    overflowWrap: "anywhere",
                    userSelect: "text",
                  }}
                >
                  {certificate}
                </pre>
              )}
              <p class="full hint">
                {tr(
                  "Enter passwords and passphrases when connecting. Leave the key blank to use the SSH agent.",
                )}
              </p>
            </>
          )}
          {edit.type === "host" && proto === "ssh" && (
            <label class="full">
              {tr("Password login")}
              <Choice
                name="password"
                defaultValue={host?.credential ? "keep" : "none"}
              >
                {host?.credential && (
                  <option value="keep">{tr("Keep encrypted password")}</option>
                )}
                <option value="none">
                  {host?.credential
                    ? tr("Remove saved password")
                    : tr("Do not save")}
                </option>
                <option value="save">
                  {windows
                    ? tr("Enter in the Windows dialog when saving")
                    : tr("Save") +
                      " · " +
                      (platform === "macos" ? "Keychain" : "Secret Service")}
                </option>
              </Choice>
              <p>
                {tr(
                  "Only for direct connections to verified hosts. This option uses password authentication only.",
                )}
              </p>
            </label>
          )}
          {edit.type === "host" && proto === "ssh" && (
            <details class="full">
              <summary>{tr("Advanced settings")}</summary>
              <div class="fields">
                <Field
                  name="configAlias"
                  label="OpenSSH · Host"
                  value={host?.configAlias}
                />
                <Field
                  name="hostKeyAlias"
                  label="HostKeyAlias"
                  value={host?.hostKeyAlias}
                />
                <label class="full">
                  {tr("Private key file")} · IdentityFile 2+
                  <textarea
                    name="extraKeys"
                    value={host?.extraKeys?.join("\n") || ""}
                  />
                </label>
                <label class="check full">
                  <input
                    type="checkbox"
                    name="strictHostKey"
                    defaultChecked={host?.strictHostKey}
                  />
                  {tr("Require a known host key")} · StrictHostKeyChecking=yes
                </label>
                <Field
                  name="keepAlive"
                  label={tr("Keepalive interval in seconds")}
                  type="number"
                  min={0}
                  value={host?.keepAlive ?? 30}
                />
                <div>
                  <label class="check">
                    <input
                      type="checkbox"
                      name="agent"
                      defaultChecked={host?.agent}
                    />
                    {tr("Forward SSH agent")}
                  </label>
                  <label class="check">
                    <input
                      type="checkbox"
                      name="x11"
                      defaultChecked={host?.x11}
                    />
                    {tr("X11 forwarding")}
                  </label>
                </div>
                <label class="full">
                  {tr("Environment variables")}
                  <textarea
                    name="env"
                    defaultValue={host?.env}
                    placeholder={tr("One NAME=value per line")}
                  />
                </label>
                <label class="full">
                  {tr("Run after login (POSIX shell)")}
                  <textarea
                    name="startup"
                    defaultValue={host?.startup}
                    placeholder={tr("Only enter commands you trust.")}
                  />
                </label>
                <label class="check full">
                  <input
                    type="checkbox"
                    name="commandOnly"
                    defaultChecked={host?.commandOnly}
                  />
                  {tr("Run command only and exit")}
                </label>
              </div>
            </details>
          )}
          {edit.type === "snippet" && (
            <>
              <Field
                full
                name="folder"
                label={tr("Folder")}
                value={edit.item?.folder}
              />
              <label class="full">
                {tr("Command")}
                <textarea
                  rows={6}
                  required
                  name="body"
                  defaultValue={edit.item?.body}
                  placeholder={tr("Use {{name}} for parameters")}
                />
              </label>
            </>
          )}
          {edit.type === "rule" && (
            <>
              <label class="full">
                {tr("SSH host")}
                <Choice name="hostId" required defaultValue={rule?.hostId}>
                  <option value="">{tr("Choose a saved SSH host")}</option>
                  {names(hosts)}
                </Choice>
              </label>
              <label>
                {tr("Forwarding type")}
                <select
                  value={mode}
                  onChange={(e) =>
                    setMode(e.currentTarget.value as Rule["mode"])
                  }
                >
                  <option value="local">{tr("Local forwarding")}</option>
                  <option value="remote">{tr("Remote forwarding")}</option>
                  <option value="dynamic">{tr("Dynamic SOCKS")}</option>
                </select>
              </label>
              <Field
                name="listen"
                label={tr("Listening port · 127.0.0.1")}
                type="number"
                required
                value={rule?.listen || 8080}
              />
              {mode !== "dynamic" && (
                <>
                  <Field
                    name="target"
                    required
                    label={tr("Destination address")}
                    value={rule?.target || "localhost"}
                  />
                  <Field
                    name="destination"
                    required
                    label={tr("Destination port")}
                    type="number"
                    value={rule?.destination || 80}
                  />
                </>
              )}
            </>
          )}
          {edit.type === "workspace" && (
            <>
              <label class="full check">
                <input
                  name="vertical"
                  type="checkbox"
                  defaultChecked={edit.item?.vertical}
                />
                {tr("Stack vertically")}
              </label>
              {[
                ...v.hosts,
                ...shells.map((s) => ({
                  id: "local:" + s.kind,
                  name: s.title,
                })),
              ].map((h) => (
                <label class="check">
                  <input
                    type="checkbox"
                    name="ids"
                    value={h.id}
                    defaultChecked={edit.item?.ids.includes(h.id)}
                  />
                  {h.name}
                </label>
              ))}
            </>
          )}
          {keygen && (
            <>
              <label class="full">
                {tr("Algorithm")}
                <select name="algorithm">
                  {["ed25519", "rsa", "ecdsa", "ed25519-sk", "ecdsa-sk"].map(
                    (n) => (
                      <option>{n}</option>
                    ),
                  )}
                </select>
              </label>
              <PathField
                name="key"
                label={tr("New private key file")}
                save
                required
              />
              <p class="full hint">
                {tr(
                  "Set a passphrase in the terminal. Then create an identity and select this key.",
                )}
              </p>
            </>
          )}
        </div>
        {actions(close, keygen ? tr("Generate") : tr("Save"))}
      </form>
    </Dialog>
  );
}
