import type { Block, Doc, Edit, Item, Outline } from "./api";
import { tidy } from "./Fields";
import { blockAt } from "./store";

export type Point = [number, number];
/** An outline in CSS pixels of the canvas. */
export type Box = { block: Block; center: Point; size: Point; rotation: number };

export function toBox(o: Outline, picture: Point, canvas: Point): Box {
  return {
    block: { list: o.list, index: o.index },
    center: [o.center[0] * canvas[0], o.center[1] * canvas[1]],
    size: [(o.size[0] * canvas[0]) / picture[0], (o.size[1] * canvas[1]) / picture[1]],
    rotation: o.rotation,
  };
}
const GRAB = 14;
export function hit(box: Box, p: Point): boolean {
  const [dx, dy] = [p[0] - box.center[0], p[1] - box.center[1]];
  if (box.size[0] === 0) return Math.hypot(dx, dy) <= GRAB;
  const [c, s] = [Math.cos(-box.rotation), Math.sin(-box.rotation)];
  // Thin things, such as a quiet waveform, still need something to grab.
  return (
    Math.abs(dx * c - dy * s) <= Math.max(box.size[0], 12) / 2 && Math.abs(dx * s + dy * c) <= Math.max(box.size[1], 12) / 2
  );
}
/** The topmost component under the pointer. */
export const pick = (boxes: Box[], p: Point) => [...boxes].reverse().find((b) => hit(b, p));

const SNAP = 6;
/** Square cells, this many per height, counted from the middle of the picture. */
export type Grid = { show: boolean; snap: boolean; rows: number };
/** The nearest grid line, or the middle, close enough to stick to. */
function near(at: number, length: number, cell: number | null): number | null {
  const middle = length / 2;
  const line = cell ? middle + Math.round((at - middle) / cell) * cell : middle;
  return Math.abs(line - at) <= (cell ? Math.min(SNAP, cell / 3) : SNAP) ? line : null;
}
const cellOf = (canvas: Point, grid: Grid) => (grid.snap ? canvas[1] / grid.rows : null);
export function snapPoint(p: Point, canvas: Point, grid: Grid, free: boolean): [number | null, number | null] {
  const cell = cellOf(canvas, grid);
  return free || !cell ? [null, null] : [near(p[0], canvas[0], cell), near(p[1], canvas[1], cell)];
}
/** Move a box by a distance: its middle sticks to the middle, its edges and middle to the grid. */
export function snap(box: Box, by: Point, canvas: Point, grid: Grid, free: boolean): { by: Point; lines: [number | null, number | null] } {
  const lines: [number | null, number | null] = [null, null];
  const cell = cellOf(canvas, grid);
  const out = by.map((d, k) => {
    if (free) return d;
    const half = box.rotation === 0 ? box.size[k] / 2 : 0;
    let best: { by: number; line: number } | null = null;
    const consider = (from: number, step: number | null) => {
      const line = near(from + d, canvas[k], step);
      if (line !== null && (!best || Math.abs(line - from - d) < Math.abs(best.by - d))) best = { by: line - from, line };
    };
    consider(box.center[k], null);
    if (cell && !best) for (const edge of half ? [-half, 0, half] : [0]) consider(box.center[k] + edge, cell);
    const found = best as { by: number; line: number } | null;
    if (!found) return d;
    lines[k as 0 | 1] = found.line;
    return found.by;
  }) as Point;
  return { by: out, lines };
}

const START: Point = [0.5, 0.5];
export function position(item: Item): [number | string, number | string] {
  if (Array.isArray(item.position)) return item.position as [number, number];
  return item.type === "spectrum" ? [0.5, 0.9] : START;
}
/** New position after a move in canvas pixels. Formulas are left alone. */
export function moved(item: Item, block: Block, by: Point, canvas: Point): Edit[] {
  const now = position(item);
  if (now.every((v) => typeof v === "string")) return [];
  const value = now.map((v, k) => (typeof v === "number" ? Number((v + by[k] / canvas[k]).toFixed(4)) : v));
  return [{ path: [block.list, block.index, "position"], value }];
}

const DEFAULTS: Record<string, number> = { image: 0.25, text: 32, shape: 0.2, radius: 0.25, width: 0.9 };
/** The value that the corner handles change, if it is a plain number. */
export function sizeOf(item: Item, block: Block): { key: string; value: number } | null {
  let key: string;
  let initial: number;
  if (block.list === "image" || block.list === "text") [key, initial] = ["size", DEFAULTS[block.list]];
  else if (block.list === "shape") [key, initial] = ["radius", DEFAULTS.shape];
  else if (block.list === "waveform") {
    key = item.type === "circular" || item.type === "ring" ? "radius" : "width";
    initial = DEFAULTS[key];
  } else return null;
  const value = item[key] ?? initial;
  return typeof value === "number" ? { key, value } : null;
}
export function resized(size: { key: string; value: number }, block: Block, ratio: number): Edit[] {
  const value = Math.max(size.value * ratio, size.key === "size" && block.list === "text" ? 4 : 0.01);
  return [{ path: [block.list, block.index, size.key], value: block.list === "text" ? Math.round(value) : tidy(Number(value.toFixed(4))) }];
}
export function canRotate(item: Item, block: Block): boolean {
  if (typeof (item.rotation ?? 0) !== "number") return false;
  return block.list === "image" || block.list === "text" || (block.list === "shape" && ["polygon", "cube", "prism", "pyramid"].includes(String(item.type)));
}
/** Angle in -pi..pi, to whole steps of 15 degrees with shift. */
export function turned(start: number, by: number, steps: boolean): number {
  let angle = start + by;
  const step = Math.PI / 12;
  if (steps) angle = Math.round(angle / step) * step;
  else if (Math.abs(angle) < 0.03) angle = 0;
  angle = Math.atan2(Math.sin(angle), Math.cos(angle));
  return Number(angle.toFixed(4));
}
export const itemOf = (doc: Doc, box: Box) => blockAt(doc, box.block) ?? {};
/** The largest area with this shape inside the space; null fills it. */
export function fit(space: Point, aspect: number | null): Point {
  if (!aspect) return space;
  const width = Math.min(space[0], space[1] * aspect);
  return [Math.floor(width), Math.floor(width / aspect)];
}
