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
  icon: IconName;
}

export interface NavItem extends LinkTarget {
  label: string;
}

export interface FooterColumn {
  title: string;
  links: readonly { label: string; href: string }[];
}

export interface PathStage {
  name: string;
  fact: string;
  evidence: string;
}

export interface EngineSession {
  commands: readonly string[];
  output: string;
}

export interface SessionField {
  key: string;
  value: string;
  note: string;
}

export type RouteStatus = "implemented" | "specified";

export interface LedgerRow {
  route: string;
  purpose: string;
  status: RouteStatus;
}

export interface Guarantee {
  statement: string;
  evidence: string;
}

export interface ProofMetric {
  label: string;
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

/** Which benchmark tests an audience row draws: their ids, or every test. The figures come from the report. */
export type AudienceMark =
  | { form: "pair"; workloads: readonly string[] }
  | { form: "multiples"; workloads: "all" };

export interface Audience {
  name: string;
  statement: string;
  body: string;
  action: Action;
  mark: AudienceMark;
}

export interface HeroContent {
  lead: string;
  finale: string;
  body: string;
  primary: Action;
  secondary: Action;
  trust: readonly string[];
}

export interface InstallExample {
  commands: readonly string[];
  steps: readonly string[];
  /** The chrome label. Defaults to "Illustrative example" for invented sessions. */
  note?: string;
}

/** One platform's install tab (LP3-11): commands and notes come from INSTALL.md. */
export interface InstallPlatform extends InstallExample {
  id: string;
  tab: string;
  caveat: string;
}

export interface InstallBandContent {
  heading: string;
  body: string;
  docs: Action;
  /** One direct download per platform, from the latest release. */
  downloads: readonly Action[];
  /** Where the checksums and every other release file live. */
  verify: Action;
  platforms: readonly InstallPlatform[];
}

export interface OperatorCheck {
  question: string;
  signal: string;
  answer: string;
}

export interface PlatformEvidence {
  platform: string;
  built: string;
  started: string;
  state: "verified" | "open";
}

export interface LicensingContent {
  heading: string;
  body: string;
  sides: readonly { title: string; statements: readonly string[] }[];
  actions: readonly Action[];
}

export interface CtaContent {
  heading: string;
  body: string;
  primary: Action;
  secondary: Action;
}
