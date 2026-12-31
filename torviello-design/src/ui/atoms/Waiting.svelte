<!-- Copyright (c) 2026 Torviello. -->
<!-- That something is being fetched, said only when the wait is long enough to
     be a wait. -->
<script lang="ts">
  let { label }: { label: string } = $props();
</script>

<p class="tv-waiting tv-type-muted" role="status">{label}</p>

<style>
  .tv-waiting {
    margin: 0;
    animation: tv-waiting 0s 300ms backwards;
  }

  @keyframes tv-waiting {
    from {
      visibility: hidden;
    }
  }
</style>
