// The list: shows the examples of one entry of the package, or all of them. The address keeps the choice,
// so that the way back from an example leads to the same list.
const filters = document.querySelector("#filters") as HTMLFieldSetElement;
const cards = [...document.querySelectorAll<HTMLElement>("#cards > li")];
const radios = [...filters.querySelectorAll<HTMLInputElement>("input")];

function show(from: string) {
  for (const card of cards) card.hidden = from !== "" && card.dataset.from !== from;
}

const asked = new URLSearchParams(location.search).get("from") ?? "";
const first = radios.find((radio) => radio.value === asked);
if (first) first.checked = true;
show(first ? asked : "");

filters.onchange = () => {
  const from = radios.find((radio) => radio.checked)?.value ?? "";
  history.replaceState(null, "", from ? `?from=${encodeURIComponent(from)}` : location.pathname);
  // Without the transition where there is none, and where less motion is asked for
  if (!document.startViewTransition || matchMedia("(prefers-reduced-motion: reduce)").matches)
    return show(from);
  // The next choice skips a transition that has not started, which is no error.
  document.startViewTransition(() => show(from)).ready.catch(() => {});
};
