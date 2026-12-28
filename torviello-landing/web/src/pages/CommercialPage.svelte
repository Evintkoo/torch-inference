<!-- Copyright (c) 2026 Torviello. -->
<!-- TD-05: the commercial terms with their contents beside them, a local inquiry
     draft and the license files. Nothing is collected or sent. -->
<script lang="ts">
  import PageToc from "@torviello/design/src/ui/molecules/PageToc.svelte";
  import Disclosures from "@torviello/design/src/ui/molecules/Disclosures.svelte";
  import InquiryBuilder from "../components/sections/InquiryBuilder.svelte";
  import LandingTemplate from "@torviello/design/src/layout/LandingTemplate.svelte";
  import NavBar from "@torviello/design/src/ui/organisms/NavBar.svelte";
  import SiteFooter from "@torviello/design/src/ui/organisms/SiteFooter.svelte";
  import Heading from "@torviello/design/src/typography/Heading.svelte";
  import { contents, terms, termsNote } from "../content/commercial";
  import { discussion, siteNav } from "../content/home";
  import { footer as footerContent } from "../content/landing";
  import { links } from "../content/site";
  import { footerFromRoot, fromRoot } from "../lib/site-links";

  // Served at /commercial/, one level below the site root.
  const DEPTH = 1;
  const clauseWords = (clause: string): string => (/^\d/.test(clause) ? `Clause ${clause}` : clause);
  const siteFooter = footerFromRoot(footerContent, DEPTH);
  const files = [
    { label: "Commercial license terms", href: fromRoot(links.commercialLicense, DEPTH) },
    { label: "Source-available license", href: fromRoot(links.license, DEPTH) },
    { label: "How to get in touch", href: fromRoot(links.security, DEPTH) },
  ];
</script>

<LandingTemplate flush>
  {#snippet nav()}
    <NavBar links={siteNav(DEPTH)} currentHref={fromRoot(links.commercial, DEPTH)} installHref={fromRoot(links.install, DEPTH)} />
  {/snippet}

  {#snippet children()}
    <div class="tv-band tv-deal">
      <div class="tv-wrap">
        <Heading variant="page" lines={["Commercial terms"]} />
        <p class="tv-deal__lede tv-type-muted">
          Torviello is free for noncommercial use. To use it in a business, a hosted service or a product you distribute,
          you need a written commercial license.
        </p>
        <p class="tv-deal__files">
          {#each files as file (file.href)}
            <a class="tv-text-link" href={file.href}>{file.label}</a>
          {/each}
        </p>
      </div>
    </div>
    <div class="tv-band">
      <div class="tv-wrap tv-terms">
        <PageToc items={contents} />
        <div class="tv-terms__body">
          <p class="tv-terms__note">{termsNote}</p>
          {#each terms as section (section.id)}
            <section class="tv-terms__section" id={section.id} aria-labelledby="{section.id}-title">
              <h2 class="tv-section__title" id="{section.id}-title">{section.title}</h2>
              <p class="tv-type-muted">{section.intro}</p>
              <dl class="tv-terms__rows">
                {#each section.rows as row (row.name)}
                  <div>
                    <dt>{row.name}<span class="tv-type-meta">{clauseWords(row.clause)}</span></dt>
                    <dd>{row.text}</dd>
                  </div>
                {/each}
              </dl>
              <a class="tv-text-link" href={fromRoot(section.source.href, DEPTH)}>Read the full text: {section.source.label}</a>
            </section>
          {/each}
          <section class="tv-terms__section" id="inquiry" aria-label="Prepare an inquiry">
            <InquiryBuilder />
          </section>
          <section class="tv-terms__section" id="questions" aria-labelledby="questions-title">
            <h2 class="tv-section__title" id="questions-title">What to bring to the discussion</h2>
            <Disclosures items={discussion} />
          </section>
        </div>
      </div>
    </div>
  {/snippet}

  {#snippet footer()}
    <SiteFooter id="community" content={siteFooter} />
  {/snippet}
</LandingTemplate>

<style>
  .tv-deal {
    background: radial-gradient(ellipse at 5% 95%, color-mix(in srgb, var(--tv-action-primary) 26%, transparent), transparent 55%);
  }

  .tv-deal__lede {
    max-width: var(--tv-measure);
    margin: 0 0 var(--tv-space-4);
  }

  .tv-deal__files {
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--tv-space-8);
    margin: 0;
  }

  .tv-terms {
    display: grid;
    gap: var(--tv-space-12);
  }

  .tv-terms__body {
    display: grid;
    gap: var(--tv-space-16);
    min-width: 0;
  }

  .tv-terms__note {
    max-width: var(--tv-measure);
    margin: 0;
    padding-left: var(--tv-space-4);
    border-left: 2px solid var(--tv-action-primary);
  }

  .tv-terms__section {
    min-width: 0;
    scroll-margin-top: calc(var(--tv-space-16) + var(--tv-space-12));
  }

  .tv-terms__section h2 {
    max-width: none;
    margin-bottom: var(--tv-space-4);
  }

  .tv-terms__section > p {
    max-width: var(--tv-measure);
    margin: 0;
  }

  .tv-terms__rows {
    margin: var(--tv-space-6) 0 var(--tv-space-2);
  }

  .tv-terms__rows > div {
    display: grid;
    gap: var(--tv-space-1) var(--tv-space-8);
    padding: var(--tv-space-4) 0;
    border-top: 1px solid var(--tv-border-glass);
  }

  .tv-terms__rows dt {
    display: grid;
    align-content: start;
    font-weight: var(--tv-weight-semibold);
  }

  .tv-terms__rows dt span {
    font-weight: var(--tv-weight-regular);
  }

  .tv-terms__rows dd {
    max-width: var(--tv-measure);
    margin: 0;
    color: var(--tv-text-muted);
  }

  @media (min-width: 600px) {
    .tv-terms__rows > div {
      grid-template-columns: 13rem minmax(0, 1fr);
    }
  }

  @media (min-width: 960px) {
    .tv-terms {
      grid-template-columns: 15rem minmax(0, 1fr);
      column-gap: var(--tv-space-16);
    }
  }
</style>
