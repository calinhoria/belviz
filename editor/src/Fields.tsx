import { ChevronDown, FolderOpen, Plus, RotateCcw, SquareFunction, X } from "lucide-react";
import { Fragment, type ReactNode, useEffect, useId, useRef, useState } from "react";
import { HexColorPicker } from "react-colorful";
import { call, type Edit, type Field, type Item, type Json, type List, type Path, refusal, type Value } from "./api";
import { blockAt, commitAll, currentOutlines, drag, enqueue, fail, get, newGesture, useStore } from "./store";
import { keepCorner } from "./resize";
import { Button, cn, IconButton, inputClass, Menu, MenuItem, Pop, Slider, Switch } from "./ui";

/** Enough digits to be exact for the engine, without noise. */
export const tidy = (n: number) => Number(n.toPrecision(6));
/** Short enough for a small box; the exact value is kept until it is edited. */
const brief = (n: number) => String(Number(n.toFixed(3)));
/** Text typed for a number: a plain number when it is one, else a formula. */
export function parseValue(text: string): Value {
  const t = text.trim();
  return t !== "" && Number.isFinite(Number(t)) ? Number(t) : t;
}
export const capital = (s: string) => (s.charAt(0).toUpperCase() + s.slice(1)).replaceAll("_", " ");

type RowProps = {
  label: string;
  help?: string;
  error?: string | null;
  /** Given when the value differs from the default. */
  onReset?: () => void;
  htmlFor?: string;
  children: ReactNode;
  below?: ReactNode;
};
export function Row({ label, help, error, onReset, htmlFor, children, below }: RowProps) {
  return (
    <div className="group py-0.5">
      <div className="flex items-center gap-2">
        <label htmlFor={htmlFor} title={help || undefined} className="flex w-[88px] shrink-0 items-center text-soft">
          <span className="truncate">{capital(label)}</span>
          {onReset && (
            <button
              type="button"
              aria-label={`Reset ${label}`}
              title="Back to the default"
              onClick={onReset}
              className="ml-auto rounded p-0.5 opacity-0 group-hover:opacity-100 hover:text-ink focus-visible:opacity-100"
            >
              <RotateCcw className="size-3" />
            </button>
          )}
        </label>
        <div className="flex min-w-0 flex-1 items-center gap-1.5">{children}</div>
      </div>
      {below}
      {error && (
        <p role="alert" className="mt-1 ml-24 text-danger select-text">
          {error}
        </p>
      )}
    </div>
  );
}

/** A text box that applies on Enter or when it loses focus; Escape reverts. */
export function Draft({
  value, onCommit, className, mono, ...props
}: {
  value: string;
  onCommit: (text: string) => Promise<string | null> | void;
  className?: string;
  mono?: boolean;
  id?: string;
  placeholder?: string;
  "aria-label"?: string;
  "aria-invalid"?: boolean;
  onFocus?: () => void;
  autoFocus?: boolean;
}) {
  const [text, setText] = useState<string | null>(null);
  // Escape blurs the box, which must not apply the text.
  const cancelled = useRef(false);
  const apply = async () => {
    if (cancelled.current || text === null || text === value) {
      cancelled.current = false;
      setText(null);
      return;
    }
    const refused = await onCommit(text);
    if (!refused) setText(null);
  };
  return (
    <input
      {...props}
      spellCheck={false}
      autoComplete="off"
      value={text ?? value}
      onChange={(e) => setText(e.target.value)}
      onBlur={() => void apply()}
      onKeyDown={(e) => {
        if (e.key === "Enter") void apply();
        if (e.key === "Escape") {
          // Only leave the box; the component stays selected.
          e.stopPropagation();
          cancelled.current = true;
          setText(null);
          e.currentTarget.blur();
        }
      }}
      className={cn(inputClass, mono && "font-mono", className)}
    />
  );
}

/** Applies values and keeps the reason when one is refused. */
function useCommit(path: Path, also?: (value: Json) => Edit[]) {
  const [error, setError] = useState<string | null>(null);
  const key = JSON.stringify(path);
  useEffect(() => setError(null), [key]);
  const apply = async (value: Json) => {
    const refused = await commitAll([{ path, value }, ...(also?.(value) ?? [])]);
    setError(refused?.message ?? null);
    return refused?.message ?? null;
  };
  return { error, apply };
}

type Props<K extends Field["kind"]> = { field: Extract<Field, { kind: K }>; value: Json | undefined; path: Path };

