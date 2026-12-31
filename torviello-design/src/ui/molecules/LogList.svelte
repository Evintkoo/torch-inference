<!-- Copyright (c) 2026 Torviello. -->
<!-- Log lines, the newest at the bottom. It follows the newest until the person
     scrolls up, and says so. The list is one Tab stop: the arrows choose a
     line, Enter or Ctrl C copies it. Every part of a line is shown as text. -->
<script lang="ts">
  import { clock } from "../../lib/clock";
  import { copy } from "../../lib/copy";
  import { visible } from "../../lib/visible";
  import Button from "../atoms/Button.svelte";

  interface Line {
    /** Unique, and larger for a newer line. */
    seq: number;
    at: number;
    level: "error" | "warn" | "info" | "debug";
    /** Null for a line written without one. */
    event: string | null;
    model: string | null;
    text: string;
  }

  interface Props {
    /** Names the list. */
    label: string;
    lines: readonly Line[];
    /** What stands where there is no line. */
    empty: string;
  }

  let { label, lines, empty }: Props = $props();

  const uid = $props.id();
  const LEVELS = { error: "error", warn: "warning", info: "info", debug: "debug" };
  /** A longer line is cut on the page; copying takes all of it. */
  const LONGEST = 2000;

  let box = $state<HTMLElement>();
  let follow = $state(true);
  /** The newest line when following stopped. */
  let seen = $state(0);
  let chosen = $state<number | null>(null);
  let copied = $state("");
  let top = 0;

  const newer = $derived(follow ? 0 : lines.filter((line) => line.seq > seen).length);
  const at = $derived(lines.findIndex((line) => line.seq === chosen));

  const shown = (text: string) =>
    text.length > LONGEST ? `${visible(text.slice(0, LONGEST))} … ${(text.length - LONGEST).toLocaleString("en-US")} more characters` : visible(text);
  const whole = (line: Line) =>
    [new Date(line.at).toISOString(), LEVELS[line.level], line.event, line.model, line.text].filter(Boolean).map((part) => visible(part!)).join(" ");

  function end(): void {
    if (!box) return;
    box.scrollTop = box.scrollHeight;
    top = box.scrollTop;
  }

  // after the new lines are on the page
  $effect(() => {
    void lines;
    if (follow) end();
  });

  function stop(): void {
    if (!follow) return;
    follow = false;
    seen = lines.at(-1)?.seq ?? 0;
  }

  function onscroll(): void {
    // a scroll can arrive after the list it happened in has been replaced
    if (!box) return;
    const up = box.scrollTop < top;
    top = box.scrollTop;
    if (up && box.scrollHeight - box.scrollTop - box.clientHeight > 8) stop();
  }

  async function take(text: string, words: string): Promise<void> {
    copied = await copy(text, words, "The browser did not allow copying. Select the text and copy it.");
  }

  const copyLine = () => at >= 0 && take(whole(lines[at]!), "Copied the line.");
  const copyAll = () => take(lines.map(whole).join("\n"), `Copied ${lines.length.toLocaleString("en-US")} ${lines.length === 1 ? "line" : "lines"}.`);

  function choose(index: number): void {
    const line = lines[Math.max(0, Math.min(lines.length - 1, index))];
    if (!line) return;
    chosen = line.seq;
    document.getElementById(`${uid}-${line.seq}`)?.scrollIntoView?.({ block: "nearest" });
  }

  function onclick(event: MouseEvent): void {
    const row = (event.target as Element).closest<HTMLElement>('[role="option"]');
    if (row) chosen = Number(row.dataset.seq);
  }

  function onkeydown(event: KeyboardEvent): void {
    const from = at < 0 ? lines.length : at;
    const to: Record<string, number> = { ArrowUp: from - 1, ArrowDown: from + 1, Home: 0, End: lines.length - 1 };
    if (event.key === "Enter" || ((event.ctrlKey || event.metaKey) && event.key === "c" && !String(getSelection()))) copyLine();
    else if (event.key in to) choose(to[event.key]!);
    else return;
    event.preventDefault();
  }
