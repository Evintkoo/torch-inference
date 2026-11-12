# Landing imagery restored (ticket 0054)

Owner direction: "banyak image, kok ga ada image sama sekali" — the request-path
redesign (0052) removed all imagery. This report evidences the restored images
(spec LP-15).

## What was added

| Slot | Asset | Treatment |
|---|---|---|
| Hero centerpiece | `request-path.svg` (hand-authored, 1600x686) | eager, `fetchpriority=high`, sized 2:1 on phones and 21:9 from 768px, sits directly above the four-stage request path |
| Audience rows (3) | `builders`, `teams`, `city` photos, trimmed, webp (2 widths) + jpg fallback | `<picture>`, intrinsic width/height, lazy, 16:9 slot on phones and 4:3 beside the text from 900px, per-image focal point, no scrim (text never overlaps) |
| Closing band | `result-horizon.svg` (hand-authored, 1600x533) | lazy, 16:9 on phones, 3:1 from 768px |

## Checks (dev server, single Chrome, 8 widths)

- Overflow 0px at 1536/1440/1280/1024/768/390/375/320; one h1; menu rules ok;
  rail and title-gap probes ok; signal animates, off under reduced motion:
  VISUAL QA PASS.
- Screenshots `1536.png` … `320.png` in this folder; desktop and phone were
  viewed by eye. A first pass cropped two of the four hero plates on phones
  (16:10); fixed by a 2:1 phone slot, then re-captured.
- `bun test src` 107 pass; `test:interaction` 7 pass; typecheck and build ok.

## Limits

- The generation quota of the Gemini image model was exhausted (free tier,
  17h reset), so the two new images are SVG illustrations authored by hand,
  not generated media; prompts that were attempted are in the media README.
- The builders photo comes from the approved board and shows an illegible
  laptop screen; it is not a product screenshot and the alt text does not
  claim one.
- No performance numbers were measured (shared CPU).
