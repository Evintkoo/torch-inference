// Copyright (c) 2026 Torviello.
// The landing imagery (ticket 0054, LP-15), imported from the owning unit
// (GOV-12.07). The hero photograph is CC0 (LP-16, ticket 0055), graded once to
// the brand duotone. The audience rows carry measurements, not photographs
// (LP-20). Provenance: torviello-media/assets/landing/README.md and
// provenance.json.
import heroJpg from "@torviello/media/assets/landing/lic-hero.jpg";
import heroWebp from "@torviello/media/assets/landing/lic-hero.webp";
import heroSmWebp from "@torviello/media/assets/landing/lic-hero-sm.webp";

import type { Picture } from "./types";

const webp = (small: string, full: string, width: number): Picture["sources"] => [
  { type: "image/webp", srcset: `${small} ${Math.round(width / 2)}w, ${full} ${width}w` },
];

/** Hero centerpiece: a long-exposure light path, the request path made visible. */
export const heroVisual = {
  src: heroJpg,
  width: 1600,
  height: 617,
  alt: "Long-exposure streaks of orange light bending along a road at dusk, one continuous path",
  sources: webp(heroSmWebp, heroWebp, 1600),
  focus: "40% 70%",
} as const satisfies Picture;
