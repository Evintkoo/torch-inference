// Copyright (c) 2026 Torviello.
// The landing imagery (ticket 0054, LP-15), imported from the owning unit
// (GOV-12.07). The hero, closing and middle photographs are CC0 (LP-16, ticket
// 0055), graded once to the brand duotone; the audience photos come from the
// approved reference board. Provenance: torviello-media/assets/landing/README.md
// and provenance.json.
import buildersJpg from "@torviello/media/assets/landing/builders-trim.jpg";
import buildersWebp from "@torviello/media/assets/landing/builders.webp";
import buildersSmWebp from "@torviello/media/assets/landing/builders-sm.webp";
import cityJpg from "@torviello/media/assets/landing/city-trim.jpg";
import cityWebp from "@torviello/media/assets/landing/city.webp";
import citySmWebp from "@torviello/media/assets/landing/city-sm.webp";
import teamsJpg from "@torviello/media/assets/landing/teams-trim.jpg";
import teamsWebp from "@torviello/media/assets/landing/teams.webp";
import teamsSmWebp from "@torviello/media/assets/landing/teams-sm.webp";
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

export const builderPhoto = {
  src: buildersJpg,
  width: 768,
  height: 340,
  alt: "A developer working at a laptop in warm lamp light at night",
  sources: webp(buildersSmWebp, buildersWebp, 768),
  focus: "35% 60%",
} as const satisfies Picture;

export const teamPhoto = {
  src: teamsJpg,
  width: 464,
  height: 478,
  alt: "Three colleagues smiling together as they look at a laptop",
  sources: webp(teamsSmWebp, teamsWebp, 464),
  focus: "50% 35%",
} as const satisfies Picture;

export const cityPhoto = {
  src: cityJpg,
  width: 668,
  height: 350,
  alt: "A dusk cityscape with an orange line of light threading through glass panels",
  sources: webp(citySmWebp, cityWebp, 668),
  focus: "45% 55%",
} as const satisfies Picture;
