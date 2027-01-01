// The theme and the language, on every page. This runs in the head before anything is drawn, so that a
// page never shows in the other theme or language first. For that it is a script without imports, which
// bar.ts puts there; the code of a page reads `lang` of the document and listens to its `language` event.
//
// The pages are in English. What changes has the Japanese next to it: `data-ja` for the text,
// `data-ja-label`, `data-ja-content`, `data-ja-href` and `data-ja-lang` for the attribute of that name.
(() => {
  const root = document.documentElement;
  const stored = (key: string) => {
    try {
      return localStorage.getItem(key);
    } catch {
      // Without storage, a choice lasts until the page is left.
      return null;
    }
  };
  const store = (key: string, value: string | null) => {
    try {
      if (value === null) localStorage.removeItem(key);
      else localStorage.setItem(key, value);
    } catch {
      // As above
    }
  };

  const THEME = "miru3d-theme";
  const dark = matchMedia("(prefers-color-scheme: dark)");
  const scheme = document.querySelector<HTMLMetaElement>('meta[name="color-scheme"]');
  const setTheme = (theme: string | null) => {
    if (scheme) scheme.content = theme === "light" || theme === "dark" ? theme : "light dark";
  };
  setTheme(stored(THEME));

  const LANGUAGE = "miru3d-language";
  /** A page of the guides is in one language, and the button leads to the page in the other. */
  const fixed = root.hasAttribute("data-fixed");
  const chosen = () => {
    const kept = stored(LANGUAGE);
    if (kept === "en" || kept === "ja") return kept;
    return navigator.languages.map((l) => l.slice(0, 2)).find((l) => l === "ja" || l === "en");
  };
  if (!fixed) root.lang = chosen() ?? "en";

  const ATTRIBUTES = { label: "aria-label", content: "content", href: "href", lang: "lang" };
  const english = new Map<Element, Record<string, string>>();
  const setText = () => {
    const ja = root.lang === "ja";
    for (const e of document.querySelectorAll<HTMLElement>("[data-ja]")) {
      const kept = english.get(e) ?? {};
      kept.text ??= e.textContent ?? "";
      english.set(e, kept);
      e.textContent = ja ? (e.dataset.ja ?? "") : kept.text;
    }
    for (const [name, attribute] of Object.entries(ATTRIBUTES))
      for (const e of document.querySelectorAll(`[data-ja-${name}]`)) {
        const kept = english.get(e) ?? {};
        kept[name] ??= e.getAttribute(attribute) ?? "";
        english.set(e, kept);
        e.setAttribute(attribute, ja ? (e.getAttribute(`data-ja-${name}`) ?? "") : kept[name]);
      }
  };

  const setLanguage = (next: string) => {
    root.lang = next;
    setText();
    document.dispatchEvent(new Event("language"));
  };

  const ready = () => {
    if (!fixed) setText();
    const language = document.querySelector<HTMLElement>("#site-language");
    language?.addEventListener("click", () => {
      const next = root.lang === "ja" ? "en" : "ja";
      store(LANGUAGE, next);
      if (!fixed) setLanguage(next);
    });
    document.querySelector("#site-theme")?.addEventListener("click", () => {
      const now = scheme?.content;
      const isDark = now === "dark" || (now !== "light" && dark.matches);
      // Back to what the device says is no choice to keep: the page follows the device again.
      const next = isDark === dark.matches ? (isDark ? "light" : "dark") : null;
      store(THEME, next);
      setTheme(next);
    });
    addEventListener("storage", ({ key, newValue }) => {
      if (key === THEME) setTheme(newValue);
    });
    // The way back may show the page as it was left, while another one changed what is chosen.
    addEventListener("pageshow", ({ persisted }) => {
      if (!persisted) return;
      document.querySelector<HTMLElement>("#site-menu:popover-open")?.hidePopover();
      setTheme(stored(THEME));
      const language = chosen() ?? "en";
      if (!fixed && language !== root.lang) setLanguage(language);
    });
  };
  document.addEventListener("readystatechange", ready, { once: true });
})();
