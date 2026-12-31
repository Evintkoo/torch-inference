# Landing: the Torviello website design

Copyright (c) 2026 Torviello.

Source: owner-supplied design package (Torviello.zip, "3D website and commercial
launch plan", revision 2, 22 December 2026), owner direction 2026-12-23.
Supersedes [landing-3d-redesign](landing-3d-redesign.md) for the home page, and
supersedes LP-01 (sticky pill nav) and house rule 10 (icon on every action)
where the design differs.

- **TD-01** The home page MUST read: hero, fact strip, engine workloads
  (`#product`; `#try` before it, TD-10), performance on paper (`#performance`), first run (`#install`),
  operations (`#operations`), release log (`#releases`), commercial (`#commercial`), footer (`#community`).
  `#download` MUST keep resolving.
- **TD-02** The hero MUST show one `h1` "Run inference on your own hardware." and
  a lazy 2D-canvas exploded engine of three layers (API, model runtime, host)
  that spins by itself, turns with a drag or the arrow keys, and pauses on
  space; it has one assemble control. Assembling MUST light it (circuit traces,
  beams, one shockwave) and separating MUST dim that light. It MUST stop
  animating off screen and MUST NOT animate under reduced motion. It carries the
  official logo mark. (Revised 2026-12-23, owner direction.)
- **TD-03** Performance figures MUST come from the validated benchmark report,
  keep its LOCAL-ONLY label and name the measured build. Without data the section
  MUST show no number.
- **TD-04** The design's tabs (workload, build, check) MUST follow the ARIA
  tablist pattern. The ONNX tab MUST keep a direct download per platform.
- **TD-05** `/commercial/` MUST be a terms page: a table of contents that stays in
  view on a wide screen, then one section per question (who needs a commercial
  license, what is free, what needs permission, what commercial terms cover,
  warranty, how the license ends). Each statement MUST repeat `LICENSE` or
  `COMMERCIAL_LICENSE.md`, name its clause and link to the full text; the page
  adds no term and says that the license decides. It MUST prepare an inquiry text
  locally, copy it on request and send nothing. (Revised 2026-12-28, owner direction.)
- **TD-06** Colours MUST be design tokens; shared nav and footer MUST carry the
  design to the benchmark and docs pages.
- **TD-07** The API reference and the API contract are pages of this site
  (LP-24). (Revised 2026-12-28, owner direction.)
- **TD-08** The release log MUST show the four newest published releases of the
  engine with version, date and a link to the notes. It MUST be read from the
  GitHub releases API when the site is deployed, never typed by hand, and a
  finished Release run MUST redeploy the site. The title and summary are the
  first `##` heading and first paragraph of the release notes; without them the
  row shows up to three `feat`, `fix` or `perf` pull request titles of the
  engine or serve units, or else the number of merged changes. An invalid answer MUST stop the deploy.
  `/releases/` MUST show every release with its full notes, and the home page MUST link to it.
  (Added 2026-12-28, owner direction.)
- **TD-09** The picture of a workload MUST morph its input into its output when it
  scrolls into view, when the tab changes and when the pointer enters it. It rests
  in between, and under reduced motion both sides stand still. (Added 2026-12-28,
  owner direction.)
- **TD-10** While the newest release holds the Torviello Serve download of all three systems, the hero's main action MUST
  be "Try it on your computer" and lead to `#try`, right after the fact strip: a screenshot of the real app, three steps,
  the install command for each system (equal to the install guide's) and what the version does not do. Otherwise the page
  MUST NOT mention Serve. The state comes from the release data the page is built from. Between the two states nothing
  in or above the hero and the fact strip may move at 1440 or 390 px. (Added 2026-12-31.)