/** Names that formulas can use: built-in ones and the script's own. */
function useVariables() {
  const builtIn = useStore((s) => s.schema.variables);
  const init = useStore((s) => (s.view.milkdrop ? "" : s.view.doc.script?.init)) ?? "";
  const own = [...init.matchAll(/(?:^|[;\n])\s*([A-Za-z_]\w*)\s*=/g)].map((m) => m[1]);
  return [...new Set([...builtIn, ...own])];
}

function NumberField({ field, value, path }: Props<"number">) {
  const { error, apply } = useCommit(path, (v) => keepCorner(path, v, field.default, null));
  const id = useId();
  const variables = useVariables();
  const [live, setLive] = useState<number | null>(null);
  const [typing, setTyping] = useState(false);
  const gesture = useRef(0);
  const box = useRef<HTMLDivElement>(null);
  const isFormula = typeof value === "string" || typing;
  const number = live ?? (typeof value === "number" ? value : field.default);
  const toggle = () => {
    if (typeof value === "string") {
      const first = value.match(/-?\d*\.?\d+/)?.[0];
      void apply(first && Number(first) >= field.min && Number(first) <= field.max ? Number(first) : field.default);
      setTyping(false);
    } else if (typing) {
      setTyping(false);
    } else {
      setTyping(true);
    }
  };
  const insert = (name: string) => {
    const input = box.current?.querySelector("input");
    if (!input) return;
    const [a, b] = [input.selectionStart ?? input.value.length, input.selectionEnd ?? input.value.length];
    // Through the native setter, so that React sees the change.
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!;
    set.call(input, input.value.slice(0, a) + name + input.value.slice(b));
    input.dispatchEvent(new Event("input", { bubbles: true }));
    input.focus();
    input.setSelectionRange(a + name.length, a + name.length);
  };
  return (
    <Row
      label={field.label}
      help={field.help}
      error={error}
      htmlFor={id}
      onReset={value !== undefined ? () => void apply(null) : undefined}
      below={
        isFormula && (
          <div className="mt-1 mb-1 ml-24 flex flex-wrap gap-1">
            {variables.map((name) => (
              <button
                key={name}
                type="button"
                // Keep the text box focused, so that its text is not applied yet.
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => insert(name)}
                className="rounded border border-line px-1 font-mono text-xs text-soft hover:border-soft hover:text-ink"
              >
                {name}
              </button>
            ))}
          </div>
        )
      }
    >
      <div ref={box} className="flex min-w-0 flex-1 items-center gap-2">
        {isFormula ? (
          <Draft
            id={id}
            mono
            autoFocus={typing}
            aria-invalid={!!error}
            value={String(value ?? field.default)}
            onCommit={async (text) => {
              const refused = await apply(text.trim() === "" ? null : text.trim());
              if (!refused) setTyping(false);
              return refused;
            }}
          />
        ) : (
          <>
            <Slider
              label={field.label}
              min={field.min}
              max={field.max}
              step={field.step}
              value={[number]}
              onPointerDown={() => (gesture.current = newGesture())}
              onKeyDown={() => (gesture.current ||= newGesture())}
              onValueChange={([v]) => {
                setLive(tidy(v));
                gesture.current ||= newGesture();
                drag([{ path, value: tidy(v) }, ...keepCorner(path, tidy(v), field.default, gesture.current)], gesture.current);
              }}
              onValueCommit={() => {
                gesture.current = 0;
                void enqueue(async () => setLive(null));
              }}
            />
            <Draft
              id={id}
              className="w-14 px-1.5 text-right tabular-nums"
              aria-invalid={!!error}
              value={brief(number)}
              onCommit={(text) => apply(text.trim() === "" ? null : parseValue(text))}
            />
          </>
        )}
      </div>
      <IconButton
        label={isFormula ? `Use a fixed ${field.label.toLowerCase()}` : `Use a formula for ${field.label.toLowerCase()}`}
        aria-pressed={isFormula}
        active={isFormula}
        className={cn("-mr-1 w-6", isFormula && "text-accent")}
        onClick={toggle}
        onMouseDown={(e) => typing && e.preventDefault()}
      >
        <SquareFunction />
      </IconButton>
    </Row>
  );
}

