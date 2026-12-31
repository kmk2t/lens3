// The editing screen: press a part, pull a handle, paint or delete it, take it back, save a GLB. The
// page loads this only when someone wants to edit.
import type { Info, Viewer } from "lens3";
import { add, type Change, cross, dot, mul, norm, startEditor, sub, type Vec } from "lens3/edit";
import { askToLeave, askUnit } from "./ask.ts";
import { type AllWords, editWords } from "./edit-text.ts";
import { painter } from "./material.ts";
import { numbers } from "./numbers.ts";
import { button, get, toolbar } from "./page.ts";
import type { Words } from "./text.ts";

const AXES: readonly (readonly [name: string, axis: Vec, color: string])[] = [
  ["X", [1, 0, 0], "#e5484d"],
  ["Y", [0, 1, 0], "#30a46c"],
  ["Z", [0, 0, 1], "#3e7bfa"],
];
/** How long an arrow is, in CSS pixels */
const REACH = 92;
/** How high the row of buttons over the view is, with the space around it */
const BAR = 64;
/** Where the square is from the middle, to the left and down */
const CORNER = REACH * 0.62;
/** A press that moves less than this is not a pull. In CSS pixels as well */
const TAP = 5;
const DEGREE = Math.PI / 180;
/** The list has no more parts than this. */
const LISTED = 200;
/** Whether a material changes on all parts that have it, until someone chooses */
const EVERYWHERE = false;
/** With the real minus sign */
const signed = (n: string) => n.replace("-", "−");

type At = readonly [x: number, y: number];

export interface Editing {
  /** Shows the screen, with everything as it was left. */
  open(): void;
  /** Takes in the words of the page again. */
  label(): void;
  /** For when another model is shown */
  dispose(): void;
  readonly unsaved: boolean;
  /**
   * Gives whether the changes may go: they are saved, or not wanted. That is asked, except when the
   * answer is known.
   */
  leave(answer?: "save"): Promise<boolean>;
  /** While this is on, nothing can be changed. */
  hold(on: boolean): void;
  /** For when the WASM stopped: nothing can be saved, so nothing is offered and nothing asked. */
  lose(): void;
}

interface Page {
  words: () => Words;
  /** Whether the numbers are in meters, or how many meters 1 is once that is known */
  readonly unit: { known: boolean; meters?: number };
  /** The names of what the file has and the page does not show, "" when there is nothing */
  ignored: () => string;
  /** The files that were not where the model says */
  elsewhere: readonly string[];
  fileNames: (paths: readonly string[], most: number) => string;
  format: Info["format"];
  vrm: boolean;
  /** Gives whether the file was written. The user can have changed their mind. */
  write: (glb: Blob) => Promise<boolean>;
  failed: (e: unknown) => void;
  /** Something was edited or saved. */
  changed: () => void;
  /** Draws the lines of the floor under this box. */
  stand: (min: Vec, max: Vec) => void;
  /** Read out by a screen reader */
  say: (text: string) => void;
  closed: () => void;
}

function draw<K extends keyof SVGElementTagNameMap>(
  tag: K,
  attributes: Record<string, string | number>,
): SVGElementTagNameMap[K] {
  const e = document.createElementNS("http://www.w3.org/2000/svg", tag);
  set(e, attributes);
  return e;
}
function set(e: Element, attributes: Record<string, string | number>): void {
  for (const [name, value] of Object.entries(attributes)) e.setAttribute(name, String(value));
}

/** Whether a box stands at the height 0 */
const isLow = (min: Vec, max: Vec) => Math.abs(min[1]) <= Math.max(...sub(max, min)) * 1e-6;

const FOLDS = ["parts", "numbers", "details"] as const;
/** The formats of CAD programs, by the names in `Info` */
const CAD = [
  ...["STEP", "IGES", "BREP", "3DM", "FreeCAD", "SolidWorks", "Fusion", "Inventor", "CATIA V5"],
  ...["NX", "Solid Edge", "Creo"],
];
const paragraph = (className: string) => Object.assign(document.createElement("p"), { className });

