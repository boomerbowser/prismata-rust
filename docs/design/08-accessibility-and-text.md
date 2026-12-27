# 08 · Accessibility, text and language

> **Revised against core 4.0.0 (21 December 2026).** Each component's role is
> now in core's component model, and each system's register maps the twelve
> model roles to that system's semantics, every mapping `proposed`. P-3
> proposes Rust's (plan §13.3, ruling 2). Only what 4.0 made wrong was
> changed.

The guide says the accessibility tree is where a Rust library is most likely to
fall short, and that pixels alone do not count. A library that draws its own
pixels has no accessibility unless it builds the tree itself, so this is
designed as a first-class output of every frame, beside the scene.

## 1. Two rulings, held together

- **Complete.** Every component exposes a real role, name, value, state,
  relations and actions to the platform's assistive technology (guide,
  "How each contract lands").
- **Comfortable.** Accessibility is balanced against the comfort of people who
  do not need a given signal (17 November 2026). Focus rings appear only for
  someone using a keyboard, a remote or a switch (04 §3.3). Announcements say what a
  non-visual user lacks and no more. Nothing is chatty.

## 2. The tree

Each element that a person would meet has one accessibility node, and one that only holds
others in place has none. While assistive technology is there, the host asks after each
frame what differs (`Root::read`) and gives that to the system's adapter. The whole screen
is gone through and compared with what was told last, so no part of the library has to
remember to say that something changed.

| Property | Where it comes from |
|---|---|
| Role | The component's role in core's model (one of twelve), mapped to the system's semantics by its register (`platforms/<os>.json` `roles`). Apple's were ruled on 21 December 2026 and the other systems' on 23 December (P3-1); core's files still say `proposed` until it takes them. Checked against the catalogue's `semantics` and against what each screen reader announces (R-22) |
| Name | The visible label, or the required `accessibility_label` |
| Value, range, step | The component's value |
| States | The interaction state machine: disabled, selected, checked, expanded, pressed, busy, invalid, required, read-only |
| Relations | Label-for, described-by, controls, error-message, position in set |
| Actions | Every interaction a pointer or a finger has. A swipe action, a drag reorder and a sheet detent are each a named action, so nothing is gesture-only |
| Bounds | From layout, in window coordinates, updated while a motion runs |
| Text | Characters, word and line boundaries, selection and caret, from `prismata-text` |

**Motion and the tree.** A departing element leaves the tree at once and
lingers only as pixels. An arriving one is in the tree before its motion
starts. A screen reader never meets something that is on its way out.

**Modals.** While a dialog or a modal sheet is open, everything beneath it is
removed from the tree, not merely hidden.

**Virtualised lists** report their full size and each row's position, and
realise a row when assistive technology asks for it.

## 3. Platforms

| System | Interface | Assistive technology walked through | Adapter status |
|---|---|---|---|
| Windows | UI Automation | Narrator, NVDA | **Stated** (H-02). Built in F-11 |
| Linux | AT-SPI | Orca | **Stated** by AccessKit; Orca end to end **reported** untested (H-02); S-01. Built in F-11 and held back: the adapter needs `zbus` 5, which has an advisory (RUSTSEC-2026-0724) |
| macOS | The accessibility protocol on the view | VoiceOver, keyboard, Switch Control | **Stated**. Built in F-11 |
| Android, Android TV | The accessibility node provider | TalkBack, Switch Access | **Stated** by S-02 on Android with TalkBack. It marks no headings and gives no list positions, so the view adds both, with what a field is called once it has words. Built in F-11, and TalkBack's speech is checked by `tools/emulator.sh`. Android TV: **stated** by S-03, with TalkBack's television edition |
| iOS, iPadOS, tvOS | UIAccessibility | VoiceOver, Switch Control, Voice Control | **Stated** by S-02 for iOS and iPadOS, text editing included; VoiceOver's own speech waits for a device. tvOS: **stated** by S-03 with the library's own elements, since the adapter's do not follow the focus. Built in F-11 |

**S-02 found the iOS adapter ready. S-03 found it unusable on tvOS**, where branch 2
below is taken: each control is one object, both a focus item and an accessibility
element. The library never ships an inaccessible build and calls it done, so the
plan fixed its branches in advance:

1. contribute to the adapter upstream, under Q-5's rule; or
2. implement `AccessibilitySink` for UIKit inside `prismata-platform::apple`,
   as an array of accessibility elements on the hosting view, and offer it
   upstream; and
3. until one of those passes the walk-through, iOS, iPadOS and tvOS builds are
   published as previews, and core's status record says so.

No adapter passes on what can be done with something by its name (`Remove`, where a
finger would swipe), so each bridge adds that itself. Apple's systems and Android have a
list of actions for it. On Apple's systems the bridge finds the adapter's object by an
identifier that the library gave the node. Windows and Linux have no such list, so there
each is a small button inside the thing (`prismata_a11y::Plain`). Linux's adapter has no
way to say what nobody asked for either, and there it is a line that is read as it comes.

## 4. Text input

Text entry is the third constraint of 00 §4. The library owns the editing
model and the pixels; the operating system owns composition, correction,
dictation, handwriting and the keyboard.

