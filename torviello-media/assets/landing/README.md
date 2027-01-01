# torviello-media/assets/landing

Photographic assets for the landing showcase cards (tickets 0038/0039).
Owned by this unit; `torviello-landing/web` imports them through the
`@torviello/media` alias (GOV-12.07 pattern: import from the owning unit,
never copy).

Delivered files (2026-10-25; re-cropped for the three-card row on ticket 0040):

- `builders.jpg` — for-builders card: person coding at a laptop at night under
  warm orange ambient light, dark dashboard on screen. 776×346.
- `teams.jpg` — for-AI-teams card: small team collaborating around a laptop in
  warm indoor light. 472×484.
- `city.jpg` — for-real-world-AI card: dark blue dusk cityscape with the
  orange inference line. 676×356.

## Provenance

Sliced from the project's approved brand board,
`torviello-design/brand/reference-board.png` (removed 2026-12-23; in git history; the showcase row), with
ImageMagick: cropped to text-free photo regions, Lanczos-upscaled 2×, stripped
of metadata, progressive JPEG quality 88. Not stock photography and not
generated media — the assets are derived from the project's own approved
design board, so there are no third-party license constraints.

Reproduction (from the repository root):

```sh
B=torviello-design/brand/reference-board.png
magick "$B" -crop 388x173+16+839 +repage -filter Lanczos -resize 776x346 \
  -strip -interlace Plane -quality 88 torviello-media/assets/landing/builders.jpg
magick "$B" -crop 236x242+630+770 +repage -filter Lanczos -resize 472x484 \
  -strip -interlace Plane -quality 88 torviello-media/assets/landing/teams.jpg
magick "$B" -crop 338x178+880+834 +repage -filter Lanczos -resize 676x356 \
  -strip -interlace Plane -quality 88 torviello-media/assets/landing/city.jpg
```

Decorative on the page (rendered `aria-hidden` behind a text scrim). Delivered
assets are evidence in the showcase-photography evaluation report at
`torviello-landing/evaluations/reports/2026-10-25-landing-showcase-photos.md`
and the re-composition report at
`torviello-landing/evaluations/reports/2026-10-25-landing-recomposition.md`.

## Ticket 0054 additions (2026-11-12)

Imagery restored to the landing page (spec LP-15).

- `builders-trim.jpg`, `teams-trim.jpg`, `city-trim.jpg` — the three photos
  above with the board's dark right and bottom edge strips trimmed
  (`magick X.jpg -crop (W-8)x(H-6)+0+0 +repage -strip -interlace Plane -quality 85`).
- `builders.webp`, `teams.webp`, `city.webp` and `*-sm.webp` (half width) —
  webp renditions of the trimmed photos (`-quality 80`), used as `srcset`
  sources with the trimmed jpg as fallback.
- `request-path.svg` (1600x686) — hero centerpiece: four glass plates in a
  row with one orange line of light passing through each (the four stages of
  the request path). Hand-authored SVG using only brand tokens (midnight,
  Torviello orange, signal teal); contains no text, logo, screenshot or data.
- `result-horizon.svg` (1600x533) — closing image: the orange line arriving
  at a bright point on a dark horizon. Hand-authored SVG, same constraints.

Provenance of the two SVGs: authored in this repository by the engineer
agent (no third-party material, no model-generated pixels). The nano-banana
generation was attempted first with the prompt "cinematic wide macro render, a
single thin glowing orange light line travelling left to right through four
evenly spaced translucent dark glass plates standing in a row like gates, deep
midnight navy background, soft teal rim light, subtle fine grid floor, no
text, no people" on `gemini-3.1-flash-image` and `gemini-2.5-flash-image`;
both returned `429 RESOURCE_EXHAUSTED` (free-tier daily quota), so no
generated file exists. Evidence:
`torviello-landing/evaluations/reports/2026-11-12-landing-imagery/report.md`.

## Ticket 0055 additions (2026-11-12): licensed photography (spec LP-16)

Five free, openly licensed photographs replace the hand-drawn plates on the
page (the two SVGs above stay in the manifest, unused). Machine-readable
provenance for every file in this directory is `provenance.json`; the test
`torviello-media/tests/unit/landing-provenance.test.ts` fails if any image here
lacks an entry or uses a license id outside `CC0-1.0`, `Unsplash`, `Pexels`,
`Pixabay`, `LicenseRef-project-original`.

