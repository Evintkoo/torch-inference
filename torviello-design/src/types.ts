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

/** One column of a DataTable. */
export interface TableColumn {
  key: string;
  label: string;
  /** Right-aligned, in equal-width figures. */
  numeric?: boolean;
  /** Left out of a compact table where it is narrow; "first" goes before the others. */
  minor?: boolean | "first";
}

/** One reading of a LineChart; a null value is a missing reading. */
export interface ChartPoint {
  /** Milliseconds since the epoch. */
  at: number;
  value: number | null;
}
