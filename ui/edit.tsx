import { useState } from "preact/hooks";
import type { TargetedSubmitEvent } from "preact";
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

export type Edit =
  | { type: "host"; item?: Host; group?: string }
  | { type: "group"; item?: Group; parent?: string }
  | { type: "identity"; item?: Identity }
  | { type: "rule"; item?: Rule }
  | { type: "snippet"; item?: Snippet }
  | { type: "workspace"; item?: Workspace }
  | { type: "keygen" };
const labels = {
  host: "主机",
  group: "分组",
  rule: "转发规则",
  identity: "身份",
  snippet: "命令片段",
  workspace: "工作区",
  keygen: "密钥对",
};
export function Editor({
  edit,
  v,
  update,
  close,
  launch,
}: {
  edit: Edit;
  v: Vault;
  update: (value: Partial<Vault>) => void;
  close: () => void;
  launch: (l: Launch) => void;
}) {
  const item = "item" in edit ? edit.item : undefined;
  const host = edit.type === "host" ? edit.item : undefined;
  const group = edit.type === "group" ? edit.item : undefined;
  const rule = edit.type === "rule" ? edit.item : undefined;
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
    const auth = { user: val("user"), key: val("key"), cert: val("cert") };
    try {
      if (edit.type !== "keygen" && !base.name) throw Error("请填写名称");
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
            x11: f.has("x11"),
            startup: val("startup"),
            env: val("env"),
            baud: Number(val("baud")) || 115200,
            credential: val("password") === "keep" ? host?.credential : "",
            proxyType: val("proxyType"),
            proxyHost: val("proxyHost"),
            proxyPort: Number(val("proxyPort")),
          };
          if (!item.address) throw Error("请输入主机地址");
          const connection = effective(v, item);
          if (
            item.proxyType &&
            (!item.proxyHost || !item.proxyPort || connection.jump)
          )
            throw Error("使用代理需填写代理地址和端口，并移除跳板链");
          if (val("password") === "save")
            item.credential = await call<string>("password", connection);
          update({ hosts: upsert(v.hosts, item) });
          break;
        }
        case "group": {
          let p = val("parent");
          while (p) {
            if (p === base.id) throw Error("分组不能包含自身");
            p = v.groups.find((g) => g.id === p)?.parent || "";
          }
          update({
            groups: upsert(v.groups, {
              ...base,
              parent: val("parent"),
              port: Number(val("port")),
              jump: val("jump"),
              identity: val("identity"),
            }),
          });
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
          if (!ids.length) throw Error("至少选择一台主机");
          update({
            workspaces: upsert(v.workspaces, {
              ...base,
              ids,
              vertical: f.has("vertical"),
            }),
          });
          break;
        }
        case "keygen":
          launch({
            kind: "keygen",
            title: "生成密钥",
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
      title={(keygen ? "生成" : item ? "编辑" : "新建") + labels[edit.type]}
      close={close}
    >
      <form onSubmit={submit}>
        <div class="fields">
          {!keygen && (
            <Field
              full
              name="name"
              label="名称"
              required={edit.type !== "host"}
              value={item?.name}
              placeholder={edit.type === "host" ? "默认使用主机地址" : ""}
            />
          )}
          {edit.type === "host" && (
            <>
              <label>
                协议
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
                  label="波特率 · 8N1"
                  type="number"
                  name="baud"
                  max={4000000}
                  required
                  value={host?.baud || 115200}
                />
              ) : (
                <Field
                  key={proto}
                  label="端口"
                  name="port"
                  type="number"
                  value={
                    host?.protocol === proto
                      ? host.port || ""
                      : proto === "telnet"
                        ? 23
                        : 22
                  }
                  placeholder="继承分组"
                />
              )}
              <Field
                full
                label={proto === "serial" ? "串口名称" : "主机地址"}
                placeholder={proto === "serial" ? "COM3" : "域名或 IP 地址"}
                name="address"
                value={host?.address}
                required
              />
              <label>
                分组
                <select name="group" defaultValue={host?.group || edit.group}>
                  <option value="">未分组</option>
                  {names(v.groups)}
                </select>
              </label>
              <Field
                name="tags"
                label="标签"
                placeholder="用逗号分隔"
                value={host?.tags}
              />
              {proto === "telnet" && (
                <p class="full warning">
                  Telnet 以明文传输，请仅在可信网络中使用。
                </p>
              )}
              {proto === "mosh" && (
                <p class="full">
                  需要在 PATH 中安装 mosh.exe，远端需要 mosh-server。
                </p>
              )}
            </>
          )}
          {edit.type === "group" && (
            <>
              <label>
                父分组
                <select
                  name="parent"
                  defaultValue={group?.parent || edit.parent}
                >
                  <option value="">顶层</option>
                  {names(v.groups.filter((g) => g.id !== group?.id))}
                </select>
              </label>
              <Field
                name="port"
                label="默认端口"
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
                身份
                <select
                  name="identity"
                  defaultValue={host?.identity || group?.identity}
                >
                  <option value="">继承分组或手动填写</option>
                  {names(v.identities)}
                </select>
              </label>
              <Field
                full
                label="跳板链"
                name="jump"
                placeholder="user@jump:22,second"
                value={host?.jump || group?.jump}
              />
            </>
          )}
          {(edit.type === "identity" ||
            (edit.type === "host" && ["ssh", "mosh"].includes(proto))) && (
            <Field full label="用户名" name="user" value={identity?.user} />
          )}
          {(edit.type === "identity" ||
            (edit.type === "host" && proto === "ssh")) && (
            <>
              <PathField label="私钥文件" name="key" value={identity?.key} />
              <PathField label="SSH 证书" name="cert" value={identity?.cert} />
              <p class="full hint">
                密码和密钥口令在连接时输入。留空时可使用系统 SSH Agent。
              </p>
            </>
          )}
          {edit.type === "host" && proto === "ssh" && (
            <label class="full">
              密码登录
              <select
                name="password"
                defaultValue={host?.credential ? "keep" : "none"}
              >
                {host?.credential && (
                  <option value="keep">保留已加密的密码</option>
                )}
                <option value="none">
                  {host?.credential ? "移除已保存的密码" : "不保存"}
                </option>
                <option value="save">保存时通过 Windows 对话框输入</option>
              </select>
              <p>仅用于已核对指纹的直连主机。启用后只使用密码认证。</p>
            </label>
          )}
          {edit.type === "host" && proto === "ssh" && (
            <details class="full">
              <summary>高级设置</summary>
              <div class="fields">
                <label class="full">
                  代理方式
                  <select name="proxyType" defaultValue={host?.proxyType || ""}>
                    <option value="">无</option>
                    <option value="http">HTTP CONNECT</option>
                    <option value="socks5">SOCKS5</option>
                  </select>
                </label>
                <Field
                  label="代理地址"
                  name="proxyHost"
                  value={host?.proxyHost}
                />
                <Field
                  type="number"
                  label="代理端口"
                  name="proxyPort"
                  value={host?.proxyPort || ""}
                />
                <Field
                  name="keepAlive"
                  label="保活间隔（秒）"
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
                    转发 SSH Agent
                  </label>
                  <label class="check">
                    <input
                      type="checkbox"
                      name="x11"
                      defaultChecked={host?.x11}
                    />
                    X11 转发
                  </label>
                </div>
                <label class="full">
                  环境变量
                  <textarea
                    name="env"
                    defaultValue={host?.env}
                    placeholder="每行一个 NAME=value"
                  />
                </label>
                <label class="full">
                  登录后自动执行（POSIX Shell）
                  <textarea
                    name="startup"
                    defaultValue={host?.startup}
                    placeholder="仅填写你信任的命令"
                  />
                </label>
              </div>
            </details>
          )}
          {edit.type === "snippet" && (
            <>
              <Field
                full
                name="folder"
                label="文件夹"
                value={edit.item?.folder}
              />
              <label class="full">
                命令
                <textarea
                  rows={6}
                  required
                  name="body"
                  defaultValue={edit.item?.body}
                  placeholder="使用 {{变量名}} 插入运行参数"
                />
              </label>
            </>
          )}
          {edit.type === "rule" && (
            <>
              <label class="full">
                SSH 主机
                <select name="hostId" required defaultValue={rule?.hostId}>
                  <option value="">选择已保存的 SSH 主机</option>
                  {names(hosts)}
                </select>
              </label>
              <label>
                转发类型
                <select
                  value={mode}
                  onChange={(e) =>
                    setMode(e.currentTarget.value as Rule["mode"])
                  }
                >
                  <option value="local">本地转发</option>
                  <option value="remote">远程转发</option>
                  <option value="dynamic">动态 SOCKS</option>
                </select>
              </label>
              <Field
                name="listen"
                label="监听端口 · 127.0.0.1"
                type="number"
                required
                value={rule?.listen || 8080}
              />
              {mode !== "dynamic" && (
                <>
                  <Field
                    name="target"
                    required
                    label="目标地址"
                    value={rule?.target || "localhost"}
                  />
                  <Field
                    name="destination"
                    required
                    label="目标端口"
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
                垂直排列
              </label>
              {v.hosts.length === 0 && <p class="full">请先添加主机。</p>}
              {v.hosts.map((h) => (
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
                算法
                <select name="algorithm">
                  {["ed25519", "rsa", "ecdsa", "ed25519-sk", "ecdsa-sk"].map(
                    (n) => (
                      <option>{n}</option>
                    ),
                  )}
                </select>
              </label>
              <PathField name="key" label="新建私钥文件" save required />
              <p class="full hint">
                在终端中设置口令。生成成功后，新建身份并选择此私钥。
              </p>
            </>
          )}
        </div>
        {actions(close, keygen ? "开始生成" : "保存")}
      </form>
    </Dialog>
  );
}
