# What Prismata Rust proposes for core's registers

Plan entry P-3. The entries themselves are in [`register-proposal.json`](register-proposal.json),
written by `tools/build-register-proposal.mjs` against core 5.11.0 and accepted by core's
own validator. Meridian ruled the roles, the materials and television on 23 December 2026
(`requirements.md`, P3-1 to P3-3).

**In core since 5.22.0 (28 December 2026):** the roles on Windows, Linux, Android and
television, the materials, and the five entries that apply to no native system. All 342 fields were
compared with the file here and agree. **In core since 5.23.0:** the services (section 3), which
Meridian ruled as proposed on 28 December. All 102 of their fields agree too. `router-provider` is not
in core. The file stays as it was proposed: the script would now leave out what core has.

A register speaks for **every** library on its system. So a row goes in only where the
libraries that share the register agree.

## 1. Roles

A role says what a component reports to a screen reader, whatever draws it. Meridian
ruled 11 of Apple's 12 that way for Prismata SwiftUI on 21 December, and the web's on 22
December. Windows, Linux, Android and television were left, and are **ruled as proposed (P3-1)**.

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

**Ruled (P3-2)**, as for Prismata SwiftUI (D-4). [S-14](spikes/S-14-native-materials.md) has the
measurements. Windows waits for a tester. Linux and Android stay as they are.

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

**Television has no more than those five.** Prismata Rust (S12-3) and Prismata SwiftUI (D-6) had
both left out 29 others. Meridian put them back in both (P3-3), so each has a form for the
remote, and what a television cannot do is listed in [`disposition.md`](disposition.md),
"Exceptions on a television".

The two libraries also differ on 26 entries that only one of them leaves out. Those were not
part of the ruling: each library keeps its own, and the register says nothing of them.

`router-provider` and `native-select` also stay out: Prismata React Native builds the
first, and it and Prismata SwiftUI draw the field of the second themselves.
