// Copyright (c) 2026 Torviello.
// The data shapes the design components take.
import type { IconName } from "../brand/icons";

export type Outcome = "win" | "tie" | "loss";

/** A link that may leave the site. External links open safely in a new tab. */
export interface LinkTarget {
  href: string;
  external?: boolean;
}

export interface NavItem extends LinkTarget {
  label: string;
}

export interface FooterContent {
  legal: string;
  links: readonly { label: string; href: string }[];
}
