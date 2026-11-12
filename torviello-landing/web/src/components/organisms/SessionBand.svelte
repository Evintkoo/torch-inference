<!-- Copyright (c) 2026 Torviello. -->
<!-- Landing redesign, fourth round (ticket 0052, LP-10): the documented engine
     session — the only transcript presented as verified behavior — beside an
     annotated list of the fields in its startup event. -->
<script lang="ts">
  import Icon from "../ui/Icon.svelte";
  import TerminalLine from "../ui/TerminalLine.svelte";

  let {
    session,
    fields,
  }: {
    session: { commands: string[]; output: string };
    fields: { key: string; value: string; note: string }[];
  } = $props();
</script>

<section class="tv-session" aria-labelledby="tv-session-title">
  <div class="tv-session__copy">
    <h2 class="tv-section__title" id="tv-session-title">A real session.</h2>
    <p class="tv-section__sub">
      This window is the documented engine session, the only transcript on the
      page presented as verified behavior. The engine logs structured JSON; the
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
    <a
      class="tv-button tv-button--ghost"
      href="https://github.com/Evintkoo/torch-inference/tree/main/torviello-docs"
      target="_blank"
      rel="noopener noreferrer"><Icon name="book-open" />Read the docs</a
    >
  </div>
  <div class="tv-session__window">
    <div class="tv-terminal-card__window">
      <div class="tv-terminal-card__chrome">
        <span class="tv-terminal-card__dots" aria-hidden="true">
          <span class="tv-terminal-card__dot"></span>
          <span class="tv-terminal-card__dot"></span>
          <span class="tv-terminal-card__dot"></span>
        </span>
        <p class="tv-terminal-card__note">Documented engine session</p>
      </div>
      <pre class="tv-session__transcript"
        >{#each session.commands as command (command)}<TerminalLine kind="prompt" text={command} />{/each}<span
            class="tv-session__output">{session.output}</span
          ></pre
      >
    </div>
  </div>
</section>
