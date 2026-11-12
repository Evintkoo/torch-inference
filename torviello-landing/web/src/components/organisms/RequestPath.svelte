<!-- Copyright (c) 2026 Torviello. -->
<!-- Ticket 0052: the request path, the page's one idea. Four stages from the
     engine contract; a decorative signal dot travels the line (motion only
     under no-preference, see organisms.css). Facts are contract/README text,
     not a transcript, and the caption says so. -->
<script lang="ts">
  let { stages }: { stages: { name: string; fact: string; evidence: string }[] } = $props();
</script>

<figure class="tv-path">
  <figcaption class="tv-path__caption">
    The path of a request, as the engine contract specifies it
  </figcaption>
  <div class="tv-path__track">
    <span class="tv-path__signal" aria-hidden="true"></span>
    <ol class="tv-path__stages" aria-label="Request, admission, model, result">
      {#each stages as stage (stage.name)}
        <li class="tv-path__stage">
          <span class="tv-path__node" aria-hidden="true"></span>
          <p class="tv-path__name">{stage.name}</p>
          <p class="tv-path__fact">{stage.fact}</p>
          <code class="tv-path__evidence">{stage.evidence}</code>
        </li>
      {/each}
    </ol>
  </div>
</figure>