</script>

<div class="tv-log">
  <div class="tv-log__tools">
    <p class="tv-log__state tv-type-muted" data-next>
      {#if follow}Following the newest line.
      {:else}Follow is off because you scrolled up.{newer ? ` ${newer.toLocaleString("en-US")} newer below.` : ""}{/if}
    </p>
    {#if !follow}<Button label="Follow" variant="quiet" size="compact" onclick={() => ((follow = true), end())} />{/if}
    <Button label="Copy line" variant="quiet" size="compact" disabled={at < 0} onclick={copyLine} />
    <Button label="Copy all shown" variant="quiet" size="compact" disabled={!lines.length} onclick={copyAll} />
    <span class="tv-type-muted" role="status">{copied}</span>
  </div>
  {#if lines.length}
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <div bind:this={box} class="tv-log__lines tv-mono" role="listbox" tabindex="0" aria-label={label}
      aria-activedescendant={at < 0 ? undefined : `${uid}-${chosen}`} data-follow={follow} {onscroll} {onclick} {onkeydown}>
      {#each lines as line (line.seq)}
        <!-- svelte-ignore a11y_interactive_supports_focus -->
        <div id="{uid}-{line.seq}" role="option" aria-selected={line.seq === chosen} data-seq={line.seq} data-level={line.level}>
          <span class="tv-type-muted">{clock(line.at)}</span>
          <span class="tv-log__level">{LEVELS[line.level]}</span>
          <bdi dir="ltr">{line.event === null ? "" : `${shown(line.event)} `}{#if line.model}<span class="tv-type-muted">{`${shown(line.model)} `}</span>{/if}{shown(line.text)}</bdi>
        </div>
      {/each}
    </div>
  {:else}
    <p class="tv-log__empty tv-type-muted">{empty}</p>
  {/if}
</div>

<style>
  .tv-log {
    display: flex;
    flex-direction: column;
    min-height: 0;
    height: 100%;
  }

  p {
    margin: 0;
  }

  .tv-log__tools {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--tv-space-2);
    padding: var(--tv-space-2) var(--tv-space-4);
    border-bottom: 1px solid var(--tv-border-glass);
  }

  .tv-log__state {
    margin-right: auto;
  }

  .tv-log__lines {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    /* the page keeps the place itself */
    overflow-anchor: none;
    font-size: var(--tv-size-xs);
  }

  /* read further up, the lines in view stay when old ones are dropped */
  .tv-log__lines[data-follow="false"] {
    overflow-anchor: auto;
  }

  .tv-log__lines:focus-visible {
    outline-offset: -2px;
  }

  [role="option"] {
    display: grid;
    grid-template-columns: 8ch 7ch minmax(0, 1fr);
    align-items: center;
    column-gap: var(--tv-space-3);
    min-height: 24px;
    padding: 0 var(--tv-space-4) 0 var(--tv-space-3);
    border-left: 3px solid transparent;
    cursor: pointer;
  }

  [role="option"]:hover {
    background: var(--tv-surface-glass);
  }

  [role="option"][aria-selected="true"] {
    border-left-color: var(--tv-action-primary);
    background: var(--tv-surface-raised);
  }

  [data-level="error"] .tv-log__level,
  [data-level="warn"] .tv-log__level {
    color: var(--tv-accent-orange-light);
    font-weight: var(--tv-weight-semibold);
  }

  bdi {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .tv-log__empty {
    padding: var(--tv-space-4);
  }

  @media (max-width: 820px) {
    [role="option"] {
      grid-template-columns: auto minmax(0, 1fr);
      min-height: 44px;
    }

    bdi {
      grid-column: 1 / -1;
    }

    /* the buttons stay together under the words */
    .tv-log__state {
      flex-basis: 100%;
    }
  }
</style>
