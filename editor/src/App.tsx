import { redo, undo } from "@codemirror/commands";
import { EditorView } from "@codemirror/view";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { ChevronDown, FilePlus2, FolderOpen, Grid3x3, Redo2, Save, Undo2, X } from "lucide-react";
import { useEffect, useState } from "react";
import { call } from "./api";
import { ASPECTS, Canvas } from "./Canvas";
import { CodePanel } from "./CodePanel";
import { moved, type Point } from "./geometry";
import { Inspector } from "./Inspector";
import { Layers } from "./Layers";
import { blockAt, currentOutlines, drag, duplicate, fail, get, newGesture, patch, remove, run, select, selection, setGrid, useStore } from "./store";
import { openSong, Transport } from "./Transport";
import { Button, cn, IconButton, Menu, MenuItem, MenuLine } from "./ui";

const typing = () => {
  const e = document.activeElement as HTMLElement | null;
  return !!e && (e.isContentEditable || e.tagName === "TEXTAREA" || (e.tagName === "INPUT" && (e as HTMLInputElement).type !== "checkbox"));
};
/** Commands from the menu bar and their shortcuts. */
export async function command(name: string) {
  const inCode = !!document.activeElement?.closest(".cm-editor");
  switch (name) {
    case "new":
      return run("new_document", { template: "blank" });
    case "new-playing":
      return run("new_document", { template: "now-playing" });
    case "open":
      return run("open_document", { path: null });
    case "song":
      return openSong();
    case "save":
    case "save-as": {
      // Apply what is still being typed in a field.
      if (typing() && !inCode) (document.activeElement as HTMLElement).blur();
      const before = get().view.path;
      const refused = await run("save_document", { elsewhere: name === "save-as" });
      const { view } = get();
      if (!refused && !view.dirty && view.path) {
        patch({ notice: { text: before === view.path ? "Saved" : `Saved as ${view.title}`, bad: false } });
      }
      return;
    }
    case "undo":
    case "redo":
      // Text being typed has its own history.
      if (inCode) {
        const editor = EditorView.findFromDOM(document.activeElement as HTMLElement);
        if (editor) (name === "undo" ? undo : redo)(editor);
        return;
      }
      if (typing()) return void document.execCommand(name);
      return run(name);
    case "duplicate":
      return duplicate(selection());
  }
}

const ARROWS: Record<string, Point> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
let nudge = { gesture: 0, at: 0 };
function onKey(e: KeyboardEvent) {
  if (e.defaultPrevented || typing() || e.metaKey || e.ctrlKey || e.altKey) return;
  const focus = document.activeElement;
  const { view, song } = get();
  if (e.key === "Escape") return select("scene");
  if (e.key === " " && (focus === document.body || focus?.getAttribute("role") === "application") && song.open) {
    e.preventDefault();
    return void call("play", { on: !song.playing });
  }
  const rows = selection();
  if (!rows.length) return;
  if (e.key === "Backspace" || e.key === "Delete") {
    e.preventDefault();
    return void remove(rows);
  }
  const by = ARROWS[e.key];
  const parts = rows.filter((r) => r.block.list !== "effect");
  // Sliders and menus use the arrows themselves.
  if (!by || !parts.length || focus?.closest("[role=slider],[role=menu],[role=radiogroup]")) return;
  e.preventDefault();
  const now = performance.now();
  if (now - nudge.at > 800) nudge = { gesture: newGesture(), at: now };
  nudge.at = now;
  const step = e.shiftKey ? 10 : 1;
  // Whole pixels of a 1080-line picture, whatever it is drawn at.
  const [w, h] = currentOutlines().size;
  const size: Point = [(1080 * w) / h, 1080];
  drag(parts.flatMap(({ block }) => moved(blockAt(view.doc, block) ?? {}, block, [by[0] * step, by[1] * step], size)), nudge.gesture);
}

const PICTURES = /\.(png|jpe?g|webp|bmp|tga|dds)$/i;
const SONGS = /\.(mp3|wav|flac|ogg)$/i;
async function dropped(paths: string[]) {
  for (const path of paths) {
    if (PICTURES.test(path)) await run("add_image", { path });
    else if (SONGS.test(path)) await call("open_song", { path }).catch(fail);
    else if (/\.(belviz|milk)$/i.test(path)) await run("open_document", { path });
    else patch({ notice: { text: "Drop a preset, a song or a picture.", bad: true } });
  }
}

function Choice({ label, value, options, onChange }: { label: string; value: string; options: string[]; onChange: (v: string) => void }) {
  return (
    <Menu
      align="end"
      trigger={
        <Button variant="quiet" aria-label={`${label}: ${value}`} title={label} className="h-6 px-1.5">
          {value} <ChevronDown className="size-3" />
        </Button>
      }
    >
      {options.map((o) => (
        <MenuItem key={o} onSelect={() => onChange(o)} hint={o === value ? "✓" : undefined}>
          {o}
        </MenuItem>
      ))}
    </Menu>
  );
}
const QUALITY: Record<string, number | null> = { "1080p": 1080, "720p": 720, "Screen size": null };

