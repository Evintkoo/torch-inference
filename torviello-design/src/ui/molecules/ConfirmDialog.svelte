<!-- Copyright (c) 2026 Torviello. -->
<!-- One question before something is lost. The safe answer has the focus, and
     Escape gives it too. -->
<script lang="ts">
  import Button from "../atoms/Button.svelte";

  interface Props {
    open: boolean;
    title: string;
    text: string;
    stay: string;
    leave: string;
    onstay: () => void;
    onleave: () => void;
  }

  let { open, title, text, stay, leave, onstay, onleave }: Props = $props();

  const uid = $props.id();
  let dialog = $state<HTMLDialogElement>();

  $effect(() => {
    if (!dialog) return;
    if (open && !dialog.open) {
      dialog.showModal();
      dialog.querySelector("button")?.focus();
    } else if (!open && dialog.open) dialog.close();
  });
</script>

<dialog bind:this={dialog} class="tv-confirm" role={open ? "alertdialog" : undefined} aria-labelledby="{uid}-title" aria-describedby="{uid}-text"
  oncancel={(e) => (e.preventDefault(), onstay())}>
  <h2 id="{uid}-title">{title}</h2>
  <p id="{uid}-text">{text}</p>
  <div>
    <Button label={stay} size="compact" onclick={onstay} />
    <Button label={leave} variant="quiet" size="compact" onclick={onleave} />
  </div>
</dialog>

<style>
  .tv-confirm {
    width: min(100% - 32px, 24rem);
    padding: var(--tv-space-4);
    border: 1px solid var(--tv-text-muted);
    border-radius: var(--tv-radius-panel);
    background: var(--tv-surface-elevated);
    color: var(--tv-text-primary);
    font-size: var(--tv-size-sm);
  }

  .tv-confirm::backdrop {
    background: color-mix(in srgb, var(--tv-surface-base) 70%, transparent);
  }

  h2,
  p {
    margin: 0 0 var(--tv-space-3);
  }

  h2 {
    font-size: var(--tv-size-base);
  }

  div {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tv-space-2);
  }
</style>
