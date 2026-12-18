# Landing licensed imagery (ticket 0055, LP-16)

Date: 2026-11-12. Five CC0 photographs from Wikimedia Commons, graded to the
brand duotone, in the hero, beside the ledger, over the guarantees, over the
proof band and in the closing band. Sources, licenses and processing:
`torviello-media/assets/landing/README.md` and `provenance.json`.

Results (from `torviello-landing/web`):

- `bun test ../../torviello-media/tests/unit`: 5 pass (RED first: 1 fail, no manifest; stray-file mutation fails the coverage test)
- `bun test src --path-ignore-patterns 'src/console/**'`: 112 pass (6 fail before the components)
- `bun run test:interaction`: 7 pass
- `bun run typecheck`: clean; `bun run build`: ok
- visual QA (`scripts/visual-qa.ts`, dev server): PASS at 1536/1440/1280/1024/768/390/375/320, overflow 0px, one h1, rail ok, title gaps 32px
- Screenshots in this directory, viewed at 1440 (hero, ledger, guarantees, proof, closing, footer) and 390 (hero, ledger)

Limitation: renditions are 1920px (not the multi-thousand-pixel originals), so
the closing band (1000px source) is upscaled slightly on wide screens.
