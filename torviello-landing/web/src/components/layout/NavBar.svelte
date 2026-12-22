<!-- Copyright (c) 2026 Torviello. -->
<!-- Sheet M1: brand anchor + fixed-order nav links + paired actions; the menu
     button toggles the link list below 768px with aria-expanded. The bar is
     the floating glass pill (LP-01, LP-12) — its outer edge is the 1200px
     content rail. -->
<script lang="ts">
  import type { NavItem } from "../../content/types";
  import Button from "../ui/Button.svelte";
  import Logo from "../ui/Logo.svelte";
  import NavLink from "../ui/NavLink.svelte";

  interface Props {
    links: readonly NavItem[];
    /** The href of the section the visitor is currently viewing. */
    currentHref?: string;
    /** The install route (F-02) — the single primary action of the bar. */
    getStartedHref: string;
    /** The GitHub repository (F-03). */
    githubHref: string;
    /** Initial menu state for deterministic server renders and tests. */
    defaultMenuOpen?: boolean;
  }

  let { links, currentHref = "", getStartedHref, githubHref, defaultMenuOpen = false }: Props = $props();

  // Initial menu state by design: defaultMenuOpen seeds the toggle like a
  // useState initializer; later changes come from the button, not the prop.
  // svelte-ignore state_referenced_locally
  let open = $state(defaultMenuOpen);
  let menuButton = $state<HTMLButtonElement | undefined>();

  // Escape closes the open menu and hands focus back to its button, so a
  // keyboard user never loses their place.
  function onKeydown(event: KeyboardEvent): void {
    if (event.key !== "Escape" || !open) return;
    open = false;
    menuButton?.focus();
  }

  // Following a link inside the open menu (an in-page anchor keeps the same
  // document) closes it, so the target is not left behind an open sheet.
  function onNavClick(event: MouseEvent): void {
    if ((event.target as Element | null)?.closest("a")) open = false;
  }
</script>

<svelte:window onkeydown={onKeydown} />

<header class="tv-navbar">
  <div class="tv-navbar__inner">
    <Logo />
    <button
      type="button"
      class="tv-navbar__menu"
      aria-expanded={open}
      aria-controls="tv-navbar-links"
      bind:this={menuButton}
      onclick={() => (open = !open)}
    >
      Menu
    </button>
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions (click delegation from the links inside) -->
    <nav
      id="tv-navbar-links"
      class="tv-navbar__nav"
      aria-label="Main"
      data-menu={open ? "open" : "closed"}
      onclick={onNavClick}
    >
      <ul class="tv-navbar__list">
        {#each links as link (link.href)}
          <li>
            <NavLink
              label={link.label}
              href={link.href}
              external={link.external}
              current={link.href === currentHref}
            />
          </li>
        {/each}
      </ul>
      <div class="tv-navbar__actions">
        <Button variant="ghost" icon="github" label="GitHub" href={githubHref} external />
        <Button variant="primary" icon="arrow-right" label="Get Started" href={getStartedHref} />
      </div>
    </nav>
  </div>
</header>

<style>
  .tv-navbar {
    background: transparent;
  }

  /* LP-01 glass pill; LP-12: box-sizing makes the outer edge the 1200px rail */
  .tv-navbar__inner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--tv-space-4);
    box-sizing: border-box;
    max-width: 1200px;
    margin: 0 auto;
    padding: var(--tv-space-2) var(--tv-space-4) var(--tv-space-2) var(--tv-space-6);
    background: color-mix(in srgb, var(--tv-surface-canvas) 94%, transparent);
    -webkit-backdrop-filter: blur(24px) saturate(1.2);
    backdrop-filter: blur(24px) saturate(1.2);
    border: 1px solid var(--tv-border-glass);
    border-radius: 999px;
    box-shadow:
      inset 0 1px 0 color-mix(in srgb, var(--tv-color-warm-white) 8%, transparent),
      0 8px 24px color-mix(in srgb, var(--tv-color-canvas) 50%, transparent);
  }

  /* Menu button: hidden at desktop widths, the sole nav control below 768px */
  .tv-navbar__menu {
    display: none;
    min-height: 44px;
    min-width: 44px;
    padding: var(--tv-space-2) var(--tv-space-4);
    background: transparent;
    border: 1px solid var(--tv-border-glass);
    border-radius: var(--tv-radius-control);
    color: var(--tv-text-primary);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-sm);
    cursor: pointer;
  }

  .tv-navbar__menu:hover {
    background: var(--tv-surface-glass);
  }

  .tv-navbar__nav {
    display: flex;
    align-items: center;
    gap: var(--tv-space-4);
    flex: 1;
    justify-content: space-between;
  }

  .tv-navbar__list {
    display: flex;
    align-items: center;
    gap: var(--tv-space-3);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .tv-navbar__actions {
    display: flex;
    align-items: center;
    gap: var(--tv-space-2);
  }

  /* Inside the pill the actions are pills too, one height: the quiet one is a
     text link with an icon, the primary one is flat orange. */
  .tv-navbar__actions :global(.tv-button) {
    min-height: 44px;
    padding: 0 var(--tv-space-4);
    border-radius: 999px;
    font-size: var(--tv-size-sm);
  }

  .tv-navbar__actions :global(.tv-button--ghost) {
    border-color: transparent;
  }

  .tv-navbar__actions :global(.tv-button--ghost:hover) {
    border-color: var(--tv-border-glass);
  }

  /* Tablet rail (T1 1024 step): the nav drops the GitHub ghost — the hero
     repeats it directly below, and keeping both wrapped the Get Started label
     (LP-01 defect, 2026-11-03). */
  @media (min-width: 768px) and (max-width: 1023px) {
    /* five links and the action share the narrow pill */
    .tv-navbar__inner {
      gap: var(--tv-space-2);
      padding-left: var(--tv-space-4);
      padding-right: var(--tv-space-2);
    }

    .tv-navbar__nav {
      gap: var(--tv-space-2);
    }

    .tv-navbar__list {
      gap: 0;
    }

    .tv-navbar__list :global(.tv-navlink) {
      padding-left: var(--tv-space-2);
      padding-right: var(--tv-space-2);
    }

    .tv-navbar__actions :global(.tv-button--ghost) {
      display: none;
    }
  }

  /* F-08: below 768px the nav collapses; the menu button drives visibility */
  @media (max-width: 767px) {
    .tv-navbar__inner {
      padding: var(--tv-space-2) var(--tv-space-4);
      border-radius: var(--tv-radius-glass);
    }

    .tv-navbar__menu {
      display: inline-flex;
      align-items: center;
    }

    .tv-navbar__nav {
      display: none;
    }

    .tv-navbar__nav[data-menu="open"] {
      display: flex;
      flex-direction: column;
      align-items: stretch;
      width: 100%;
      padding-bottom: var(--tv-space-4);
    }

    .tv-navbar__list {
      flex-direction: column;
      align-items: stretch;
      gap: var(--tv-space-2);
    }

    .tv-navbar__actions {
      flex-direction: column;
      align-items: stretch;
      gap: var(--tv-space-2);
    }

    .tv-navbar__actions :global(.tv-button) {
      justify-content: center;
    }
  }
</style>
