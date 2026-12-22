import { invoke } from "@tauri-apps/api/core";

export type List = "image" | "text" | "shape" | "waveform" | "particles" | "effect";
export type Block = { list: List; index: number };
export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };
export type Item = { [key: string]: Json };
/** Numbers can be formulas such as `0.4+0.3*bass`. */
export type Value = number | string;
export type Path = (string | number)[];
export type Edit = { path: Path; value: Json };

export type Doc = Item & {
  name: string;
  fragment: string;
  script: { init: string; frame: string; beat: string; projectm?: boolean };
} & { [K in List]?: Item[] };

export type View = {
  doc: Doc;
  path: string | null;
  title: string;
  dirty: boolean;
  undo: boolean;
  redo: boolean;
  hidden: Block[];
  milkdrop: boolean;
  warnings: string[];
  invalid: string | null;
};
export type ShaderProblem = {
  part: "fragment" | "foreground" | "effect";
  index: number;
  line: number | null;
  column: number | null;
  message: string;
};
export type Refused = { message: string; shaders: ShaderProblem[] };

type NumberKind = { default: number; min: number; max: number; step: number };
export type Field = { key: string; label: string; help: string; group?: string | null; when?: [string, string[]] | null } & (
  | ({ kind: "number" } & NumberKind)
  | ({ kind: "plain" } & Omit<NumberKind, "default"> & { default: number | null })
  | { kind: "point"; default: [number, number] }
  | ({ kind: "triple" } & Omit<NumberKind, "default"> & { default: [number, number, number] })
  | { kind: "color"; default: string; channels: boolean }
  | { kind: "switch"; default: boolean }
  | { kind: "stops" }
  | { kind: "text"; placeholder: string; insert: string[] }
  | { kind: "choice"; default: string; options: string[] }
  | { kind: "file"; accept: string; special: string[] }
);
export type Effect = { name: string; help: string; color: string; /** Rain, snow and smoke: one for the whole scene. */ atmosphere: boolean; /** Only on layers, not on the scene. */ layers: boolean; params: Field[] };
export type Schema = {
  lists: Record<Exclude<List, "effect">, Field[]>;
  singles: Record<"feedback" | "post", Field[]>;
  effects: Effect[];
  variables: string[];
};
export type Outline = Block & { center: [number, number]; size: [number, number]; rotation: number };
export type EngineEvent =
  | { type: "outlines"; size: [number, number]; outlines: Outline[] }
  | { type: "stats"; fps: number; ms: number; size: [number, number] }
  | { type: "problem"; message: string | null }
  | ({ type: "song" } & Song);
export type Song = {
  title: string;
  artist: string;
  duration: number | null;
  position: number;
  playing: boolean;
  open: boolean;
};
export type Reply = { view: View; select: Block | null; /** Selected together with it. */ also?: Block[] };

export const call = <T,>(command: string, args?: Record<string, unknown>) => invoke<T>(command, args);

export function refusal(e: unknown): Refused {
  if (e && typeof e === "object" && "message" in e) {
    const r = e as Partial<Refused>;
    return { message: String(r.message), shaders: r.shaders ?? [] };
  }
  return { message: String(e), shaders: [] };
}
