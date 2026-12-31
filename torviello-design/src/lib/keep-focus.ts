// Copyright (c) 2026 Torviello.
// A pressed control often goes away: it is replaced, hidden or disabled. The
// focus then moves to what stands in its place, never to the body. The areas
// that may take it are marked with data-region (and tabindex="-1"); inside one,
// data-next marks what should be tried first.

const CONTROLS = "button, a[href], input, select, textarea, [tabindex='0']";

/** Typing may remove or replace things; the next key must not press anything. */
const TYPED = "textarea, input:not([type=button], [type=submit], [type=checkbox], [type=radio], [type=range], [type=file])";

const shown = (e: Element): boolean => e.isConnected && !e.closest("[hidden]") && (e.checkVisibility?.() ?? true);
const usable = (e: Element): boolean => shown(e) && !e.matches(":disabled");

function first(region: HTMLElement): HTMLElement | undefined {
  const marked = region.querySelectorAll<HTMLElement>("[data-next][tabindex], [data-next] button");
  // what acts comes before what leads away
  const all = [...region.querySelectorAll<HTMLElement>(CONTROLS)];
  return [...marked, ...all.filter((e) => e.tagName !== "A"), ...all.filter((e) => e.tagName === "A")].find(usable);
}

/** A button that cannot be pressed yet may be what comes next, so no other is taken for it. */
const next = (region: HTMLElement): HTMLElement | undefined =>
  [...region.querySelectorAll("button:disabled")].some(shown) ? undefined : first(region);

export function keepFocus(root: HTMLElement) {
  let last: HTMLElement | null = null;
  let regions: HTMLElement[] = [];
  /** An area holding the focus while its control cannot take it. */
  let holder: HTMLElement | null = null;

  function onfocusin(event: FocusEvent): void {
    const target = event.target as HTMLElement;
    if (target === holder) return;
    holder = null;
    last = target;
    regions = [];
    for (let e = target.parentElement; e; e = e.parentElement) if (e.hasAttribute("data-region")) regions.push(e);
  }

  function check(): void {
    if (!last || document.querySelector("dialog[open]")) return;
    const at = document.activeElement;
    if (holder && at === holder) {
      if (usable(last)) last.focus();
      else if (!shown(last) && !last.matches(TYPED)) next(holder)?.focus();
      return;
    }
    // the focus is somewhere sensible, or what had it still can
    if ((at !== last && at !== document.body) || usable(last)) return;
    const region = regions.find(shown) ?? root;
    // only disabled for a while: wait in its area, not on a neighbour
    const instead = shown(last) || last.matches(TYPED) ? undefined : next(region);
    if (instead) return instead.focus();
    holder = region;
    region.focus();
  }

  const watch = new MutationObserver(check);
  watch.observe(root, { subtree: true, childList: true, attributes: true, attributeFilter: ["disabled", "hidden", "class", "style"] });
  root.addEventListener("focusin", onfocusin);

  return {
    destroy() {
      watch.disconnect();
      root.removeEventListener("focusin", onfocusin);
    },
  };
}
