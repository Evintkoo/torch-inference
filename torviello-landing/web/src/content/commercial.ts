// Copyright (c) 2026 Torviello.
// TD-05: the commercial page as a summary of the license, one section per
// question. Each statement repeats LICENSE, COMMERCIAL_LICENSE.md or SECURITY.md
// and names its clause; the page adds no term of its own.
import { links } from "./site";

export interface TermsRow {
  /** Clause numbers of LICENSE, or the document's name. */
  clause: string;
  name: string;
  text: string;
}

export interface TermsSection {
  id: string;
  title: string;
  intro: string;
  rows: readonly TermsRow[];
  source: { label: string; href: string };
}

const licensePart = (anchor: string): string => `${links.license}#${anchor}`;

export const termsNote =
  "This page is a summary and grants no rights. The license text decides, and a permission counts only when it is in writing.";

export const terms: readonly TermsSection[] = [
  {
    id: "who-needs-one",
    title: "Who needs a commercial license",
    intro: "You need a written commercial license before you use the engine, or anything it produces, for a commercial purpose.",
    rows: [
      { clause: "1.6", name: "Business use", text: "Use by or for a for-profit company to build, operate, host, price, market or sell a product or service." },
      { clause: "1.6", name: "Hosted inference", text: "Running the engine as a hosted or managed service, or as part of a service offered for a fee." },
      { clause: "1.6", name: "Products and resale", text: "Resale, managed distribution, or including the engine in a commercial product." },
    ],
    source: { label: "License, definitions", href: licensePart("1-definitions") },
  },
  {
    id: "free-use",
    title: "What is free",
    intro: "The source-available license covers noncommercial purposes at no cost.",
    rows: [
      { clause: "2.1", name: "Read, install, run", text: "Study the source and run the unmodified engine on equipment you control." },
      { clause: "2.2", name: "Your data and settings", text: "Supplying your own input and configuration counts as use, not as modification." },
      { clause: "1.7", name: "Who this covers", text: "Personal study, public research, hobby projects, and charities, schools, public research bodies and government institutions." },
    ],
    source: { label: "License, grant", href: licensePart("2-grant") },
  },
  {
    id: "permission",
    title: "What needs permission first",
    intro: "Without prior written permission, the license does not allow any of these.",
    rows: [
      { clause: "3.2", name: "Changes", text: "Modifying the software or creating work based on it." },
      { clause: "3.3", name: "Sharing copies", text: "Publishing, hosting, mirroring, forking or packaging it for anyone else." },
      { clause: "3.4", name: "Benchmark figures", text: "Publishing a benchmark figure without its hardware, date, configuration and method, and a note that Torviello did not produce or endorse it." },
      { clause: "3.7", name: "The name", text: "Using the Torviello name to suggest an endorsement." },
    ],
    source: { label: "License, restrictions", href: licensePart("3-restrictions") },
  },
  {
    id: "commercial-terms",
    title: "What commercial terms cover",
    intro: "A commercial license is a written agreement. Its terms cover these subjects; the details and the price are agreed case by case.",
    rows: [
      { clause: "Commercial license", name: "Use and redistribution", text: "Hosted inference, resale, managed distribution or inclusion in your product." },
      { clause: "Commercial license", name: "Support and service levels", text: "Support and service-level commitments. The free license includes no duty to maintain or support." },
      { clause: "Commercial license", name: "Warranty and indemnity", text: "Both are subjects of the commercial terms. The free license provides the software as is." },
    ],
    source: { label: "Commercial license", href: links.commercialLicense },
  },
  {
    id: "warranty",
    title: "Warranty and liability",
    intro: "Under the free license you carry the risk of using the engine.",
    rows: [
      { clause: "8.1", name: "As is", text: "The software and its outputs come without warranty, to the fullest extent the law permits." },
      { clause: "8.2", name: "Model answers", text: "Predictions can be wrong or biased. Verify them independently before a safety, medical, legal, financial, employment or procurement decision." },
      { clause: "9", name: "Liability", text: "Liability is limited to the amount you paid for the software, except where the law does not allow that limit." },
    ],
    source: { label: "License, no warranty", href: licensePart("8-no-warranty-nature-of-the-results") },
  },
  {
    id: "ending",
    title: "How the license ends",
    intro: "The free license continues until it is terminated.",
    rows: [
      { clause: "7.2", name: "Breach", text: "A breach ends it. After a first written notice you have 32 days to comply fully and correct the consequences." },
      { clause: "7.4", name: "Afterwards", text: "Stop using the software and delete every copy, including benchmark reports you hold." },
    ],
    source: { label: "License, term and termination", href: licensePart("7-term-and-termination") },
  },
];

export const contents = [
  ...terms.map(({ id, title }) => ({ id, label: title })),
  { id: "inquiry", label: "Prepare an inquiry" },
  { id: "questions", label: "What to bring" },
];
