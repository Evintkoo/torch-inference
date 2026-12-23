<!-- Copyright (c) 2026 Torviello. -->
<!-- The website design's footer: brand and legal line, then one row of real
     destinations; externals carry safe rel attributes. -->
<script lang="ts">
  import type { FooterContent } from "../../content/types";
  import { linkAttrs } from "../../lib/link";
  import Logo from "../ui/Logo.svelte";

  let { id, content }: { id?: string; content: FooterContent } = $props();

  const year = new Date().getFullYear();
</script>

<footer class="tv-footer" {id}>
  <div class="tv-wrap tv-footer__layout">
    <div>
      <Logo />
      <p class="tv-footer__small">© {year} Torviello</p>
      <p class="tv-footer__small">{content.legal}</p>
    </div>
    <nav class="tv-footer__links" aria-label="Footer">
      {#each content.links as link (link.label)}
        <a class="tv-footer__link" href={link.href} {...linkAttrs(link.href.startsWith("https://"))}>{link.label}</a>
      {/each}
    </nav>
  </div>
</footer>

<style>
  .tv-footer {
    padding: var(--tv-space-12) 0;
  }

  .tv-footer__layout {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--tv-space-8);
  }

  .tv-footer__small {
    margin: 0;
    color: var(--tv-text-muted);
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-xs);
  }

  .tv-footer__links {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tv-space-4);
  }

  .tv-footer__link {
    display: inline-flex;
    align-items: center;
    min-width: 44px;
    min-height: 44px;
    color: var(--tv-text-primary);
    font-size: var(--tv-size-sm);
    text-decoration: none;
  }

  .tv-footer__link:hover {
    color: var(--tv-action-primary);
  }
</style>
