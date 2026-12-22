import { ChevronRight, Code2, Copy, Eye, EyeOff, Plus, Trash2 } from "lucide-react";
import { type ReactNode, useState } from "react";
import type { Block, Field, Item } from "./api";
import { capital, Draft, FieldControl, Fields, Row } from "./Fields";
import { blockAt, blockName, canCopy, commit, duplicate, effectRows, excluded, get, hide, inFront, isBlock, isHidden, items, layers, openCode, type Part, remove, type Row as LayerRow, run, select, selection, separate, takesEffects, targets, useStore } from "./store";
import { Button, cn, IconButton, Menu, MenuItem, Switch } from "./ui";

const KINDS = { image: "Image", text: "Text", shape: "Shape", waveform: "Waveform", particles: "Particles", effect: "Effect" };

function Header({ title, kind, children }: { title: string; kind?: string; children?: ReactNode }) {
  return (
    <header className="flex h-11 shrink-0 items-center gap-2 border-b border-line pr-2 pl-3">
      <h2 className="truncate text-base font-medium">{title}</h2>
      {kind && <span className="shrink-0 text-soft">{kind}</span>}
      <div className="ml-auto flex">{children}</div>
    </header>
  );
}
export function Section({ title, action, children }: { title: string; action?: ReactNode; children?: ReactNode }) {
  return (
    <section className="border-b border-line px-3 py-2.5" aria-label={title}>
      <div className="mb-1 flex h-7 items-center justify-between">
        <h3 className="font-medium">{title}</h3>
        {action}
      </div>
      {children}
    </section>
  );
}
function BlockActions({ rows }: { rows: LayerRow[] }) {
  const hidden = useStore((s) => rows.every((r) => isHidden(s.view, r.block)));
  return (
    <>
      <IconButton label={hidden ? "Show" : "Hide while editing"} onClick={() => void hide(rows, !hidden)}>
        {hidden ? <EyeOff /> : <Eye />}
      </IconButton>
      {rows.some((r) => canCopy(r.block)) && (
        <IconButton label="Duplicate" onClick={() => void duplicate(rows)}>
          <Copy />
        </IconButton>
      )}
      <IconButton label="Delete" onClick={() => void remove(rows)}>
        <Trash2 />
      </IconButton>
    </>
  );
}

const LAYER: Field = { key: "layer", label: "Layer", help: "Behind or in front of what it is on", kind: "choice", default: "back", options: ["back", "front"] };
const COLOR: Field = { key: "color", label: "Color", help: "", kind: "color", default: "#FFFFFF", channels: false };

/** Which layers rain, snow or smoke touches. */
function AffectedLayers({ index }: { index: number }) {
  const doc = useStore((s) => s.view.doc);
  const left = excluded(items(doc, "effect")[index]);
  const list = layers(doc).filter((b) => takesEffects(doc, b));
  if (!list.length) return null;
  return (
    <div className="mt-3 border-t border-line pt-2" role="group" aria-label="Affected layers">
      <h4 className="mb-1 font-medium">Affected layers</h4>
      {list.map((block) => {
        const name = blockName(doc, block);
        const on = !left.includes(String(blockAt(doc, block)?.id ?? ""));
        return (
          <label key={`${block.list}${block.index}`} className="flex h-7 items-center justify-between gap-2">
            <span className={cn("truncate", !on && "text-soft")}>{name}</span>
            <Switch aria-label={name} checked={on} onCheckedChange={(next) => void run("exclude", { effect: index, block, on: !next }, true)} />
          </label>
        );
      })}
    </div>
  );
}

function EffectSettings({ index, holder = null }: { index: number; holder?: Block | null }) {
  const doc = useStore((s) => s.view.doc);
  const schema = useStore((s) => s.schema);
  const item = items(doc, "effect")[index];
  const effect = schema.effects.find((e) => e.name === item?.type);
  if (!item || !effect) return null;
  const on = targets(item);
  const path = ["effect", index];
  return (
    <>
      <FieldControl field={{ ...COLOR, default: effect.color } as Field} value={item.color} path={[...path, "color"]} />
      <Fields fields={effect.params} item={item} path={path} />
      <FieldControl field={{ ...LAYER, default: inFront(schema, { ...item, layer: null }) ? "front" : "back" } as Field} value={item.layer} path={[...path, "layer"]} />
      {effect.atmosphere && <AffectedLayers index={index} />}
      {(on.length > 1 || on[0] === "all") && (
        <div className="mt-2 flex items-center gap-2">
          <p className="flex-1 text-soft">Shared by {on[0] === "all" ? "every component" : on.join(", ")}. Changes here apply to all of them.</p>
          <Button title="Gives each component its own copy" onClick={() => void separate(index, holder)}>Make separate</Button>
        </div>
      )}
      <div className="mt-2 flex gap-2">
        {typeof item.shader === "string" ? (
          <>
            <Button onClick={() => openCode({ title: String(item.shader), effect: index })}>
              <Code2 className="size-4" /> Edit shader
            </Button>
            <Button onClick={() => void run("set", { edits: [{ path: [...path, "shader"], value: null }], gesture: null })}>Use built-in</Button>
          </>
        ) : (
          <Button title="Saves a copy of the built-in shader next to your preset" onClick={() => void run("customise", { effect: index })}>
            <Code2 className="size-4" /> Customise shader
          </Button>
        )}
      </div>
    </>
  );
}

