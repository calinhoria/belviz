import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { bracketMatching, HighlightStyle, indentOnInput, indentUnit, StreamLanguage, syntaxHighlighting } from "@codemirror/language";
import { type Diagnostic, lintGutter, setDiagnostics } from "@codemirror/lint";
import { EditorState, Prec } from "@codemirror/state";
import { drawSelection, EditorView, highlightActiveLine, keymap, lineNumbers } from "@codemirror/view";
import { tags } from "@lezer/highlight";
import { X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { call, type Doc, type Json, type Refused, refusal } from "./api";
import { type Code, commit, enqueue, get, patch, run, useStore } from "./store";
import { Button, IconButton } from "./ui";

const KEYWORDS = /^(?:fn|let|var|const|return|if|else|for|while|loop|break|continue|struct|switch|case|default|discard|true|false|alias|override)\b/;
const TYPES = /^(?:f32|i32|u32|bool|vec[234][fiu]?|mat[234]x[234]f?|array|texture_2d|sampler)\b/;
const language = StreamLanguage.define<{ comment: boolean }>({
  startState: () => ({ comment: false }),
  token(stream, state) {
    if (state.comment) {
      if (stream.match(/^.*?\*\//)) state.comment = false;
      else stream.skipToEnd();
      return "comment";
    }
    if (stream.eatSpace()) return null;
    if (stream.match("//")) {
      stream.skipToEnd();
      return "comment";
    }
    if (stream.match("/*")) {
      state.comment = true;
      return "comment";
    }
    if (stream.match(/^(?:0x[\da-fA-F]+|\d*\.?\d+(?:[eE][+-]?\d+)?\.?)[fhiu]?/)) return "number";
    if (stream.match(KEYWORDS)) return "keyword";
    if (stream.match(TYPES)) return "typeName";
    if (stream.match(/^@\w+/)) return "meta";
    if (stream.match(/^[A-Za-z_]\w*(?=\s*\()/)) return "function";
    if (stream.match(/^[A-Za-z_]\w*/)) return "variableName";
    stream.next();
    return null;
  },
  tokenTable: { function: tags.function(tags.variableName) },
  languageData: { commentTokens: { line: "//" } },
});
const colors = HighlightStyle.define([
  { tag: tags.comment, color: "#85858e" },
  { tag: tags.number, color: "#e8b98a" },
  { tag: tags.keyword, color: "#9db8f5" },
  { tag: tags.typeName, color: "#86cfc0" },
  { tag: tags.function(tags.variableName), color: "#e6dca0" },
  { tag: tags.meta, color: "#c9a5e8" },
]);
const theme = EditorView.theme(
  {
    "&": { background: "var(--color-field)", color: "var(--color-ink)" },
    ".cm-scroller": { fontFamily: "var(--font-mono)", lineHeight: "18px" },
    ".cm-gutters": { background: "var(--color-field)", color: "#77777f", border: "none" },
    ".cm-activeLine": { background: "#ffffff0a" },
    ".cm-cursor": { borderLeftColor: "var(--color-ink)" },
    "&.cm-focused .cm-selectionBackground, .cm-selectionBackground": { background: "#35527d !important" },
    ".cm-tooltip": { background: "var(--color-raised)", border: "1px solid var(--color-line)" },
  },
  { dark: true },
);

function textAt(doc: Doc, code: Code): string {
  if (!("path" in code)) return "";
  let at: Json | undefined = doc as Json;
  for (const step of code.path) at = (at as Record<string | number, Json> | undefined)?.[step];
  return Array.isArray(at) ? at.join("\n") : String(at ?? "");
}
const keyOf = (code: Code) => ("path" in code ? code.path.join(".") : `effect.${code.effect}.${code.title}`);
/** Text that was typed but not applied, kept when the panel is closed. */
const drafts = new Map<string, string>();

export function CodePanel({ code }: { code: Code }) {
  const key = keyOf(code);
  const saved = useStore((s) => textAt(s.view.doc, code));
  const [file, setFile] = useState<string | null>("path" in code ? "" : null);
  const [refused, setRefused] = useState<Refused | null>(null);
  const [changed, setChanged] = useState(drafts.has(key));
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const isFile = "effect" in code;
  const text = isFile ? file : saved;

  useEffect(() => {
    if (!("effect" in code)) return;
    call<string>("read_shader", { effect: code.effect }).then(setFile, (e) => {
      setFile("");
      setRefused(refusal(e));
    });
  }, [code]);

  const apply = async () => {
    const now = view.current!.state.doc.toString();
    let result: Refused | null;
    if ("effect" in code) {
      result = await run("write_shader", { effect: code.effect, text: now });
      if (!result) setFile(now);
    } else {
      result = await commit(code.path, code.lines ? now.split("\n").filter((l) => l.trim()) : now);
    }
    setRefused(result);
    if (result) {
      patch({ notice: null });
    } else {
      drafts.delete(key);
      setChanged(false);
    }
  };
  const latest = useRef(apply);
  latest.current = apply;

  // One editor for each text, created when the text is known.
  const known = text !== null;
  useEffect(() => {
    if (!known) return;
    const initial = text ?? "";
    const editor = new EditorView({
      parent: host.current!,
      state: EditorState.create({
        doc: drafts.get(key) ?? initial,
        extensions: [
          Prec.highest(keymap.of([{ key: "Mod-Enter", run: () => (void latest.current(), true) }])),
          keymap.of([...defaultKeymap, ...historyKeymap, indentWithTab]),
          history(),
          lineNumbers(),
          drawSelection(),
          highlightActiveLine(),
          bracketMatching(),
          indentOnInput(),
          indentUnit.of("    "),
          lintGutter(),
          language,
          syntaxHighlighting(colors),
          theme,
          EditorView.contentAttributes.of({ "aria-label": code.title }),
          EditorView.updateListener.of((u) => {
            if (!u.docChanged) return;
            const now = u.state.doc.toString();
            const differs = now !== base.current;
            if (differs) drafts.set(key, now);
            else drafts.delete(key);
            setChanged(differs);
          }),
        ],
      }),
    });
    base.current = initial;
    view.current = editor;
    editor.focus();
    return () => editor.destroy();
    // eslint-disable-next-line
  }, [key, known]);
  const base = useRef("");
  // Follow undo and redo, unless something typed here would be lost.
  useEffect(() => {
    const editor = view.current;
    if (!editor || text === null) return;
    const before = base.current;
    base.current = text;
    const now = editor.state.doc.toString();
    if (now === before && now !== text) {
      editor.dispatch({ changes: { from: 0, to: now.length, insert: text } });
      setRefused(null);
    }
  }, [text]);
  useEffect(() => {
    const editor = view.current;
    if (!editor) return;
    const marks: Diagnostic[] = (refused?.shaders ?? []).flatMap((p) => {
      if (!p.line || p.line > editor.state.doc.lines) return [];
      const line = editor.state.doc.line(p.line);
      return [{ from: line.from, to: line.to, severity: "error" as const, message: p.message }];
    });
    editor.dispatch(setDiagnostics(editor.state, marks));
  }, [refused]);
  const go = () => {
    const n = refused?.shaders[0]?.line;
    const editor = view.current;
    if (!n || !editor) return;
    const line = editor.state.doc.line(Math.min(n, editor.state.doc.lines));
    editor.dispatch({ selection: { anchor: line.from }, effects: EditorView.scrollIntoView(line.from, { y: "center" }) });
    editor.focus();
  };
  return (
    <section aria-label={code.title} className="flex h-full min-h-0 flex-col border-t border-line bg-panel">
      <header className="flex h-9 shrink-0 items-center gap-2 pr-1.5 pl-3">
        <h2 className="truncate font-medium">{code.title}</h2>
        {changed && <span className="text-soft">Not applied yet</span>}
        <div className="ml-auto flex items-center gap-1.5">
          {changed && (
            <Button
              variant="quiet"
              onClick={() => {
                drafts.delete(key);
                const editor = view.current!;
                editor.dispatch({ changes: { from: 0, to: editor.state.doc.length, insert: base.current } });
                setRefused(null);
              }}
            >
              Discard
            </Button>
          )}
          <Button variant={changed ? "solid" : "plain"} disabled={!changed} title="⌘↩" onClick={() => void apply()}>
            Apply
          </Button>
          <IconButton label="Close code" onClick={() => patch({ code: null })}>
            <X />
          </IconButton>
        </div>
      </header>
      <div ref={host} className="min-h-0 flex-1 overflow-hidden" />
      {refused && (
        <button type="button" role="alert" onClick={go} className="max-h-20 shrink-0 overflow-y-auto border-t border-line px-3 py-2 text-left text-danger select-text">
          {refused.message}
        </button>
      )}
    </section>
  );
}
/** Wait for edits in progress, for tests and before closing. */
export const settled = () => enqueue(async () => get().view);
