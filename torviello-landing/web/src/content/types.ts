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

export interface Audience {
  name: string;
  statement: string;
  body: string;
  action: Action;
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
}

export interface InstallBandContent {
  heading: string;
  body: string;
  docs: Action;
  example: InstallExample;
}

export interface CtaContent {
  heading: string;
  body: string;
  primary: Action;
  secondary: Action;
}
