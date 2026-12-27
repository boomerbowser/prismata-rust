# S-02 · The phone and tablet host

**Entry:** `handoff-entries.md` S-02. **Run:** 22 December 2026, on this Mac.
iOS and iPadOS 27.2 in the simulator (iPhone 17 and iPad mini); Android 17 in the
emulator, on the Mac's graphics. AccessKit 0.25.2 with `accesskit_ios` 0.3.0 and
`accesskit_android` 0.10.0, winit 0.30.13, wgpu 30.0.2, Parley 0.14.0, NDK 30.
**Spike code** (throwaway, and no part of it a design):
[`spikes/S-02/` at commit `0cbdcd5`](https://github.com/boomerbowser/prismata-rust/tree/0cbdcd5/spikes/S-02/).

## Verdict

| Question (design 00 §4) | iOS and iPadOS | Android |
|---|---|---|
| Are the pixels behind a surface the library's? | Yes, **stated** (Metal) | Yes, **stated** (Vulkan) |
| Is there a tree a screen reader can use? | Yes, **stated**: every control is in it with the right role. VoiceOver itself does not run in the simulator | Yes, **stated**: TalkBack reads every control, the heading and the status (§2) |
| Does the library own text entry? | Yes, **stated**: the system keyboard, corrections, Japanese, selection and the edit menu (§4) | Yes, **stated**: the system keyboard, suggestions, Japanese and Arabic. The selection handles are ours to draw (§4) |

**The decision.** On phones and tablets the library writes its own native view, and
winit is not used. `prismata-embed` is that view. `prismata-shell` puts the same
view in an application of its own: a scene on iOS, an activity on Android.

**Neither branch of design 08 §3 is needed for iOS.** The adapter's
version 0.3.0, of 6 December 2026, includes text editing. Two small gaps on Android are filled
in our own view (§3).

**Done-when, against the entry.** An accessible view that takes text exists on
both systems, and its cost is in §6: met. The run on an older system version was not
done (§7).

## 1. Why not winit

| | iOS | Android |
|---|---|---|
| What happened | **The system stops the application as it opens.** iOS 27 requires scenes of anything built with its kit, and winit has none. Run with 0.30.13; the crash report names the missing scene | Read, not run |
| Text | Letters and backspace only. Nothing is composed, corrected or dictated | The keyboard is shown and hidden. Text arrives as key presses, and winit gives the keyboard no text to work on |

winit 0.31.0-beta.5 reads the same on both counts. Our own first iOS build was
stopped for the same reason, and ran once it had a scene.

## 2. What TalkBack said

| Moment | TalkBack |
|---|---|
| The heading | "Shopping list. Heading" |
| The field | "Item name. Edit box" |
| The button | "Add. Button" |
| Into the list | "Items. List", then "selected. Bread. In list Items" |
| After Add | "Added Tea, 4 items", with the focus still on the button |
| The dialog opens | **"Keep. Button"** alone |
| The dialog closes | "selected. Bread. In list Items" |

It was read from TalkBack's own written speech, one picture for each step, so a
phrase that was quickly replaced can be missing. The touches went in through the
emulator's hardware channel. Those sent from the shell never reach TalkBack.

Three things the library must do:

1. **A dialog announces its title and question as it opens**, on Android as on
   macOS. VoiceOver on iOS is unheard, so F-11 checks it there on a device.
2. **What lies behind a modal dialog leaves the tree.** Both adapters keep it.
3. **A list tells Android its length and each row's place.** TalkBack never said
   "1 of 3".

## 3. The roles, for P-3

| Role | iOS | Android |
|---|---|---|
| action | the button trait | `Button`, click |
| text-entry | a text field, marked while it is edited | `EditText`, with its text and selection |
| overlay | none of its own; its text and buttons are read | `Dialog` |
| status | "updates frequently", and the adapter posts an announcement | a live region, spoken when it changes |
| list, option | a list, with the selected trait | `ListView`, rows with selected |
| heading | the header trait | **nothing from the adapter** |

These agree with what core's registers propose for the first four, with one
exception: iOS says nothing for the overlay. The register asks for the "screen
changed" notice there, and the library sends it.

`accesskit_android` 0.10.0 never marks a heading and gives no list positions. The
view builds each node itself, through the adapter's lower layer, so it adds both.
The spike added the heading, and TalkBack spoke it.

## 4. Text entry

| What a person does | iOS and iPadOS | Android |
|---|---|---|
| Types on the system keyboard | Works | Works |
| Has a word corrected | Works: "teh" became "the" | A suggestion replaces the word. Space left "teh" as typed, in Android's own Settings field too |
| Composes Japanese | Works, with the system's candidates | Works |
| Composes Arabic | Not run | Works: joined, with the caret on its left |
| Holds a word to select it | Works, with the system's own handles | Works. **The handles are ours to draw** |
| Cuts, copies and pastes | The system's menu appears; its actions were not run | Works: copy and paste, from the system's floating menu |
| Dictates | The key is there; not run | The key is there; not run |

Japanese and Arabic on Android came from a small keyboard written for the test, in
its own process, through the system's input channel. It read back the right text
before and after the caret at every step.

iOS gives any view its selection gestures, handles, magnifier and menu. Android
keeps the handles and the magnifier for its own text views, so F-07 builds them.

**Draw once a frame.** Android's keyboard makes several calls for one letter. The
spike first drew on every call and the system declared it hung. A call from the
keyboard changes the text, and the drawing waits for the next frame.

## 5. The screen, and coming back to it

- The safe area and the keyboard's height arrive as numbers on both systems, and
  again after a turn of the device.
- On Android, leaving the application destroys the surface. It is made again on
  return, and the text, the focus and the keyboard's state are as they were. On iOS
  the surface survived. The same path rebuilds it when Android is turned.
- Arabic and Japanese drew in the system's own fonts on all of them.

## 6. What it costs

| Piece | Size in the spike |
|---|---|
| iOS: the view, the scene and the adapter | 150 lines of Rust |
| iOS: the text-input protocol, whole | 94 lines of Rust |
| Android: the view and its input connection | 171 lines of Java, compiled into the library's package |
| Android: the other side of it | 129 lines of Rust |

The lines are long, and the finished ones will be several times that. Android also
needs its selection handles and magnifier. `accesskit_ios` is built on `objc2` 0.5
and the workspace on 0.6, so both are compiled until the adapter moves. The `ndk`
crate is not needed: the two calls it was for are declared directly.

## 7. Not run

- **VoiceOver on iOS.** It needs a device. TestFlight's checklist holds it, with
  dictation and one-time codes.
- **An older system version.** Only iOS 27.2 and 27.3 and Android 17 are on this
  Mac. Older ones have to be downloaded.
- **TalkBack on the Pixel.** The screen itself ran there on 25 December 2026: it drew,
  took text from the phone's own keyboard, showed Arabic and Japanese, and every
  control had its name in the tree. TalkBack was not turned on, because that changes
  the phone's settings. The emulator has the same TalkBack.
- **Swiping out of the open dialog with TalkBack.** The attempt failed to open it.
  The tree shows the rest of the page is still there, so §2's second rule stands.
