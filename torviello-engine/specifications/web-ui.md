# Built-in web UI

Behavior of the web UI that the engine serves at `/ui`. It is an operator and
try-out surface over routes the engine already implements; it adds no engine
capability. Related requirements: ENG-016 (serving edge), ENG-021 (HTTP
contract), ENG-024 (offline operation).

"Test" names a function in `services/engine/tests/contract/test_web_ui.rs`,
which runs the real engine binary. "Browser check" is a recorded manual run in a
headless browser against the real engine.

| ID | Requirement | Verification |
|---|---|---|
| WEB-UI-001 | `GET /ui`, `/ui/app.js`, `/ui/tasks.js`, `/ui/app.css`, and `/ui/logo.svg` MUST answer 200 with the matching content type without a token. | `shell_is_served_without_a_token` |
| WEB-UI-002 | Publishing the shell MUST NOT publish the API: `/models` without a token MUST answer 401, and with a valid token 200. | `api_still_requires_the_token` |
| WEB-UI-003 | Every UI response MUST carry a `Content-Security-Policy` with `default-src 'none'`, script, style and connect limited to `'self'`, no `unsafe-inline` and no `unsafe-eval`, plus `X-Content-Type-Options: nosniff` and `Referrer-Policy: no-referrer`. | `responses_carry_a_strict_policy` |
| WEB-UI-004 | The embedded files MUST NOT reference any external origin, and the HTML MUST NOT contain inline script, inline style, or event-handler attributes. | `assets_are_self_contained` |
| WEB-UI-005 | Scripts MUST NOT use `innerHTML`, `outerHTML`, `insertAdjacentHTML`, `document.write`, or `eval`; server strings are rendered with `textContent` or canvas text. | `scripts_avoid_html_sinks` |
| WEB-UI-006 | The token MUST be held in memory or `sessionStorage` only and sent only in the `Authorization` header; scripts MUST NOT use `localStorage`, cookies, console output, or a token query parameter. | `scripts_keep_the_token_private` |
| WEB-UI-007 | Every API path the scripts call MUST be a route of the engine. | `every_called_path_is_routed` |
| WEB-UI-008 | The colors in `app.css` MUST equal the design tokens in `torviello-design`, and the logo MUST equal the canonical brand mark (`brand/logo-mark.svg`). | `styles_and_icon_follow_the_brand` |
| WEB-UI-009 | The UI MUST offer: health, readiness and device; model list with status, download, load and unload; classification; detection with boxes drawn on the image; speech synthesis with playback; transcription of a chosen file. It MUST NOT offer a screen for an unimplemented route. | Browser check |
| WEB-UI-010 | A failed API call MUST show the problem `code` and `detail` on the screen that made it. | Browser check |
| WEB-UI-011 | A task screen MUST preselect a loaded model of its task when one exists. | Browser check |
| WEB-UI-012 | Detection boxes MUST be drawn on the pixels as stored in the file, the ones the engine reads; EXIF rotation is not applied. | Browser check |
| WEB-UI-013 | `openapi.yaml` MUST list every UI route as public with the content type the engine sends (ENG-021). | `contract_lists_every_ui_route` |
| WEB-UI-014 | When an upload is refused with 413, the screen MUST say it is too large and name `INFERENCE_MAX_BODY_BYTES`, and the other limits that answer the same way. The default limit is unchanged. | Browser check |
| WEB-UI-015 | At viewport widths of 320 and 390 CSS pixels, every model action button MUST be reachable without sideways scrolling. | Browser check |

## Assurance

This document is governed by HPA-4 in [`assurance-standard.md`](../../torviello-enforcer/requirements/assurance-standard.md). The browser checks are manual observations, not automated regression evidence.

## Limits

- The UI calls the same origin only and does not use the WebSocket routes, `/infer`, `/system`, or `/metrics`.
- Download progress is polled from `/models/{modelId}/status`; the server-sent-events route cannot carry the bearer header from a browser `EventSource`.
- Uploads are bounded by the engine's `max_body_bytes` (default 1 MiB).
