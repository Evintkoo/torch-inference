# torviello-design/src

Part of **torviello-design** — Brand identity, design tokens, UI components, and visual assets. Brand message: A precise, infrastructure-grade visual system.

## Layout

| Level | Folder | Parts |
| --- | --- | --- |
| Tokens | `styles/tokens.css` | colour, spacing, radius, type scale (`base.css` holds page layout) |
| Typography | `typography/` | `fonts.ts`, `type.css` (text roles), `Heading`, `prose.css` |
| Atoms | `ui/atoms/` | `Button`, `TextButton`, `Icon`, `Logo`, `NavLink`, `OutcomeBadge`, `StoryIcon` |
| Molecules | `ui/molecules/` | `ViewTabs`, `DeckNav`, `SelectField`, `Disclosures`, `TaskVisual`, `PageToc`, `ShareMeter`, `DataTable`, `FileDrop`, `StatusPill`, `TextField`, `LineChart`, `Progress`, `PictureBoxes`, `MenuButton`, `SearchDialog`, `RequestStrip`, `MemoryBar`, `Slider` |
| Organisms | `ui/organisms/` | `NavBar`, `SiteFooter` |
| Templates | `layout/` | `LandingTemplate`, `AppFrame`, `AppScreen` |

A level imports only from the levels above it in this table. Consumers build
pages from these parts, take type from the classes in `type.css`, and keep only
layout and colour in their own styles.

`AppFrame` keeps the keyboard's place (`lib/keep-focus.ts`): when the focused
control is removed, hidden or disabled, the focus goes to what stands in its
place. An area that may take it has `data-region` and `tabindex="-1"`; inside
one, `data-next` marks what is tried first.
When what went away was being typed in, the focus stays on the area and goes to
no control, so that the next key presses nothing.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
