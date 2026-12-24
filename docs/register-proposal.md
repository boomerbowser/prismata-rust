# What Prismata Rust proposes for core's registers

Plan entry P-3. The entries themselves are in [`register-proposal.json`](register-proposal.json),
written by `tools/build-register-proposal.mjs` against core 5.8.0 and accepted by core's
own validator. Nothing here is in core. Meridian rules it, and the Core & Baseline
session then takes it.

A register speaks for **every** library on its system. So a row goes in only where the
libraries that share the register agree.

## 1. Roles

A role says what a component reports to a screen reader, whatever draws it. Meridian
ruled 11 of Apple's 12 that way for Prismata SwiftUI on 21 December, and the web's on 22
December. **Windows, Linux, Android and television are left.**

Core's wording there names other toolkits' controls (`TextBox`, `GtkEntry`, `EditText`),
and a library that draws its own has none of them. The proposal says the same thing in
the system's accessibility terms, and adds what the screen readers showed:

| Where | What changes | Why |
|---|---|---|
| Windows, Linux | Eight roles each name the system's role and pattern in place of a toolkit's control | No library here uses those controls |
| Everywhere | What lies behind a modal overlay leaves the tree | NVDA, Orca and TalkBack could all walk out of an open dialog |
| Android, Android TV | A dialog announces its title and question as it opens | TalkBack read only "Keep. Button" |
| Linux | A status carries its words as its name | Orca never read them as a value |
| Android TV | A field repeats its label once it has text | That TalkBack leaves it out |

Action, text entry, overlay and status were read aloud on all four. The other eight have
not been heard yet, and F-11 checks each before a component that uses it ships.

## 2. Materials

| Material | macOS, iOS, tvOS |
|---|---|
| Frost, Resin | Prismata's own over everything the library draws. Over content an application cannot read, the system's thin blur beneath all of Prismata's paint: `native-adjusted` |
| Plastic, Haze, Stone | Prismata's own, as now |

It is Prismata SwiftUI's ruling (D-4), and [S-14](spikes/S-14-native-materials.md) measured the same
for this library. Windows waits for a tester. Linux and Android stay as they are.

## 3. The system's own services

| Service | In place of | Without it | Systems |
|---|---|---|---|
| Open and save files | A file browser | The trigger says so | Windows, Linux, macOS, iOS, Android |
| Choose photos | A photo browser | The file panel | macOS, iOS, Android |
| Share | A share sheet | Copy | Windows, macOS, iOS, Android |
| Print | A print dialog | The trigger is not shown | Windows, Linux, macOS, iOS, Android |
| The menu bar | `menubar` in the window | `menubar` in the window | macOS |
| The menu of `native-select`, and of `select` with 2 to 7 plain options | Prismata's list | Prismata's list | iOS, Android. Ruled, U8-2 |

## 4. Entries that do not apply

**Every system:** `no-ssr`, `ssr-provider`, `global-styles`, `terminal` and
`border-beam`. Prismata Rust, SwiftUI and React Native were each ruled the same five.

**Television:** the 29 entries that Prismata Rust (S12-3) and Prismata SwiftUI (D-6) both
leave out. The two were ruled separately, and they differ on 26 more:

| Only Prismata Rust leaves out | Only Prismata SwiftUI leaves out |
|---|---|
| `overflow-list`, `nav-rail`, `affix`, `table-of-contents`, `transfer`, `overlay-arrow`, `code-block`, `coupon-input`, `compare-table`, `status-bar`, `focus-mode`, `data-table-block`, `profile-block`, `activity-feed`, `notification-centre`, `cart-drawer` | `anchor`, `breadcrumbs`, `command-palette`, `textarea`, `color-input`, `knob`, `color-slider`, `kbd`, `click-away`, `drag-handle` |

Those 26 stay out of the register, and each library keeps its own ruling, unless
Meridian wants one television list for both.

`router-provider` and `native-select` also stay out: Prismata React Native builds the
first, and it and Prismata SwiftUI draw the field of the second themselves.

## 5. Questions for Meridian

1. Are the roles for Windows, Linux, Android and television ruled as proposed, as what a
   component reports, whatever draws it?
2. Is the technique for Frost and Resin ruled for this library too?
3. Do the 26 television entries stay each library's own, or become one list?
4. May the entries go to the Core & Baseline session to be put into core?
