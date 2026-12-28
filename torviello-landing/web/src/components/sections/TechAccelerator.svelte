<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-21, LP-23: the newest Neural Engine run, apart from the CPU report because
     it was measured another day, with another build and on other hardware. -->
<script lang="ts">
  import { accelerator, acceleratorChart } from "../../content/accelerator";
  import ChartBars from "../charts/ChartBars.svelte";
</script>

<section class="tv-accel" aria-labelledby="tech-accelerator">
  <h2 class="tv-section__title" id="tech-accelerator">Same model, same chip{accelerator.win ? `. ${accelerator.times} times the answers` : ""}</h2>
  <p class="tv-accel__note tv-size-sm">
    New in {accelerator.version}: the engine runs image classifiers on the Neural Engine. ResNet-18 on one Apple M4 Mac, {accelerator.date}: the {accelerator.version} download with CoreML turned on, three rounds in rotated order,
    on battery. The figures above are from the CPU report of an earlier version; the two are not compared.
  </p>
  {#each [1, 2] as clients (clients)}
    <ChartBars uid="accel-{clients}" data={acceleratorChart(clients)} />
  {/each}
</section>

<style>
  .tv-accel {
    display: grid;
    gap: var(--tv-space-8);
    min-width: 0;
  }

  .tv-accel h2,
  .tv-accel__note {
    margin: 0;
  }

  .tv-accel__note {
    max-width: var(--tv-measure);
    color: var(--tv-text-muted);
  }
</style>
