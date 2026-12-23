<!-- Copyright (c) 2026 Torviello. -->
<!-- TD-05: commercial use. What to decide, a local inquiry draft, and the
     license files. Nothing is collected or sent. -->
<script lang="ts">
  import InquiryBuilder from "../components/sections/InquiryBuilder.svelte";
  import LandingTemplate from "@torviello/design/src/layout/LandingTemplate.svelte";
  import NavBar from "@torviello/design/src/layout/NavBar.svelte";
  import SiteFooter from "@torviello/design/src/layout/SiteFooter.svelte";
  import SectionHead from "@torviello/design/src/ui/SectionHead.svelte";
  import { discussion, siteNav } from "../content/home";
  import { footer as footerContent } from "../content/landing";
  import { links } from "../content/site";
  import { linkAttrs } from "@torviello/design/src/lib/link";
  import { footerFromRoot, fromRoot } from "../lib/site-links";

  // Served at /commercial/, one level below the site root.
  const DEPTH = 1;
  const siteFooter = footerFromRoot(footerContent, DEPTH);
  const files = [
    { label: "Commercial license terms", href: links.commercialLicense },
    { label: "Source-available license", href: links.license },
    { label: "How to get in touch", href: links.security },
  ];
</script>

<LandingTemplate flush>
  {#snippet nav()}
    <NavBar links={siteNav(DEPTH)} currentHref={fromRoot(links.commercial, DEPTH)} installHref={fromRoot(links.install, DEPTH)} />
  {/snippet}

  {#snippet children()}
    <div class="tv-band tv-deal">
      <div class="tv-wrap tv-split">
        <div>
          <p class="tv-eyebrow">Commercial use</p>
          <h1 class="tv-deal__title">Shipping Torviello<br />in a product?</h1>
          <p class="tv-deal__lede">
            Describe where the engine will run and how you plan to distribute it. Use that summary to discuss licensing,
            support and deployment with the product owner.
          </p>
          <p class="tv-deal__files">
            {#each files as file (file.href)}
              <a class="tv-text-link" href={file.href} {...linkAttrs(true)}>{file.label}</a>
            {/each}
          </p>
        </div>
        <InquiryBuilder />
      </div>
    </div>
    <div class="tv-band">
      <div class="tv-wrap tv-split">
        <div><SectionHead eyebrow="Deployment review" lines={["What to bring", "to the discussion"]} /></div>
        <div>
          {#each discussion as item, i (item.question)}
            <details class="tv-details" open={i === 0}>
              <summary>{item.question}</summary>
              <p>{item.answer}</p>
            </details>
          {/each}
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

  .tv-deal__title {
    margin: var(--tv-space-6) 0;
    font-size: var(--tv-size-title);
    font-weight: var(--tv-weight-medium);
    letter-spacing: var(--tv-tracking-headline);
    line-height: var(--tv-leading-display);
  }

  .tv-deal__lede {
    color: var(--tv-text-muted);
  }

  .tv-deal__files {
    display: grid;
    justify-items: start;
    margin: 0;
  }
</style>
