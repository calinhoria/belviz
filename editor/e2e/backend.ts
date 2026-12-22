import type { Page } from "@playwright/test";
import fixture from "./fixture.json" with { type: "json" };

/**
 * Stands in for the Rust side: the real schema and document, with a small
 * version of the editing commands. The real ones are tested in Rust.
 */
export async function open(page: Page, change?: (view: typeof fixture.view) => void) {
  const data = structuredClone(fixture);
  change?.(data.view);
  await page.addInitScript((start) => {
    type Any = any;
    const callbacks = new Map<number, (e: unknown) => void>();
    const listeners: { event: string; id: number }[] = [];
    let next = 1;
    const view: Any = start.view;
    const past: string[] = [];
    let lastGesture: number | null = null;
    const w = window as Any;
    w.calls = [];
    const emit = (event: string, payload: unknown) =>
      listeners.filter((l) => l.event === event).forEach((l) => callbacks.get(l.id)?.({ event, id: l.id, payload }));
    w.emitEvent = emit;
    const sizes: Any = { image: (b: Any) => [1080 * b.size, 1080 * b.size], text: (b: Any) => [b.size * 6, b.size] };
    const outlines = () => {
      const list: Any[] = [];
      for (const l of ["shape", "particles", "waveform", "image", "text"]) {
        (view.doc[l] ?? []).forEach((b: Any, index: number) => {
          const [x, y] = b.position ?? [0.5, 0.5];
          const r = typeof b.radius === "number" ? b.radius : 0.2;
          list.push({
            list: l, index, center: [typeof x === "number" ? x : 0.5, typeof y === "number" ? y : 0.5],
            size: sizes[l]?.(b) ?? (l === "particles" ? [0, 0] : [2160 * r, 2160 * r]), rotation: typeof b.rotation === "number" ? b.rotation : 0,
          });
        });
      }
      emit("engine", { type: "outlines", size: [1920, 1080], outlines: list });
    };
    const refuse = (message: string, shaders: unknown[] = []) => Promise.reject({ message, shaders });
    const reply = (select: unknown = null) => {
      view.dirty = true;
      view.undo = past.length > 0;
      setTimeout(outlines);
      return { view: structuredClone(view), select };
    };
    const remember = () => past.push(JSON.stringify(view.doc));
    const commands: Record<string, (a: Any) => unknown> = {
      start: () => {
        setTimeout(() => {
          outlines();
          emit("engine", { type: "stats", fps: 60, ms: 8.4, size: [1920, 1080] });
        });
        return structuredClone(start);
      },
      set: ({ edits, gesture }) => {
        for (const { value } of edits) {
          if (String(value).includes("nope")) return refuse("unknown variable nope");
          if (String(value).includes("BROKEN")) return refuse("Line 2: no definition in scope", [{ part: "fragment", index: 0, line: 2, column: 1, message: "no definition in scope" }]);
        }
        if (gesture === null || gesture !== lastGesture) remember();
        lastGesture = gesture;
        for (const { path, value } of edits) {
          let at = view.doc;
          for (const step of path.slice(0, -1)) at = at[step];
          if (value === null) delete at[path.at(-1)];
          else at[path.at(-1)] = value;
        }
        return reply();
      },
      add: ({ list, kind }) => {
        remember();
        (view.doc[list] ??= []).push({ id: `${kind ?? list}-new`, ...(kind ? { type: kind } : {}), position: [0.5, 0.5], ...(list === "text" ? { value: "New", size: 64 } : {}), ...(list === "image" ? { source: "x.png", size: 0.4 } : {}) });
        return reply({ list, index: view.doc[list].length - 1 });
      },
      remove: ({ rows }) => {
        remember();
        const sorted = [...rows].sort((a: Any, b: Any) => b.block.index - a.block.index);
        for (const { block, on } of sorted) {
          const e = view.doc[block.list][block.index];
          if (on && Array.isArray(e.apply_to) && e.apply_to.length > 1) e.apply_to = e.apply_to.filter((t: string) => t !== view.doc[on.list][on.index].id);
          else view.doc[block.list].splice(block.index, 1);
        }
        return reply();
      },
      duplicate: ({ blocks }) => {
        remember();
        const sorted = [...blocks].sort((a: Any, b: Any) => b.index - a.index);
        for (const b of sorted) view.doc[b.list].splice(b.index + 1, 0, structuredClone(view.doc[b.list][b.index]));
        const copies = blocks.map((b: Any) => ({ list: b.list, index: b.index + 1 + blocks.filter((o: Any) => o.list === b.list && o.index < b.index).length }));
        return { ...reply(copies[0]), also: copies.slice(1) };
      },
      reorder: ({ blocks: [block], to }) => {
        remember();
        if (block.list !== to.list) return reply(block);
        view.doc[block.list].splice(to.index, 0, ...view.doc[block.list].splice(block.index, 1));
        return reply(to);
      },
      hide: ({ blocks, on }) => {
        view.hidden = view.hidden.filter((h: Any) => !blocks.some((b: Any) => b.list === h.list && b.index === h.index));
        if (on) view.hidden.push(...blocks);
        return reply();
      },
      toggle: ({ name, on }) => {
        remember();
        if (on) view.doc[name] = name === "foreground" ? { shader: "fn foreground(uv: vec2f) -> vec4f {\n}" } : {};
        else delete view.doc[name];
        return reply();
      },
      add_effect: ({ kind, on }) => {
        remember();
        view.doc.effect.push({ type: kind, ...(on ? { apply_to: view.doc[on.list][on.index].id } : {}) });
        return reply({ list: "effect", index: view.doc.effect.length - 1 });
      },
      move_effect: ({ effect, from, to }) => {
        remember();
        const e = view.doc.effect[effect];
        const id = (b: Any) => b && view.doc[b.list][b.index].id;
        const ids = [e.apply_to ?? []].flat().filter((i: string) => i !== id(from) && i !== id(to)).concat(to ? [id(to)] : []);
        if (to) e.apply_to = ids.length === 1 ? ids[0] : ids;
        else delete e.apply_to;
        return reply();
      },
      exclude: ({ effect, block, on }) => {
        remember();
        const e = view.doc.effect[effect];
        const b = view.doc[block.list][block.index];
        b.id ??= block.list;
        const list = [e.exclude ?? []].flat().filter((n: string) => n !== b.id);
        if (on) list.push(b.id);
        if (list.length) e.exclude = list;
        else delete e.exclude;
        return reply();
      },
      separate: ({ effect }) => {
        remember();
        const e = view.doc.effect[effect];
        view.doc.effect.splice(effect, 1, ...e.apply_to.map((apply_to: string) => ({ ...e, apply_to })));
        return reply();
      },
      undo: () => {
        if (past.length) view.doc = JSON.parse(past.pop()!);
        return reply();
      },
      save_document: () => {
        const r = reply();
        view.dirty = r.view.dirty = false;
        return r;
      },
      pick_file: () => "photo.png",
      add_image: () => commands.add({ list: "image" }),
    };
    w.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => undefined };
    w.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: "main" }, currentWebview: { windowLabel: "main", label: "main" } },
      transformCallback: (f: (e: unknown) => void) => {
        callbacks.set(next, f);
        return next++;
      },
      unregisterCallback: (id: number) => callbacks.delete(id),
      invoke: async (command: string, args: Any) => {
        if (command === "plugin:event|listen") {
          listeners.push({ event: args.event, id: args.handler });
          return args.handler;
        }
        if (command === "plugin:event|unlisten") return null;
        w.calls.push({ command, args });
        return commands[command]?.(args) ?? null;
      },
    };
  }, data);
  // The engine is a native view; a flat colour makes the opening visible.
  await page.addInitScript(() => document.addEventListener("DOMContentLoaded", () => (document.documentElement.style.background = "#3a2418")));
  await page.goto("/");
  await page.getByTestId("layer-image-0").waitFor();
  // The first layout measures the space before the canvas gets its size.
  await page.waitForFunction(() => document.querySelector("[data-testid=canvas]")!.clientWidth > 100);
}
export const calls = (page: Page, command: string) =>
  page.evaluate((c) => (window as any).calls.filter((x: any) => x.command === c).map((x: any) => x.args), command) as Promise<any[]>;
