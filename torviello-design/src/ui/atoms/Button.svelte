<!-- Copyright (c) 2026 Torviello. -->
<!-- Sheet A1/A2: one primary action per view; ghost is the secondary pairing,
     inverse the closing band's primary. With an href it renders an anchor and
     owns the external-link attributes; without one it is a button. House rule
     10: the icon pairs with the label and stays decorative. -->
<script lang="ts">
  import { linkAttrs } from "../../lib/link";
  import type { IconName } from "../../../brand/icons";
  import Icon from "./Icon.svelte";

  export type ButtonVariant = "primary" | "ghost" | "inverse" | "quiet";
  export type ButtonState = "idle" | "loading" | "error" | "empty";

  interface Props {
    label: string;
    variant?: ButtonVariant;
    state?: ButtonState;
    icon?: IconName;
    /** When set the control is a link to this destination. */
    href?: string;
    /** The link leaves the site: new tab, no opener. */
    external?: boolean;
    onclick?: () => void;
    disabled?: boolean;
    /** "submit" sends the form the button stands in. */
    type?: "button" | "submit";
    /** "compact" for a tool's bars: smaller, with no arrow. */
    size?: "regular" | "compact";
  }

  let { label, variant = "primary", state = "idle", icon, href, external, onclick, disabled = false, type = "button", size = "regular" }: Props = $props();
</script>

{#if href}
  <a class="tv-button tv-button--{variant}" {href} {...linkAttrs(external)}>
    {#if icon}<Icon name={icon} />{/if}{label}
  </a>
{:else}
  <button
    {type}
    {disabled}
    class="tv-button tv-button--{variant}"
    class:tv-button--compact={size === "compact"}
    aria-busy={state === "loading"}
    aria-disabled={state === "loading" ? "true" : "false"}
    data-state={state}
    {onclick}
  >
    {#if icon}<Icon name={icon} />{/if}{label}
  </button>
{/if}

<style>
  /* A1 Button — primary: the single primary action of a view */
  .tv-button {
    display: inline-flex;
    justify-content: center;
    align-items: center;
    gap: var(--tv-space-2);
    min-height: 48px;
    padding: 0 var(--tv-space-6);
    border: 1px solid transparent;
    border-radius: calc(var(--tv-radius-control) / 2);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-ui);
    font-weight: var(--tv-weight-medium);
    text-decoration: none;
    cursor: pointer;
    /* Button labels never wrap; the tablet rail drops a redundant action
       instead (LP-01, 2026-11-03) */
    white-space: nowrap;
    transition:
      background-color 120ms ease,
      border-color 120ms ease,
      transform 120ms ease;
  }

  /* a label with no icon of its own ends in an arrow, ruled off from it */
  .tv-button:not(:has(:global(.tv-icon))) {
    padding-right: var(--tv-space-4);
  }

  .tv-button:not(:has(:global(.tv-icon)))::after {
    content: "\2192" / "";
    margin-left: var(--tv-space-3);
    padding-left: var(--tv-space-4);
    min-width: 1.5em;
    border-left: 1px solid color-mix(in srgb, currentColor 30%, transparent);
    line-height: 24px;
    transition: text-indent 160ms ease;
  }

  .tv-button:hover::after,
  .tv-button:focus-visible::after {
    text-indent: 4px;
  }

  .tv-button:active:not([aria-disabled="true"], :disabled) {
    transform: scale(0.98);
  }

  /* House rule 8: the paired icon nudges toward the label's direction on hover
     and keyboard focus — visible feedback on every activation path */
  .tv-button :global(.tv-icon) {
    transition: transform 120ms ease;
  }

  .tv-button:hover :global(.tv-icon),
  .tv-button:focus-visible :global(.tv-icon) {
    transform: translateX(2px);
  }

  @media (prefers-reduced-motion: reduce) {
    .tv-button::after {
      transition: none;
    }

    .tv-button:hover::after,
    .tv-button:focus-visible::after {
      text-indent: 0;
    }

    .tv-button :global(.tv-icon) {
      transition: none;
    }

    .tv-button:hover :global(.tv-icon),
    .tv-button:focus-visible :global(.tv-icon) {
      transform: none;
    }
  }

  .tv-button[aria-disabled="true"],
  .tv-button:disabled {
    cursor: default;
  }

  /* Flat orange: no gradient, no glow, so it stays clean on any backdrop */
  .tv-button--primary {
    background: var(--tv-action-primary);
    color: var(--tv-action-label);
  }

  .tv-button--primary:hover:not([aria-disabled="true"]) {
    background: var(--tv-action-primary-hover);
  }

  /* A2 Button — ghost: secondary pairing with a glass hairline */
  .tv-button--ghost {
    background: transparent;
    border-color: var(--tv-border-glass);
    color: var(--tv-text-primary);
  }

  .tv-button--ghost:hover:not([aria-disabled="true"]) {
    background: var(--tv-surface-glass);
    border-color: color-mix(in srgb, var(--tv-action-primary) 45%, transparent);
  }

  /* LP-07 inverse: midnight fill keeps the 4.5:1 label contrast the
     orange-on-orange pairing loses */
  .tv-button--inverse {
    background: var(--tv-surface-base);
    color: var(--tv-text-primary);
    box-shadow: 0 12px 32px color-mix(in srgb, var(--tv-color-canvas) 45%, transparent);
  }

  .tv-button--inverse:hover:not([aria-disabled="true"]) {
    background: var(--tv-surface-elevated);
    box-shadow: 0 16px 44px color-mix(in srgb, var(--tv-color-canvas) 55%, transparent);
  }

  .tv-button--quiet {
    background: var(--tv-surface-raised);
    color: var(--tv-text-primary);
  }

  .tv-button--quiet:hover:not([aria-disabled="true"]) {
    background: var(--tv-border-glass);
  }

  .tv-button.tv-button--compact {
    min-height: 36px;
    padding: 0 var(--tv-space-3);
    border-radius: var(--tv-radius-control);
    font-size: var(--tv-size-sm);
    font-weight: var(--tv-weight-semibold);
    transition: none;
  }

  .tv-button.tv-button--compact::after {
    content: none;
  }

  @media (max-width: 820px) {
    .tv-button.tv-button--compact {
      min-height: 44px;
    }
  }

  .tv-button[aria-disabled="true"],
  .tv-button:disabled,
  .tv-button:disabled:hover,
  .tv-button[data-state="loading"] {
    background: var(--tv-surface-raised);
    border-color: var(--tv-border-glass);
    color: var(--tv-text-muted);
  }
</style>
