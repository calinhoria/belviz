import { type PointerEvent, useCallback, useLayoutEffect, useRef, useState } from "react";
import { type Block, call, type Item } from "./api";
import { type Box, canRotate, fit, itemOf, moved, pick, type Point, position, resized, sizeOf, snap, snapPoint, toBox, turned } from "./geometry";
import { blockAt, drag, get, isBlock, isHidden, newGesture, patch, same, select, selection, toggleRow, useOutlines, useStore } from "./store";
import { moveEdit, shift } from "./resize";
import { cn } from "./ui";

export const ASPECTS: Record<string, number | null> = { "16:9": 16 / 9, "9:16": 9 / 16, "1:1": 1, Fill: null };
/** `item` holds the values at the start; every move is measured from them. */
type Grab = { what: "move" | "size" | "turn"; box: Box; item: Item; from: Point; gesture: number; started: boolean; corner: Point; others: { box: Box; item: Item }[]; click?: () => void };

export function Canvas({ aspect }: { aspect: string }) {
  const space = useRef<HTMLDivElement>(null);
  const frame = useRef<HTMLDivElement>(null);
  const [room, setRoom] = useState<Point>([0, 0]);
  const size = fit(room, ASPECTS[aspect]);

  useLayoutEffect(() => {
    const observer = new ResizeObserver(([e]) => setRoom([e.contentRect.width, e.contentRect.height]));
    observer.observe(space.current!);
    return () => observer.disconnect();
  }, []);
  useLayoutEffect(() => {
    const r = frame.current!.getBoundingClientRect();
    const rect = { x: r.x, y: r.y, width: r.width, height: r.height, page: window.innerHeight };
    void call("place_canvas", { rect });
  });

  const { size: picture, list } = useOutlines();
  const doc = useStore((s) => s.view.doc);
  const view = useStore((s) => s.view);
  const selected = useStore((s) => s.selected);
  const also = useStore((s) => s.also);
  const grid = useStore((s) => s.grid);
  const invalid = useStore((s) => s.view.invalid ?? s.problem);
  const boxes = list.map((o) => toBox(o, picture, size)).filter((b) => !isHidden(view, b.block));
  const chosen = isBlock(selected) ? [{ block: selected }, ...also] : [];
  const [over, setOver] = useState<Box | null>(null);
  const grab = useRef<Grab | null>(null);
  const [lines, setLines] = useState<[number | null, number | null]>([null, null]);
  /** Where the dragged components will be, ahead of the next frame. */
  const [ahead, setAhead] = useState<Box[]>([]);

  const at = useCallback((e: PointerEvent): Point => {
    const r = frame.current!.getBoundingClientRect();
    return [e.clientX - r.x, e.clientY - r.y];
  }, []);
  const begin = (e: PointerEvent, what: Grab["what"], box: Box, corner: Point = [1, 1], click?: () => void) => {
    frame.current!.setPointerCapture(e.pointerId);
    // Other selected components move along.
    const rest = what === "move" ? selection().filter((r) => !same(r.block, box.block)) : [];
    const others = boxes.filter((b) => rest.some((r) => same(r.block, b.block))).map((b) => ({ box: b, item: blockAt(get().view.doc, b.block) ?? {} }));
    grab.current = { what, box, item: itemOf(doc, box), from: at(e), gesture: newGesture(), started: false, corner, others, click };
  };
  const onDown = (e: PointerEvent) => {
    if (e.button !== 0) return;
    (document.activeElement as HTMLElement | null)?.blur?.();
    frame.current!.focus({ preventScroll: true });
    const p = at(e);
    // Keep what is selected when it is under the pointer, even below others.
    const current = boxes.filter((b) => chosen.some((r) => same(r.block, b.block)));
    if (e.shiftKey || e.metaKey) {
      const box = pick(boxes, p);
      if (!box) return;
      const row = { block: box.block, on: null };
      const had = current.some((b) => same(b.block, box.block));
      if (!had) toggleRow(row);
      // One already selected is taken out on release, as this can be a drag.
      return begin(e, "move", box, undefined, had ? () => toggleRow(row) : undefined);
    }
    const held = pick(current, p);
    const box = held ?? pick(boxes, p);
    if (!held || !also.length) select(box ? box.block : "scene");
    if (box) begin(e, "move", box, undefined, () => select(box.block));
  };
  const onMove = (e: PointerEvent) => {
    const p = at(e);
    const g = grab.current;
    if (!g) {
      setOver(pick(boxes, p) ?? null);
      return;
    }
    if (!g.started && Math.hypot(p[0] - g.from[0], p[1] - g.from[1]) < 3) return;
    const { box, item } = g;
    if (!g.started) {
      g.started = true;
      if (g.what === "move" && position(item).some((v) => typeof v === "string")) {
        patch({ notice: { text: "The position is a formula. Change it in the properties.", bad: false } });
      }
    }
    // Everything grows and turns around its position, not its middle.
    const place = position(item);
    const pivot = box.center.map((c, k) => (typeof place[k] === "number" ? (place[k] as number) * size[k] : c)) as Point;
    if (g.what === "move") {
      const s = snap(box, [p[0] - g.from[0], p[1] - g.from[1]], size, grid, e.metaKey);
      const by = s.by.map((d, k) => (typeof place[k] === "number" ? d : 0)) as Point;
      const all = [{ box, item }, ...g.others];
      const edits = all.flatMap((o) => moved(o.item, o.box.block, by, size));
      setLines(s.lines);
      setAhead(all.map(({ box: b, item }) => ({ ...b, center: b.center.map((c, k) => (typeof position(item)[k] === "number" ? c + by[k] : c)) as Point })));
      if (edits.length) drag(edits, g.gesture);
    } else if (g.what === "size") {
      // The opposite corner stays in place.
      const now = sizeOf(item, box.block);
      if (!now) return;
      const [c, n] = [Math.cos(box.rotation), Math.sin(box.rotation)];
      const pin: Point = [1 - g.corner[0], 1 - g.corner[1]];
      const at = (q: Point): Point => {
        const [x, y] = [(q[0] - 0.5) * box.size[0], (q[1] - 0.5) * box.size[1]];
        return [box.center[0] + x * c - y * n, box.center[1] + x * n + y * c];
      };
      const [still, corner] = [at(pin), at(g.corner)];
      const aim: Point = [corner[0] + p[0] - g.from[0], corner[1] + p[1] - g.from[1]];
      const stop = snapPoint(aim, size, grid, e.metaKey || box.rotation !== 0);
      const way: Point = [corner[0] - still[0], corner[1] - still[1]];
      const wide = now.key === "width";
      const k = stop[0] !== null && Math.abs(way[0]) > 4 ? 0 : !wide && stop[1] !== null && Math.abs(way[1]) > 4 ? 1 : null;
      let ratio: number;
      if (k !== null) ratio = (stop[k]! - still[k]) / way[k];
      else if (wide) ratio = (aim[0] - still[0]) / (way[0] || 1);
      else ratio = ((aim[0] - still[0]) * way[0] + (aim[1] - still[1]) * way[1]) / Math.max(way[0] ** 2 + way[1] ** 2, 1);
      ratio = Math.max(ratio, 0.02);
      setLines([k === 0 ? stop[0] : null, k === 1 ? stop[1] : null]);
      if (now.key === "radius" && now.value > 0) ratio = Math.max(0.02, 1 + ((ratio - 1) * box.size[0]) / 2 / size[1] / now.value);
      const edits = resized(now, box.block, ratio);
      const by = shift(item, box, now.key, now.value, edits[0].value as number, size, pin);
      drag([...edits, ...moveEdit(item, box.block, by, size)], g.gesture);
    } else {
      const angle = (q: Point) => Math.atan2(q[1] - pivot[1], q[0] - pivot[0]);
      const value = turned(box.rotation, angle(p) - angle(g.from), e.shiftKey);
      drag([{ path: [box.block.list, box.block.index, "rotation"], value }], g.gesture);
    }
  };
  const end = (e: PointerEvent) => {
    const g = grab.current;
    grab.current = null;
    if (g && !g.started && e.type === "pointerup") g.click?.();
    setLines([null, null]);
    setAhead([]);
  };

  const shown = (block: Block) => [...ahead, ...boxes].find((b) => same(b.block, block));
  const several = chosen.flatMap((r) => shown(r.block) ?? []);
  const active = isBlock(selected) && !also.length ? shown(selected) : undefined;
  const item = active && itemOf(doc, active);
  const hover = over && !grab.current && boxes.find((b) => same(b.block, over.block));
  return (
    <div ref={space} className="relative flex min-h-0 min-w-0 items-center justify-center overflow-hidden">
      {/* Shadows paint the stage around the clear opening. */}
      <div
        ref={frame}
        data-testid="canvas"
        role="application"
        aria-label="Preview. Arrow keys move the selected component."
        tabIndex={0}
        onPointerDown={onDown}
        onPointerMove={onMove}
        onPointerUp={end}
        onPointerCancel={end}
        onPointerLeave={() => setOver(null)}
        className={cn("relative shrink-0 shadow-[0_0_0_9999px_var(--color-stage)] outline-none", hover && "cursor-move")}
        style={{ width: size[0], height: size[1] }}
      >
        {grid.show && <GridLines size={size} rows={grid.rows} />}
        {lines[0] !== null && <div className="pointer-events-none absolute inset-y-0 w-px bg-accent" style={{ left: lines[0] }} />}
        {lines[1] !== null && <div className="pointer-events-none absolute inset-x-0 h-px bg-accent" style={{ top: lines[1] }} />}
        {hover && !several.some((b) => same(b.block, hover.block)) && <Frame box={hover} faint />}
        {also.length > 0 && several.map((b) => <Frame key={`${b.block.list}${b.block.index}`} box={b} />)}
        {active && item && (
          <Frame box={active} pinned={item.align === "left" || item.align === "right" ? item.align : undefined}>
            {sizeOf(item, active.block) &&
              ([[0, 0], [1, 0], [0, 1], [1, 1]] as const).map(([x, y]) => (
                <span
                  key={`${x}${y}`}
                  data-testid={`size-${x}${y}`}
                  onPointerDown={(e) => {
                    e.stopPropagation();
                    begin(e, "size", active, [x, y]);
                  }}
                  className="pointer-events-auto absolute -m-2 p-1"
                  style={{ left: `${x * 100}%`, top: `${y * 100}%`, cursor: x === y ? "nwse-resize" : "nesw-resize" }}
                >
                  <span className="block size-2 border border-accent bg-white" />
                </span>
              ))}
            {canRotate(item, active.block) && (
              <span
                data-testid="turn"
                title="Rotate. Hold Shift for steps of 15°."
                onPointerDown={(e) => {
                  e.stopPropagation();
                  begin(e, "turn", active);
                }}
                className="pointer-events-auto absolute -top-7 left-1/2 -ml-2.5 cursor-grab p-1.5"
              >
                <span className="block size-2 rounded-full border border-accent bg-white" />
              </span>
            )}
          </Frame>
        )}
        {invalid && (
          <p role="status" className="absolute inset-x-3 bottom-3 rounded-md bg-black/80 px-3 py-2 text-ink select-text">
            This is the last picture that worked. <span className="text-danger">{invalid}</span>
          </p>
        )}
      </div>
    </div>
  );
}

