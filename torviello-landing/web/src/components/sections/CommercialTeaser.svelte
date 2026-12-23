<!-- Copyright (c) 2026 Torviello. -->
<!-- TD-01 #commercial: the closing question, with the orange light behind it. -->
<script lang="ts">
  import { commercialTeaser as copy } from "../../content/home";
  import Button from "@torviello/design/src/ui/atoms/Button.svelte";
  import Heading from "@torviello/design/src/typography/Heading.svelte";
</script>

<section class="tv-band tv-license" id="commercial">
  <div class="tv-wrap tv-split">
    <div><Heading lines={copy.lines} stop="?" /></div>
    <div class="tv-license__side">
      <p class="tv-type-muted">{copy.body}</p>
      <Button label={copy.action.label} href={copy.action.href} />
    </div>
  </div>
</section>

<style>
  .tv-license {
    background: radial-gradient(ellipse at 0 110%, color-mix(in srgb, var(--tv-action-primary) 30%, transparent), transparent 54%);
  }

  .tv-license__side {
    align-self: center;
  }

  .tv-license__side p {
    margin: 0 0 var(--tv-space-6);
  }
</style>
