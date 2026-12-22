import { closestCenter, type Collision, DndContext, KeyboardSensor, type Over, PointerSensor, useDroppable, useSensor, useSensors } from "@dnd-kit/core";
import { SortableContext, sortableKeyboardCoordinates, useSortable, verticalListSortingStrategy } from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import { AudioWaveform, Circle, CodeXml, Copy, Eye, EyeOff, Image, Layers2, Plus, Sparkles, Trash2, Type, WandSparkles, Box, Globe, Hexagon, Pyramid, Triangle } from "lucide-react";
import { type MouseEvent, type ReactNode, useState } from "react";
import { type Block, call, type List, refusal } from "./api";
import { capital } from "./Fields";
import { blockAt, blockName, canCopy, duplicate, effectRows, fail, get, hide, inFront, isBlock, isHidden, isSelected, isWeather, layers, type Part, remove, run, same, select, selection, selectTo, takesEffects, toggleRow, useStore } from "./store";
import { cn, IconButton, Menu, MenuItem, MenuLabel, MenuLine } from "./ui";

const ICONS: Record<List, typeof Image> = {
  image: Image, text: Type, shape: Circle, waveform: AudioWaveform, particles: Sparkles, effect: WandSparkles,
};
const keyOf = (b: Block, parent = "") => `${parent}/${b.list}:${b.index}`;

const SCENE = "scene";
/** Where a row is: `on` is the component holding an effect, null for the scene. */
type Place = { block: Block | null; on?: Block | null };
const place = (o: { data: { current?: unknown } } | null) => o?.data.current as Place | undefined;
/** The layer an effect would land on when dropped here. */
const holder = (p: Place) => (p.block?.list === "effect" ? (p.on ?? null) : p.block);
const holderKey = (b: Block | null) => (b ? keyOf(b) : SCENE);

/** Buttons of a row: all of them appear together, also while its menu is open, so none changes place. */
const QUICK =
  "h-6 w-0 overflow-hidden opacity-0 [&_svg]:size-3.5 group-hover:w-6 group-hover:opacity-100 group-has-[:focus-visible]:w-6 group-has-[:focus-visible]:opacity-100 group-has-[[data-state=open]]:w-6 group-has-[[data-state=open]]:opacity-100";

function EffectMenu({ on, name }: { on: Block | null; name: string }) {
  const schema = useStore((s) => s.schema);
  return (
    <Menu
      trigger={
        <IconButton label={`Add an effect to ${name}`} className={QUICK}>
          <Plus />
        </IconButton>
      }
    >
      {schema.effects.filter((e) => (on ? !e.atmosphere : !e.layers)).map((e) => (
        <MenuItem key={e.name} onSelect={() => void run("add_effect", { kind: e.name, on })}>{capital(e.name)}</MenuItem>
      ))}
    </Menu>
  );
}

function Line({ block, parent, on, drop, depth = 0 }: { block: Block; parent: string; on?: Block | null; drop?: boolean; depth?: number }) {
  const view = useStore((s) => s.view);
  const active = useStore((s) => isSelected(s, block, on));
  const { attributes, listeners, setNodeRef, transform, transition, isDragging } = useSortable({ id: keyOf(block, parent), data: { block, on } satisfies Place });
  const Icon = ICONS[block.list];
  const hidden = isHidden(view, block);
  const name = blockName(view.doc, block);
  const behind = useStore((s) => !!on && !inFront(s.schema, blockAt(s.view.doc, block) ?? {}));
  const row = { block, on: on ?? null };
  const pick = (e: MouseEvent) => {
    if (e.shiftKey) selectTo(row);
    else if (e.metaKey || e.ctrlKey) toggleRow(row);
    else select(block, on);
  };
  return (
    <div
      ref={setNodeRef}
      data-testid={`layer-${block.list}-${block.index}`}
      style={{ transform: CSS.Translate.toString(transform), transition }}
      className={cn("group flex h-7 items-center rounded-md pr-0.5 hover:bg-raised has-[[data-state=open]]:bg-raised", active && "bg-[#33435a] hover:bg-[#33435a] has-[[data-state=open]]:bg-[#33435a]", drop && "ring-1 ring-accent ring-inset", isDragging && "z-10 bg-raised opacity-90")}
    >
      <button
        type="button"
        {...attributes}
        {...listeners}
        role="button"
        aria-roledescription={undefined}
        aria-pressed={active}
        onClick={pick}
        className="flex h-full min-w-0 flex-1 items-center gap-2 rounded-md text-left"
        style={{ paddingLeft: 8 + depth * 20 }}
      >
        <Icon className="size-3.5 shrink-0 text-soft" />
        <span className={cn("truncate", hidden && "text-soft line-through")}>{name}</span>
        {behind && <span className="text-xs text-soft group-hover:hidden group-has-[[data-state=open]]:hidden">behind</span>}
      </button>
      {takesEffects(view.doc, block) && <EffectMenu on={block} name={name} />}
      {canCopy(block) && (
        <IconButton label={`Duplicate ${name}`} className={QUICK} onClick={() => void duplicate([row])}>
          <Copy />
        </IconButton>
      )}
      <IconButton label={`Delete ${name}`} className={cn(QUICK, "hover:text-danger")} onClick={() => void remove([row])}>
        <Trash2 />
      </IconButton>
      <IconButton
        label={`${hidden ? "Show" : "Hide"} ${name}`}
        className={cn(QUICK, hidden && "w-6 opacity-100")}
        onClick={() => void hide([row], !hidden)}
      >
        {hidden ? <EyeOff /> : <Eye />}
      </IconButton>
    </div>
  );
}
function Sortable({ blocks, parent, children }: { blocks: Block[]; parent: string; children: ReactNode }) {
  return (
    <SortableContext items={blocks.map((b) => keyOf(b, parent))} strategy={verticalListSortingStrategy}>
      {children}
    </SortableContext>
  );
}
function PartLine({ part, label, icon: Icon }: { part: Part; label: string; icon: typeof Image }) {
  const active = useStore((s) => s.selected === part);
  return (
    <button
      type="button"
      aria-pressed={active}
      onClick={() => select(part)}
      className={cn("flex h-7 w-full items-center gap-2 rounded-md px-2 text-left hover:bg-raised", active && "bg-[#33435a] hover:bg-[#33435a]")}
    >
      <Icon className="size-3.5 text-soft" />
      {label}
    </button>
  );
}