export async function startEditing(viewer: Viewer, page: Page): Promise<Editing> {
  const { canvas } = viewer;
  const words = (): AllWords => {
    const own = editWords[document.documentElement.lang === "ja" ? "ja" : "en"];
    return { ...page.words(), ...own, saveGlb: page.vrm ? own.saveVrm : own.saveGlb };
  };
  const editor = await startEditor(viewer);
  const parts = editor.parts.map((p) => p.node);
  const order = new Map(parts.map((node, i) => [node, i + 1]));
  /** With only one, there is nothing to choose. */
  const single = parts.length <= 1;
  const bar = get(".tools.editing", HTMLElement);
  const panel = get("#edit", HTMLElement);
  const svg = document.querySelector("#handles") as SVGSVGElement;
  let screen = new AbortController();
  let shown = false;
  let held = false;
  /** How many parts were not deleted */
  let left = parts.length;

  // The handles are made once. After that only their attributes change.

  const group = (handle: string) => {
    const g = draw("g", {});
    g.dataset.handle = handle;
    return g;
  };
  const arcs = AXES.map(([name, , color]) => {
    const all = [
      draw("path", { class: "edge" }),
      draw("path", { class: "line dots", stroke: color }),
      draw("path", { class: "hit" }),
    ];
    const g = group(`arc${name}`);
    g.append(...all);
    return { g, all };
  });
  const arrows = AXES.map(([name, , color]) => {
    const [edge, line, tip, hit] = [
      draw("path", { class: "edge" }),
      draw("path", { class: "line", stroke: color }),
      draw("path", { class: "knob", fill: color }),
      draw("path", { class: "hit" }),
    ];
    const g = group(`axis${name}`);
    g.append(edge, line, tip, hit);
    return { g, edge, line, tip, hit };
  });
  const orange = "#f5a524";
  const scale = group("scale");
  scale.append(
    draw("path", { class: "leash", d: `M0 0 L${-CORNER} ${CORNER}` }),
    draw("rect", {
      ...{ x: -CORNER - 7, y: CORNER - 7, width: 14, height: 14, rx: 3 },
      ...{ class: "knob", fill: orange },
    }),
    draw("circle", { class: "hit", cx: -CORNER, cy: CORNER }),
  );
  const free = group("free");
  free.append(
    draw("circle", { class: "knob", r: 8, fill: orange }),
    draw("circle", { class: "hit" }),
  );
  const amount = draw("text", { y: 18 });
  const bubble = draw("g", { class: "amount" });
  bubble.append(draw("rect", { x: -62, width: 124, height: 26, rx: 13 }), amount);
  // The later ones are on top.
  const all = [...arcs.map((a) => a.g), ...arrows.map((a) => a.g), scale, free, bubble];

  /** Between the scene and the page, in CSS pixels from the corner of the canvas */
  const look = (middle: Vec) => {
    const { eye, target, fov } = viewer.camera;
    const [from, to] = [eye, target] as unknown as [Vec, Vec];
    const front = norm(sub(to, from));
    const right = norm(cross(front, [0, 1, 0]));
    const up = cross(right, front);
    const { clientWidth: w, clientHeight: h } = canvas;
    const focal = h / 2 / Math.tan((fov * DEGREE) / 2);
    const depth = dot(sub(middle, from), front);
    return {
      ...{ eye: from, front, depth },
      /** How long a pixel is where the middle is */
      pixel: depth / focal,
      project: (p: Vec): At => {
        const d = sub(p, from);
        const k = focal / Math.max(1e-6, dot(d, front));
        return [w / 2 + dot(d, right) * k, h / 2 - dot(d, up) * k];
      },
      ray: ([x, y]: At): Vec =>
        norm(add(add(mul(front, focal), mul(right, x - w / 2)), mul(up, h / 2 - y))),
    };
  };

  let label = "";
  /** Whether a press adds a part to the chosen ones or takes it away, as with Shift */
  let several = false;
  const place = () => {
    const middle = editor.middle;
    const v = look(middle);
    // While parts are chosen one after the other, the handles are not in the way of the next one.
    const show = (editor.selected.length > 0 || single) && left > 0 && v.depth > 0 && !several;
    svg.toggleAttribute("hidden", !show);
    if (!show) return;
    const [x, y] = v.project(middle);
    // Smaller where there is little room under the row of buttons, down to half.
    const tops = AXES.map(([, axis]) => v.project(add(middle, mul(axis, REACH * v.pixel)))[1] ?? y);
    const room = (y - BAR) / Math.max(1, y - Math.min(...tops) + 14);
    const small = Math.min(1, Math.max(0.5, room));
    const reach = REACH * small * v.pixel;
    AXES.forEach(([, axis], i) => {
      const arrow = arrows[i];
      const [ax, ay] = v.project(add(middle, mul(axis, reach)));
      const long = Math.hypot(ax - x, ay - y);
      // An arrow that points at the eye cannot be pulled, and neither can an arc seen from its edge.
      arrow?.g.toggleAttribute("hidden", long < 24);
      if (arrow && long >= 24) {
        const [ux, uy] = [(ax - x) / long, (ay - y) / long];
        const from = `M${x + ux * 14} ${y + uy * 14}`;
        const side = `L${ax - uy * 7} ${ay + ux * 7} L${ax + uy * 7} ${ay - ux * 7}Z`;
        for (const e of [arrow.edge, arrow.line]) set(e, { d: `${from} L${ax} ${ay}` });
        set(arrow.tip, { d: `M${ax + ux * 11} ${ay + uy * 11} ${side}` });
        set(arrow.hit, { d: `${from} L${ax + ux * 14} ${ay + uy * 14}` });
      }
      const arc = arcs[i];
      const flat = Math.abs(dot(norm(sub(middle, v.eye)), axis)) < 0.12;
      arc?.g.toggleAttribute("hidden", flat);
      const [a, b] = [AXES[(i + 1) % 3]?.[1], AXES[(i + 2) % 3]?.[1]];
      if (!arc || flat || !a || !b) return;
      const points = Array.from({ length: 13 }, (_, k) => {
        const angle = (18 + k * 4.5) * DEGREE;
        const to = add(mul(a, Math.cos(angle)), mul(b, Math.sin(angle)));
        return v.project(add(middle, mul(to, reach * 0.86))).join(" ");
      });
      for (const e of arc.all) set(e, { d: `M${points.join(" L")}` });
    });
    for (const g of [scale, free]) set(g, { transform: `translate(${x} ${y}) scale(${small})` });
    // Of these two, what a finger has to hit stays as large as it was.
    svg.style.setProperty("--small", String(small));
    bubble.toggleAttribute("hidden", !label);
    set(bubble, { transform: `translate(${x} ${Math.max(60, y - REACH - 48)})` });
    if (amount.textContent !== label) amount.textContent = label;
  };

  /** What a pull of a handle does, from where it was taken to where the pointer is */
  const pull = (handle: string, start: At): ((to: At, steps: boolean) => Change) => {
    const at = editor.middle;
    const v = look(at);
    const [name, axis] = AXES.find(([name]) => handle.endsWith(name)) ?? ["", v.front];
    const still: Change = { at };
    if (handle === "scale") {
      const [x, y] = v.project(at);
      const far = Math.hypot(start[0] - x, start[1] - y) || 1;
      return (to) => {
        const scale = Math.max(0.01, Math.hypot(to[0] - x, to[1] - y) / far);
        label = `${Math.round(scale * 100)}%`;
        return { at, scale };
      };
    }
    if (handle.startsWith("axis")) {
      // The point of the axis that is closest to the ray
      const along = (to: At) => {
        const ray = v.ray(to);
        const n = cross(ray, cross(axis, ray));
        return dot(sub(v.eye, at), n) / dot(axis, n);
      };
      const first = along(start);
      let d = 0;
      const digits = Math.min(20, Math.max(0, Math.floor(-Math.log10(v.pixel))));
      return (to) => {
        // Where the axis ends in the distance it goes on behind the eye. The part stays here.
        const next = along(to);
        const depth = dot(sub(add(at, mul(axis, next)), v.eye), v.front);
        if (Number.isFinite(next) && depth > 0) d = next - first;
        label = `${name} ${d < 0 ? "" : "+"}${signed(d.toFixed(digits))}`;
        return { at, by: mul(axis, d) };
      };
    }
    /** From the middle to where the ray meets the plane through it */
    const meet = (to: At): Vec => {
      const ray = v.ray(to);
      return sub(add(v.eye, mul(ray, dot(sub(at, v.eye), axis) / dot(ray, axis))), at);
    };
    const first = meet(start);
    if (handle === "free") return (to) => ({ at, by: sub(meet(to), first) });
    return (to, steps) => {
      const now = meet(to);
      let angle = Math.atan2(dot(cross(first, now), axis), dot(first, now)) / DEGREE;
      if (!Number.isFinite(angle)) return still;
      const near = Math.round(angle / 15) * 15;
      if (steps || Math.abs(angle - near) < 3) angle = near;
      label = signed(`${Math.round(angle)}°`);
      return { at, axis, angle: angle * DEGREE };
    };
  };

  const from = (a: PointerEvent, b: PointerEvent) =>
    Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
  /** Selects what is under the pointer. */
  const tap = (e: PointerEvent) => {
    const corner = canvas.getBoundingClientRect();
    const node = editor.pick(e.clientX - corner.left, e.clientY - corner.top);
    settle();
    if (e.shiftKey || several) {
      if (node !== undefined) editor.toggle(node);
      return;
    }
    const [first, ...others] = editor.selected;
    if (node !== first || others.length) editor.select(node);
  };

  /** Ends the pull that is going on, and forgets what it did. */
  let drop: (() => void) | undefined;
  const take = (e: PointerEvent, signal: AbortSignal) => {
    const { handle } = (e.target as Element).closest<SVGElement>("[data-handle]")?.dataset ?? {};
    if (drop || held || !handle) return;
    e.preventDefault();
    if (!e.isPrimary || e.button) {
      // The second finger of a pinch, or the button that moves the view
      canvas.dispatchEvent(new PointerEvent(e.type, e));
      return;
    }
    settle();
    const corner = canvas.getBoundingClientRect();
    const at = (e: PointerEvent): At => [e.clientX - corner.left, e.clientY - corner.top];
    const change = pull(handle, at(e));
    let last: Change | undefined;
    const over = new AbortController();
    const end = (keep: boolean) => {
      over.abort();
      drop = undefined;
      svg.removeAttribute("data-pulled");
      label = "";
      // Whoever pulls sees where it goes.
      seen = undefined;
      if (keep && last) editor.move(last);
      else editor.cancel();
      place();
    };
    drop = () => end(false);
    // No other finger can turn the model now.
    svg.setAttribute("data-pulled", handle);
    svg.setPointerCapture(e.pointerId);
    const options = { signal: AbortSignal.any([over.signal, signal]) };
    const listen = (type: "pointermove" | "pointerup" | "pointercancel", f: typeof move) =>
      svg.addEventListener(type, (now) => now.pointerId === e.pointerId && f(now), options);
    const move = (now: PointerEvent) => {
      if (!last && from(e, now) <= TAP) return;
      last = change(at(now), now.shiftKey);
      editor.preview(last);
      place();
    };
    listen("pointermove", move);
    listen("pointerup", (now) => {
      const tapped = !last;
      end(true);
      // The handles do not hide what is behind them.
      if (tapped) tap(now);
    });
    listen("pointercancel", () => end(false));
  };

  // The panel

  const path = document.createElement("div");
  path.className = "path";
  path.setAttribute("role", "group");
  const trash = button("", () => remove());
  trash.className = "danger";
  const head = document.createElement("div");
  head.className = "head";
  head.append(path, trash);
  const hint = paragraph("hint");
  hint.id = "edit-hint";
  const title = document.createElement("h2");
  const quarters = document.createElement("div");
  quarters.className = "three";
  quarters.append(
    ...AXES.map(([name, axis, color]) => {
      const e = button(name, () => {
        if (drop || held) return;
        settle();
        editor.move({ at: editor.middle, axis, angle: Math.PI / 2 });
      });
      e.style.setProperty("--axis", color);
      return e;
    }),
  );
  const floor = button("", () => {
    if (drop || held) return;
    settle();
    const [min, max] = editor.box;
    // What is left of rounding is no step.
    if (!isLow(min, max)) editor.move({ at: editor.middle, by: [0, -min[1], 0] });
  });
  floor.className = "floor";
  const may = () => !drop && !held;
  const paints = painter(editor, words, may);
  paints.element.className = "paints";
  const values = numbers(editor, words, page.unit.known, may);
  /** Keeps what a slider or a field shows. */
  const settle = () => {
    values.settle();
    paints.settle();
  };
  const list = document.createElement("div");
  list.className = "parts";
  const folds = document.createElement("div");
  folds.className = "folds";
  const fold = (name?: string) => {
    if (name) panel.dataset.fold = name;
    else delete panel.dataset.fold;
    // A phone has the switch in the list: without the list, nobody sees that it is on.
    if (name !== "parts" && folds.checkVisibility()) several = false;
    place();
    if (shown) fill();
  };
  folds.append(
    ...FOLDS.map((name) => {
      const e = button("", () => fold(panel.dataset.fold === name ? undefined : name));
      e.dataset.fold = name;
      e.setAttribute("aria-expanded", "false");
      return e;
    }),
  );
  const rest = paragraph("ignored");
  /**
   * What of it a saved GLB has. The files of glTF stay as they are. Another format became a GLB when
   * it was opened, and what is not shown was lost then.
   */
  const notShown = () => {
    const t = words();
    const names = page.ignored();
    const same = /^(GLB|glTF|VRM)\b/.test(page.format);
    const steps = CAD.includes(page.format) ? t.noSteps : "";
    const left = new Set(editor.leftOut);
    const saved = page.fileNames(
      page.elsewhere.filter((name) => !left.has(name)),
      1000,
    );
    const unused = page.fileNames([...left], 1000);
    return [
      names && `${same ? t.kept : t.dropped} ${names}`,
      steps,
      saved && `${t.elsewhere} ${saved}`,
      unused && `${t.leftOut} ${unused}`,
    ]
      .filter(Boolean)
      .join("\n");
  };
  const nameOf = ({ node, name }: { node: number; name: string }) =>
    name || words().part(order.get(node) ?? 0);
  /** What an edit is for */
  const target = () => {
    const t = words();
    if (!editor.selected.length) return t.whole;
    const last = editor.path.at(-1);
    return last ? nameOf(last) : t.chosenParts(editor.selectedParts.length);
  };

  let listed = "";
  let limit = LISTED;
  /** The parts to choose from. They are made again only when others are there. */
  const fillList = () => {
    const asked = panel.dataset.fold === "parts";
    list.hidden = (folds.checkVisibility() && !asked) || single || !left;
    if (list.hidden) several = false;
    if (list.hidden) return;
    const t = words();
    const all = editor.parts;
    const chosen = new Set(editor.selectedParts.map((p) => p.node));
    // A part that was chosen on the model is in the list, also when it comes late in it.
    const at = chosen.size === 1 ? all.findIndex((p) => chosen.has(p.node)) : -1;
    if (at >= limit) limit = Math.ceil((at + 1) / LISTED) * LISTED;
    const shown = all.slice(0, limit);
    const mark = () => {
      for (const [i, e] of list.querySelectorAll("li button").entries()) {
        e.setAttribute("aria-pressed", String(chosen.has(shown[i]?.node ?? -1)));
      }
      list.querySelector(".several")?.setAttribute("aria-pressed", String(several));
    };
    const wanted = JSON.stringify([t.partList, left, limit, shown.map((p) => p.node)]);
    if (wanted === listed) return mark();
    listed = wanted;
    const title = Object.assign(document.createElement("h2"), { textContent: t.partList });
    title.id = "edit-parts";
    const items = document.createElement("ul");
    // Safari does not say that it is a list when it has no bullets.
    items.setAttribute("role", "list");
    items.setAttribute("aria-labelledby", title.id);
    items.append(
      ...shown.map((part) => {
        const item = document.createElement("li");
        const e = button(nameOf(part), () => {});
        e.addEventListener("click", ({ shiftKey, detail }) => {
          if (drop) return;
          settle();
          const more = shiftKey || several;
          if (more) editor.toggle(part.node);
          else editor.select(part.node);
          // A phone shows the list or the part. While more are chosen, it is the list.
          if (!more) fold();
          // With the keys, what the part has comes next. A pointer is left where the list is.
          if (!more && !detail) path.querySelector<HTMLElement>('[aria-pressed="true"]')?.focus();
        });
        item.append(e);
        return item;
      }),
    );
    const more = Object.assign(paragraph("hint"), {
      textContent: left > limit ? t.moreParts(left - limit) : "",
    });
    const next = button(t.nextParts(Math.min(LISTED, left - limit)), () => {
      const first = limit;
      limit += LISTED;
      fillList();
      list.querySelectorAll<HTMLElement>("li button")[first]?.focus();
    });
    const mode = button(t.several, () => {
      several = !several;
      mark();
      place();
    });
    mode.className = "several";
    const top = document.createElement("div");
    top.append(title, mode);
    list.replaceChildren(top, items, more, ...(left > limit ? [next] : []));
    mark();
  };

  const fill = () => {
    const t = words();
    bar.setAttribute("aria-label", t.editTools);
    for (const e of buttons) {
      const action = e.dataset.do as Action;
      e.textContent = t[action];
      // A phone shows an arrow for these two.
      if (action === "undo" || action === "redo") e.title = t[action];
    }
    if (!left) delete panel.dataset.fold;
    folds.hidden = !left;
    for (const e of folds.children) {
      const name = (e as HTMLElement).dataset.fold as (typeof FOLDS)[number];
      e.textContent = t.folds[name];
      e.setAttribute("aria-expanded", String(name === panel.dataset.fold));
      (e as HTMLElement).hidden = name === "parts" && (single || !left);
    }
    const { selected } = editor;
    const steps: { nodes: readonly number[]; name: string }[] = [
      { nodes: [], name: t.whole },
      ...editor.path.slice(-3).map((p) => ({ nodes: [p.node], name: nameOf(p) })),
    ];
    if (selected.length > 1) steps.push({ nodes: selected, name: target() });
    const focused = panel.contains(document.activeElement);
    path.setAttribute("aria-label", t.path);
    path.replaceChildren(
      ...steps.map(({ nodes, name }, i) => {
        const e = button(name, () => {
          if (drop) return;
          settle();
          editor.select(nodes);
        });
        e.setAttribute("aria-pressed", String(i === steps.length - 1));
        const step = document.createElement("span");
        step.className = "step";
        step.append(e);
        if (i === steps.length - 1) return step;
        const next = Object.assign(document.createElement("span"), { textContent: "›" });
        next.setAttribute("aria-hidden", "true");
        // With the name before it: a row does not start with it.
        step.append(next);
        return step;
      }),
    );
    const count = editor.selectedParts.length;
    trash.textContent = count > 1 ? `${t.removeShort} (${count})` : t.removeShort;
    trash.setAttribute("aria-label", t.remove(count));
    trash.hidden = !selected.length;
    paints.fill();
    values.fill();
    fillList();
    const whole = !left ? t.noParts : single ? t.single : t.hint;
    hint.textContent = !selected.length ? whole : editor.onBones ? t.onBones : "";
    title.textContent = t.quarter;
    title.hidden = quarters.hidden = values.position.hidden = !left;
    floor.textContent = t.toFloor;
    floor.hidden = selected.length > 0 || !left;
    for (const [i, e] of [...quarters.children].entries()) {
      e.setAttribute("aria-label", `${t.quarter} ${AXES[i]?.[0]}`);
    }
    rest.textContent = notShown();
    // What had the focus can be gone.
    const now = document.activeElement;
    if (focused && !(panel.contains(now) && now?.checkVisibility())) {
      path.querySelector<HTMLElement>('[aria-pressed="true"]')?.focus();
    }
  };

  /** How high the lines of the floor are */
  let ground = editor.box[0][1];
  /** What the camera was placed for: the whole model after the last edit of it */
  let seen: { middle: Vec; long: number; left: number } | undefined;
  /** Keeps the floor under the model, and a model in view that a number made much larger. */
  const stand = () => {
    const before = seen;
    seen = undefined;
    if (editor.selected.length || !left) return;
    const [min, max] = editor.box;
    const long = Math.max(...sub(max, min));
    const middle = mul(add(min, max), 0.5);
    seen = { middle, long, left };
    let far = false;
    if (before?.left === left) {
      const [small, large] = [Math.min(long, before.long), Math.max(long, before.long)];
      far = large > small * 3 || Math.hypot(...sub(middle, before.middle)) > large;
    }
    const lands = ground !== 0 && isLow(min, max);
    if (lands) ground = 0;
    if (far) viewer.fit();
    if (far || lands) page.stand([min[0], ground, min[2]], max);
  };

  // Saving

  const write = async (): Promise<boolean> => {
    const { unit } = page;
    try {
      const asks = !unit.known && left > 0;
      const meters = asks ? (unit.meters ?? (await askUnit(words(), editor.size))) : 1;
      if (!meters) return false;
      const glb = editor.toGlb({ metersPerUnit: meters });
      if (!(await page.write(glb))) return false;
      unit.meters = meters;
      editor.markSaved(glb);
      return true;
    } catch (e) {
      page.failed(e);
      return false;
    }
  };
  let saving: Promise<boolean> | undefined;
  /** Whoever asks for it while it goes on gets the same. */
  const save = () => {
    saving ??= write().finally(() => {
      saving = undefined;
    });
    return saving;
  };
  const hold = (on: boolean) => {
    if (on) {
      drop?.();
      settle();
    }
    // Once the WASM stopped, a question that ends later does not give the model back.
    held = lost || on;
  };

  // The buttons

  const press = {
    undo: () => held || editor.undo(),
    redo: () => held || editor.redo(),
    saveGlb: () => void save(),
    done: () => close(),
  };
  const can = { undo: false, redo: false, saveGlb: false, done: true };
  type Action = keyof typeof press;
  const run = (action: Action) => {
    if (drop) return;
    settle();
    if (!can[action]) return;
    press[action]();
    const t = words();
    if (held || action === "saveGlb" || action === "done") return;
    const done = action === "undo" ? t.undone : t.redone;
    page.say(left ? done : `${done} ${t.noParts}`);
  };
  const remove = () => {
    if (drop || held || !editor.selected.length) return;
    settle();
    const name = target();
    editor.remove();
    if (editor.parts.length) page.say(words().removed(name));
  };
  const buttons = [...bar.querySelectorAll("button")];

  /** The nodes that were read out last */
  let said = "";
  let lost = false;
  const change = () => {
    left = editor.parts.length;
    const saveGlb = !lost && editor.unsaved && left > 0;
    Object.assign(can, { undo: !lost && editor.canUndo, redo: !lost && editor.canRedo, saveGlb });
    for (const e of buttons) {
      // They keep the focus, so they are not `disabled`.
      e.setAttribute("aria-disabled", String(!can[e.dataset.do as Action]));
      if (e.dataset.do !== "saveGlb") continue;
      if (left) e.removeAttribute("aria-describedby");
      else e.setAttribute("aria-describedby", hint.id);
    }
    page.changed();
    if (!shown) return;
    fill();
    stand();
    place();
    const now = editor.selected.join();
    if (now !== said) {
      said = now;
      page.say(left ? target() : words().noParts);
    }
  };
  editor.addEventListener("change", change);

  const key = (e: KeyboardEvent) => {
    // A question has keys of its own.
    if (document.querySelector("dialog") || values.takes(e)) return;
    const command = (e.metaKey || e.ctrlKey) && !e.altKey;
    const letter = e.key.toLowerCase();
    if (e.key === "Escape") {
      settle();
      if (drop) drop();
      else if (editor.selected.length) editor.select();
      else return;
    } else if ((e.key === "Delete" || e.key === "Backspace") && !command && !e.altKey) {
      if (!editor.selected.length) return;
      remove();
    } else if (command && letter === "z") run(e.shiftKey ? "redo" : "undo");
    else if (e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey && letter === "y") run("redo");
    else if (command && letter === "s") run("saveGlb");
    else return;
    e.preventDefault();
  };

  const open = () => {
    if (shown) return;
    shown = true;
    screen = new AbortController();
    const { signal } = screen;
    viewer.pause();
    svg.replaceChildren(...all);
    paints.everywhere = EVERYWHERE;
    panel.replaceChildren(
      ...[head, folds, hint, values.position, title, quarters, floor, values.size],
      ...[paints.element, rest, list],
    );
    document.body.dataset.editing = "";
    for (const e of buttons) {
      e.addEventListener("click", () => run(e.dataset.do as Action), { signal });
    }
    svg.addEventListener("pointerdown", (e) => take(e, signal), { signal });
    svg.addEventListener(
      "wheel",
      (e) => {
        e.preventDefault();
        if (!drop) canvas.dispatchEvent(new WheelEvent(e.type, e));
      },
      { signal, passive: false },
    );
    svg.addEventListener("contextmenu", (e) => e.preventDefault(), { signal });

    // A pull on the model turns it as always. Only a short press selects.
    let down: PointerEvent | undefined;
    const moved = (e: PointerEvent) => !down || from(down, e) > TAP;
    canvas.addEventListener(
      "pointerdown",
      (e) => {
        down = e.isPrimary && !e.button ? e : undefined;
      },
      { signal },
    );
    canvas.addEventListener(
      "pointermove",
      (e) => {
        if (moved(e)) down = undefined;
      },
      { signal },
    );
    canvas.addEventListener(
      "pointerup",
      (e) => {
        if (moved(e)) return;
        down = undefined;
        tap(e);
      },
      { signal },
    );
    viewer.addEventListener("render", place, { signal });
    // The numbers wait until the animation stands still: measuring takes too long for every frame.
    let still: ReturnType<typeof setTimeout> | undefined;
    viewer.addEventListener(
      "time",
      () => {
        clearTimeout(still);
        still = setTimeout(() => shown && !drop && values.refresh(), 200);
      },
      { signal },
    );
    addEventListener("keydown", key, { signal });
    change();
    buttons.find((b) => b.dataset.do === "done")?.focus();
  };
  const close = () => {
    if (!shown) return;
    drop?.();
    settle();
    shown = false;
    screen.abort();
    if (editor.selected.length) editor.select();
    said = "";
    seen = undefined;
    svg.replaceChildren();
    panel.replaceChildren();
    list.replaceChildren();
    listed = "";
    limit = LISTED;
    several = false;
    fold();
    delete document.body.dataset.editing;
    page.closed();
  };
  return {
    open,
    label: () => shown && fill(),
    dispose: () => {
      close();
      editor.removeEventListener("change", change);
    },
    get unsaved() {
      return editor.unsaved;
    },
    async leave(answer) {
      if (lost) return true;
      hold(true);
      try {
        const now = answer ?? (await askToLeave(words()));
        return now === "save" ? await save() : now === "drop";
      } finally {
        hold(false);
      }
    },
    hold,
    lose() {
      lost = true;
      for (const e of document.querySelectorAll("dialog")) e.close();
      hold(true);
      svg.toggleAttribute("hidden", true);
      panel.inert = true;
      change();
    },
  };
}

toolbar(get(".tools.editing", HTMLElement));