| System | Protocol the library's view implements | What the system then provides |
|---|---|---|
| Windows | Text Services | Composition for East Asian input, the emoji panel, handwriting, voice typing |
| macOS | The text-input client protocol | Composition, marked text, press-and-hold accents, the character viewer, dictation |
| iOS, iPadOS | The text-input protocol | The software keyboard, autocorrection, predictive text, dictation, Scribble, the edit menu, one-time-code and password offers |
| tvOS | The system's full-screen text entry | The system keyboard and dictation, on its own screen |
| Android | An input connection | The software keyboard, suggestions, voice, autofill |
| Linux | `text-input` on Wayland; XIM or the toolkit's context on X11 | IBus and Fcitx composition |

Each field declares its **content type** (name, e-mail, address, password, new
password, one-time code, number) and its **keyboard** and **return key**, so the
system offers the right keyboard and the right saved values.

All of these ask the same few things, so the library answers them once
(`prismata_text::Typing`), and each bridge only turns its system's protocol into that. An
application that changes what is typed waits until a composition is finished.

During composition the marked text is drawn underlined in place, the candidate
window is positioned at the caret in screen coordinates, and no motion or
optical effect runs on the field.

On macOS and Windows `prismata-shell` uses the platform backend's own bridge
(S-01 §4). The windowing crate composes correctly there, but it loses dictated text
and inserted emoji on macOS, adds held accents beside the letter they replace, and
does not speak Text Services. On Linux it uses the windowing crate's events, from
the release that passes surrounding text (winit 0.31). On phones and tablets winit is
not used, and both hosts share the library's own view (S-02). On Android the handles,
the magnifier and the menu are the system's own pieces, which it gives to any view one by
one and the library puts where the words are. A call from the keyboard changes the text, and the drawing waits for the next frame.
The caret's place is sent only when it moved: on Wayland each call brings an event
back. While a dialog is modal, the rest of the screen is left out of the tree, since
the adapters do not hide it. On macOS and Android a dialog's title and question are
announced as it opens, because VoiceOver and TalkBack read only the button that takes the focus. `prismata-embed` always uses the
backend's bridge, on the native view the host supplied.

## 5. Text

| Concern | Design |
|---|---|
| Typeface | Manrope, bundled from core's assets under its licence. `Font::System` is the documented alternative, mapped to each system's interface face |
| Fallback | The system's font fallback for scripts Manrope lacks, through the platform's font services, so every language the device can show, the library can |
| Shaping and bidirectional text | The maintained text stack. Mixed-direction rows are reordered; the caret moves visually and the selection is logical |
| Scale | Core's type scale by ratio from the reading size. The system's text-size setting multiplies it; layouts reflow (04 §4.1) |
| Sharpness | Every baseline is on a device pixel at every scale factor, and letters keep the typeface's distances across (F-10). They are hinted or not as the system does for its own text. Checked at five scale factors in three scripts (02 §4.1) |
| Line length | `Prose` holds the reading measure token |
| Truncation | By grapheme, with the whole text reachable by assistive technology and by the form's own reveal (tooltip, long press, focus dwell) |
| Selection | The platform's own selection handles, loupe and edit menu on touch; the platform's caret shape and blink setting everywhere |

## 6. Language

- **Locale** comes from the system and can be overridden per scope. Calendars,
  first weekday, hour cycle, numbering system, plural rules and collation come
  from ICU4X, checked against the behaviour of the libraries React uses.
- **Direction** follows the locale and mirrors layout, directional icons, push
  direction and swipe edges.
- **The library's own strings** (a few dozen: "Close", "Clear", "Show more",
  the months picker's labels) are in a message catalogue, shipped translated
  for the locales Prismata React's own strings cover, and replaceable by the
  application.
- **Nothing is concatenated.** Messages with numbers use plural rules.

## 7. Announcements

A live announcement is made only when something changed that a non-visual user
could not otherwise find:

| Event | Announced | Not announced |
|---|---|---|
| A toast or an alert | Its text, politely; assertively only for `danger` | Its arrival motion |
| Validation failing on submit | The count of errors, then focus moves to the first | Each field as it is typed |
| A long operation ending | Its result | Its progress ticks |
| A list changing under the reader | The count that changed | Each row |
| Selection travelling | Nothing: the tree's selected state already changed | — |

## 8. Other needs

| Need | Design |
|---|---|
| Keyboard only | Every component is fully operable; the gate walks all of them on each desktop |
| Switch access | Follows from the focus order and the named actions |
| Voice control | Follows from visible labels matching accessible names; the gate checks they match |
| Reduced motion | The `still` tier (03 §4) |
| Reduced transparency, forced colours | The material fallbacks (02 §2) |
| Colour | No state is carried by hue alone; status always has a symbol and words |
| Targets | The minimum target token, at every scale and text size |
| Time | Nothing expires that a person must read; toasts wait while hovered, focused or read by a screen reader |
| Flashing | Nothing flashes; no recipe exceeds the general flash threshold |

## 9. What is claimed

Only what was checked. The status record for each component says which
assistive technologies it was walked through with, on which system and build.
The library claims conformance for no system on which that walk-through has not
been done (AGENTS.md: "Do not claim broader accessibility or platform
certification than the checks performed").
