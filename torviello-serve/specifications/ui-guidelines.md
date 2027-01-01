# Torviello Serve: rules for the page

What the page must do for the person using it, with the source of each rule. Checked on 2026-12-30. WCAG rules are
requirements; the others are advice we chose to follow. "Ours" marks our own decision where no source settles it.

## Seeing it

| Id | Rule | Source |
|---|---|---|
| UI-1 | Text has a contrast of at least 4.5:1 | [WCAG 1.4.3](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html) |
| UI-2 | Anything needed to recognise a control or its state, or to read a chart, has at least 3:1: request bars, slider track, field borders, the mark of the current screen, focus rings | [WCAG 1.4.11](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html) |
| UI-3 | A box on a photo has a light line with a dark line on both sides, so it shows on a bright and on a dark photo | Ours, from WCAG 1.4.11 |
| UI-4 | Colour is never the only sign of a state: failed, loaded, selected and "from this page" also differ in shape or words | [Vercel guidelines](https://vercel.com/design/guidelines) |
| UI-5 | The page declares `color-scheme: dark` and a matching `theme-color`; numbers that change or line up use tabular figures | [Vercel guidelines](https://vercel.com/design/guidelines) |

## Reaching it

| Id | Rule | Source |
|---|---|---|
| UI-6 | A target is at least 24 by 24 px, on a phone 44 by 44 px | [WCAG 2.5.8](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html), [Vercel guidelines](https://vercel.com/design/guidelines) |
| UI-7 | The request strip is one stop for the Tab key. Left and right move between requests, Enter opens one, a click opens the nearest one that can be opened. On a phone a tap opens the list of requests instead | Ours, from WCAG 2.5.8: the bars are thinner than a target may be |
| UI-8 | A box that opens on hover or focus closes with Escape, stays while the pointer is on it, and does not vanish by itself | [WCAG 1.4.13](https://www.w3.org/WAI/WCAG22/Understanding/content-on-hover-or-focus.html) |
| UI-9 | A bottom bar has 3 to 5 entries: Playground, Models, Activity, Logs, More (API and Settings) | [Android navigation bar](https://developer.android.com/develop/ui/compose/components/navigation-bar) |
| UI-10 | Screens and the selected model have an address, so back, reload and links work; navigation is made of links | [Vercel guidelines](https://vercel.com/design/guidelines) |
| UI-11 | On a phone, fields use at least 16 px text, zoom stays on, and the bars keep clear of the safe areas | [Vercel guidelines](https://vercel.com/design/guidelines) |

## Waiting

| Id | Rule | Source |
|---|---|---|
| UI-12 | Every press shows a reaction within 0.1 s. An answer is shown the moment it arrives; no animation may delay it | [Nielsen Norman: response times](https://www.nngroup.com/articles/response-times-3-important-limits/) |
| UI-13 | A waiting sign appears only after 300 ms and then says what is happening | [Vercel guidelines](https://vercel.com/design/guidelines), [Nielsen Norman: progress](https://www.nngroup.com/articles/progress-indicators/) |
| UI-14 | A download shows percent, amount, a rough time left and Cancel | [Nielsen Norman: progress](https://www.nngroup.com/articles/progress-indicators/) |
| UI-15 | Results, progress and errors are announced to screen readers without moving the focus; progress in steps, not every second | [WCAG 4.1.3](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html) |
| UI-16 | Live charts and the strip can be paused with one button; continuing jumps to now | [WCAG 2.2.2](https://www.w3.org/WAI/WCAG22/Understanding/pause-stop-hide.html) |

## Understanding it

| Id | Rule | Source |
|---|---|---|
| UI-17 | No area is blank without a reason: it says what will be here and how to get it. "Nothing" is never shown while still loading | [Nielsen Norman: empty states](https://www.nngroup.com/articles/empty-state-interface-design/) |
| UI-18 | An empty screen has one main action. Beside "Add photo" there is a sample photo, so a first result needs no file | [Carbon: empty states](https://carbondesignsystem.com/patterns/empty-states-pattern/) |
| UI-19 | Confidence is a whole percent, with one line saying it is the model's own estimate. No traffic-light colours: we have no measured limits for "good" | [PAIR: explainability](https://pair.withgoogle.com/chapter/explainability-trust/) |
| UI-20 | A classifier shows its next best answers too | [PAIR: explainability](https://pair.withgoogle.com/chapter/explainability-trust/) |
| UI-21 | The memory a model needs is shown before it is loaded, with a warning if it is more than what is free | Practice of [LM Studio](https://lmstudio.ai/docs/cli/load) |
| UI-22 | An error says what went wrong and what to do, in plain words | [Nielsen Norman: heuristics](https://www.nngroup.com/articles/ten-usability-heuristics/) |
| UI-23 | Deleting names the model and what is lost. The buttons say "Delete ResNet-50" and "Keep it"; delete is never preselected | [Nielsen Norman: confirmation](https://www.nngroup.com/articles/confirmation-dialog/) |

## The search

| Id | Rule | Source |
|---|---|---|
| UI-24 | It is a combobox: focus stays in the field, arrows move, Enter runs, Escape closes and returns the focus | [ARIA combobox](https://www.w3.org/WAI/ARIA/apg/patterns/combobox/) |
| UI-25 | Before typing it lists the useful things in groups (Screens, Models, Actions); a query also finds common other names; no hit says so | [Cognite Aura](https://docs.cognite.com/aura-design-system/primitives/command) |
| UI-26 | The shortcut shown is the one of the computer in use: ⌘K or Ctrl K. Everything in the search can also be reached without it | [Vercel guidelines](https://vercel.com/design/guidelines) |

## Not covered

Apple's and Google's Material pages did not open for our reader, so nothing here rests on them. No rule here has been
tried with people yet; hypothesis H1 of the stage 1 plan needs a person.
