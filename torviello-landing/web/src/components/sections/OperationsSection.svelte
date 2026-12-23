<!-- Copyright (c) 2026 Torviello. -->
<!-- TD-01 #operations: the deployment constraints as a quiet accordion. -->
<script lang="ts">
  import Disclosures from "@torviello/design/src/ui/molecules/Disclosures.svelte";
  import { questions } from "../../content/home";
  import Heading from "@torviello/design/src/typography/Heading.svelte";
</script>

<section class="tv-band tv-operations" id="operations">
  <div class="tv-wrap tv-split">
    <div><Heading lines={["Know what runs", "on your machine"]} /></div>
    <div>
      <Disclosures items={questions} />
    </div>
  </div>
</section>
