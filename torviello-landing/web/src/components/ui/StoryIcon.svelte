<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-17 story: the three rule icons (computer, check, repeat), drawn with
     stroke only so they take the surrounding text colour. Decorative. -->
<script lang="ts">
  let { name }: { name: "computer" | "check" | "repeat" } = $props();
</script>

<svg
  class="tv-story-icon"
  data-icon={name}
  viewBox="0 0 48 48"
  width="48"
  height="48"
  fill="none"
  stroke="currentColor"
  stroke-width="2.5"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
  focusable="false"
>
  {#if name === "computer"}
    <rect x="6" y="9" width="36" height="24" rx="3" />
    <path d="M16 41h16M24 33v8" />
  {:else if name === "check"}
    <circle cx="24" cy="24" r="17" />
    <path d="M16 25l6 6 11-13" />
  {:else}
    <path d="M10 22a14 14 0 0 1 24-8l4 4M38 26a14 14 0 0 1-24 8l-4-4" />
    <path d="M38 8v10H28M10 40V30h10" />
  {/if}
</svg>

<style>
  .tv-story-icon {
    display: block;
    flex: none;
  }
</style>
