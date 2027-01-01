// The part of the panel for the materials of the selected parts.
import type { Editor, Look, Material } from "miru3d/edit";
import type { AllWords } from "./edit-text.ts";
import { button } from "./page.ts";

type Field = keyof Look;
const SLIDERS = ["metal", "roughness", "opacity"] as const;

export interface Painter {
  readonly element: HTMLElement;
  /** Shows the materials of what is selected now. */
  fill(): void;
  /** Keeps what a slider shows. To be called before anything else is done. */
  settle(): void;
  /** Whether a change is for all parts with the material */
  everywhere: boolean;
}

/** `may` is whether something can be changed now. */
export function painter(editor: Editor, words: () => AllWords, may: () => boolean): Painter {
  const element = document.createElement("div");
  let everywhere = false;
  /** What is shown but not kept yet: a slider is one step, however far it goes. */
  let trying: { input: HTMLInputElement; keep: () => void } | undefined;
  /** A key that is held down moves a slider many times. */
  let pressed = false;
  let updates: ((m: Material) => void)[] = [];
  let made = "";

  const settle = () => {
    const last = trying;
    trying = undefined;
    pressed = false;
    last?.keep();
  };

  const row = (text: string, input: HTMLInputElement) => {
    const label = document.createElement("label");
    label.append(Object.assign(document.createElement("span"), { textContent: text }), input);
    return label;
  };
  const make = (type: string, field: Field) => {
    const input = Object.assign(document.createElement("input"), { type });
    input.dataset.look = field;
    return input;
  };
  /** Shows what the input says, and keeps it when the input is let go. */
  const connect = (index: number, input: HTMLInputElement, read: () => Partial<Look>) => {
    input.addEventListener("input", () => {
      if (!may()) {
        fill();
        return;
      }
      const look = read();
      if (trying && trying.input !== input) {
        const { value } = input;
        settle();
        input.value = value;
      }
      const all = everywhere;
      trying = { input, keep: () => editor.paint(index, look, all) };
      editor.previewPaint(index, look, all);
    });
    input.addEventListener("change", () => {
      if (!pressed) settle();
    });
  };

  const block = (m: Material): HTMLElement => {
    const t = words();
    const { index, look } = m;
    const box = document.createElement("div");
    box.className = "material";
    box.setAttribute("role", "group");
    const title = Object.assign(document.createElement("h2"), { textContent: t.material(m.name) });
    title.id = `material-${index}`;
    box.setAttribute("aria-labelledby", title.id);
    box.append(title);
    const shows: ((m: Material) => void)[] = [];

    // When everything with the material is selected, both would do the same.
    if (m.users > m.selected) {
      const choice = (all: boolean, text: string) => {
        const e = button(text, () => {
          settle();
          everywhere = all;
          fill();
        });
        shows.push(() => e.setAttribute("aria-pressed", String(everywhere === all)));
        return e;
      };
      const both = document.createElement("div");
      both.className = "segment";
      both.append(
        choice(false, m.selected > 1 ? t.chosenParts(m.selected) : t.onePart),
        choice(true, t.allParts(m.users)),
      );
      box.append(both);
    }

    const color = make("color", "color");
    connect(index, color, () => ({ color: Number.parseInt(color.value.slice(1), 16) }));
    shows.push(({ look }) => {
      color.value = `#${look.color.toString(16).padStart(6, "0")}`;
    });
    box.append(row(t.color, color));

    for (const field of SLIDERS) {
      if (look[field] === undefined) continue;
      const input = Object.assign(make("range", field), { min: "0", max: "1", step: "0.01" });
      const paint = () => input.style.setProperty("--done", `${input.valueAsNumber * 100}%`);
      input.addEventListener("input", paint);
      connect(index, input, () => ({ [field]: input.valueAsNumber }));
      input.addEventListener("keydown", () => {
        pressed = true;
      });
      for (const type of ["keyup", "blur"]) {
        input.addEventListener(type, () => {
          if (pressed) settle();
        });
      }
      shows.push(({ look }) => {
        input.value = String(look[field]);
        paint();
      });
      box.append(row(t[field], input));
    }

    if (look.image !== undefined) {
      const image = make("checkbox", "image");
      connect(index, image, () => ({ image: image.checked }));
      shows.push(({ look }) => {
        image.checked = look.image ?? false;
      });
      box.append(row(t.image, image));
    }
    updates.push((m) => {
      for (const show of shows) show(m);
    });
    return box;
  };

  const fill = () => {
    const materials = editor.materials;
    // The inputs stay while they are the same ones: the browser may have a color picker open.
    const wanted = JSON.stringify([
      words().material(""),
      ...materials.map((m) => [m.index, m.name, m.selected, m.users, Object.keys(m.look)]),
    ]);
    if (wanted !== made) {
      made = wanted;
      updates = [];
      element.replaceChildren(...materials.map(block));
    }
    materials.forEach((m, i) => {
      updates[i]?.(m);
    });
  };

  return {
    element,
    fill,
    settle,
    get everywhere() {
      return everywhere;
    },
    set everywhere(all) {
      everywhere = all;
    },
  };
}
