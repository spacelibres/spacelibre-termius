import { useRef } from "preact/hooks";
import { tr } from "./i18n";

type Measures = { start: number; size: number; first: number; sign: number };

export function Divider({
  vertical,
  first,
  second,
  resize,
}: {
  vertical: boolean;
  first: number;
  second: number;
  resize: (first: number, second: number) => void;
}) {
  const drag = useRef<Measures | undefined>(undefined);
  const total = first + second;
  const adjust = (fraction: number) => {
    const ratio = Math.max(0.1, Math.min(0.9, fraction));
    resize(total * ratio, total * (1 - ratio));
  };
  return (
    <div
      class="divider"
      role="separator"
      tabIndex={0}
      aria-label={tr("Resize panes")}
      title={tr("Resize panes")}
      aria-orientation={vertical ? "horizontal" : "vertical"}
      aria-valuemin={10}
      aria-valuemax={90}
      aria-valuenow={Math.round((100 * first) / total)}
      onDblClick={() => adjust(0.5)}
      onKeyDown={(e) => {
        const step =
          e.key === (vertical ? "ArrowUp" : "ArrowLeft")
            ? -1
            : e.key === (vertical ? "ArrowDown" : "ArrowRight")
              ? 1
              : 0;
        if (!step && e.key !== "Home") return;
        e.preventDefault();
        e.stopPropagation();
        const direction = !vertical && document.dir === "rtl" ? -1 : 1;
        adjust(step ? first / total + direction * step * 0.05 : 0.5);
      }}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        const bar = e.currentTarget;
        const a = bar.previousElementSibling!.getBoundingClientRect();
        const b = bar.nextElementSibling!.getBoundingClientRect();
        const size = vertical ? a.height + b.height : a.width + b.width;
        if (!size) return;
        bar.setPointerCapture(e.pointerId);
        drag.current = {
          start: vertical ? e.clientY : e.clientX,
          size,
          first: vertical ? a.height : a.width,
          sign: !vertical && a.left > b.left ? -1 : 1,
        };
        e.preventDefault();
      }}
      onPointerMove={(e) => {
        const d = drag.current;
        if (!d || !e.currentTarget.hasPointerCapture(e.pointerId)) return;
        adjust(
          (d.first + d.sign * ((vertical ? e.clientY : e.clientX) - d.start)) /
            d.size,
        );
      }}
      onLostPointerCapture={() => {
        drag.current = undefined;
      }}
    />
  );
}