export function App() {
  const ready = useStore((s) => s.ready);
  const [aspect, setAspect] = useState("16:9");
  const [quality, setQuality] = useState("1080p");
  const code = useStore((s) => s.code);
  const notice = useStore((s) => s.notice);
  useEffect(() => {
    window.addEventListener("keydown", onKey);
    const off = [
      listen<string>("menu", (e) => void command(e.payload)),
      getCurrentWebview().onDragDropEvent((e) => {
        if (e.payload.type === "drop") void dropped(e.payload.paths);
      }),
    ];
    return () => {
      window.removeEventListener("keydown", onKey);
      off.forEach((p) => void p.then((f) => f()));
    };
  }, []);
  useEffect(() => {
    if (!notice || notice.bad) return;
    const timer = setTimeout(() => patch({ notice: null }), 3000);
    return () => clearTimeout(timer);
  }, [notice]);
  if (!ready) return <div className="h-full bg-panel" />;
  return (
    <div className="grid h-full grid-cols-[232px_minmax(0,1fr)_308px] grid-rows-[44px_minmax(0,1fr)_28px]">
      <TopBar />
      <Layers />
      <main className={cn("grid min-h-0 min-w-0", code ? "grid-rows-[minmax(0,1fr)_minmax(0,1fr)]" : "grid-rows-[minmax(0,1fr)]")}>
        <Canvas aspect={aspect} />
        {code && <CodePanel key={JSON.stringify(code)} code={code} />}
      </main>
      <Inspector />
      <StatusBar>
        <Choice label="Shape of the preview" value={aspect} options={Object.keys(ASPECTS)} onChange={setAspect} />
        <Choice
          label="Size the preset is drawn at"
          value={quality}
          options={Object.keys(QUALITY)}
          onChange={(q) => {
            setQuality(q);
            void call("preview_height", { height: QUALITY[q] });
          }}
        />
      </StatusBar>
    </div>
  );
}

function TopBar() {
  const view = useStore((s) => s.view);
  return (
    <header className="col-span-3 grid grid-cols-[1fr_auto_1fr] items-center gap-4 border-b border-line bg-panel px-2">
      <div className="flex items-center gap-0.5">
        <Menu trigger={<IconButton label="New preset"><FilePlus2 /></IconButton>}>
          <MenuItem onSelect={() => void command("new")} hint="⌘N">Blank</MenuItem>
          <MenuItem onSelect={() => void command("new-playing")}>Cover, title and artist</MenuItem>
        </Menu>
        <IconButton label="Open a preset (⌘O)" onClick={() => void command("open")}><FolderOpen /></IconButton>
        <IconButton label="Save (⌘S)" onClick={() => void command("save")}><Save /></IconButton>
        <span className="mx-1 h-4 w-px bg-line" />
        <IconButton label="Undo (⌘Z)" disabled={!view.undo} onClick={() => void run("undo")}><Undo2 /></IconButton>
        <IconButton label="Redo (⇧⌘Z)" disabled={!view.redo} onClick={() => void run("redo")}><Redo2 /></IconButton>
      </div>
      <h1 className="max-w-80 truncate text-base" title={view.path ?? "Not saved yet"}>
        {view.title.replace(/\.belviz$/, "")}
        {view.dirty && <span className="text-soft"> (edited)</span>}
      </h1>
      <div className="flex min-w-0 justify-end">
        <Transport />
      </div>
    </header>
  );
}

function StatusBar({ children }: { children: React.ReactNode }) {
  const notice = useStore((s) => s.notice);
  const problem = useStore((s) => s.view.invalid ?? s.problem);
  const warnings = useStore((s) => s.view.warnings);
  const { fps, ms, size } = useStore((s) => s.stats);
  const bad = notice?.bad || (!notice && !!problem);
  const text = notice?.text ?? problem ?? (warnings.length ? `${warnings.length} parts of this preset are not supported: ${warnings[0]}` : "No problems");
  return (
    <footer className="col-span-3 flex items-center gap-3 border-t border-line bg-panel pr-2 pl-3 text-soft">
      <p role={bad ? "alert" : "status"} title={warnings.length && !notice ? warnings.join("\n") : text} className={cn("min-w-0 truncate select-text", bad && "text-danger")}>
        {text}
      </p>
      {notice?.bad && (
        <button type="button" aria-label="Dismiss" onClick={() => patch({ notice: null })} className="rounded hover:text-ink">
          <X className="size-3.5" />
        </button>
      )}
      <div className="ml-auto flex shrink-0 items-center gap-1">
        <GridMenu />
        {children}
        <span className="ml-2 tabular-nums" title={`Drawn at ${size[0]} × ${size[1]}`}>
          {fps.toFixed(0)} FPS, {ms.toFixed(1)} ms
        </span>
      </div>
    </footer>
  );
}

function GridMenu() {
  const grid = useStore((s) => s.grid);
  return (
    <Menu align="end" trigger={<IconButton label="Grid" active={grid.show || grid.snap}><Grid3x3 /></IconButton>}>
      <MenuItem onSelect={() => setGrid({ show: !grid.show })} hint={grid.show ? "On" : "Off"}>Show grid</MenuItem>
      <MenuItem onSelect={() => setGrid({ snap: !grid.snap })} hint={grid.snap ? "On" : "Off"}>Snap to grid</MenuItem>
      <MenuLine />
      {[12, 24, 36, 54].map((rows) => (
        <MenuItem key={rows} onSelect={() => setGrid({ rows, show: true })} hint={grid.rows === rows ? "✓" : ""}>
          {rows} rows
        </MenuItem>
      ))}
    </Menu>
  );
}
