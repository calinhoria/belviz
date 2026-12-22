import { listen } from "@tauri-apps/api/event";
import { useSyncExternalStore } from "react";
import {
  type Block, call, type Doc, type Edit, type EngineEvent, type Item, type Json, type List, type Outline,
  type Path, type Refused, refusal, type Reply, type Schema, type Song, type View,
} from "./api";
import type { Grid } from "./geometry";

/** What the inspector shows: a block, a part of the scene, or the scene itself. */
export type Part = "scene" | "feedback" | "post" | "foreground" | "script";
export type Selection = Block | Part;
/** A row of the layer list: `on` is the component an effect is shown under. */
export type Row = { block: Block; on: Block | null };
/** `lines` is for text stored as a list of lines. */
export type Code = { title: string; path: Path; lines?: boolean } | { title: string; effect: number };

type State = {
  ready: boolean;
  schema: Schema;
  view: View;
  selected: Selection;
  /** For a selected effect: the component it was picked on, as several can share it. */
  on: Block | null;
  /** More selected rows, besides `selected`. */
  also: Row[];
  code: Code | null;
  notice: { text: string; bad: boolean } | null;
  /** A preset that is valid but could not be drawn, such as a missing picture. */
  problem: string | null;
  stats: { fps: number; ms: number; size: [number, number] };
  song: Song;
  grid: Grid;
};
const silent: Song = { title: "", artist: "", duration: null, position: 0, playing: false, open: false };
function savedGrid(): Grid {
  try {
    return { show: false, snap: false, rows: 24, ...JSON.parse(localStorage.getItem("grid") ?? "{}") };
  } catch {
    return { show: false, snap: false, rows: 24 };
  }
}
let state = {
  ready: false,
  selected: "scene",
  on: null,
  also: [],
  code: null,
  notice: null,
  problem: null,
  stats: { fps: 0, ms: 0, size: [0, 0] },
  song: silent,
  grid: savedGrid(),
} as unknown as State;
const listeners = new Set<() => void>();

export const get = () => state;
export function patch(next: Partial<State>) {
  state = { ...state, ...next };
  listeners.forEach((f) => f());
}
const subscribe = (f: () => void) => {
  listeners.add(f);
  return () => listeners.delete(f);
};
export const useStore = <T,>(select: (s: State) => T): T => useSyncExternalStore(subscribe, () => select(state));

// Outlines arrive up to 30 times a second and only the canvas needs them.
let outlines: { size: [number, number]; list: Outline[] } = { size: [1, 1], list: [] };
const outlineListeners = new Set<() => void>();
export const useOutlines = () =>
  useSyncExternalStore(
    (f) => {
      outlineListeners.add(f);
      return () => outlineListeners.delete(f);
    },
    () => outlines,
  );
export function setGrid(next: Partial<Grid>) {
  const grid = { ...state.grid, ...next };
  localStorage.setItem("grid", JSON.stringify(grid));
  patch({ grid });
}
export const currentOutlines = () => outlines;

export const isBlock = (s: Selection): s is Block => typeof s === "object";
export const same = (a: Selection, b: Selection) =>
  isBlock(a) && isBlock(b) ? a.list === b.list && a.index === b.index : a === b;
export const items = (doc: Doc, list: List): Item[] => doc[list] ?? [];
/** Lists in the order they are drawn when no block has a `z`. */
const STACK: List[] = ["shape", "particles", "waveform", "image", "text"];
/** Components of every kind, from the highest to the lowest. */
export const layers = (doc: Doc): Block[] =>
  STACK.flatMap((list) => items(doc, list).map((item, index) => ({ list, index, z: Number(item.z ?? 0) })))
    .sort((a, b) => a.z - b.z)
    .map(({ list, index }) => ({ list, index }))
    .reverse();
export const blockAt = (doc: Doc, b: Block): Item | undefined => doc[b.list]?.[b.index];
export const isHidden = (view: View, b: Block) => view.hidden.some((h) => same(h, b));

export const targets = (effect: Item) => names(effect.apply_to);
export const excluded = (effect: Item) => names(effect.exclude);
function names(on: unknown): string[] {
  return typeof on === "string" ? [on] : Array.isArray(on) ? (on as string[]) : [];
}
/** Everything except effects and waveforms drawn by a MilkDrop script. */
export const takesEffects = (doc: Doc, b: Block) => b.list !== "effect" && !!blockAt(doc, b) && !blockAt(doc, b)?.milk;
/** Effects attached to a component, or the ones on the whole scene. */
export function effectsOn(doc: Doc, component: Block | null): number[] {
  const id = component && blockAt(doc, component)?.id;
  return items(doc, "effect").flatMap((e, i) => {
    const on = targets(e);
    if (!component) return on.length === 0 ? [i] : [];
    return (on.includes("all") && takesEffects(doc, component)) || (id && on.includes(id as string)) ? [i] : [];
  });
}
/** Whether an effect is drawn over what it is on, or behind it. */
export const inFront = (schema: Schema, effect: Item) =>
  effect.layer ? effect.layer === "front" : targets(effect).length > 0 || isWeather(schema, effect);
