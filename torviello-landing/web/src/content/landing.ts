// Copyright (c) 2026 Torviello.
// What the shared chrome, the benchmark page and the install section share:
// the closing actions, the footer and the release downloads.
import { links } from "./site";
import type { Action, CtaContent, FooterContent } from "./types";

export const cta = {
  heading: "Start building today.",
  body: "From install to a running server, the docs walk you through every step.",
  primary: { label: "Get Started", href: "#download", icon: "arrow-right" },
  secondary: { label: "View on GitHub", href: links.repo, icon: "github", external: true },
} as const satisfies CtaContent;

export const footer = {
  legal: "Source-available. Commercial use needs a license.",
  links: [
    { label: "Docs", href: links.docs },
    { label: "API", href: links.apiReference },
    { label: "Licensing", href: links.commercial },
    { label: "Releases", href: links.releases },
    { label: "GitHub", href: links.repo },
    { label: "Issues", href: links.issues },
    { label: "Contribute", href: links.contributing },
    { label: "License", href: links.license },
  ],
} as const satisfies FooterContent;

/** One direct download per platform, from the latest release. */
export const downloads = [
  { label: "macOS arm64", href: links.downloadMacos, icon: "package" },
  { label: "Linux x86_64", href: links.downloadLinux, icon: "package" },
  { label: "Windows .msi", href: links.downloadWindows, icon: "package" },
] as const satisfies readonly Action[];
