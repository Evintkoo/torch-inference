<!-- Copyright (c) 2026 Torviello. -->
<!-- Landing redesign (ticket 0041, LP-08 second amendment): the footer —
     brand block, link columns, an oversized decorative wordmark, and the legal
     bar. Every link resolves to a real, reachable location (ticket 0047);
     externals carry safe rel attributes through the link helper. -->
<script lang="ts">
  import type { FooterColumn } from "../../content/types";
  import { linkAttrs } from "../../lib/link";

  interface Props {
    id?: string;
    content: {
      tagline: string;
      legal: string;
      credits: string;
      columns: readonly FooterColumn[];
    };
  }

  let { id, content }: Props = $props();

  const year = new Date().getFullYear();
</script>

<footer class="tv-footer" {id}>
  <div class="tv-container tv-footer__layout">
    <div class="tv-footer__brand">
      <a class="tv-footer__wordmark" href="#top" aria-label="Torviello home">torviello</a>
      <p class="tv-footer__tagline">{content.tagline}</p>
    </div>
    <nav class="tv-footer__columns" aria-label="Footer">
      {#each content.columns as column (column.title)}
        <div class="tv-footer__column">
          <p class="tv-footer__column-title">{column.title}</p>
          {#each column.links as link (link.label)}
            <a class="tv-footer__link" href={link.href} {...linkAttrs(link.href.startsWith("https://"))}>{link.label}</a>
          {/each}
        </div>
      {/each}
    </nav>
  </div>
  <div class="tv-container tv-footer__mega" aria-hidden="true">torviello</div>
  <p class="tv-container tv-footer__credits">{content.credits}</p>
  <div class="tv-container tv-footer__bottom">
    <p class="tv-footer__copyright">© {year} Torviello</p>
    <p class="tv-footer__legal">{content.legal}</p>
  </div>
</footer>

<style>
  .tv-footer__credits {
    margin-top: 0;
    margin-bottom: var(--tv-space-4);
    color: var(--tv-text-muted);
    font-size: var(--tv-size-label);
    line-height: 1.6;
  }

  .tv-footer {
    padding: var(--tv-space-16) 0 var(--tv-space-6);
    overflow: hidden;
  }

  /* Footer content rail — content-box, so the footer's content edges sit on
     the same 1200px rail as the sections (LP-12) */
  .tv-container {
    max-width: 1200px;
    margin-left: auto;
    margin-right: auto;
    padding-left: var(--tv-space-8);
    padding-right: var(--tv-space-8);
  }

  .tv-footer__layout {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--tv-space-12);
  }

  .tv-footer__wordmark {
    color: var(--tv-text-primary);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-body);
    font-weight: var(--tv-weight-semibold);
    text-decoration: none;
    display: inline-flex;
    align-items: center;
    min-height: 44px;
  }

  .tv-footer__tagline {
    margin: var(--tv-space-1) 0 0;
    color: var(--tv-text-muted);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-label);
  }

  .tv-footer__columns {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tv-space-16);
  }

  .tv-footer__column {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--tv-space-1);
    min-width: 120px;
  }

  .tv-footer__column-title {
    margin: 0 0 var(--tv-space-2);
    color: var(--tv-text-muted);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-small);
    font-weight: var(--tv-weight-semibold);
    letter-spacing: 0.12em;
    text-transform: uppercase;
  }

  .tv-footer__link {
    color: var(--tv-text-primary);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-label);
    text-decoration: none;
    display: inline-flex;
    align-items: center;
    min-height: 44px;
  }

  .tv-footer__link:hover {
    text-decoration: underline;
    text-decoration-color: var(--tv-action-primary);
    text-underline-offset: 4px;
  }

  .tv-footer__bottom {
    margin-top: var(--tv-space-8);
    padding-top: var(--tv-space-6);
    border-top: 1px solid var(--tv-border-glass);
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--tv-space-4);
  }

  .tv-footer__copyright {
    margin: 0;
    color: var(--tv-text-muted);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-label);
  }

  .tv-footer__legal {
    margin: 0;
    color: color-mix(in srgb, var(--tv-text-muted) 72%, transparent);
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-small);
    letter-spacing: 0.06em;
  }

  /* The oversized decorative wordmark — the signature reference-site close.
     Clipped by the footer's overflow so it can never widen the page. */
  .tv-footer__mega {
    margin-top: var(--tv-space-12);
    color: color-mix(in srgb, var(--tv-color-warm-white) 4%, transparent);
    font-family: var(--tv-font-sans);
    font-size: clamp(96px, 17vw, 280px);
    font-weight: var(--tv-weight-semibold);
    letter-spacing: -0.04em;
    line-height: 0.72;
    white-space: nowrap;
    text-align: center;
    user-select: none;
    pointer-events: none;
  }

  @media (max-width: 767px) {
    .tv-container {
      padding-left: var(--tv-space-4);
      padding-right: var(--tv-space-4);
    }

    .tv-footer__layout {
      flex-direction: column;
      gap: var(--tv-space-8);
    }

    .tv-footer__columns {
      gap: var(--tv-space-8);
    }
  }
</style>
