<!-- Copyright (c) 2026 Torviello. -->
<!-- The website design's bar: brand left, the site's pages in the centre, the
     outlined install action right. The menu button takes over below 981px. -->
<script lang="ts">
  import type { NavItem } from "../../types";
  import Logo from "../atoms/Logo.svelte";
  import NavLink from "../atoms/NavLink.svelte";

  interface Props {
    links: readonly NavItem[];
    /** The href of the page being shown. */
    currentHref?: string;
    /** The install guide, the bar's one action. */
    installHref: string;
    /** Initial menu state for deterministic server renders and tests. */
    defaultMenuOpen?: boolean;
  }

  let { links, currentHref = "", installHref, defaultMenuOpen = false }: Props = $props();

  // Initial menu state by design: defaultMenuOpen seeds the toggle like a
  // useState initializer; later changes come from the button, not the prop.
  // svelte-ignore state_referenced_locally
  let open = $state(defaultMenuOpen);
  let menuButton = $state<HTMLButtonElement | undefined>();

  // Escape closes the open menu and hands focus back to its button.
  function onKeydown(event: KeyboardEvent): void {
    if (event.key !== "Escape" || !open) return;
    open = false;
    menuButton?.focus();
  }

  // Following a link inside the open menu closes it.
  function onNavClick(event: MouseEvent): void {
    if ((event.target as Element | null)?.closest("a")) open = false;
  }
</script>

<svelte:window onkeydown={onKeydown} />

<header class="tv-navbar">
  <div class="tv-wrap tv-navbar__inner">
    <Logo />
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions (click delegation from the links inside) -->
    <nav id="tv-navbar-links" class="tv-navbar__nav" aria-label="Main" data-menu={open ? "open" : "closed"} onclick={onNavClick}>
      <ul class="tv-navbar__list">
        {#each links as link (link.href)}
          <li><NavLink label={link.label} href={link.href} external={link.external} current={link.href === currentHref} /></li>
        {/each}
      </ul>
    </nav>
    <a class="tv-navbar__install" href={installHref}>Install engine</a>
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
  </div>
</header>

<style>
  .tv-navbar__inner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--tv-space-4);
    min-height: 84px;
    border-bottom: 1px solid var(--tv-border-glass);
  }

  .tv-navbar__list {
    display: flex;
    gap: var(--tv-space-3);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .tv-navbar__install {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    padding: 0 var(--tv-space-4);
    border: 1px solid var(--tv-border-glass);
    border-radius: calc(var(--tv-radius-control) / 2);
    color: var(--tv-text-primary);
    font-size: var(--tv-size-sm);
    font-weight: var(--tv-weight-medium);
    text-decoration: none;
    white-space: nowrap;
  }

  .tv-navbar__install:hover {
    border-color: var(--tv-action-primary);
    color: var(--tv-action-primary);
  }

  .tv-navbar__menu {
    display: none;
    min-height: 44px;
    min-width: 44px;
    padding: 0 var(--tv-space-3);
    border: 1px solid var(--tv-border-glass);
    border-radius: var(--tv-radius-control);
    background: none;
    color: var(--tv-text-primary);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-sm);
    cursor: pointer;
  }

  @media (max-width: 980px) {
    .tv-navbar__inner {
      position: relative;
      min-height: 70px;
      gap: var(--tv-space-2);
    }

    .tv-navbar__install {
      margin-left: auto;
    }

    .tv-navbar__menu {
      display: inline-flex;
      align-items: center;
    }

    .tv-navbar__nav {
      display: none;
    }

    .tv-navbar__nav[data-menu="open"] {
      display: block;
      position: absolute;
      top: 100%;
      right: 0;
      left: 0;
      padding: var(--tv-space-4);
      border: 1px solid var(--tv-border-glass);
      border-radius: var(--tv-radius-panel);
      background: var(--tv-surface-card);
    }

    .tv-navbar__list {
      flex-direction: column;
    }
  }
</style>
