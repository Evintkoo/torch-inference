<!-- Copyright (c) 2026 Torviello. -->
<!-- TD-10 #try: a picture of Torviello Serve, three steps and the command for
     each system. Shown only once a release holds the download. -->
<script lang="ts">
  import Heading from "@torviello/design/src/typography/Heading.svelte";
  import TextButton from "@torviello/design/src/ui/atoms/TextButton.svelte";
  import ViewTabs from "@torviello/design/src/ui/molecules/ViewTabs.svelte";
  import phone from "@torviello/media/assets/landing/serve-playground-phone.jpg";
  import wide from "@torviello/media/assets/landing/serve-playground.jpg";

  import { serveCopy } from "../../content/serve";
  import { copyText } from "../../features/copy-command/copy-command";

  let system = $state<string>(serveCopy.systems[0].id);
  let copied = $state(false);

  async function copy(): Promise<void> {
    const command = serveCopy.systems.find((s) => s.id === system)!.command;
    copied = await copyText(command, navigator.clipboard);
    if (copied) setTimeout(() => (copied = false), 2000);
  }
</script>

<section class="tv-band" id="try">
  <div class="tv-wrap tv-try">
    <div>
      <Heading lines={serveCopy.lines} />
      <p class="tv-type-muted">{serveCopy.body}</p>
    </div>
    <figure>
      <!-- the sizes hold the picture's place before it arrives -->
      <picture>
        <source media="(max-width: 780px)" srcset={phone} width="780" height="1520" />
        <img src={wide} alt={serveCopy.picture} width="1280" height="760" loading="lazy" decoding="async" />
      </picture>
      <figcaption class="tv-type-meta">{serveCopy.caption}</figcaption>
    </figure>
    <div class="tv-split">
      <ol>
        {#each serveCopy.steps as step (step.title)}
          <li>
            <h3 class="tv-type-title-sm">{step.title}</h3>
            <p class="tv-type-muted">{step.body}</p>
          </li>
        {/each}
      </ol>
      <div class="tv-panel tv-underline">
        <ViewTabs views={serveCopy.systems} active={system} label="System" onselect={(id) => (system = id)} />
        <div class="tv-try__commands">
          {#each serveCopy.systems as item (item.id)}
            <div id="view-panel-{item.id}" role="tabpanel" aria-labelledby="view-tab-{item.id}" hidden={item.id !== system}>
              <pre class="tv-type-code">{item.command}</pre>
            </div>
          {/each}
        </div>
        <TextButton aria-label="Copy install command" onclick={copy}>{copied ? "Copied" : "Copy command"}</TextButton>
      </div>
    </div>
    <p class="tv-type-muted">{serveCopy.limits}</p>
    <p><a class="tv-text-link" href={serveCopy.guide.href}>{serveCopy.guide.label}</a></p>
  </div>
</section>

<style>
  .tv-try {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-8);
  }

  .tv-try p,
  figure,
  h3 {
    margin: 0;
  }

  img {
    display: block;
    width: 100%;
    height: auto;
    border: 1px solid var(--tv-border-glass);
    border-radius: var(--tv-radius-card);
  }

  figcaption {
    margin-top: var(--tv-space-2);
  }

  ol {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    padding: var(--tv-space-4) 0;
    border-top: 1px solid var(--tv-border-glass);
  }

  .tv-panel {
    min-width: 0;
  }

  /* The commands share one place, as tall as the longest: a tab moves nothing. */
  .tv-try__commands {
    display: grid;
  }

  .tv-try__commands > div {
    grid-area: 1 / 1;
    min-width: 0;
  }

  .tv-try__commands > div[hidden] {
    display: block;
    visibility: hidden;
  }

  pre {
    margin: var(--tv-space-4) 0;
    font-size: var(--tv-size-sm);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  /* a phone's picture is tall: it need not fill the page */
  @media (max-width: 780px) {
    figure {
      width: min(100%, 20rem);
      justify-self: center;
    }
  }
</style>