function SceneLine({ drop }: { drop: boolean }) {
  const { setNodeRef } = useDroppable({ id: SCENE, data: { block: null } satisfies Place });
  return (
    <div ref={setNodeRef} data-testid="layer-scene" className={cn("group flex items-center rounded-md pr-0.5", drop && "ring-1 ring-accent ring-inset")}>
      <PartLine part="scene" label="Scene" icon={Layers2} />
      <EffectMenu on={null} name="the scene" />
    </div>
  );
}

export function AddMenu({ trigger }: { trigger: ReactNode }) {
  const schema = useStore((s) => s.schema);
  const selected = useStore((s) => s.selected);
  const doc = useStore((s) => s.view.doc);
  const on = isBlock(selected) && takesEffects(doc, selected) ? selected : null;
  const add = (list: List, kind?: string) => void run("add", { list, kind: kind ?? null });
  const picture = async () => {
    try {
      const file = await call<string | null>("pick_file", { accept: "image" });
      if (file) await run("add_image", { path: file });
    } catch (e) {
      fail(refusal(e));
    }
  };
  return (
    <Menu trigger={trigger}>
      <MenuItem onSelect={() => add("image")}><Image /> Cover of the song</MenuItem>
      <MenuItem onSelect={() => void picture()}><Image /> Image file…</MenuItem>
      <MenuItem onSelect={() => add("text")}><Type /> Text</MenuItem>
      <MenuLine />
      <MenuItem onSelect={() => add("shape", "circle")}><Circle /> Circle</MenuItem>
      <MenuItem onSelect={() => add("shape", "polygon")}><Hexagon /> Polygon</MenuItem>
      <MenuItem onSelect={() => add("shape", "sphere")}><Globe /> Sphere</MenuItem>
      <MenuItem onSelect={() => add("shape", "cube")}><Box /> Cube</MenuItem>
      <MenuItem onSelect={() => add("shape", "prism")}><Triangle /> Prism</MenuItem>
      <MenuItem onSelect={() => add("shape", "pyramid")}><Pyramid /> Pyramid</MenuItem>
      <MenuItem onSelect={() => add("waveform", "linear")}><AudioWaveform /> Wave line</MenuItem>
      <MenuItem onSelect={() => add("waveform", "circular")}><AudioWaveform /> Wave circle</MenuItem>
      <MenuItem onSelect={() => add("waveform", "spectrum")}><AudioWaveform /> Spectrum bars</MenuItem>
      <MenuItem onSelect={() => add("waveform", "ring")}><AudioWaveform /> Spectrum ring</MenuItem>
      <MenuItem onSelect={() => add("particles")}><Sparkles /> Particles</MenuItem>
      <MenuLine />
      <MenuLabel>Effect on {on ? blockName(doc, on) : "the whole scene"}</MenuLabel>
      {schema.effects.filter((e) => !e.atmosphere && (on || !e.layers)).map((e) => (
        <MenuItem key={e.name} onSelect={() => void run("add_effect", { kind: e.name, on })}>
          <WandSparkles /> {capital(e.name)}
        </MenuItem>
      ))}
      <MenuLine />
      <MenuLabel>Weather over everything</MenuLabel>
      {schema.effects.filter((e) => e.atmosphere).map((e) => (
        <MenuItem key={e.name} onSelect={() => void run("add_effect", { kind: e.name, on: null })}>
          <WandSparkles /> {capital(e.name)}
        </MenuItem>
      ))}
    </Menu>
  );
}

