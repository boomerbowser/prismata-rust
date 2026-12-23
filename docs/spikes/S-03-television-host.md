# S-03 · The television host

**Entry:** `handoff-entries.md` S-03. **Run:** 22 December 2026, on this Mac.
**Partial.** The tvOS half is built and has not run. The Android half ran in the
Android 17 phone emulator with a remote's keys, and not on a television's system.
**Spike code** (throwaway, and no part of it a design):
[`../../spikes/S-03/`](../../spikes/S-03/).

## What is known

| Question | tvOS | Android TV |
|---|---|---|
| Does it build? | Yes, **stated**: wgpu 30.0.2, Parley 0.14, `vello_cpu` 0.4 and `accesskit_ios` 0.3.0 compile for `aarch64-apple-tvos-sim` on Rust 1.100.1, with nothing patched | Yes, **stated**: the phone's build |
| Can a remote operate it? | Not run | Yes, **stated**: every direction, the centre button and Back |
| Does the screen reader follow the remote? | Not run | Yes, **stated**: TalkBack |
| Text entry | Not run | The system keyboard, opened by the centre button |
| Overscan, GPU limits, the root Back rule on the device | Not run | Not run on a television |

**winit is not used on televisions either.** Neither 0.30.13 nor 0.31.0-beta.5 has
any code for the presses of an Apple TV remote (read, not run). The library's view
from S-02 serves both systems.

## Android, by remote

The view moves its own focus: a direction goes to the nearest control on that side,
and nowhere if there is none. While a dialog is open only its buttons take the focus.

| Key | What happened |
|---|---|
| Right, down, down, up, up | Add, Bread, نعناع, Bread, the field |
| Left, at the left edge | Nothing, and the focus stayed |
| Centre on the chosen row | The dialog opened on Keep |
| Back, with the dialog open | The dialog closed |
| Back, with the keyboard open | The keyboard closed |
| Back, with nothing open | The application was left |

TalkBack said "Keep. Button", "Remove. Button", "selected. Bread. In list Items" and
"Item name. Edit box" as the focus arrived. It needed nothing beyond S-02's tree.

Two rules for `prismata-platform::android`:

1. **Back is no key.** Android 17 did not deliver it. The application registers for
   it while something is open and gives the registration up when nothing is. The
   first build waited for a key, and Back left the application over an open dialog.
2. **The keyboard opens when it is asked for.** On a television the focus passes
   over a field on its way elsewhere. The window asks for the keyboard to stay
   hidden, and the centre button opens it.

## tvOS, as designed and not yet run

tvOS moves the focus itself, between objects that declare they take it, and VoiceOver
follows. AccessKit's elements declare nothing of the kind (read in 0.3.0). The spike
therefore makes each control one object that is both a focus item and an
accessibility element. That is branch 2 of design 08 §3, for tvOS alone. A second
mode puts AccessKit's adapter on the view, for comparison.

## Still to run

- tvOS in its simulator: the remote, the root Back rule, the system's text entry,
  the safe area, and the elements as the system reads them.
- Android TV's own system image: its launcher, its keyboard, its TalkBack, and the
  safe area.
- Stick-class limits, overscan on a real panel and VoiceOver's speech are for beta
  testers, as the entry says.