function PlainField({ field, value, path }: Props<"plain">) {
  const { error, apply } = useCommit(path);
  const id = useId();
  return (
    <Row label={field.label} help={field.help} error={error} htmlFor={id} onReset={value !== undefined ? () => void apply(null) : undefined}>
      <Draft
        id={id}
        className="w-20 shrink-0 text-right tabular-nums"
        placeholder={field.default === null ? "off" : String(field.default)}
        aria-invalid={!!error}
        value={value === undefined ? "" : String(value)}
        onCommit={(text) => {
          if (text.trim() === "") return apply(null);
          const n = Number(text);
          if (!Number.isFinite(n)) return apply(text);
          const whole = field.step === 1 ? Math.round(n) : n;
          return apply(Math.min(field.max, Math.max(field.min, whole)));
        }}
      />
    </Row>
  );
}

const AXES = { point: ["X", "Y"], triple: ["R", "G", "B"] };
function ListField({ field, value, path }: Props<"point" | "triple">) {
  const { error, apply } = useCommit(path);
  const list = (Array.isArray(value) ? value : field.default) as Value[];
  return (
    <Row label={field.label} help={field.help} error={error} onReset={value !== undefined ? () => void apply(null) : undefined}>
      {AXES[field.kind].map((axis, i) => (
        <div key={axis} className="relative min-w-0 flex-1">
          <span className="pointer-events-none absolute top-1.5 left-2 text-xs leading-4 text-soft">{axis}</span>
          <Draft
            aria-label={`${field.label} ${axis}`}
            className="pl-5 tabular-nums"
            mono={typeof list[i] === "string"}
            aria-invalid={!!error}
            value={typeof list[i] === "number" ? brief(list[i]) : String(list[i])}
            onCommit={(text) => apply(list.map((v, k) => (k === i ? parseValue(text) : v)))}
          />
        </div>
      ))}
    </Row>
  );
}

