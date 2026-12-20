import { tr } from "./i18n";
import { useState } from "preact/hooks";
import {
  Bookmark,
  Trash2,
  Download,
  Search,
  ScrollText,
  ArrowRight,
} from "lucide";
import { Btn, I, Dialog, Empty, formatDate } from "./controls";
import { type Vault, type RecordEntry, upsert } from "./model";
import { call, report } from "./bridge";
import { insert } from "./terminal";
type Data = { v: Vault; update: (change: Partial<Vault>) => void };
const match = (text: string, q: string) =>
  text.toLocaleLowerCase().includes(q.toLocaleLowerCase());

export function Journal({ v, update }: Data) {
  const [query, search] = useState("");
  const [favorites, toggle] = useState(false);
  const [record, view] = useState<RecordEntry>();
  const logs = v.logs.filter(
    (l) =>
      (!favorites || l.star) &&
      match(l.name + " " + l.host + " " + l.body, query),
  );
  return (
    <>
      <div class="line">
        <I icon={Search} />
        <input
          value={query}
          onInput={(e) => search(e.currentTarget.value)}
          placeholder={tr("Search hosts, titles or log text")}
        />
        <Btn
          title={tr("Bookmarks only")}
          icon={Bookmark}
          active={favorites}
          onClick={() => toggle(!favorites)}
        />
      </div>
      {!logs.length ? (
        <Empty
          icon={ScrollText}
          title={tr("No matching logs")}
          detail={tr(
            "Use the archive button in the terminal toolbar to save encrypted scrollback to the local vault.",
          )}
        />
      ) : (
        <section class="rows">
          {logs.map((r) => (
            <article key={r.id}>
              <Btn
                icon={Bookmark}
                title={tr("Toggle bookmark")}
                active={r.star}
                onClick={() =>
                  update({ logs: upsert(v.logs, { ...r, star: !r.star }) })
                }
              />
              <button class="plain grow" onClick={() => view(r)}>
                <b>{r.name}</b>
              </button>
              <code>{r.host}</code>
              <code>{formatDate(r.date)}</code>
              <Btn
                icon={Download}
                title={tr("Export plain text")}
                onClick={() =>
                  call("log", { text: r.body, plain: true }).catch(report)
                }
              />
              <Btn
                icon={Trash2}
                title={tr("Delete log")}
                onClick={() => {
                  if (confirm(tr("Delete this log?")))
                    update({ logs: v.logs.filter((l) => l.id !== r.id) });
                }}
              />
            </article>
          ))}
        </section>
      )}
      {record && (
        <Dialog title={record.name} close={() => view(undefined)} wide>
          <p>
            {record.host} · {formatDate(record.date)}
          </p>
          <pre class="logview">{record.body}</pre>
        </Dialog>
      )}
    </>
  );
}

export function Composer({
  v,
  update,
  dest,
  close,
}: { dest: string; close: () => void } & Data) {
  const [text, set] = useState("");
  const [remember, keep] = useState(false);
  const options = [
    ...new Set([
      ...v.commands,
      ...v.snippets
        .map((s) => s.body)
        .filter((x) => !x.includes("\n") && !x.includes("{{")),
    ]),
  ]
    .filter((s) => match(s, text))
    .slice(0, 8);
  return (
    <Dialog title={tr("Command input")} close={close}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (!text.trim()) return;
          if (remember)
            update({
              commands: [text, ...v.commands.filter((c) => c !== text)].slice(
                0,
                200,
              ),
            });
          close();
          requestAnimationFrame(() => insert(dest, text));
        }}
      >
        <div class="line">
          <input
            placeholder={tr("Search history and snippets. Tab completes.")}
            required
            autoFocus
            autoComplete="off"
            spellcheck={false}
            value={text}
            onInput={(e) => set(e.currentTarget.value)}
            onKeyDown={(e) => {
              if (
                e.key === "Tab" &&
                !e.shiftKey &&
                text &&
                options[0] &&
                text !== options[0]
              ) {
                e.preventDefault();
                set(options[0]);
              }
            }}
          />
          <button class="primary">
            {tr("Insert")}
            <I icon={ArrowRight} />
          </button>
        </div>
        <label class="check">
          <input
            type="checkbox"
            checked={remember}
            onChange={(e) => keep(e.currentTarget.checked)}
          />
          {tr("Save this command in local history")}
        </label>
        <p>
          {tr(
            "Insert into the current terminal without pressing Enter. Never enter passwords here.",
          )}
        </p>
        <section class="choices">
          {options.map((s) => (
            <button type="button" onClick={() => set(s)}>
              <code>{s}</code>
            </button>
          ))}
        </section>
        {v.commands.length > 0 && (
          <button
            class="link"
            type="button"
            onClick={() => {
              if (confirm(tr("Delete all saved commands?")))
                update({ commands: [] });
            }}
          >
            {tr("Clear command history")}
          </button>
        )}
      </form>
    </Dialog>
  );
}