function GridLines({ size, rows }: { size: Point; rows: number }) {
  const cell = size[1] / rows;
  const line = "rgba(255,255,255,0.13)";
  return (
    <div
      data-testid="grid"
      className="pointer-events-none absolute inset-0"
      style={{
        backgroundImage: `linear-gradient(to right, ${line} 1px, transparent 1px), linear-gradient(to bottom, ${line} 1px, transparent 1px)`,
        backgroundSize: `${cell}px ${cell}px`,
        backgroundPosition: `${size[0] / 2}px ${size[1] / 2}px`,
      }}
    >
      <div className="absolute inset-y-0 left-1/2 w-px bg-white/30" />
      <div className="absolute inset-x-0 top-1/2 h-px bg-white/30" />
    </div>
  );
}
/** `pinned` is the edge that stays in place when the text changes. */
function Frame({ box, faint, pinned, children }: { box: Box; faint?: boolean; pinned?: "left" | "right"; children?: React.ReactNode }) {
  const point = box.size[0] === 0;
  const [w, h] = point ? [28, 28] : [Math.max(box.size[0], 12), Math.max(box.size[1], 12)];
  return (
    <div
      data-testid={faint ? "hover" : "selection"}
      className={cn(
        "pointer-events-none absolute border border-accent shadow-[0_0_0_1px_rgba(0,0,0,0.45)]",
        faint && "border-accent/60",
        point && "rounded-full",
        pinned === "left" && "border-l-[3px]",
        pinned === "right" && "border-r-[3px]",
      )}
      style={{ left: box.center[0] - w / 2, top: box.center[1] - h / 2, width: w, height: h, transform: `rotate(${box.rotation}rad)` }}
    >
      {point && <span className="absolute top-1/2 left-1/2 -mt-0.5 -ml-0.5 size-1 rounded-full bg-accent" />}
      {children}
    </div>
  );
}