export function ColorField({ field, value, path }: Props<"color">) {
  const { error, apply } = useCommit(path);
  const id = useId();
  const [live, setLive] = useState<string | null>(null);
  const gesture = useRef(0);
  const reset = value !== undefined ? () => void apply(null) : undefined;
  if (Array.isArray(value)) {
    const rgb = value as Value[];
    return (
      <Row label={field.label} error={error} onReset={reset}>
        {["R", "G", "B"].map((c, i) => (
          <Draft
            key={c}
            mono
            aria-label={`${field.label} ${c}`}
            className="flex-1 px-1.5"
            value={String(rgb[i])}
            onCommit={(text) => apply(rgb.map((v, k) => (k === i ? parseValue(text) : v)))}
          />
        ))}
        <IconButton label="Use a fixed color" active className="-mr-1 w-6 text-accent" onClick={() => void apply(field.default)}>
          <SquareFunction />
        </IconButton>
      </Row>
    );
  }
  const color = live ?? String(value ?? field.default);
  return (
    <Row label={field.label} error={error} onReset={reset} htmlFor={id}>
      <Pop
        trigger={
          <button
            type="button"
            aria-label={`Choose ${field.label.toLowerCase()}`}
            className="size-7 shrink-0 rounded-md border border-white/20"
            style={{ background: color }}
          />
        }
      >
        <div
          onPointerDown={() => (gesture.current = newGesture())}
          onPointerUp={() => void enqueue(async () => setLive(null))}
        >
          <HexColorPicker
            color={color}
            onChange={(c) => {
              const hex = c.toUpperCase();
              if (hex === color.toUpperCase()) return;
              setLive(hex);
              drag([{ path, value: hex }], (gesture.current ||= newGesture()));
            }}
          />
        </div>
      </Pop>
      <Draft
        id={id}
        mono
        className="w-24"
        aria-invalid={!!error}
        value={color.toUpperCase()}
        onCommit={(text) => {
          const t = text.trim().replace(/^#?/, "#").toUpperCase();
          return apply(/^#[0-9A-F]{3}$/.test(t) ? `#${[...t.slice(1)].map((c) => c + c).join("")}` : t);
        }}
      />
      {field.channels && (
        <IconButton
          label={`Use formulas for ${field.label.toLowerCase()}`}
          className="-mr-1 ml-auto w-6"
          onClick={() => void apply([1, 3, 5].map((i) => tidy(linear(Number.parseInt(color.slice(i, i + 2), 16) / 255))))}
        >
          <SquareFunction />
        </IconButton>
      )}
    </Row>
  );
}
/** Formulas work in linear light, hex colours in sRGB. */
export const linear = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);

function TextField({ field, value, path }: Props<"text">) {
  const { error, apply } = useCommit(path);
  const id = useId();
  const text = String(value ?? "");
  const required = field.key === "value";
  return (
    <Row label={field.label} help={field.help} error={error} htmlFor={id}>
      <Draft
        id={id}
        placeholder={field.placeholder}
        aria-invalid={!!error}
        value={text}
        onCommit={(t) => apply(t === "" && !required ? null : t)}
      />
      {field.insert.length > 0 && (
        <Menu align="end" trigger={<IconButton label="Insert song information" className="-mr-1 w-6"><Plus /></IconButton>}>
          {field.insert.map((s) => (
            <MenuItem key={s} onSelect={() => void apply(text + s)}>
              {capital(s.slice(8, -1))}
            </MenuItem>
          ))}
        </Menu>
      )}
    </Row>
  );
}

/** Changing the side a component is pinned at must not move it on the screen. */
function alignEdits(path: Path, align: string): Edit[] {
  const edits: Edit[] = [{ path, value: align }];
  const { size, list } = currentOutlines();
  const box = list.find((o) => o.list === path[0] && o.index === path[1]);
  const item = blockAt(get().view.doc, { list: path[0] as List, index: path[1] as number });
  const now = (item?.position ?? [0.5, 0.5]) as Json[];
  if (!box || now.some((v) => typeof v !== "number")) return edits;
  const side = { left: -0.5, center: 0, right: 0.5 }[align] ?? 0;
  const turn = [Math.cos(box.rotation), Math.sin(box.rotation)];
  const value = box.center.map((c, k) => Number((c + (side * box.size[0] * turn[k]) / size[k]).toFixed(4)));
  return [...edits, { path: [path[0], path[1], "position"], value }];
}
function ChoiceField({ field, value, path }: Props<"choice">) {
  const { error, apply: plain } = useCommit(path);
  const apply = (o: string) => (field.key === "align" ? commitAll(alignEdits(path, o)).then((r) => r && fail(r)) : plain(o));
  const now = String(value ?? field.default);
  return (
    <Row label={field.label} help={field.help} error={error}>
      <div role="radiogroup" aria-label={field.label} className="flex min-w-0 flex-1 rounded-md border border-line bg-field p-0.5">
        {field.options.map((o) => (
          <button
            key={o}
            type="button"
            role="radio"
            aria-checked={o === now}
            onClick={() => void apply(o)}
            className={cn("h-[22px] min-w-0 flex-auto truncate rounded px-1 text-soft hover:text-ink", o === now && "bg-[#37373c] text-ink")}
          >
            {capital(o)}
          </button>
        ))}
      </div>
    </Row>
  );
}

const SPECIAL: Record<string, string> = { "${track.cover}": "Cover of the song", sans: "Arial", bold: "Arial Bold" };
function FileField({ field, value, path }: Props<"file">) {
  const { error, apply } = useCommit(path);
  const text = value === undefined || value === null ? "" : String(value);
  const name = SPECIAL[text] ?? (text.split("/").pop() || (field.key === "font" ? SPECIAL.sans : "None"));
  const choose = async () => {
    try {
      const file = await call<string | null>("pick_file", { accept: field.accept });
      if (file) await apply(file);
    } catch (e) {
      fail(refusal(e));
    }
  };
  return (
    <Row label={field.label} help={field.help} error={error}>
      <Menu
        align="end"
        trigger={
          <Button className="min-w-0 flex-1 justify-between px-2" aria-label={`${field.label}: ${name}`} title={text || undefined}>
            <span className={cn("truncate", !text && field.key !== "font" && "text-soft")}>{name}</span>
            <ChevronDown className="size-3.5 shrink-0 text-soft" />
          </Button>
        }
      >
        {field.special.map((s) => (
          <MenuItem key={s} onSelect={() => void apply(s)}>
            {SPECIAL[s] ?? s}
          </MenuItem>
        ))}
        <MenuItem onSelect={() => void choose()}>
          <FolderOpen /> Choose a file…
        </MenuItem>
        {text && field.key === "fallback" && <MenuItem onSelect={() => void apply(null)}>None</MenuItem>}
      </Menu>
    </Row>
  );
}

function SwitchField({ field, value, path }: Props<"switch">) {
  const { error, apply } = useCommit(path);
  return (
    <Row label={field.label} help={field.help} error={error}>
      <div className="flex h-7 items-center">
        <Switch aria-label={field.label} checked={Boolean(value ?? field.default)} onCheckedChange={(on) => void apply(on)} />
      </div>
    </Row>
  );
}

type Stop = { at: number; color: string };
const NEXT = ["#3DDC84", "#FFC93C", "#FF8A3C", "#FF3B3B", "#C04BFF", "#4F8CFF", "#35D0E0", "#FFFFFF"];
function StopsField({ field, value, path }: Props<"stops">) {
  const { error, apply } = useCommit(path);
  const gesture = useRef(0);
  const stops = (Array.isArray(value) ? value : []) as Stop[];
  const sorted = (list: Stop[]) => [...list].sort((a, b) => a.at - b.at) as unknown as Json;
  const change = (i: number, next: Partial<Stop>) => stops.map((s, k) => (k === i ? { ...s, ...next } : s));
  const add = () => {
    const last = stops.at(-1);
    const at = last ? Number(Math.min(1, last.at + (1 - last.at) / 2).toFixed(2)) : 0;
    void apply(sorted([...stops, { at, color: NEXT[stops.length % NEXT.length] }]));
  };
  return (
    <Row label={field.label} help={field.help} error={error}>
      <div className="flex min-w-0 flex-1 flex-col gap-1">
        {stops.map((stop, i) => (
          <div key={i} className="flex items-center gap-1.5">
            <Pop
              trigger={<button type="button" aria-label={`${field.label} color ${i + 1}`} className="size-7 shrink-0 rounded-md border border-white/20" style={{ background: stop.color }} />}
            >
              <div onPointerDown={() => (gesture.current = newGesture())}>
                <HexColorPicker
                  color={stop.color}
                  onChange={(c) => {
                    const color = c.toUpperCase();
                    if (color !== stop.color.toUpperCase()) drag([{ path, value: change(i, { color }) as unknown as Json }], (gesture.current ||= newGesture()));
                  }}
                />
              </div>
            </Pop>
            <span className="text-soft">from</span>
            <Draft
              aria-label={`${field.label} start ${i + 1}`}
              className="w-14 px-1.5 text-right tabular-nums"
              value={String(Math.round(stop.at * 100))}
              onCommit={(text) => {
                const n = Number(text);
                if (!Number.isFinite(n)) return;
                return apply(sorted(change(i, { at: Math.min(100, Math.max(0, n)) / 100 })));
              }}
            />
            <span className="text-soft">%</span>
            <IconButton label={`Remove ${field.label.toLowerCase()} color ${i + 1}`} className="ml-auto w-6" onClick={() => void apply(stops.length > 1 ? sorted(stops.filter((_, k) => k !== i)) : null)}>
              <X />
            </IconButton>
          </div>
        ))}
        {stops.length < 8 && (
          <Button className="self-start px-2" onClick={add}>
            <Plus className="size-3.5" /> Color
          </Button>
        )}
      </div>
    </Row>
  );
}

export function FieldControl({ field, value, path }: { field: Field; value: Json | undefined; path: Path }) {
  const props = { field, value, path } as never;
  switch (field.kind) {
    case "number":
      return <NumberField {...(props as Props<"number">)} />;
    case "plain":
      return <PlainField {...(props as Props<"plain">)} />;
    case "point":
    case "triple":
      return <ListField {...(props as Props<"point">)} />;
    case "color":
      return <ColorField {...(props as Props<"color">)} />;
    case "text":
      return <TextField {...(props as Props<"text">)} />;
    case "choice":
      return <ChoiceField {...(props as Props<"choice">)} />;
    case "switch":
      return <SwitchField {...(props as Props<"switch">)} />;
    case "stops":
      return <StopsField {...(props as Props<"stops">)} />;
    case "file":
      return <FileField {...(props as Props<"file">)} />;
  }
}
export function Fields({ fields, item, path }: { fields: Field[]; item: Item; path: Path }) {
  const shown = fields.filter((f) => {
    if (!f.when) return true;
    const [key, values] = f.when;
    const other = fields.find((o) => o.key === key);
    return values.includes(String(item[key] ?? (other?.kind === "choice" ? other.default : "")));
  });
  return shown.map((f, i) => (
    <Fragment key={[...path, f.key].join(".")}>
      {f.group && f.group !== shown[i - 1]?.group && <h4 className="mt-3 mb-1 border-t border-line pt-2.5 font-medium">{f.group}</h4>}
      <FieldControl field={f} value={item[f.key]} path={[...path, f.key]} />
    </Fragment>
  ));
}
