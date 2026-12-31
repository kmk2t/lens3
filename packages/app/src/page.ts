// Small helpers for the elements of the page. Text from files only ever goes in as text.

export function get<T extends HTMLElement>(selector: string, type: { new (): T }): T {
  const e = document.querySelector(selector);
  if (!(e instanceof type)) throw new Error(`the page has no ${selector}`);
  return e;
}

export function button(text: string, action: () => void): HTMLButtonElement {
  const e = document.createElement("button");
  e.type = "button";
  e.textContent = text;
  e.addEventListener("click", action);
  return e;
}

/** Names with their values. `true` at the end means that a phone leaves the row out. */
export type Row = readonly [name: string, value: string, detail?: boolean];

export function list(box: HTMLElement, rows: readonly Row[], title?: string): void {
  const dl = box instanceof HTMLDListElement ? box : document.createElement("dl");
  dl.replaceChildren(
    ...rows.map(([name, value, detail]) => {
      const row = document.createElement("div");
      row.className = "fact";
      row.toggleAttribute("data-detail", detail ?? false);
      for (const [tag, text] of [
        ["dt", name],
        ["dd", value],
      ] as const) {
        row.append(Object.assign(document.createElement(tag), { textContent: text }));
      }
      return row;
    }),
  );
  if (dl === box) return;
  const h2 = Object.assign(document.createElement("h2"), { textContent: title });
  box.replaceChildren(...(rows.length ? [h2, dl] : []));
}

export function listen(selector: string, open: (files: File[]) => void): void {
  const input = get(selector, HTMLInputElement);
  input.addEventListener("change", () => {
    const items = [...(input.files ?? [])];
    // So that the same file can be chosen again.
    input.value = "";
    if (items.length) open(items);
  });
}

/** One stop for the Tab key; the arrows move inside. */
export function toolbar(bar: HTMLElement): void {
  const all = () =>
    [...(bar.querySelector(":popover-open") ?? bar).querySelectorAll("button")].filter((b) =>
      b.checkVisibility(),
    );
  const choose = (e: HTMLElement) => {
    for (const b of bar.querySelectorAll("button")) b.tabIndex = b === e ? 0 : -1;
  };
  bar.addEventListener("focusin", (e) => {
    if (e.target instanceof HTMLButtonElement) choose(e.target);
  });
  bar.addEventListener(
    "toggle",
    () => {
      const opener = bar.querySelector<HTMLElement>("[popovertarget]");
      if (opener && !bar.querySelector<HTMLElement>('[tabindex="0"]')?.checkVisibility())
        choose(opener);
    },
    true,
  );
  bar.addEventListener("keydown", (e) => {
    const buttons = all();
    const at = buttons.indexOf(e.target as HTMLButtonElement);
    const next = (at + 1) % buttons.length;
    const before = (Math.max(at, 0) - 1 + buttons.length) % buttons.length;
    const to = {
      ArrowRight: next,
      ArrowDown: next,
      ArrowLeft: before,
      ArrowUp: before,
      Home: 0,
      End: buttons.length - 1,
    }[e.key];
    const open = (e.target as Element).matches("[popovertarget]") && buttons.length > 0;
    if (to === undefined || (at < 0 && !open)) return;
    e.preventDefault();
    buttons[to]?.focus();
  });
  const first = bar.querySelector("button");
  if (first) choose(first);
}