export function Layers() {
  const doc = useStore((s) => s.view.doc);
  const schema = useStore((s) => s.schema);
  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 5 } }),
    useSensor(KeyboardSensor, {
      coordinateGetter: sortableKeyboardCoordinates,
      // Enter selects; Space lifts a row to move it with the arrows.
      keyboardCodes: { start: ["Space"], cancel: ["Escape"], end: ["Space", "Enter"] },
    }),
  );
  const [drop, setDrop] = useState<string | null>(null);
  /** The layer an effect is being moved to, if it is another one. */
  const target = (active: { data: { current?: unknown } }, over: Over | null) => {
    const [a, b] = [place(active), place(over)];
    if (a?.block?.list !== "effect" || !b) return undefined;
    const to = holder(b);
    return holderKey(to) === holderKey(a.on ?? null) ? undefined : { effect: a.block.index, from: a.on ?? null, to };
  };
  /** Drawn last is listed first, as in other editors. */
  const stack = layers(doc);
  const [top, bottom] = [effectRows(schema, doc, null, true), effectRows(schema, doc, null, false)];
  return (
    <nav aria-label="Layers" className="flex min-h-0 flex-col overflow-y-auto border-r border-line bg-panel">
      <header className="flex h-11 shrink-0 items-center justify-between border-b border-line pr-2 pl-3">
        <h2 className="text-base font-medium">Layers</h2>
        <AddMenu trigger={<IconButton label="Add a component or effect"><Plus /></IconButton>} />
      </header>
      <DndContext
        sensors={sensors}
        collisionDetection={(args): Collision[] => {
          // Effects can go to any layer that takes them, the rest among each other.
          const dragged = place(args.active)?.block;
          const list = dragged?.list;
          const weather = list === "effect" && isWeather(get().schema, blockAt(doc, dragged!));
          const allowed = args.droppableContainers.filter((c) => {
            const to = place(c);
            if (weather) return !!to && !holder(to);
            if (list !== "effect") return !!to?.block && to.block.list !== "effect";
            return !to?.block || to.block.list === "effect" || takesEffects(doc, to.block);
          });
          return closestCenter({ ...args, droppableContainers: allowed });
        }}
        onDragOver={({ active, over }) => {
          const move = target(active, over);
          setDrop(move ? holderKey(move.to) : null);
        }}
        onDragCancel={() => setDrop(null)}
        onDragEnd={({ active, over }) => {
          setDrop(null);
          const move = target(active, over);
          if (move) {
            return void run("move_effect", move).then((refused) => {
              const effect: Block = { list: "effect", index: move.effect };
              if (!refused && same(get().selected, effect)) select(effect, move.to);
            });
          }
          const [a, b] = [place(active)?.block, place(over)?.block];
          // Dropped on the scene itself: behind every component.
          if (a?.list === "effect" && !b && over) return void run("set", { edits: [{ path: ["effect", a.index, "layer"], value: "back" }], gesture: null });
          if (!a || !b || (a.list === "effect") !== (b.list === "effect") || same(a, b)) return;
          // The other selected components come along.
          const rest = selection().map((r) => r.block);
          const along = a.list !== "effect" && rest.some((r) => same(r, a)) ? rest.filter((r) => r.list !== "effect" && !same(r, a)) : [];
          void run("reorder", { blocks: [a, ...along], to: b });
        }}
      >
        {(top.length > 0 || !!doc.foreground) && (
          <div className="border-b border-line p-1.5" role="group" aria-label="Over everything">
            <Sortable blocks={top} parent="over">
              {top.map((e) => <Line key={e.index} block={e} parent="over" on={null} />)}
            </Sortable>
            {!!doc.foreground && <PartLine part="foreground" label="Foreground shader" icon={CodeXml} />}
          </div>
        )}
        <div className="p-1.5">
          {stack.length === 0 && (
            <div className="px-2 py-3 text-soft">
              <p>No components yet.</p>
              <AddMenu trigger={<button type="button" className="mt-1 rounded text-accent hover:underline">Add the first one</button>} />
            </div>
          )}
          <Sortable blocks={stack} parent="">
            {stack.map((block) => {
              const effects = effectRows(schema, doc, block);
              const parent = keyOf(block);
              return (
                <div key={parent}>
                  <Line block={block} parent="" drop={drop === parent} />
                  <Sortable blocks={effects} parent={parent}>
                    {effects.map((e) => <Line key={e.index} block={e} parent={parent} on={block} depth={1} />)}
                  </Sortable>
                </div>
              );
            })}
          </Sortable>
        </div>
        <div className="border-t border-line p-1.5">
          <SceneLine drop={drop === SCENE} />
          <Sortable blocks={bottom} parent="scene">
            {bottom.map((e) => <Line key={e.index} block={e} parent="scene" on={null} depth={1} />)}
          </Sortable>
          {!!doc.post && <PartLine part="post" label="Post-processing" icon={Sparkles} />}
          {!!doc.feedback && <PartLine part="feedback" label="Feedback" icon={Layers2} />}
          <PartLine part="script" label="Script" icon={CodeXml} />
        </div>
      </DndContext>
    </nav>
  );
}
