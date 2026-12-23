// Copyright (c) 2026 Torviello.
// The exploded engine of the website design (ticket 0084, TD-02): three rounded
// plates (API cover, model runtime, host base) in an orthographic projection on
// a 2D canvas. `yaw` turns the stack; `gap` is 1 separated, 0 assembled. The
// colours are the drawing's materials, painted, not page styling.
import { drawBeams, drawBlast, drawBoard, lightPower } from "./engine-light";

const TAU = Math.PI * 2;
export const SCENE_WIDTH = 1200;
export const SCENE_HEIGHT = 1050;

export function drawEngine(c: CanvasRenderingContext2D, yaw: number, gap: number, mark: CanvasImageSource | null, time = 0, flash = 0, charge = 0): void {
  const gradient = (x: number, y: number, X: number, Y: number, colours: readonly string[]): CanvasGradient => {
    const g = c.createLinearGradient(x, y, X, Y);
    colours.forEach((colour, i) => g.addColorStop(i / (colours.length - 1), colour));
    return g;
  };
  const plane = (z: number): void => {
    const k = Math.cos(yaw);
    const s = Math.sin(yaw);
    c.setTransform(k, 0.49 * s, -s, 0.49 * k, 600, 540 - z);
  };
  const tile = (w: number, r: number, fill: string | CanvasGradient | null, stroke: string | null = null, width = 1): void => {
    c.beginPath();
    c.roundRect(-w / 2, -w / 2, w, w, r);
    if (fill) {
      c.fillStyle = fill;
      c.fill();
    }
    if (stroke) {
      c.lineWidth = width;
      c.strokeStyle = stroke;
      c.stroke();
    }
  };
  const glow = (z: number, w: number, h: number, colour: string, edge = "#ff510000"): void => {
    c.save();
    c.setTransform(w, 0, 0, h, 600, 540 - z);
    const g = c.createRadialGradient(0, 0, 0, 0, 0, 1);
    g.addColorStop(0, colour);
    g.addColorStop(1, edge);
    c.fillStyle = g;
    c.fillRect(-1, -1, 2, 2);
    c.restore();
  };
  const slab = (z: number, w: number, depth: number, r: number, hot = false): void => {
    c.resetTransform();
    const edge = gradient(120, 0, 1080, 0, hot
      ? ["#7a1e02", "#ff7825", "#fff7bd", "#ff9f47", "#fff6b7", "#ff4c00", "#87230b"]
      : ["#141619", "#76777a", "#292b2c", "#13151a", "#48494b", "#989a9b", "#292929", "#101012", "#484b4c"]);
    for (let j = depth; j >= 1; j -= 1) {
      plane(z - j);
      tile(w, r, edge, j === depth || j === 3 ? "#ffffff92" : null, 2);
    }
    plane(z);
    tile(w, r, gradient(-360, -280, 310, 380, hot ? ["#fff0aa", "#ff7a24", "#ff3700"] : ["#66686c", "#292b30", "#16171b", "#393a3d"]), hot ? "#ffdf9a" : "#b2b4b6", 2);
  };

  c.resetTransform();
  c.clearRect(0, 0, SCENE_WIDTH, SCENE_HEIGHT);
  const base = -72 - 120 * gap;
  const top = 100 + 126 * gap;

  const power = lightPower(gap);

  // Board light, under everything.
  const halo = (z: number, w: number, h: number, rgb: string, alpha: string): void => {
    c.globalAlpha = power;
    glow(z, w, h, `#${rgb}${alpha}`, `#${rgb}00`);
    c.globalAlpha = 1;
  };
  halo(base + 40, 600, 420, "c2410c", "55");
  halo(base - 60, 560, 330, "ff713f", "66");
  plane(base - 60);
  drawBoard(c, power, time, flash);

  // Host base.
  glow(-20, 590, 490, "#d8e4ff19");
  glow(base - 65, 500, 230, "#fa3c0017");
  slab(base - 34, 663, 25, 60);
  slab(base, 690, 38, 65);
  plane(base);
  for (let i = 0; i < 4; i += 1) {
    c.rotate(TAU / 4);
    for (let j = -253; j < 254; j += 9) {
      c.fillStyle = "#969799";
      c.fillRect(j, 296, 3, 30);
      c.fillStyle = "#0d0e10";
      c.fillRect(j + 3, 296, 3, 30);
    }
  }
  tile(568, 40, "#0b0c10", "#8c8c8c", 3);

  // Model runtime.
  glow(base + 10, 410, 190, "#ff53009c");
  slab(4, 608, 39, 46, true);
  glow(-22, 520, 180, "#ff4a0066");
  plane(5);
  for (let i = 0; i < 12; i += 1) tile(598 - i * 15, 44, null, "#fff6c77d", 2);
  slab(20, 465, 15, 29);
  plane(20);
  tile(418, 14, "#ff5a12", "#ffbb62", 3);
  for (let i = -195; i <= 195; i += 15) {
    for (let j = -195; j <= 195; j += 15) {
      c.fillStyle = (i + j) % 3 ? "#ffbc56" : "#ff9637";
      c.fillRect(i, j, 10, 10);
    }
  }
  glow(35, 480, 245, "#ff722c70");

  // API cover.
  slab(top - 55, 653, 12, 55);
  slab(top, 680, 55, 60);
  plane(top);
  tile(655, 49, null, "#111215", 3);
  tile(648, 46, null, "#ffffff49", 1.7);
  for (let i = -312; i < 313; i += 2) {
    c.fillStyle = `rgba(255,255,255,${0.015 + 0.022 * Math.abs(Math.sin(i * 44))})`;
    c.fillRect(-300, i, 600, 1);
  }
  for (let i = 0; i < 4; i += 1) {
    c.rotate(TAU / 4);
    c.fillStyle = "#131417";
    c.beginPath();
    c.arc(285, 285, 11, 0, TAU);
    c.fill();
    c.strokeStyle = "#999";
    c.stroke();
    c.fillStyle = "#595959";
    c.fillRect(278, 284, 14, 2);
  }
  if (mark) c.drawImage(mark, -135, -135, 270, 270);
  c.font = "bold 19px monospace";
  c.fillStyle = "#cbcaca";
  c.fillText("T O R V I E L L O    /    E N G I N E", -233, 282);

  drawBeams(c, 540 - top, yaw, power, time);
  drawBlast(c, 540 - (base + top) / 2, charge, flash);
}