/** Effects as listed: the one drawn last comes first. */
export function effectRows(schema: Schema, doc: Doc, component: Block | null, front?: boolean): Block[] {
  const all = effectsOn(doc, component).reverse().map((index): Block => ({ list: "effect", index }));
  const over = (b: Block) => inFront(schema, blockAt(doc, b)!);
  return all.filter((b) => over(b) && front !== false).concat(all.filter((b) => !over(b) && front !== true));
}
/** Every row of the layer list, from the top of the picture to the bottom. */
export const allRows = (schema: Schema, doc: Doc): Row[] => [
  ...effectRows(schema, doc, null, true).map((block) => ({ block, on: null })),
  ...layers(doc).flatMap((on) => [{ block: on, on: null }, ...effectRows(schema, doc, on).map((block) => ({ block, on }))]),
  ...effectRows(schema, doc, null, false).map((block) => ({ block, on: null })),
];

/** Rain, snow and smoke cover the scene and can only leave layers out. */
export const isWeather = (schema: Schema, effect?: Item) => !!schema.effects.find((e) => e.name === effect?.type)?.atmosphere;
const capital = (s: string) => s.charAt(0).toUpperCase() + s.slice(1).replaceAll("_", " ");
/** What a block is called in the interface. */
export function blockName(doc: Doc, b: Block): string {
  const item = blockAt(doc, b);
  if (!item) return "";
  if (typeof item.id === "string") return item.id;
  switch (b.list) {
    case "text":
      return String(item.value ?? "Text").replace(/\$\{track\.(\w+)\}/g, "$1") || "Text";
    case "image":
      return String(item.source ?? "").includes("${track.cover}") ? "cover" : (String(item.source).split("/").pop() ?? "Image");
    case "shape":
    case "effect":
      return capital(String(item.type));
    case "waveform":
      return item.type === "spectrum" ? "Spectrum" : item.type === "ring" ? "Spectrum ring" : `${capital(String(item.type))} wave`;
    case "particles":
      return "Particles";
  }
}

function show(view: View, select?: Block | null, also: Row[] = state.also) {
  let selected = select ?? state.selected;
  if (isBlock(selected) && !blockAt(view.doc, selected)) selected = "scene";
  if (!isBlock(selected) && selected !== "scene" && selected !== "script" && !view.doc[selected]) selected = "scene";
  let code = state.code;
  if (code && "effect" in code && !view.doc.effect?.[code.effect]?.shader) code = null;
  if (code && "path" in code && code.path[0] === "foreground" && !view.doc.foreground) code = null;
  also = isBlock(selected) ? also.filter((r) => blockAt(view.doc, r.block)) : [];
  patch({ view, selected, code, also, on: same(selected, state.selected) ? state.on : null });
}
export const fail = (e: unknown) => patch({ notice: { text: refusal(e).message, bad: true } });

// One command at a time, so answers can never arrive out of order.
let queue: Promise<unknown> = Promise.resolve();
export function enqueue<T>(job: () => Promise<T>): Promise<T> {
  const next = queue.then(job, job);
  queue = next.catch(() => undefined);
  return next;
}
/** Commands that leave every block in its place. */
const STILL = ["hide", "set", "exclude", "toggle", "save_document"];
/**
 * Run an editing command and show its result or the reason it was refused.
 * `stay` keeps the selection instead of moving to the new block.
 */
export async function run(command: string, args?: Record<string, unknown>, stay = false): Promise<Refused | null> {
  flush();
  try {
    const reply = await enqueue(() => call<Reply>(command, args));
    const also = stay || STILL.includes(command) ? state.also : (reply.also ?? []).map((block) => ({ block, on: null }));
    show(reply.view, stay ? null : reply.select, also);
    if (state.notice?.bad) patch({ notice: null });
    return null;
  } catch (e) {
    fail(e);
    return refusal(e);
  }
}
/** Like `run`, but the caller shows the refusal next to the control. */
export const commit = (path: Path, value: Json) => commitAll([{ path, value }]);
export async function commitAll(edits: Edit[]): Promise<Refused | null> {
  flush();
  try {
    const reply = await enqueue(() => call<Reply>("set", { edits, gesture: null }));
    show(reply.view);
    return null;
  } catch (e) {
    return refusal(e);
  }
}

