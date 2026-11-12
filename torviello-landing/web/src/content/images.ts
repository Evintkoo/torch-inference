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
import ledgerJpg from "@torviello/media/assets/landing/lic-ledger.jpg";
import ledgerWebp from "@torviello/media/assets/landing/lic-ledger.webp";
import ledgerSmWebp from "@torviello/media/assets/landing/lic-ledger-sm.webp";
import guaranteesJpg from "@torviello/media/assets/landing/lic-guarantees.jpg";
import guaranteesWebp from "@torviello/media/assets/landing/lic-guarantees.webp";
import guaranteesSmWebp from "@torviello/media/assets/landing/lic-guarantees-sm.webp";
import proofJpg from "@torviello/media/assets/landing/lic-proof.jpg";
import proofWebp from "@torviello/media/assets/landing/lic-proof.webp";
import proofSmWebp from "@torviello/media/assets/landing/lic-proof-sm.webp";
import closingJpg from "@torviello/media/assets/landing/lic-closing.jpg";
import closingWebp from "@torviello/media/assets/landing/lic-closing.webp";
import closingSmWebp from "@torviello/media/assets/landing/lic-closing-sm.webp";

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

/** Closing image: light carried through a run of optical fibre. */
export const closingVisual = {
  src: closingJpg,
  width: 1000,
  height: 333,
  alt: "Close-up of optical fibres running in parallel, lit orange against midnight blue",
  sources: webp(closingSmWebp, closingWebp, 1000),
  focus: "30% 50%",
} as const satisfies Picture;

/** Beside the capability ledger: patched server faces in a rack. */
export const ledgerPhoto = {
  src: ledgerJpg,
  width: 800,
  height: 1000,
  alt: "A rack of servers with a patch cable plugged into each machine",
  sources: webp(ledgerSmWebp, ledgerWebp, 800),
  focus: "50% 50%",
} as const satisfies Picture;

/** Over the guarantees: the repeating cells of a silicon wafer. */
export const guaranteesPhoto = {
  src: guaranteesJpg,
  width: 1280,
  height: 427,
  alt: "Macro view of a silicon wafer, a grid of identical chip dies catching orange light",
  sources: webp(guaranteesSmWebp, guaranteesWebp, 1280),
  focus: "50% 60%",
} as const satisfies Picture;

/** Over the proof band: chips and traces on a circuit board. */
export const proofPhoto = {
  src: proofJpg,
  width: 1280,
  height: 427,
  alt: "Close-up of integrated circuits and solder pins on a circuit board in warm orange light",
  sources: webp(proofSmWebp, proofWebp, 1280),
  focus: "50% 50%",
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
