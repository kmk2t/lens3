// For the pages with text and code: the buttons that copy code, and the list of what is on the page,
// which shows where the reader is.
import type { Language } from "./bar.ts";

const COPIED = { en: "Copied", ja: "コピーしました" };
for (const button of document.querySelectorAll<HTMLElement>("[data-copy]")) {
  const code = button.closest(".code")?.querySelector("code");
  button.onclick = async () => {
    await navigator.clipboard.writeText(code?.textContent ?? "");
    const before = button.textContent;
    const copied = COPIED[document.documentElement.lang as Language];
    if (before === copied) return;
    button.textContent = copied;
    setTimeout(() => {
      // The language may have changed in the meantime.
      if (button.textContent === copied) button.textContent = before;
    }, 1600);
  };
  button.ariaLive = "polite";
}

// The code of an example leaves out what happens without WebGL 2 or without its model.
const failed = document.querySelector<HTMLElement>("#failed");
if (failed) {
  const tell = (error: unknown) => {
    if (error instanceof Error && !(error instanceof DOMException)) failed.hidden = false;
  };
  addEventListener("error", ({ error }) => tell(error));
  addEventListener("unhandledrejection", ({ reason }) => tell(reason));
}

const links = new Map(
  [...document.querySelectorAll<HTMLAnchorElement>(".here a")].map((link) => [
    decodeURIComponent(link.hash.slice(1)),
    link,
  ]),
);
const headings = [...links.keys()].flatMap((id) => document.getElementById(id) ?? []);
function showPlace() {
  // The last heading above the upper part of the window, or the last one at the end of the page
  const line = innerHeight * 0.3;
  const atEnd = scrollY + innerHeight >= document.documentElement.scrollHeight - 2;
  const passed = headings.filter((heading) => heading.getBoundingClientRect().top < line);
  const now = scrollY > 0 && atEnd ? headings.at(-1) : passed.at(-1);
  for (const [id, link] of links) {
    if (id !== now?.id) link.removeAttribute("aria-current");
    else if (link.ariaCurrent !== "location") {
      link.ariaCurrent = "location";
      // Only the list scrolls, and not the page with it.
      const list = link.closest("nav");
      if (!list) continue;
      const [a, b] = [link.getBoundingClientRect(), list.getBoundingClientRect()];
      if (a.top < b.top || a.bottom > b.bottom) list.scrollTop += a.top - b.top - b.height / 3;
    }
  }
}
if (headings.length) {
  let asked = 0;
  const ask = () => {
    cancelAnimationFrame(asked);
    asked = requestAnimationFrame(showPlace);
  };
  addEventListener("scroll", ask, { passive: true });
  addEventListener("resize", ask);
  showPlace();
}
