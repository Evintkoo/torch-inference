# Landing imagery tied to evidence (ticket 0071, LP-18)

Date: 2026-12-09. Owner direction: "improve landing page design". The hero
photograph and the request path are one unit, the guarantees sit beside their
photograph from 1024px, the proof band draws one tally cell per benchmark test,
and the ledger and hero copy follow the engine README (detect, stt and tts are
implemented; only the assistant proxy is in the contract).

Results (from `torviello-landing/web`):

- `bun run test`: 231 pass, 0 fail (5 failed first: the new LP-18 tests and the selectors pinned to the old path class)
- `bun run test:interaction`: 14 pass
- `bun run typecheck`: clean; `bun run build`: ok
- visual QA (`scripts/visual-qa.ts`, dev server): PASS at 1536/1440/1280/1024/768/390/375/320, overflow 0px, one h1, rail ok, title gaps 32px
- AC-LP-18a at 1440x900: path node 0px from the photograph's lower edge, four stage names in the first viewport (`first-viewport-1440.png`)
- proof band at 1536: 0 pending, 3 keyed counts, 12 tally cells (11 faster, 1 level, 0 slower)
- motion: the signal animates under no-preference and is absent under reduce

Benchmark data built in: `torviello-bench/evaluations/reports/2026-12-05-competitive-cpu-channels-last/results.json`,
sha256 `911251605af8f144445086726262691a6bba35e222010f1be2a6bb197453a537`
(synced with `scripts/sync-benchmark.ts`; the file was absent from the tree, so the dev server and build refused to start).

Probe changes: the title-gap probe skips content set beside its title (the
guarantees photograph from 1024px); the 1536 proof probe accepts either three
pending slots or three keyed counts whose sum equals the tally cells (it still
required pending slots after LP-17 built data in); a new 1440 probe checks the
attached path.

Not checked: real devices and browsers other than Chrome; the deployed site.
