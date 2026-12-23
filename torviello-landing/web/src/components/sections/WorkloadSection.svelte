<!-- Copyright (c) 2026 Torviello. -->
<!-- TD-01/04 #product: one local request, switched between the four tasks. The
     panel keeps its height as the text changes. The picture is decorative. -->
<script lang="ts">
  import { workloads } from "../../content/home";
  import { links } from "../../content/site";
  import { linkAttrs } from "@torviello/design/src/lib/link";
  import Heading from "@torviello/design/src/typography/Heading.svelte";
  import TaskVisual from "@torviello/design/src/ui/molecules/TaskVisual.svelte";
  import ViewTabs from "@torviello/design/src/ui/molecules/ViewTabs.svelte";

  let active = $state<(typeof workloads)[number]["id"]>(workloads[0].id);
</script>

<section class="tv-band tv-product" id="product" aria-labelledby="tv-product-title">
  <div class="tv-wrap tv-split">
    <div>
      <div id="tv-product-title"><Heading lines={["From a local call", "to a prediction"]} /></div>
      <p class="tv-product__lede tv-type-muted">
        Your application sends a request to Torviello. The engine checks access, runs the loaded model and returns a result
        through the same local interface.
      </p>
    </div>
    <div class="tv-panel tv-underline">
      <ViewTabs views={workloads} {active} label="Workload" onselect={(id) => (active = id as typeof active)} />
      <TaskVisual task={active} />
      {#each workloads as work (work.id)}
        <div class="tv-product__example" id="view-panel-{work.id}" role="tabpanel" aria-labelledby="view-tab-{work.id}" hidden={work.id !== active}>
          <p class="tv-product__name tv-type-title-sm">{work.title}</p>
          <code class="tv-type-code">{work.route}</code>
          <p class="tv-type-muted">{work.body}</p>
        </div>
      {/each}
      <a class="tv-text-link" href={links.contract} {...linkAttrs(true)}>Explore the API contract</a>
    </div>
  </div>
</section>

<style>
  .tv-product__example {
    min-height: 11rem;
  }

  .tv-product__name {
    margin: 0 0 var(--tv-space-3);
  }
</style>
