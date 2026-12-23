<!-- Copyright (c) 2026 Torviello. -->
<!-- TD-01/04 #product: one local request, switched between the four tasks. The
     panel keeps its height as the text changes. The bars are decorative. -->
<script lang="ts">
  import { workloads } from "../../content/home";
  import { links } from "../../content/site";
  import { linkAttrs } from "@torviello/design/src/lib/link";
  import SectionHead from "@torviello/design/src/ui/SectionHead.svelte";
  import ViewTabs from "@torviello/design/src/ui/ViewTabs.svelte";

  let active = $state<string>(workloads[0].id);
  const index = $derived(workloads.findIndex((w) => w.id === active));
  const bars = $derived(
    Array.from({ length: 52 }, (_, j) => Math.round(7 + 83 * Math.abs(Math.sin((j + 3) * (0.13 + index * 0.08)) * Math.cos(j * 0.055 + index)))),
  );
</script>

<section class="tv-band tv-product" id="product" aria-labelledby="tv-product-title">
  <div class="tv-wrap tv-split">
    <div>
      <div id="tv-product-title"><SectionHead eyebrow="The engine" lines={["From a local call", "to a prediction"]} /></div>
      <p class="tv-product__lede">
        Your application sends a request to Torviello. The engine checks access, runs the loaded model and returns a result
        through the same local interface.
      </p>
    </div>
    <div class="tv-panel tv-underline">
      <ViewTabs views={workloads} {active} label="Workload" onselect={(id) => (active = id)} />
      <div class="tv-product__signal" aria-hidden="true">
        {#each bars as height, i (i)}<i style:height="{height}%"></i>{/each}
      </div>
      {#each workloads as work (work.id)}
        <div class="tv-product__example" id="view-panel-{work.id}" role="tabpanel" aria-labelledby="view-tab-{work.id}" hidden={work.id !== active}>
          <p class="tv-product__name">{work.title}</p>
          <code>{work.route}</code>
          <p>{work.body}</p>
        </div>
      {/each}
      <a class="tv-text-link" href={links.contract} {...linkAttrs(true)}>Explore the API contract</a>
    </div>
  </div>
</section>

<style>
  .tv-product__lede {
    color: var(--tv-text-muted);
  }

  .tv-product__signal {
    display: flex;
    align-items: center;
    gap: 1%;
    height: 96px;
    margin: var(--tv-space-4) 0;
  }

  .tv-product__signal i {
    flex: 1;
    border-radius: 2px;
    background: var(--tv-action-primary);
  }

  .tv-product__example {
    min-height: 11rem;
  }

  .tv-product__name {
    margin: 0 0 var(--tv-space-3);
    font-size: var(--tv-size-lg);
    font-weight: var(--tv-weight-medium);
  }

  .tv-product__example code {
    color: var(--tv-action-primary);
    font-family: var(--tv-font-mono);
  }

  .tv-product__example p:last-child {
    color: var(--tv-text-muted);
  }
</style>
