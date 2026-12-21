import { tr } from "./i18n";
import { useEffect, useRef, useState } from "preact/hooks";
import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { SearchAddon } from "@xterm/addon-search";
import { SerializeAddon } from "@xterm/addon-serialize";
import "@xterm/xterm/css/xterm.css";
import {
  ChevronUp,
  ChevronDown,
  Search,
  RotateCw,
  Download,
  Eraser,
  X,
  Copy,
  Clipboard,
  Archive,
  SquareTerminal,
} from "lucide";
import { call, streams, report, notify } from "./bridge";
import { Btn, I } from "./controls";
import { presets } from "./theme";
import type { Launch, Vault } from "./model";

export type Pane = Launch & { id: string };
export type Tab = { id: string; panes: Pane[]; vertical: boolean };
const active = new Map<string, Terminal>();
export const send = (session: string, text: string) =>
  call("input", { session, text }).catch(report);
export const selectedText = (session: string) =>
  active.get(session)?.getSelection() ?? "";
export function insert(session: string, text: string) {
  const t = active.get(session);
  if (t) {
    t.paste(text);
    t.focus();
  }
}
export function focus(session: string) {
  active.get(session)?.focus();
}
export function Console({
  pane,
  v,
  selected,
  visible,
  select,
  close,
  siblings,
  broadcast,
  archive,
}: {
  pane: Pane;
  v: Vault;
  selected: boolean;
  visible: boolean;
  select: () => void;
  close: () => void;
  siblings: Pane[];
  broadcast: boolean;
  archive?: (body: string) => void;
}) {
  const container = useRef<HTMLDivElement>(null);
  const [attempt, restart] = useState(0);
  const [ended, end] = useState("");
  const [find, search] = useState(false);
  const [query, setQuery] = useState("");
  const props = useRef({ siblings, broadcast });
  props.current = { siblings, broadcast };
  const api = useRef<{
    term: Terminal;
    fit: FitAddon;
    search: SearchAddon;
    serialize: SerializeAddon;
  } | null>(null);
  const { id } = pane;
  const c = presets[v.palette].colors;
  const colors = {
    background: c.deep,
    foreground: c.card,
    cursor: c.primaryOnDark,
    selectionBackground: c.primaryOnDark + "70",
  };
  useEffect(() => {
    const term = new Terminal({
      cursorBlink: true,
      fontFamily: "Consolas, monospace",
      fontSize: v.font,
      cursorStyle: v.cursor,
      scrollback: v.scrollback,
      theme: colors,
      allowProposedApi: false,
    });
    const fit = new FitAddon(),
      finder = new SearchAddon(),
      serialize = new SerializeAddon();
    term.loadAddon(fit);
    term.loadAddon(finder);
    term.loadAddon(serialize);
    api.current = { term, fit, search: finder, serialize };
    const el = container.current!;
    term.open(el);
    fit.fit();
    end("");
    let live = true;
    streams.set(id, (event) => {
      if (event.chunk)
        term.write(Uint8Array.from(atob(event.chunk), (x) => x.charCodeAt(0)));
      if (event.ended !== undefined) {
        end(event.ended);
        live = false;
        active.delete(id);
      }
    });
    active.set(id, term);
    call("start", {
      ...pane,
      session: id,
      cols: term.cols,
      rows: term.rows,
    }).catch((e) => {
      end(String(e));
      active.delete(id);
    });
    term.onData((text) => {
      if (!live) return;
      send(id, text);
      if (props.current.broadcast)
        for (const p of props.current.siblings)
          if (p.id !== id && active.has(p.id)) send(p.id, text);
    });
    term.attachCustomKeyEventHandler((e) => {
      if (
        e.ctrlKey &&
        (["KeyK", "KeyT", "KeyW"].includes(e.code) ||
          (e.shiftKey && e.code === "KeyP"))
      )
        return false;
      if (e.type === "keydown" && e.ctrlKey && e.shiftKey) {
        if (e.code === "KeyC") {
          if (term.hasSelection())
            navigator.clipboard.writeText(term.getSelection()).catch(report);
          return false;
        }
        if (e.code === "KeyV") {
          navigator.clipboard
            .readText()
            .then((t) => term.paste(t))
            .catch(report);
          return false;
        }
        if (e.code === "KeyF") {
          search(true);
          return false;
        }
      }
      return true;
    });
    term.onResize(({ cols, rows }) => {
      if (live) call("resize", { session: id, cols, rows }).catch(report);
    });
    let frame = 0;
    const observer = new ResizeObserver(() => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        if (el.clientWidth) fit.fit();
      });
    });
    observer.observe(el);
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
      streams.delete(id);
      active.delete(id);
      live = false;
      term.dispose();
      void call("stop", { session: id }).catch(report);
    };
  }, [id, attempt]);
  useEffect(() => {
    const t = api.current?.term;
    if (!t) return;
    t.options.fontSize = v.font;
    t.options.theme = colors;
    t.options.scrollback = v.scrollback;
    t.options.cursorStyle = v.cursor;
    if (visible) {
      api.current!.fit.fit();
      if (selected) t.focus();
    }
  }, [v.font, v.palette, v.cursor, v.scrollback, selected, visible, attempt]);
  const save = () =>
    call<boolean>("log", {
      text: api.current!.serialize.serialize({
        excludeModes: true,
        excludeAltBuffer: true,
      }),
    })
      .then((ok) => {
        if (ok) notify(tr("Session log exported"));
      })
      .catch(report);
  return (
    <div
      class={"console " + (selected ? "chosen" : "")}
      onMouseDown={select}
      onFocusIn={select}
    >
      <div class="tools">
        <I icon={SquareTerminal} size={16} />
        <strong>{pane.title}</strong>
        <Btn
          title={tr("Reconnect")}
          icon={RotateCw}
          onClick={() => {
            if (ended || confirm(tr("Disconnect and reconnect this session?")))
              restart((a) => a + 1);
          }}
        />
        <Btn title={tr("Find")} icon={Search} onClick={() => search(!find)} />
        {archive && (
          <Btn
            title={tr("Archive to vault")}
            icon={Archive}
            onClick={() => {
              const buf = api.current!.term.buffer.active;
              let text = "";
              for (let i = 0; i < buf.length; i++) {
                const line = buf.getLine(i);
                if (!line) continue;
                if (i && !line.isWrapped) text += "\n";
                text += line.translateToString(true);
              }
              archive(text.trimEnd());
            }}
          />
        )}
        <Btn
          title={tr("Copy selection")}
          icon={Copy}
          onClick={() => {
            const text = api.current!.term.getSelection();
            if (text) navigator.clipboard.writeText(text).catch(report);
          }}
        />
        <Btn
          title={tr("Paste")}
          icon={Clipboard}
          onClick={() =>
            navigator.clipboard
              .readText()
              .then((t) => insert(id, t))
              .catch(report)
          }
        />
        <Btn
          title={tr("Clear screen")}
          icon={Eraser}
          onClick={() => api.current!.term.clear()}
        />
        <Btn
          title={tr("Export session log with ANSI codes")}
          icon={Download}
          onClick={save}
        />
        <Btn title={tr("Close pane")} icon={X} onClick={close} />
      </div>
      {find && (
        <div class="tools">
          <input
            autoFocus
            placeholder={tr("Find in terminal")}
            value={query}
            onInput={(e) => {
              setQuery(e.currentTarget.value);
              api.current!.search.findNext(e.currentTarget.value);
            }}
            onKeyDown={(e) => {
              if (e.key === "Enter") api.current!.search.findNext(query);
              if (e.key === "Escape") search(false);
            }}
          />
          <Btn
            title={tr("Previous match")}
            icon={ChevronUp}
            onClick={() => api.current!.search.findPrevious(query)}
          />
          <Btn
            title={tr("Next match")}
            icon={ChevronDown}
            onClick={() => api.current!.search.findNext(query)}
          />
          <Btn
            title={tr("Close search")}
            icon={X}
            onClick={() => search(false)}
          />
        </div>
      )}
      <div class="screen" ref={container} />
      {ended && (
        <div class="end">
          {ended}
          <button onClick={() => restart((a) => a + 1)}>
            {tr("Reconnect")}
          </button>
        </div>
      )}
    </div>
  );
}
