// Copyright (c) 2026 Torviello.
// The landing imagery (ticket 0054, LP-15), imported from the owning unit
// (GOV-12.07). Photos come from the approved reference board; the two
// illustrations are hand-authored SVG. Provenance:
// torviello-media/assets/landing/README.md.
import buildersJpg from "@torviello/media/assets/landing/builders-trim.jpg";
import buildersWebp from "@torviello/media/assets/landing/builders.webp";
import buildersSmWebp from "@torviello/media/assets/landing/builders-sm.webp";
import cityJpg from "@torviello/media/assets/landing/city-trim.jpg";
import cityWebp from "@torviello/media/assets/landing/city.webp";
import citySmWebp from "@torviello/media/assets/landing/city-sm.webp";
import teamsJpg from "@torviello/media/assets/landing/teams-trim.jpg";
import teamsWebp from "@torviello/media/assets/landing/teams.webp";
import teamsSmWebp from "@torviello/media/assets/landing/teams-sm.webp";
import requestPathSvg from "@torviello/media/assets/landing/request-path.svg";
import resultHorizonSvg from "@torviello/media/assets/landing/result-horizon.svg";

import type { Picture } from "./types";

const webp = (small: string, full: string, width: number): Picture["sources"] => [
  { type: "image/webp", srcset: `${small} ${Math.round(width / 2)}w, ${full} ${width}w` },
];

/** Hero centerpiece: the request path as light passing through four stages. */
export const heroVisual = {
  src: requestPathSvg,
  width: 1600,
  height: 686,
  alt: "A thin orange line of light travelling through four glass plates in a row, one for each stage of a request",
  sources: [],
  focus: "50% 50%",
} as const satisfies Picture;

/** Closing image: the line arriving, the result. */
export const closingVisual = {
  src: resultHorizonSvg,
  width: 1600,
  height: 533,
  alt: "An orange line of light arriving at a bright point on a dark horizon",
  sources: [],
  focus: "70% 50%",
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
