import { rendered } from "./bridge";
import { tr } from "./i18n";
import { useEffect, useRef, useState } from "preact/hooks";
import { Terminal, type IMarker } from "@xterm/xterm";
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
  Bookmark,
  ChevronsUp,
  ChevronsDown,
  CaseSensitive,
  WholeWord,
  SquareTerminal,
} from "lucide";
import { call, streams, report, notify } from "./bridge";
import { Btn, I } from "./controls";
import { presets } from "./theme";
import type { Launch, Vault } from "./model";

export type Pane = Launch & { id: string };
export type Tab = {
  id: string;
  panes: Pane[];
  vertical: boolean;
  sizes?: number[];
  focus?: boolean;
  selected?: string;
};
function allowPaste(text: string) {
  return (
    !/[\n\r\u2028\u2029]/u.test(text) ||
    confirm(tr("Paste multiple lines? This may execute commands."))
  );
}
// Shared DOM bindings for the desktop WebView, WASM and guest terminals.
export function terminalClipboard(
  el: HTMLElement,
  term: Terminal,
  writable: () => boolean,
) {
  let disposed = false;
  const review = (event: ClipboardEvent) => {
    const text = event.clipboardData?.getData("text/plain");
    if (!writable() || text === undefined || !allowPaste(text)) {
      event.preventDefault();
      event.stopImmediatePropagation();
    }
  };
  const right = (event: MouseEvent) => {
    if (
      !event.isTrusted ||
      event.button !== 2 ||
      event.shiftKey ||
      (event instanceof PointerEvent && event.pointerType === "touch") ||
      term.modes.mouseTrackingMode !== "none" ||
      !navigator.clipboard
    )
      return;
    const selection = term.getSelection();
    if (!selection && (!writable() || !navigator.clipboard.readText)) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    term.focus();
    if (selection) {
      navigator.clipboard
        .writeText(selection)
        .then(() => {
          if (!disposed && term.getSelection() === selection)
            term.clearSelection();
        })
        .catch(report);
      return;
    }
    navigator.clipboard
      .readText()
      .then((text) => {
        if (
          !disposed &&
          text &&
          writable() &&
          el.contains(document.activeElement) &&
          document.visibilityState === "visible" &&
          allowPaste(text)
        )
          term.paste(text);
      })
      .catch(report);
  };
  el.addEventListener("paste", review, true);
  el.addEventListener("contextmenu", right, true);
  return () => {
    disposed = true;
    el.removeEventListener("paste", review, true);
    el.removeEventListener("contextmenu", right, true);
  };
}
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
  hidden = false,
  size = 1,
}: {
  hidden?: boolean;
  size?: number;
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
  const [caseSensitive, matchCase] = useState(false);
  const [wholeWord, matchWord] = useState(false);
  function findText(
    text = query,
    previous = false,
    sensitive = caseSensitive,
    word = wholeWord,
    incremental = false,
  ) {
    // The addon's wholeWord option stops at a partial hit on the same line.
    // Match a literal with boundaries instead, including terminal punctuation.
    const regex = word && !!text;
    const literal = text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    const part = "[^\\s!-/:-@\\[-\\^\\x60{-~，。？！、；：（）【】]";
    const term = regex
      ? "(?<!" + part + ")" + literal + "(?!" + part + ")"
      : text;
    const options = { caseSensitive: sensitive, regex, incremental };
    const addon = api.current!.search;
    if (previous) addon.findPrevious(term, options);
    else addon.findNext(term, options);
  }
  const marks = useRef<IMarker[]>([]);
  const promptTarget = useRef<IMarker | undefined>(undefined);
  const scrollJob = useRef(0);
  const mark = () => {
    const term = api.current?.term;
    if (!term || term.buffer.active.type !== "normal") return;
    const b = term.buffer.active;
    if (marks.current.at(-1)?.line === b.baseY + b.cursorY) return;
    const marker = term.registerMarker(0);
    if (!marker) return;
    marks.current.push(marker);
    if (marks.current.length > 512) marks.current.shift()?.dispose();
  };
  const jump = (back: boolean) => {
    const term = api.current?.term;
    if (!term || term.buffer.active.type !== "normal") return;
    cancelAnimationFrame(scrollJob.current);
    const top = term.buffer.active.viewportY;
    // A reflow or fractional cell height can leave the viewport one row
    // above a marker. Do not immediately select the same prompt again.
    const last = promptTarget.current;
    const y =
      last && !last.isDisposed && Math.abs(last.line - top) <= 1
        ? last.line
        : top;
    const ordered = marks.current
      .filter((m) => !m.isDisposed)
      .sort((a, b) => a.line - b.line);
    const target = back
      ? ordered.reverse().find((m) => m.line < y)
      : ordered.find((m) => m.line > y);
    promptTarget.current = target;
    if (target) term.scrollToLine(target.line);
    else if (!back) {
      term.scrollToBottom();
      // Fit and the viewport can each have work queued for the next paint.
      scrollJob.current = requestAnimationFrame(() => {
        if (
          api.current?.term === term &&
          term.buffer.active.viewportY < term.buffer.active.baseY
        )
          term.scrollToBottom();
      });
    }
  };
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
    // OSC 133 A indicates a prompt boundary. Never parse output as a
    // command, URL or working directory, and discard marks on reconnect.
    marks.current = [];
    promptTarget.current = undefined;
    term.parser.registerOscHandler(133, (data) => {
      if (data === "A" || data.startsWith("A;")) mark();
      return true;
    });
    const el = container.current!;
    const removeClipboard = terminalClipboard(
      el,
      term,
      () => active.get(id) === term,
    );
    term.open(el);
    fit.fit();
    end("");
    let live = true;
    streams.set(id, (event) => {
      if (event.chunk)
        term.write(
          Uint8Array.from(atob(event.chunk), (x) => x.charCodeAt(0)),
          () => rendered(event),
        );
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
        if (
          e.code === "KeyM" ||
          e.code === "ArrowUp" ||
          e.code === "ArrowDown"
        ) {
          if (e.code === "KeyM") mark();
          else jump(e.code === "ArrowUp");
          return false;
        }
        if (e.code === "KeyC") {
          if (term.hasSelection())
            navigator.clipboard.writeText(term.getSelection()).catch(report);
          return false;
        }
        if (e.code === "KeyV") {
          navigator.clipboard
            .readText()
            .then((t) => {
              if (allowPaste(t)) term.paste(t);
            })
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
      cancelAnimationFrame(scrollJob.current);
      removeClipboard();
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
      hidden={hidden}
      style={{ flexGrow: size }}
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
              .then((t) => {
                if (allowPaste(t)) insert(id, t);
              })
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
              findText(
                e.currentTarget.value,
                false,
                caseSensitive,
                wholeWord,
                true,
              );
            }}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                findText(query, e.shiftKey);
              }
              if (e.key === "Escape") search(false);
            }}
          />
          <Btn
            title={tr("Match case")}
            icon={CaseSensitive}
            active={caseSensitive}
            onClick={() => {
              matchCase(!caseSensitive);
              findText(query, false, !caseSensitive, wholeWord, true);
            }}
          />
          <Btn
            title={tr("Whole word")}
            icon={WholeWord}
            active={wholeWord}
            onClick={() => {
              matchWord(!wholeWord);
              findText(query, false, caseSensitive, !wholeWord, true);
            }}
          />
          <Btn
            title={tr("Previous match")}
            icon={ChevronUp}
            onClick={() => findText(query, true)}
          />
          <Btn
            title={tr("Next match")}
            icon={ChevronDown}
            onClick={() => findText()}
          />
          <Btn title={tr("Mark line")} icon={Bookmark} onClick={mark} />
          <Btn
            title={tr("Previous prompt")}
            icon={ChevronsUp}
            onClick={() => jump(true)}
          />
          <Btn
            title={tr("Next prompt")}
            icon={ChevronsDown}
            onClick={() => jump(false)}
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
