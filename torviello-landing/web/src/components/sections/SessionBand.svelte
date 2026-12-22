<!-- Copyright (c) 2026 Torviello. -->
<!-- Landing redesign, fourth round (ticket 0052, LP-10): the documented engine
     session — the only transcript presented as verified behavior — beside an
     annotated list of the fields in its startup event. -->
<script lang="ts">
  import type { Action, EngineSession, SessionField } from "../../content/types";
  import Button from "../ui/Button.svelte";
  import TerminalLine from "../ui/TerminalLine.svelte";
  import TerminalWindow from "../ui/TerminalWindow.svelte";

  interface Props {
    session: EngineSession;
    fields: readonly SessionField[];
    docs: Action;
  }

  let { session, fields, docs }: Props = $props();
</script>

<section class="tv-session" id="how" aria-labelledby="tv-session-title">
  <div class="tv-session__copy">
    <h2 class="tv-section__title" id="tv-session-title">A real session.</h2>
    <p class="tv-section__sub">
      This window is the documented engine session, presented as verified behavior.
      The engine logs structured JSON; the
      startup event is read field by field.
    </p>
    <dl class="tv-session__fields">
      {#each fields as field (field.key)}
        <div class="tv-session__field">
          <dt>{field.key}</dt>
          <dd><code>{field.value}</code> {field.note}</dd>
        </div>
      {/each}
    </dl>
    <Button variant="ghost" {...docs} />
  </div>
  <div class="tv-session__window">
    <TerminalWindow note="Documented engine session" tone="teal">
      <pre class="tv-session__transcript"
        >{#each session.commands as command (command)}<TerminalLine kind="prompt" text={command} />{/each}<span
            class="tv-session__output">{session.output}</span
          ></pre
      >
    </TerminalWindow>
  </div>
</section>

<style>
  .tv-session {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-8);
    align-items: start;
  }

  .tv-session__fields {
    margin: 0 0 var(--tv-space-8);
  }

  .tv-session__field {
    display: grid;
    grid-template-columns: minmax(0, 9.5rem) minmax(0, 1fr);
    gap: var(--tv-space-4);
    padding: var(--tv-space-3) 0;
    border-top: 1px solid var(--tv-border-panel);
  }

  .tv-session__field:last-child {
    border-bottom: 1px solid var(--tv-border-panel);
  }

  .tv-session__field dt {
    color: var(--tv-accent-secondary);
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-sm);
    overflow-wrap: anywhere;
  }

  .tv-session__field dd {
    margin: 0;
    color: var(--tv-text-muted);
    font-size: var(--tv-size-ui);
    line-height: 1.5;
  }

  .tv-session__field code {
    color: var(--tv-text-primary);
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-sm);
  }

  .tv-session__window {
    min-width: 0;
  }

  .tv-session__transcript {
    margin: 0;
    padding: var(--tv-space-6);
    overflow-x: auto;
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-sm);
    line-height: 1.9;
    white-space: pre;
  }

  .tv-session__transcript :global(.tv-terminal-line) {
    font-size: var(--tv-size-sm);
  }

  .tv-session__output {
    display: block;
    margin-top: var(--tv-space-3);
    color: var(--tv-accent-secondary);
    word-break: break-all;
    white-space: pre-wrap;
  }

  @media (min-width: 1024px) {
    /* Heading and lede sit beside the window, the annotated fields run
       beneath both as two ruled columns: no side is left with empty space. */
    .tv-session {
      grid-template-columns: minmax(0, 5fr) minmax(0, 6fr);
      gap: 0 var(--tv-space-16);
    }

    .tv-session__copy {
      display: contents;
    }

    .tv-session :global(.tv-section__title) {
      grid-column: 1;
      grid-row: 1;
    }

    .tv-session :global(.tv-section__sub) {
      grid-column: 1;
      grid-row: 2;
      margin-bottom: 0;
    }

    .tv-session__window {
      grid-column: 2;
      grid-row: 1 / 3;
    }

    .tv-session__fields {
      grid-column: 1 / -1;
      grid-row: 3;
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
      column-gap: var(--tv-space-16);
      margin: var(--tv-space-12) 0 var(--tv-space-8);
    }

    .tv-session__field:nth-last-child(2) {
      border-bottom: 1px solid var(--tv-border-panel);
    }

    .tv-session__copy > :global(.tv-button) {
      grid-column: 1;
      grid-row: 4;
      justify-self: start;
    }
  }
</style>
