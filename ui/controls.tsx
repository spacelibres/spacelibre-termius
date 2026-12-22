import { tr, currentLocale } from "./i18n";
import { h, type ComponentChildren } from "preact";
import { useEffect, useRef } from "preact/hooks";
import { X, FolderOpen, type IconNode } from "lucide";
import { call, report } from "./bridge";

export function I({ icon, size = 18 }: { icon: IconNode; size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      stroke="currentColor"
      stroke-width={1.8}
      stroke-linecap="round"
      stroke-linejoin="round"
      fill="none"
      aria-hidden="true"
    >
      {icon.map(([tag, attr]) => h(tag, attr))}
    </svg>
  );
}
export function Btn({
  icon,
  title,
  onClick,
  active = false,
  disabled = false,
}: {
  icon: IconNode;
  title: string;
  onClick: () => void;
  active?: boolean;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      title={title}
      aria-label={title}
      onClick={onClick}
      disabled={disabled}
      class={"icon " + (active ? "active" : "")}
    >
      <I icon={icon} />
    </button>
  );
}
export function Dialog({
  title,
  close,
  children,
  wide = false,
}: {
  title: string;
  close: () => void;
  children: ComponentChildren;
  wide?: boolean;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const d = ref.current!;
    d.showModal();
    return () => d.close();
  }, []);
  return (
    <dialog
      ref={ref}
      class={wide ? "wide" : ""}
      onCancel={(e) => {
        e.preventDefault();
        close();
      }}
    >
      <header>
        <h2>{title}</h2>
        <Btn icon={X} title={tr("Close")} onClick={close} />
      </header>
      {children}
    </dialog>
  );
}
export function Field({
  label,
  name,
  value = "",
  required = false,
  placeholder = "",
  type = "text",
  full = false,
  max = 65535,
  min = 1,
}: {
  label: string;
  name: string;
  value?: number | string;
  required?: boolean;
  placeholder?: string;
  type?: "number" | "text";
  full?: boolean;
  min?: number;
  max?: number;
}) {
  const attrs = { name, required, placeholder, defaultValue: value };
  return (
    <label class={full ? "full" : ""}>
      {label}
      {type === "number" ? (
        <input {...attrs} type="number" min={min} max={max} />
      ) : (
        <input {...attrs} type="text" autoComplete="off" />
      )}
    </label>
  );
}
export function PathField({
  onEdit,
  label,
  name,
  value = "",
  save = false,
  required = false,
}: {
  label: string;
  name: string;
  value?: string;
  save?: boolean;
  onEdit?: () => void;
  required?: boolean;
}) {
  const ref = useRef<HTMLInputElement>(null);
  return (
    <label class="full">
      {label}
      <span class="line">
        <input
          name={name}
          ref={ref}
          required={required}
          onInput={onEdit}
          placeholder={tr("Select a local file")}
          defaultValue={value}
        />
        <Btn
          icon={FolderOpen}
          title={tr("Choose path")}
          onClick={() =>
            call<string>("pick", { save })
              .then((p) => {
                if (p && ref.current) {
                  ref.current.value = p;
                  onEdit?.();
                }
              })
              .catch(report)
          }
        />
      </span>
    </label>
  );
}
export function Empty({
  icon,
  title,
  detail,
  children,
}: {
  icon: IconNode;
  title: string;
  detail: string;
  children?: ComponentChildren;
}) {
  return (
    <section class="empty">
      <div class="tile">
        <I icon={icon} size={27} />
      </div>
      <h3>{title}</h3>
      <p>{detail}</p>
      {children}
    </section>
  );
}
export function actions(close: () => void, submit = tr("Save")) {
  return (
    <footer>
      <button type="button" onClick={close}>
        {tr("Cancel")}
      </button>
      <button class="primary" type="submit">
        {submit}
      </button>
    </footer>
  );
}
export type SyncHost = {
  name: string;
  address: string;
  user: string;
  port: number;
};
export type SyncRow = {
  host: SyncHost;
  matched?: string;
  grant?: string;
  local: boolean;
  visits: { date: number; web: boolean }[];
};
export function Endpoint({ host }: { host: SyncHost }) {
  return (
    <span class="sync-endpoint">
      <b dir="auto">{host.name}</b>
      <code dir="ltr">
        {host.user && host.user + "@"}
        {host.address.includes(":") ? "[" + host.address + "]" : host.address}:
        {host.port}
      </code>
    </span>
  );
}
export function DeviceRows({
  rows,
  action,
}: {
  rows: SyncRow[];
  action: (row: SyncRow) => ComponentChildren;
}) {
  return (
    <section class="sync-list">
      <strong>
        {tr("Hosts")} · {rows.length}
      </strong>
      {rows.map((row) => (
        <article
          class="sync-row"
          key={JSON.stringify([row.host.address, row.host.port, row.host.user])}
        >
          <div class="sync-actions">
            <Endpoint host={row.host} />
            {action(row)}
          </div>
          <small>
            {row.local && "PC · "}
            {row.grant ? "Web · " + row.grant : tr("Requires a host grant")}
          </small>
          {row.visits.length > 0 && (
            <details>
              <summary>
                {tr("Connection history")} · {row.visits.length} ·{" "}
                {formatDate(row.visits[0].date)}
              </summary>
              {row.visits.map((v) => (
                <div>
                  <bdi>{v.web ? "Web" : "PC"}</bdi> · {formatDate(v.date)}
                </div>
              ))}
            </details>
          )}
        </article>
      ))}
    </section>
  );
}
export const formatDate = (date: number) =>
  new Date(date).toLocaleString(currentLocale(), { hour12: false });
