# torviello-serve/web

The page of Torviello Serve: try image models on your own computer. A Svelte 5 app built with Vite and Bun, with the
design unit's parts and tokens. It is static files; the Serve program sends them and answers the calls in
[`../contracts/serve-api.md`](../contracts/serve-api.md). The build puts the files into that program.

## The frame

The window does not scroll as a whole: screens in a rail with the engine's state, the work with its top bar, the details of
what is selected, and a strip with one bar per request. On a phone the screens are a bottom bar and the details follow the
work. Search opens with ⌘K or Ctrl K. The rules it follows are in
[`../specifications/ui-guidelines.md`](../specifications/ui-guidelines.md).

## Screens

Playground (with the first start), Models, Activity, Logs, API and Settings. Each has its own address
(`#/playground`, `#/models`, `#/activity`, `#/logs`, `#/api`, `#/settings`), and so has a model that is selected or
counted (`#/models/<id>`, `#/activity/<id>`). On a phone the last two are under More.

**Activity** shows the last hour and the latest requests; Pause also stops the request strip. **Logs** holds at most
5,000 lines and shows every one as text. **Settings** asks before unsaved changes are left.

**Add your own** reads the chosen `.onnx` file in the page, without sending it, and obeys its `config.json` and
`preprocessor_config.json` when they are chosen too. What it cannot read it guesses and says so. The usual names for
1,000 and 80 answers are in `../catalog/labels/`.

Photos and answers of the page's own requests are kept in memory only, the newest 50.

## Commands

Run them in this folder, after `bun install --frozen-lockfile`.

| Command | Does |
| --- | --- |
| `bun run dev` | Vite's development server (the calls have no server there) |
| `bun run typecheck` | `tsc --noEmit` |
| `bun run test` | logic, and the shown calls run by a real shell, Bun and Python |
| `bun run test:interaction` | the whole app in a DOM, against a real HTTP server on localhost |
| `bun run test:browser` | the built app in Chrome (installed): pictures, policy, frame, strip, search, target sizes, contrast; then, in a process of their own, the tests that kill their Chrome |
| `bun run test:package` | a built download, unpacked and run in Chrome: first start to first answer, and a download that outlives its tab; `TORVIELLO_SERVE_PACKAGE` names the archive, and `TORVIELLO_E2E_MODELS` a folder with `<id>/model.onnx` in place of the real download |
| `bun run build` | static files in `dist/`, with relative asset paths |

The test server is `tests/server.ts`. It answers with the documented shapes; it is not the engine.

`scripts/picture.ts` takes the pictures of the app that the site shows
([how](../../torviello-media/assets/landing/README.md#torviello-serve-screenshots-2026-12-31)).

## What the server must do

- Send the files of `dist/` so that the page is at `/`. The policy it is tested under is
  `default-src 'self'; img-src 'self' blob:` (previews are `blob:` addresses).
- Fill in the body of `POST /engine/models/{id}/download`: the page sends none, because the contract gives it no source
  address.

## Known limits

The engine does not apply a picture's rotation tag, so the page turns such a picture before sending it. A transparent PNG
and a picture with a colour profile are sent as they are, so the preview can differ from the pixels the engine reads.
A config with `do_rescale: false` (colours from 0 to 255) is not used for the preparation, which is then a guess.