let gestures = Date.now();
export const newGesture = () => ++gestures;
let pending: { edits: Edit[]; gesture: number } | null = null;
let sending = false;
/** Values during a drag. Only the newest is kept while one is being applied. */
export function drag(edits: Edit[], gesture: number) {
  if (pending && pending.gesture !== gesture) flush();
  pending = { edits, gesture };
  if (!sending) void send();
}
async function send() {
  sending = true;
  while (pending) {
    const now = pending;
    pending = null;
    try {
      const reply = await enqueue(() => call<Reply>("set", now));
      show(reply.view);
    } catch (e) {
      fail(e);
    }
  }
  sending = false;
}
function flush() {
  if (!pending) return;
  const now = pending;
  pending = null;
  enqueue(() => call<Reply>("set", now)).then((r) => show(r.view), fail);
}

export const select = (selected: Selection, on: Block | null = null) => patch({ selected, on, also: [] });
/** Every selected row; the first one is shown in the properties. */
export const selection = (s: State = state): Row[] => (isBlock(s.selected) ? [{ block: s.selected, on: s.on }, ...s.also] : []);
const setSelection = ([first, ...also]: Row[]) => patch({ selected: first?.block ?? "scene", on: first?.on ?? null, also });
/** A shared effect has a row on each of its components. */
function isRow(doc: Doc, r: Row, block: Block, on?: Block | null): boolean {
  if (!same(r.block, block)) return false;
  const picked = block.list === "effect" && r.on && effectsOn(doc, r.on).includes(block.index);
  return !picked || (!!on && same(on, r.on!));
}
export const isSelected = (s: State, block: Block, on?: Block | null) => selection(s).some((r) => isRow(s.view.doc, r, block, on));
/** Add a row to the selection, or take it out. */
export function toggleRow(row: Row) {
  const now = selection();
  const rest = now.filter((r) => !isRow(state.view.doc, r, row.block, row.on));
  setSelection(rest.length < now.length ? rest : [row, ...now]);
}
/** Select every row from the current one to this one. */
export function selectTo(row: Row) {
  const { schema, view, selected, on } = state;
  const all = allRows(schema, view.doc);
  const at = (block: Block, on: Block | null) => all.findIndex((r) => isRow(view.doc, { block, on }, r.block, r.on));
  const from = isBlock(selected) ? at(selected, on) : -1;
  const to = at(row.block, row.on);
  if (from < 0 || to < 0) return select(row.block, row.on);
  const between = all.slice(Math.min(from, to), Math.max(from, to) + 1);
  setSelection([all[from], ...between.filter((r) => r !== all[from])]);
}

const effectCount = (doc: Doc) => items(doc, "effect").length;
/** Delete rows as one step. What else was selected stays selected. */
export async function remove(rows: Row[]) {
  if (!rows.length) return;
  const before = state;
  if (await run("remove", { rows })) return;
  const { doc } = state.view;
  const kept = before.selected;
  if (!isBlock(kept)) return;
  const gone = rows.some((r) => isRow(before.view.doc, r, kept, before.on));
  // Effects can also go away together with a component.
  const lost = kept.list === "effect" && effectCount(before.view.doc) - effectCount(doc) !== rows.filter((r) => r.block.list === "effect").length;
  if (gone || lost) return select("scene");
  const by = rows.filter((r) => r.block.list === kept.list && r.block.index < kept.index).length;
  select({ list: kept.list, index: kept.index - by }, null);
}
/** Weather is one for the whole scene, so it has no copies. */
export const canCopy = (block: Block) => !isWeather(state.schema, blockAt(state.view.doc, block));
/** Copy rows as one step and select the copies. Components bring their effects. */
export async function duplicate(rows: Row[]) {
  const parts = rows.filter((r) => r.block.list !== "effect");
  const picked = (parts.length ? parts : rows).filter((r) => canCopy(r.block));
  const blocks = picked.map((r) => r.block).filter((b, i, all) => all.findIndex((o) => same(o, b)) === i);
  if (!blocks.length) return;
  if (await run("duplicate", { blocks })) return;
  if (blocks.length === 1 && picked[0].on) patch({ on: picked[0].on });
}
export const hide = (rows: Row[], on: boolean) => run("hide", { blocks: rows.map((r) => r.block), on });
/** Split a shared effect and stay on the copy of the component it was picked on. */
export async function separate(effect: number, on: Block | null) {
  if (await run("separate", { effect })) return;
  const own = on && effectsOn(state.view.doc, on).find((i) => i >= effect);
  if (typeof own === "number" && isBlock(state.selected) && state.selected.list === "effect") select({ list: "effect", index: own }, on);
}
export const openCode = (code: Code) => patch({ code });

export async function start() {
  await listen<EngineEvent>("engine", ({ payload: e }) => {
    switch (e.type) {
      case "outlines":
        outlines = { size: e.size, list: e.outlines };
        outlineListeners.forEach((f) => f());
        break;
      case "stats":
        patch({ stats: e });
        break;
      case "problem":
        patch({ problem: e.message });
        break;
      case "song":
        patch({ song: e });
    }
  });
  await listen<Refused>("refused", (e) => fail(e.payload));
  const { schema, view } = await call<{ schema: Schema; view: View }>("start");
  patch({ ready: true, schema, view });
}