Source: Wikimedia Commons, retrieved 2026-11-12 through the public MediaWiki API
(`action=query`, descriptive User-Agent, a handful of requests, no scraping).
License policy checked: Commons licensing page and the CC0 1.0 legal code
(<https://creativecommons.org/publicdomain/zero/1.0/legalcode>). Each file's
own page was checked, not the site: the wikitext of every file page carries the
`cc-zero` template (author-released CC0), `AttributionRequired` is false. The
five were chosen after rejecting candidates with a recognizable person
(an NERSC iDataPlex photo), third-party marks in frame (Fujikura label, a
Raspberry Pi chip logo, Intel and ATI die marks) or an unclear provenance
(a search hit family from a US-government release). Originals are not stored
in the repo; the processed derivatives are. Downloaded renditions are the
Commons-generated 1920px-wide JPEGs (sha256 prefixes in `provenance.json`).

| Files | Slot | Work | Author | Source page | Original px |
|---|---|---|---|---|---|
| `lic-hero.*` | hero | Light trails near Paris, 27 May 2022 | Pierre Blaché | <https://commons.wikimedia.org/wiki/File:Light_trails_near_Paris,_27_May_2022.jpg> | 5920x3330 |
| `lic-ledger.*` | beside the ledger | Rear of rack at NERSC data center - closeup | Derrick Coetzee | <https://commons.wikimedia.org/wiki/File:Rear_of_rack_at_NERSC_data_center_-_closeup.jpg> | 2860x4304 |
| `lic-guarantees.*` | over the guarantees | Micro-chips wafer | Syced | <https://commons.wikimedia.org/wiki/File:Micro-chips_wafer.jpg> | 4000x3000 |
| `lic-proof.*` | over the proof band | Amiga A500+ motherboard and chips closeup | Werner Ziegelwanger | <https://commons.wikimedia.org/wiki/File:Amiga_A500%2B_motherboard_and_chips_closeup_(35178333722).jpg> | 5456x3632 |
| `lic-closing.*` | closing band | Fujikura optic fiber at Science Museum | Syced | <https://commons.wikimedia.org/wiki/File:Fujikura_optic_fiber_at_Science_Museum.jpg> | 4032x3024 |

All five: CC0 1.0 Universal, <https://creativecommons.org/publicdomain/zero/1.0/>.
Attribution is not required and is given anyway (page footer "Image credits").

Processing (every file, derivative of the 1920px rendition, ImageMagick):
crop to the subject (hero: road only, skyline and landmarks removed; ledger:
patched server faces, rack-maker text removed; closing: fibre run only,
manufacturer label removed), then one shared duotone grade, then encode:

```sh
# clut.png: 5-stop gradient #080d14 #16233f #c2512f #ff683b #ffd9c7 (256x1)
magick SRC -crop WxH+X+Y +repage -colorspace Gray -level 4%,96% \
  -sigmoidal-contrast 3,45% -filter Lanczos -resize OUTWxOUTH^ \
  -gravity center -extent OUTWxOUTH clut.png -clut -strip graded.png
magick graded.png -strip -interlace Plane -quality 76 lic-NAME.jpg
magick graded.png -strip -quality 74 -define webp:method=6 lic-NAME.webp
magick graded.png -resize 50% -strip -quality 72 -define webp:method=6 lic-NAME-sm.webp
```

Crops (WxH+X+Y on the 1920px rendition) and outputs: hero 1920x740+0+340 ->
1600x617; ledger 1200x1500+360+1350 -> 800x1000; guarantees 1920x640+0+800 ->
1280x427; proof 1220x407+560+330 -> 1280x427; closing 1000x333+0+250 ->
1000x333. Transfer weight on the page (webp, one width chosen by the browser):
about 505 KB at desktop, about 152 KB on a phone for all five.

## Torviello Serve screenshots (2026-12-31)

`serve-playground.jpg` (1280x760) and `serve-playground-phone.jpg` (390x760 at twice the size) show the real app finding
objects in a CC0 photo. Take them again from `torviello-serve/web/` with built programs, the D-FINE small file and the
photo `snow-cyclist.jpg` of `torviello-serve/catalog/photos.txt`:

```sh
bun run scripts/picture.ts --serve <torviello-serve> --engine <torviello-engine> \
  --model <dfine-small/model.onnx> --photo <snow-cyclist.jpg> --out ../../torviello-media/assets/landing
```

Use release builds, the engine with `--features onnx,turbojpeg`. The script asks for the photo a few times first, so the
time shown is not the first answer of a fresh engine. It takes a port from 18700 and a data folder of its own, which it
removes.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
