// Questions that have to be answered before the page goes on.
import type { AllWords } from "./edit-text.ts";
import { plain } from "./measure.ts";
import type { Unit } from "./text.ts";

/** How long the units are, in meters */
const UNITS: Record<Unit, number> = { mm: 0.001, cm: 0.01, m: 1, inch: 0.0254 };

let asked = 0;

/** Shows a question with a button for every answer, and gives the answer. "" is for Esc. */
function ask<A extends string>(
  title: string,
  content: readonly HTMLElement[],
  answers: Record<A, string>,
): Promise<A | ""> {
  const dialog = document.createElement("dialog");
  const form = document.createElement("form");
  form.method = "dialog";
  // A file can be dropped while something else is asked, and then there are two.
  const id = `question-${++asked}`;
  const h1 = Object.assign(document.createElement("h1"), { id, textContent: title });
  dialog.setAttribute("aria-labelledby", id);
  const row = Object.assign(document.createElement("div"), { className: "row answers" });
  row.append(
    ...Object.entries<string>(answers).map(([value, textContent]) =>
      Object.assign(document.createElement("button"), { value, textContent }),
    ),
  );
  // Enter presses the first one from everywhere in the form.
  row.firstElementChild?.classList.add("primary");
  form.append(h1, ...content, row);
  dialog.append(form);
  document.body.append(dialog);
  dialog.showModal();
  return new Promise((done) => {
    dialog.addEventListener("close", () => {
      dialog.remove();
      done(dialog.returnValue as A | "");
    });
  });
}

export function askToLeave(t: AllWords): Promise<"save" | "drop" | "stay" | ""> {
  const text = Object.assign(document.createElement("p"), { textContent: t.unchanged });
  return ask(t.unsaved, [text], { save: t.saveGlb, drop: t.dontSave, stay: t.keepEditing });
}

let last: Unit = "mm";

/**
 * Asks what the numbers of a model stand for, and gives how many meters 1 is. With the size, one
 * sees whether the answer can be right.
 */
export async function askUnit(
  t: AllWords,
  [width, height, depth]: readonly [number, number, number],
): Promise<number | undefined> {
  // A flat model that was turned is as good as flat.
  const flat = Math.max(width, height, depth) * 1e-5;
  const size = document.createElement("output");
  const show = () => {
    const unit = t.units[last];
    if (height > flat) size.textContent = t.height(plain(height), unit);
    else if (flat) size.textContent = t.width(plain(width > flat ? width : depth), unit);
  };
  const units = document.createElement("div");
  units.className = "units";
  units.setAttribute("role", "radiogroup");
  units.setAttribute("aria-label", t.whichUnit);
  for (const unit of Object.keys(UNITS) as Unit[]) {
    const input = Object.assign(document.createElement("input"), {
      ...{ type: "radio", name: "unit", checked: unit === last, autofocus: unit === last },
    });
    input.addEventListener("change", () => {
      last = unit;
      show();
    });
    const label = document.createElement("label");
    label.append(input, t.units[unit]);
    units.append(label);
  }
  show();
  const answer = await ask(t.whichUnit, [units, size], { save: t.saveGlb, stay: t.keepEditing });
  return answer === "save" ? UNITS[last] : undefined;
}
