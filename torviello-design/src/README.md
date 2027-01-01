# torviello-design/src

Part of **torviello-design** — Brand identity, design tokens, UI components, and visual assets. Brand message: A precise, infrastructure-grade visual system.

## Layout

| Level | Folder | Parts |
| --- | --- | --- |
| Tokens | `styles/tokens.css` | colour, spacing, radius, type scale (`base.css` holds page layout) |
| Typography | `typography/` | `fonts.ts`, `type.css` (text roles), `Heading`, `prose.css` |
| Atoms | `ui/atoms/` | `Button`, `TextButton`, `Waiting`, `Icon`, `Logo`, `NavLink`, `OutcomeBadge`, `StoryIcon` |
| Molecules | `ui/molecules/` | `ViewTabs`, `DeckNav`, `SelectField`, `Disclosures`, `TaskVisual`, `PageToc`, `ShareMeter`, `DataTable`, `FileDrop`, `StatusPill`, `TextField`, `LineChart`, `Progress`, `PictureBoxes`, `MenuButton`, `SearchDialog`, `RequestStrip`, `MemoryBar`, `Slider`, `LogList`, `CopyText`, `SwitchField`, `ConfirmDialog` |
| Organisms | `ui/organisms/` | `NavBar`, `SiteFooter` |
| Templates | `layout/` | `LandingTemplate`, `AppFrame`, `AppScreen` |

A level imports only from the levels above it in this table. Consumers build
pages from these parts, take type from the classes in `type.css`, and keep only
layout and colour in their own styles.

`AppFrame` keeps the keyboard's place (`lib/keep-focus.ts`): when the focused
control is removed or hidden, the focus goes to something that does not act: the
message marked `data-next` in its area, else the area's heading, else the area
(`data-region` and `tabindex="-1"`). It never goes to another button, link or
field, so a second key press does nothing by surprise. A panel closed by its own
button (inside `data-close="name"`) gives the focus back to the control that
opened it (`data-opens="name"`). While a control is only disabled, or while a
field being typed in is away, the area holds the focus and gives it back.

`lib/copy.ts` and `lib/clock.ts` hold copying and times of day; `lib/labels.ts`
places the labels of `PictureBoxes` so that none covers another; `.tv-alert` in
`type.css` is what went wrong. `AppScreen` styles the `h1` and
`.tv-screen__space` of its bar.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
