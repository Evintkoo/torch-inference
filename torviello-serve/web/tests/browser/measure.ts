// Copyright (c) 2026 Torviello.
// Target sizes (UI-6) and contrast (UI-1, UI-2) as the browser computes them.
import type { Page } from "playwright-core";

/** Every control smaller than a target may be, and every text or part too faint. */
export const misses = (page: Page, smallest: number): Promise<string[]> =>
  page.evaluate((smallest) => {
    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = 1;
    const draw = canvas.getContext("2d", { willReadFrequently: true })!;
    /** Any CSS colour painted over others, as the screen would show it. */
    const paint = (...layers: string[]) => {
      draw.clearRect(0, 0, 1, 1);
      for (const layer of layers) {
        draw.fillStyle = layer;
        draw.fillRect(0, 0, 1, 1);
      }
      return [...draw.getImageData(0, 0, 1, 1).data.slice(0, 3)];
    };
    const light = (rgb: number[]) => {
      const [r, g, b] = rgb.map((v) => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4));
      return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
    };
    const ratio = (a: number[], b: number[]) => (Math.max(light(a), light(b)) + 0.05) / (Math.min(light(a), light(b)) + 0.05);
    const behind = (from: Element | null): string[] => {
      const layers: string[] = [];
      for (let e = from; e; e = e.parentElement) layers.unshift(getComputedStyle(e).backgroundColor);
      return [getComputedStyle(document.body).backgroundColor, ...layers];
    };
    const open = document.querySelector("dialog[open]");
    const seen = (e: Element) => {
      const box = e.getBoundingClientRect();
      return e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) && box.width > 1 && box.height > 1 && (!open || open.contains(e));
    };
    const off = (e: Element) => !!e.closest(":disabled, [data-disabled=true]");
    const name = (e: Element) => `${e.tagName.toLowerCase()}.${e.getAttribute("class")?.split(" ")[0] ?? ""} "${(e.getAttribute("aria-label") ?? e.textContent ?? "").trim().slice(0, 30)}"`;
    const out: string[] = [];

    // a box on the photo is as large as what it marks; its row is the other way to it.
    // a bar of the strip is part of one target (UI-7)
    const controls = "a[href], button, input, select, textarea, [role=tab], [role=option], [tabindex='0'], label.tv-drop__zone";
    for (const e of document.querySelectorAll(controls)) {
      if (!seen(e) || off(e) || e.matches(".tv-picture__box, .tv-strip [role=option], pre, input[type=file]")) continue;
      const box = e.getBoundingClientRect();
      if (box.width < smallest - 0.5 || box.height < smallest - 0.5) out.push(`small ${Math.round(box.width)}x${Math.round(box.height)} ${name(e)}`);
    }

    for (const e of document.querySelectorAll("body *")) {
      const text = [...e.childNodes].some((n) => n.nodeType === 3 && n.textContent!.trim());
      if (!text || !seen(e) || off(e) || e.closest("option, [data-marking] .tv-picture__box:not([data-marked])")) continue;
      const under = behind(e);
      const got = ratio(paint(...under, getComputedStyle(e).color), paint(...under));
      if (got < 4.5) out.push(`text ${got.toFixed(2)} ${name(e)}`);
    }

    const part = (e: Element, colour: string, under: Element | null, what: string) => {
      const got = ratio(paint(...behind(under), colour), paint(...behind(under)));
      if (got < 3) out.push(`part ${got.toFixed(2)} ${what} ${name(e)}`);
    };
    for (const e of document.querySelectorAll(".tv-strip [role=option]")) {
      if (!seen(e)) continue;
      const bar = getComputedStyle(e.querySelector(".tv-strip__bar")!);
      part(e, e.hasAttribute("data-failed") ? bar.borderTopColor : bar.backgroundColor, e, "bar");
    }
    for (const e of document.querySelectorAll("input:not([type=file], [type=range]), textarea, select, .tv-drop__zone, .tv-menu__button")) {
      // the search field is bounded by the line under it
      const style = getComputedStyle(e);
      if (seen(e) && !off(e)) part(e, e.getAttribute("role") === "combobox" ? style.borderBottomColor : style.borderTopColor, e.parentElement, "border");
    }
    for (const e of document.querySelectorAll("[aria-current=page], [role=option][aria-selected=true]:not(.tv-strip *), tr[aria-selected=true] th")) {
      if (!seen(e)) continue;
      const style = getComputedStyle(e);
      const mark = e.tagName === "TH" ? style.boxShadow.replace(/ -?[\d.]+px.*$/, "")
        : e.tagName === "A" ? getComputedStyle(e, "::before").backgroundColor : style.borderLeftColor;
      part(e, mark, e, "mark");
    }
    const focused = document.activeElement;
    if (focused?.matches(":focus-visible")) {
      const style = getComputedStyle(focused);
      if (style.outlineStyle !== "none") part(focused, style.outlineColor, focused.parentElement, "ring");
    }
    return [...new Set(out)];
  }, smallest);

/** The unfilled end of a range's track against what is beside it, read from the screen. */
export async function trackContrast(page: Page, track = "input[type=range]"): Promise<number> {
  const box = (await page.locator(track).filter({ visible: true }).first().boundingBox())!;
  // a few pixels above are taken too: they show what the track lies on
  const clip = { x: box.x, y: box.y - 4, width: box.width, height: box.height + 4 };
  const shot = (await page.screenshot({ clip })).toString("base64");
  return page.evaluate(async (data) => {
    const bytes = Uint8Array.from(atob(data), (c) => c.charCodeAt(0));
    const bitmap = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
    const canvas = document.createElement("canvas");
    [canvas.width, canvas.height] = [bitmap.width, bitmap.height];
    const draw = canvas.getContext("2d")!;
    draw.drawImage(bitmap, 0, 0);
    const light = (x: number, y: number) => {
      const [r, g, b] = [...draw.getImageData(x, y, 1, 1).data].map((v) => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4));
      return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
    };
    const x = bitmap.width - 4;
    const [track, ground] = [light(x, 4 + Math.floor((bitmap.height - 4) / 2)), light(x, 1)];
    return (Math.max(track, ground) + 0.05) / (Math.min(track, ground) + 0.05);
  }, shot);
}
