<!-- Copyright (c) 2026 Torviello. -->
<!-- TD-01 #operations: the deployment constraints as a quiet accordion. -->
<script lang="ts">
  import { questions } from "../../content/home";
  import SectionHead from "@torviello/design/src/ui/SectionHead.svelte";
</script>

<section class="tv-band tv-operations" id="operations">
  <div class="tv-wrap tv-split">
    <div><SectionHead eyebrow="Operations" lines={["Know what runs", "on your machine"]} /></div>
    <div>
      {#each questions as item, i (item.question)}
        <details class="tv-details" open={i === 0}>
          <summary>{item.question}</summary>
          <p>{item.answer}</p>
        </details>
      {/each}
    </div>
  </div>
</section>
