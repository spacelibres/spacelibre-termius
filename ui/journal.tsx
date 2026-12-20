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
          placeholder="搜索主机、标题或日志正文"
        />
        <Btn
          title="仅书签"
          icon={Bookmark}
          active={favorites}
          onClick={() => toggle(!favorites)}
        />
      </div>
      {!logs.length ? (
        <Empty
          icon={ScrollText}
          title="没有匹配的日志"
          detail="使用终端工具栏的存档按钮，将当前回滚内容加密保存到本地保险库。"
        />
      ) : (
        <section class="rows">
          {logs.map((r) => (
            <article key={r.id}>
              <Btn
                icon={Bookmark}
                title="切换书签"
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
                title="导出明文"
                onClick={() =>
                  call("log", { text: r.body, plain: true }).catch(report)
                }
              />
              <Btn
                icon={Trash2}
                title="删除日志"
                onClick={() => {
                  if (confirm("删除这份日志？"))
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
    <Dialog title="命令输入" close={close}>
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
            placeholder="搜索历史和片段，按 Tab 补全"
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
            插入
            <I icon={ArrowRight} />
          </button>
        </div>
        <label class="check">
          <input
            type="checkbox"
            checked={remember}
            onChange={(e) => keep(e.currentTarget.checked)}
          />
          将此命令加入本地历史
        </label>
        <p>仅插入当前终端，不追加回车。请勿在这里输入密码。</p>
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
              if (confirm("清空已保存的命令？")) update({ commands: [] });
            }}
          >
            清空命令历史
          </button>
        )}
      </form>
    </Dialog>
  );
}
