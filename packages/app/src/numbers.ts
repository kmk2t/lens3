// The part of the panel with numbers: where the selected parts are, and how large.
import { type Editor, sub, type Vec } from "lens3/edit";
import type { AllWords } from "./edit-text.ts";

/** What fits in 32 bits with room for some calculation */
const [SMALLEST, LARGEST] = [1e-9, 1e9];

interface Field {
  readonly input: HTMLInputElement;
  /** The number now, not rounded */
  read: () => number;
  /** Whether it can become this */
  may: (value: number) => boolean;
  /** Gets how much larger the number has to be, and how many times as large. */
  apply: (more: number, times: number) => void;
  shown: string;
}

export interface Numbers {
  readonly position: HTMLElement;
  readonly size: HTMLElement;
  /** Shows the numbers of what is selected now. */
  fill(): void;
  /** The same when time goes on, but leaves alone what someone writes. */
  refresh(): void;
  /** Takes in what was written. To be called before anything else is done. */
  settle(): void;
  /** Whether a key is for the field that has the focus, and not for the parts */
  takes(e: KeyboardEvent): boolean;
}

/** The longest side of what is selected */
const longest = (editor: Editor) => Math.max(...sub(editor.box[1], editor.box[0]));

/** `may` is whether something can be changed now. */
export function numbers(
  editor: Editor,
  words: () => AllWords,
  hasUnit: boolean,
  may: () => boolean,
): Numbers {
  const fields: Field[] = [];
  const box = (name: string) => {
    const element = document.createElement("div");
    element.className = "numbers";
    element.setAttribute("role", "group");
    const title = document.createElement("h2");
    title.id = `edit-${name}`;
    element.setAttribute("aria-labelledby", title.id);
    const row = document.createElement("div");
    element.append(title, row);
    return { element, title, row };
  };
  const [position, size] = [box("position"), box("size")];

  const isWritten = ({ input, shown }: Field) => input.value !== shown || input.validity.badInput;
  const show = () => {
    const all = longest(editor);
    // Three or four digits of the size, on all fields alike
    const digits = Math.min(12, Math.max(0, 3 - Math.floor(Math.log10(all || 1))));
    for (const f of fields) {
      f.shown = String(Number(f.read().toFixed(digits)));
      f.input.value = f.shown;
    }
    size.element.hidden = !all;
  };
  const commit = (f: Field) => {
    if (!isWritten(f)) return;
    const value = f.input.valueAsNumber;
    const now = f.read();
    const good = Math.abs(value) <= LARGEST && f.may(value) && value !== Number(f.shown);
    if (good && may()) f.apply(value - now, value / now);
    show();
  };
  const settle = () => fields.forEach(commit);

  const add = (row: HTMLElement, f: Omit<Field, "input" | "shown">) => {
    const input = Object.assign(document.createElement("input"), { type: "number", step: "any" });
    const field: Field = { ...f, input, shown: "" };
    // An arrow makes a step that fits the size. However long it is held, it is one edit.
    input.addEventListener("keydown", (e) => {
      const way = { ArrowUp: 1, ArrowDown: -1 }[e.key];
      if (!way || e.metaKey || e.ctrlKey || e.altKey) return;
      e.preventDefault();
      const power = Math.floor(Math.log10(longest(editor) || 1)) - 1;
      const from = input.validity.badInput || !input.value ? field.shown : input.value;
      const next = Number(from) + way * 10 ** power;
      if (f.may(next)) input.value = String(Number(next.toFixed(Math.max(0, 2 - power))));
    });
    input.addEventListener("keyup", (e) => {
      if (e.key === "ArrowUp" || e.key === "ArrowDown") commit(field);
    });
    for (const type of ["change", "blur"]) input.addEventListener(type, () => commit(field));
    fields.push(field);
    row.append(input);
    return input;
  };

  position.row.className = "three";
  const axes = ["X", "Y", "Z"].map((name, axis) => {
    const label = document.createElement("label");
    label.append(Object.assign(document.createElement("span"), { textContent: name }));
    position.row.append(label);
    const input = add(label, {
      read: () => ((editor.box[0][axis] ?? 0) + (editor.box[1][axis] ?? 0)) / 2,
      may: Number.isFinite,
      apply: (more) => {
        const by = [0, 0, 0].map((_, i) => (i === axis ? more : 0)) as unknown as Vec;
        editor.move({ at: editor.middle, by });
      },
    });
    return { name, input };
  });
  const side = add(size.row, {
    read: () => longest(editor),
    may: (value) => value >= SMALLEST,
    apply: (_, scale) => {
      const [x, y, z] = editor.middle;
      // The whole model keeps standing where it stands.
      const at: Vec = [x, editor.selected.length ? y : editor.box[0][1], z];
      editor.move({ at, scale });
    },
  });

  return {
    position: position.element,
    size: size.element,
    fill: () => {
      const t = words();
      const unit = `(${hasUnit ? "m" : t.noUnit})`;
      position.title.textContent = `${t.position} ${unit}`;
      size.title.textContent = `${t.extent} ${unit}`;
      for (const { name, input } of axes) input.setAttribute("aria-label", `${t.position} ${name}`);
      side.setAttribute("aria-label", t.extent);
      show();
    },
    refresh: () => fields.some(isWritten) || show(),
    settle,
    takes: (e) => {
      const field = fields.find((f) => f.input === e.target);
      if (!field) return false;
      if (e.key === "Delete" || e.key === "Backspace") return true;
      if (!isWritten(field)) return false;
      const undo = (e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "z";
      if (!undo && e.key !== "Escape") return false;
      // The undo of Safari goes back further than this field, and into others.
      e.preventDefault();
      if (!undo || !e.shiftKey) show();
      return true;
    },
  };
}
// Only to measure CI
// Only to measure CI (2)
export const broken: number = "not a number";
