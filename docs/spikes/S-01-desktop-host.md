# S-01 · The desktop host and its three answers

**Entry:** `handoff-entries.md` S-01. **Run:** 22 December 2026. macOS 27.3 on
an Apple M2 Pro; Windows on GitHub's `windows-latest`; Debian trixie in a
container, with GNOME Shell 48.7, KDE's KWin 6.3.6 and Sway 1.10.1, all headless.
winit 0.30.13, AccessKit 0.25.2, wgpu 30.0.2, Parley 0.14.0, Rust 1.100.1.
**Spike code** (throwaway, and no part of it a design):
[`spikes/S-01/` at commit `0cbdcd5`](https://github.com/boomerbowser/prismata-rust/tree/0cbdcd5/spikes/S-01/).

## Verdict

| Question (design 00 §4) | Windows | Linux, GNOME and KDE on Wayland | macOS |
|---|---|---|---|
| Are the pixels behind a surface the library's? | Yes, **stated** (Direct3D 12) | Yes, **stated** (Vulkan) | Yes, **stated** (Metal) |
| Is there a tree a screen reader can use? | Yes, **stated**: NVDA reads every control, the caret and the status (§2) | Yes, **stated**: Orca does, on both desktops (§2) | Yes, **stated**: VoiceOver reads the field, buttons, list and status. It does not read a dialog's question as it opens (§2), and one role is wrong (§3) |
| Does the library own text entry? | Composition yes, **stated**. Voice typing, handwriting and reconversion need the library's own bridge (§4) | Composition yes, **stated**. Changing text already typed no, until winit 0.31 (§4) | Composition yes, **stated**. Dictation, the character viewer and held accents **fail** and need the library's own bridge (§4) |

**The decision.** `prismata-shell` stays on winit and AccessKit on all three
systems. Text entry on macOS and Windows goes through a bridge the library
writes itself, the one `prismata-embed` needs in any case (design 08 §4). On
Linux it goes through winit once 0.31 is stable.

**Done-when, against the entry.** Each answer is stated for each system, or its
shortfall has a decided fallback: met. The WinUI and GTK embedding check, Narrator, and real per-monitor
scaling stay on the first beta's checklist, as the entry says.

## 1. What was run

One window holds a heading, a text field, a list in three scripts, a button, a
status line and a dialog. The state, the tree and the pixels come from the same
code. The dialog blurs what is behind it, read back from the frame just drawn.

| System | How it was read |
|---|---|
| Windows | The tree through UI Automation from another process, then a walk with key presses while NVDA kept its own log of what it says |
| Linux | The tree through AT-SPI, then moved through as an assistive technology does while Orca logged its speech. The container has no sound card, so each sentence was logged and not sent on to the speech engine |
| macOS | The window stayed hidden and never took the focus, because the Mac was in use. The spike calls the accessibility and text-input protocols on its own view, as the system does. No system input method or dictation ran. VoiceOver ran after that, twice for about a minute with Meridian's leave, over a visible window that moved its own focus |

## 2. What the screen readers said

| Moment | NVDA | Orca (the same on GNOME and KDE) | VoiceOver |
|---|---|---|---|
| The field | "Item name, edit, Tea" | "Item name entry Tea" | "Insertion at end of text. Item name edit text has keyboard focus" |
| The button | "Add, button" | "Add button." | not caught |
| Into the list | "Items, list", "Bread" | "Items List with 4 items", "Bread." | "Bread (1 of 4)" |
| Arabic item | "نعناع" | "نعناع.", "not selected." | "نعناع (2 of 4)" |
| Japanese item | not reached | "お茶.", "not selected." | "お茶 (3 of 4)" |
| After Add | "Added Tea a, 4 items" | "Added Sugar, 4 items" | "Added Tea a, 4 items" |
| The dialog opens | "Remove this item?, dialog, Bread will be taken off the list.", "Keep, button" | "Remove this item? dialog お茶 will be taken off the list.", "Keep button." | **"Keep button"** alone |
| Left, left, left, right, Home, End in "Tea a" | "a", "space", "a", "space", "T", "blank" | not pressed | the letter typed, no more was caught |

UI Automation reads "Tea 日本" letter by letter, each with its place on the screen.

Four things the library must do, each learned from a silence:

1. **A status line carries its words as its name.** As a value, Orca never spoke it.
2. **GNOME gives no focus to a window until there is a keyboard**, so a headless
   gate has to supply one or it tests nothing.
3. **What lies behind a modal dialog stays in the tree** on all three systems.
   AccessKit marks the dialog modal and hides nothing, so `prismata-ui` leaves the
   rest out while a dialog is open.

4. **On macOS a dialog announces its title and question itself.** VoiceOver went
   straight to the button in both runs. `prismata-a11y` sends them as an
   announcement when the dialog opens, and F-11 holds a test to it.

VoiceOver was read through its own scripting, by its last phrase, so a phrase that
was quickly replaced can be missing here. Its command for the next heading could
not be called that way, so the effect of the wrong role stays **unknown**.

## 3. The roles, for P-3

| Role | Windows (UI Automation) | Linux (AT-SPI) | macOS |
|---|---|---|---|
| action | `Button`, Invoke | `button`, click | `AXButton` |
| text-entry | `Edit`, Value and Text | `entry`, editable, single line | `AXTextField` |
| overlay | "dialog" to NVDA | `dialog` | `AXWindow`, `AXDialog` |
| status | `StatusBar`, spoken when it changes | `status bar`, spoken when it changes | `AXGroup`, `AXApplicationStatus` |
| list, option | `List`, `ListItem`, SelectionItem | `list box`, `list item`, selectable | `AXList`, `AXStaticText` with selected |
| heading | `Text`, "heading" | `heading` | **`Heading`**, which should be `AXHeading` |

The first four agree with what core's registers propose. Three things differ:

- The heading role on macOS is a defect in `accesskit_macos` 0.27.3
  (`src/node.rs`, line 125), so VoiceOver may not offer it as a heading.
- The registers propose `ProgressBar` or a live region for status. AccessKit's
  `Status` gives a status bar with a live region, which both readers speak.
- On macOS a dialog's description is not in the tree. The others read it.

## 4. Text entry

Japanese and Arabic compose, show in place and commit on all three systems. The
caret's place reaches the system, so the candidate window opens beside it.

| What a person does | Windows | Linux | macOS |
|---|---|---|---|
| Composes Japanese or Arabic | Works | Works | Works |
| Inserts an emoji from the system's panel | Not run | Works | **Lost** in a field where nothing was composed before |
| Dictates | Not run. winit speaks the older input-method manager, not Text Services | Not run | **Lost**, the same way |
| Holds a key and picks an accent | Does not apply | Does not apply | **Wrong**: the letter is added, not replaced |
| Lets the input method change text already typed | Not offered | **Wrong**: the new text is added, the old stays | Not offered: the view gives no selection and no surrounding text |

winit 0.31.0-beta.5, read and not run: Wayland gains surrounding text and
deletion, more content types arrive, and macOS accepts text with nothing composed.
Held accents, surrounding text on macOS and Text Services on Windows are still
missing, so the bridge is needed after it too.

**A loop to avoid.** On Wayland, telling the system where the caret is brings an
input-method event back. A view that answers each event by telling it again never
stops: 12,465 times in one run. The library sends the caret only when it moved.

## 5. Settings and scale

winit reports the scale, the number of screens, and light or dark on Windows and
macOS. On Linux it reported no theme. It has nothing for contrast, reduced
motion, reduced transparency, text size or accent, so `prismata-platform` reads
all of them itself, as design 04 has it.

The screen draws at its exact size at 100, 125, 150, 175 and 200% on macOS, and at
100, 150 and 200% on Windows. Those scales were asked for, not set by a real screen.
