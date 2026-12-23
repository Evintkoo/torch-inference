// Copyright (c) 2026 Torviello.
// Domain types shared by the landing content module and the components that
// render it. Components accept these shapes instead of loose per-field strings.
import type { IconName } from "../lib/icons";

export type { IconName };

/** A link that may leave the site. External links open safely in a new tab. */
export interface LinkTarget {
  href: string;
  external?: boolean;
}

/** A labelled call to action rendered by the Button primitive. */
export interface Action extends LinkTarget {
  label: string;
  icon?: IconName;
}

export interface NavItem extends LinkTarget {
  label: string;
}

export interface FooterContent {
  legal: string;
  links: readonly { label: string; href: string }[];
}

/** A responsive image: a fallback file plus modern sources, with intrinsic size. */
export interface Picture {
  /** The fallback file; its size is `width` x `height`. */
  src: string;
  width: number;
  height: number;
  /** Meaningful alt text; empty only for purely decorative images. */
  alt: string;
  sources: readonly { type: string; srcset: string }[];
  /** CSS object-position: the art-directed focal point of the crop. */
  focus?: string;
}

export interface CtaContent {
  heading: string;
  body: string;
  primary: Action;
  secondary: Action;
}