function Effects({ on }: { on: Block | null }) {
  const doc = useStore((s) => s.view.doc);
  const schema = useStore((s) => s.schema);
  const view = useStore((s) => s.view);
  const list = effectRows(schema, doc, on).map((b) => b.index);
  const [open, setOpen] = useState<number | null>(list.length === 1 ? list[0] : null);
  return (
    <Section
      title="Effects"
      action={
        <Menu align="end" trigger={<IconButton label="Add an effect"><Plus /></IconButton>}>
          {schema.effects.filter((e) => (on ? !e.atmosphere : !e.layers)).map((e) => (
            <MenuItem
              key={e.name}
              onSelect={async () => {
                // Stay on the component; only open the new effect's settings.
                const refused = await run("add_effect", { kind: e.name, on }, true);
                if (!refused) setOpen(items(get().view.doc, "effect").length - 1);
              }}
            >
              {capital(e.name)}
            </MenuItem>
          ))}
        </Menu>
      }
    >
      {list.length === 0 && <p className="text-soft">None yet. Add one, or drag one here in Layers.</p>}
      {list.map((i) => {
        const block: Block = { list: "effect", index: i };
        const shared = targets(items(doc, "effect")[i]).length;
        return (
          <div key={i} className="-mx-1 rounded-md">
            <div className="flex h-7 items-center rounded-md pl-1 hover:bg-raised">
              <button type="button" aria-expanded={open === i} className="flex h-full min-w-0 flex-1 items-center gap-1 text-left" onClick={() => setOpen(open === i ? null : i)}>
                <ChevronRight className={cn("size-3.5 text-soft transition-transform", open === i && "rotate-90")} />
                <span className={cn("truncate", isHidden(view, block) && "text-soft")}>{blockName(doc, block)}</span>
                {shared > 1 && <span className="text-soft">on {shared} components</span>}
              </button>
              <BlockActions rows={[{ block, on }]} />
            </div>
            {open === i && (
              <div className="px-1 pt-1 pb-3">
                <EffectSettings index={i} holder={on} />
              </div>
            )}
          </div>
        );
      })}
    </Section>
  );
}

function CodeRow({ label, path, lines }: { label: string; path: (string | number)[]; lines?: boolean }) {
  return (
    <Row label={label}>
      <Button onClick={() => openCode({ title: label, path, ...(lines ? { lines } : {}) })}>
        <Code2 className="size-4" /> Edit
      </Button>
    </Row>
  );
}
function Toggle({ part, title, help }: { part: "feedback" | "post" | "foreground"; title: string; help: string }) {
  const on = useStore((s) => !!s.view.doc[part]);
  const milkdrop = useStore((s) => s.view.milkdrop);
  // MilkDrop presets are built around their feedback.
  const fixed = milkdrop && part === "feedback";
  return (
    <div className="flex min-h-7 items-center gap-2 py-1">
      <button type="button" disabled={!on} onClick={() => select(part)} className="min-w-0 flex-1 rounded text-left enabled:hover:underline">
        {title}
        <span className="block text-xs text-soft">{help}</span>
      </button>
      <Switch
        aria-label={title}
        checked={on}
        disabled={fixed}
        onCheckedChange={async (next) => {
          if (!(await run("toggle", { name: part, on: next })) && next) select(part);
        }}
      />
    </div>
  );
}

