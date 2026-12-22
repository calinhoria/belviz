import type { Block, Edit, Item, Json, List, Path } from "./api";
import { type Box, type Point, position, toBox } from "./geometry";
import { blockAt, currentOutlines, get } from "./store";

const SIZES: Partial<Record<List, string[]>> = {
  image: ["size", "scale"], text: ["size", "scale"], shape: ["radius"], waveform: ["width", "radius", "amplitude"],
};
/**
 * How far the position must move, in canvas pixels, so that one corner of the
 * box stays in place when a size changes. `pin` is 0 or 1 for each axis: the
 * left or right edge and the top or bottom one.
 */
export function shift(item: Item, box: Box, key: string, from: number, to: number, canvas: Point, pin: Point): Point {
  const side = (k: 0 | 1) => 1 - 2 * pin[k];
  if (box.block.list === "image" || box.block.list === "text") {
    if (!from) return [0, 0];
    const [c, s] = [Math.cos(box.rotation), Math.sin(box.rotation)];
    const [x, y] = [(pin[0] - 0.5) * box.size[0], (pin[1] - 0.5) * box.size[1]];
    const corner = [box.center[0] + x * c - y * s, box.center[1] + x * s + y * c];
    const at = position(item).map((v, k) => (typeof v === "number" ? v * canvas[k] : corner[k]));
    return at.map((v, k) => (to / from - 1) * (v - corner[k])) as Point;
  }
  const round = box.block.list === "shape" || item.type === "circular" || item.type === "ring";
  const by = (to - from) * canvas[1];
  if (round) return [by * side(0), by * side(1)];
  if (key === "width") return [((to - from) * canvas[0] * side(0)) / 2, 0];
  return [0, item.type === "spectrum" && item.direction === "down" ? 0 : by * side(1)];
}
export function moveEdit(item: Item, block: Block, by: Point, canvas: Point): Edit[] {
  const now = position(item);
  if (now.every((v) => typeof v === "string") || (Math.abs(by[0]) < 1e-6 && Math.abs(by[1]) < 1e-6)) return [];
  const value = now.map((v, k) => (typeof v === "number" ? Number((v + by[k] / canvas[k]).toFixed(5)) : v)) as Json[];
  return [{ path: [block.list, block.index, "position"], value }];
}

let start: { gesture: number; item: Item; box: Box } | null = null;
/** The extra edit that keeps the left and top edges when a size is changed in the properties. */
export function keepCorner(path: Path, next: Json, fallback: number, gesture: number | null): Edit[] {
  const [list, index, key] = path as [List, number, string];
  if (path.length !== 3 || !SIZES[list]?.includes(key)) return [];
  const { size, list: outlines } = currentOutlines();
  if (!gesture || start?.gesture !== gesture) {
    const item = blockAt(get().view.doc, { list, index });
    const outline = outlines.find((o) => o.list === list && o.index === index);
    if (!item || !outline) return [];
    start = { gesture: gesture ?? 0, item, box: toBox(outline, size, size) };
  }
  const { item, box } = start;
  const [from, to] = [item[key] ?? fallback, next ?? fallback];
  if (typeof from !== "number" || typeof to !== "number") return [];
  // An alignment to the right keeps that edge instead.
  return moveEdit(item, { list, index }, shift(item, box, key, from, to, size, [item.align === "right" ? 1 : 0, 0]), size);
}
