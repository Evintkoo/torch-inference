// Copyright (c) 2026 Torviello.
// A pressed or focused control often goes away: it is replaced, hidden or
// disabled. The focus then moves to something that does not act, never to the
// body: the message or heading that says what happened, or, when a panel is
// closed by its own button, the control that opened it. So a second key press
// does nothing by surprise.
//
// Areas are marked with data-region (and tabindex="-1"); inside one, data-next
// marks the message. A panel's close button lies in data-close="name" and the
// control that opens it in data-opens="name".

/** Never given the focus in place of what went away. */
const ACTS = "button, a[href], input, select, textarea, summary, label, [tabindex='0']";

/** Typing may remove or replace things; what is typed in comes back to itself. */
const TYPED = "textarea, input:not([type=button], [type=submit], [type=checkbox], [type=radio], [type=range], [type=file])";

const shown = (e: Element): boolean => e.isConnected && !e.closest("[hidden]") && (e.checkVisibility?.() ?? true);
const usable = (e: Element): boolean => shown(e) && !e.matches(":disabled");

/** What says what happened in an area: its marked message, else its heading. */
const says = (region: HTMLElement): HTMLElement | undefined =>
  [...region.querySelectorAll<HTMLElement>("[data-next]"), ...region.querySelectorAll<HTMLElement>("h1, h2, h3")].find(
    (e) => shown(e) && !e.matches(ACTS) && !!(e.getAttribute("aria-label") ?? e.textContent)!.trim(),
  );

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

  /** Where the focus belongs once `gone` is no longer on the page. */
  function move(gone: HTMLElement, region: HTMLElement): void {
    const closed = gone.closest("[data-close]")?.getAttribute("data-close");
    const opener = closed ? root.querySelector<HTMLElement>(`[data-opens="${closed}"] :is(button, a[href])`) : null;
    const to = opener && usable(opener) ? opener : says(region) ?? region;
    if (!to.hasAttribute("tabindex") && !to.matches(ACTS)) to.setAttribute("tabindex", "-1");
    to.focus();
  }

  function check(): void {
    if (!last || document.querySelector("dialog[open]")) return;
    const at = document.activeElement;
    if (holder && at === holder) {
      if (usable(last)) last.focus();
      else if (!shown(last) && !last.matches(TYPED)) move(last, holder);
      return;
    }
    // the focus is somewhere sensible, or what had it still can
    if ((at !== last && at !== document.body) || usable(last)) return;
    const region = regions.find(shown) ?? root;
    // only disabled for a while: wait in its area, and come back
    if (!shown(last) && !last.matches(TYPED)) return move(last, region);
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