function Scene() {
  const doc = useStore((s) => s.view.doc);
  const milkdrop = useStore((s) => s.view.milkdrop);
  const [error, setError] = useState<string | null>(null);
  return (
    <>
      <Header title="Scene" />
      <Section title="Preset">
        <Row label="Name" error={error}>
          <Draft
            aria-label="Name"
            value={doc.name}
            onCommit={async (name) => {
              const refused = await commit(["name"], name);
              setError(refused?.message ?? null);
              return refused?.message ?? null;
            }}
          />
        </Row>
        {!milkdrop && <CodeRow label="Background" path={["fragment"]} />}
        {milkdrop && (
          <>
            <p className="py-1 text-soft">Imported from MilkDrop. You can edit its code and add your own components. It saves as a .belviz file.</p>
            {typeof doc.milk_warp_source === "string" && <CodeRow label="Warp shader" path={["milk_warp_source"]} />}
            {typeof doc.milk_comp_source === "string" && <CodeRow label="Final shader" path={["milk_comp_source"]} />}
            {Array.isArray(doc.per_pixel) && <CodeRow label="Per pixel" path={["per_pixel"]} lines />}
          </>
        )}
        <Row label="Script">
          <Button onClick={() => select("script")}>Edit variables</Button>
        </Row>
      </Section>
      <Effects on={null} />
      <Section title="Picture">
        <Toggle part="feedback" title="Feedback" help="Leaves moving trails" />
        <Toggle part="post" title="Post-processing" help="Glow, blur and colors" />
        <Toggle part="foreground" title="Foreground shader" help="Your own code over everything" />
      </Section>
    </>
  );
}
function PartSettings({ part }: { part: Exclude<Part, "scene"> }) {
  const doc = useStore((s) => s.view.doc);
  const schema = useStore((s) => s.schema);
  const back = <Button variant="quiet" onClick={() => select("scene")}>Scene</Button>;
  if (part === "script") {
    return (
      <>
        <Header title="Script">{back}</Header>
        <Section title="Variables for formulas">
          <p className="pb-1 text-soft">Values you set here can be used in every formula.</p>
          <CodeRow label="At the start" path={["script", "init"]} />
          <CodeRow label="Every frame" path={["script", "frame"]} />
          <CodeRow label="On each beat" path={["script", "beat"]} />
        </Section>
      </>
    );
  }
  if (part === "foreground") {
    const item = (doc.foreground ?? {}) as Item;
    const texture: Field = { key: "texture", label: "Texture", help: "Read it with fg_tex(uv)", kind: "file", accept: "image", special: [] };
    const coarse: Field = { key: "coarse", label: "Coarse", help: "Drawn this many times smaller and enlarged, for soft light", kind: "plain", min: 1, max: 8, step: 1, default: 1 } as Field;
    return (
      <>
        <Header title="Foreground shader">{back}</Header>
        <Section title="Drawn over everything">
          <CodeRow label="Shader" path={["foreground", "shader"]} />
          <FieldControl field={texture} value={item.texture} path={["foreground", "texture"]} />
          <FieldControl field={coarse} value={item.coarse} path={["foreground", "coarse"]} />
        </Section>
      </>
    );
  }
  return (
    <>
      <Header title={part === "post" ? "Post-processing" : "Feedback"}>{back}</Header>
      <div className="px-3 py-2.5">
        <Fields fields={schema.singles[part]} item={(doc[part] ?? {}) as Item} path={[part]} />
      </div>
    </>
  );
}

export function Inspector() {
  const selected = useStore((s) => s.selected);
  const holder = useStore((s) => s.on);
  const doc = useStore((s) => s.view.doc);
  const schema = useStore((s) => s.schema);
  const item = isBlock(selected) ? blockAt(doc, selected) : undefined;
  const also = useStore((s) => s.also);
  let body: ReactNode;
  if (also.length && isBlock(selected)) {
    const rows = selection();
    body = (
      <>
        <Header title={`${rows.length} layers selected`}>
          <BlockActions rows={rows} />
        </Header>
        <ul className="px-3 py-2.5">
          {rows.map(({ block, on }) => (
            <li key={`${block.list}${block.index}${on?.list}${on?.index}`} className="truncate leading-6">
              {blockName(doc, block)} <span className="text-soft">{on ? `on ${blockName(doc, on)}` : KINDS[block.list]}</span>
            </li>
          ))}
        </ul>
        <p className="px-3 text-soft">Drag in the preview or use the arrow keys to move them together. Click one layer to change its properties.</p>
      </>
    );
  } else if (!isBlock(selected) || !item) {
    body = isBlock(selected) || selected === "scene" ? <Scene /> : <PartSettings part={selected} />;
  } else {
    const key = `${selected.list}${selected.index}`;
    const fields = selected.list === "effect" ? null : schema.lists[selected.list];
    const help = selected.list === "effect" ? schema.effects.find((e) => e.name === item.type)?.help : null;
    body = (
      <div key={key}>
        <Header title={blockName(doc, selected)} kind={KINDS[selected.list]}>
          <BlockActions rows={[{ block: selected, on: holder }]} />
        </Header>
        <div className="border-b border-line px-3 py-2.5">
          {help && <p className="pb-2 text-soft">{capital(help)}.</p>}
          {fields ? <Fields fields={fields} item={item} path={[selected.list, selected.index]} /> : <EffectSettings index={selected.index} holder={holder} />}
        </div>
        {takesEffects(doc, selected) && <Effects on={selected} />}
      </div>
    );
  }
  return (
    <aside aria-label="Properties" className="min-h-0 overflow-x-hidden overflow-y-auto border-l border-line bg-panel">
      {body}
    </aside>
  );
}
