# S-03 · The television host

**Entry:** `handoff-entries.md` S-03. **Run:** 22 and 23 December 2026, on this Mac.
tvOS 27.2 in the simulator (Apple TV 4K at 1080p); Android TV 16 in its own
emulator image, and Android 17 on the phone's; both on the Mac's graphics. wgpu
30.0.2, AccessKit 0.25.2, Parley 0.14, Rust 1.100.1.
**Spike code** (throwaway, and no part of it a design):
[`spikes/S-03/` at commit `0cbdcd5`](https://github.com/boomerbowser/prismata-rust/tree/0cbdcd5/spikes/S-03/).

## Verdict

| Question | tvOS | Android TV |
|---|---|---|
| Does it build and draw? | Yes, **stated** (Metal), with nothing patched | Yes, **stated** (Vulkan), once debug names were off (§3) |
| Can a remote operate it? | Yes, **stated**, by the system's own focus engine | Yes, **stated**, by the library's own focus |
| Is there a tree the screen reader can use? | Yes, **stated**, from the library's own elements (§2). VoiceOver does not run in the simulator | Yes, **stated**: TalkBack's television edition reads every control |
| Text entry | Yes, **stated**: the system's full-screen keyboard | Yes, **stated**: the system's keyboard, by remote |

**The decision.** Both systems are a go. Each uses the library's own view from S-02,
and winit is used on neither: it has no code for the presses of an Apple TV remote
(read in 0.30.13 and 0.31.0-beta.5, not run).

**tvOS takes branch 2 of design 08 §3:** the library writes its own accessibility
elements there. AccessKit's adapter stays for iOS and iPadOS.

**Done-when, against the entry.** A go for each system: met. What a stick-class
device cannot do is not known until testers have one (§5).

## 1. By remote

| Key | tvOS | Android TV |
|---|---|---|
| A direction | The system picks the next control | The library picks the nearest on that side |
| A direction, at an edge | Not run | Nothing, and the focus stays |
| Centre, on the chosen row | The dialog opens on Keep | The same |
| Back, with the dialog open | The dialog closes | The same |
| Back, with the keyboard open | Not run | The keyboard closes |
| Back, with nothing open | The application is left | The same |
| Centre, on the field | The system's text screen opens, holding the field's text, and gives back what was typed | The system's keyboard opens. A letter chosen by remote was composed in the field |

A focus passing over a field opens no keyboard on either system.

## 2. tvOS: one object for focus and for accessibility

tvOS moves the focus between objects that say they take it, and VoiceOver follows
that focus. The spike makes each control one object of both kinds. The system then
showed "Keep" as focused when the dialog opened, "Remove" after a press to the
right, and none of the page behind the dialog.

With AccessKit's adapter on the view instead, the tree was richer: a real text
field, and the list as a group. But the focus moved and no element ever showed it,
because its elements are not focus items. VoiceOver would have nothing to follow.

The library's elements still lack two things the adapter has, and F-11 adds them:
the field announced as a text field, and the list as a container.

## 3. Android TV

TalkBack 14.1, the television edition, said "Add, Button", "selected, Bread, In list
Items", "Keep, Button", "Remove, Button" and "Added Tea, 4 items" as the remote moved.
As on the phone, a dialog has to announce its own question.

**It leaves out a field's label once the field has text**: "Editing, Tea, Edit box",
where the phone's says "Item name". F-11 gives the label where this edition reads it.

Three rules for the library, each from something that went wrong:

1. **Back is acted on once, by either route.** Android TV 16 sends it as a key, press
   and release. Android 17 on the phone sends no key and asks whoever registered.
   Television did both for one press. Closing the dialog on the press let the release
   close the application, so the view acts on the release, and a second call does nothing.
2. **wgpu's debug names are off unless asked for.** They crashed the television
   image's Vulkan driver (`vk_common_SetDebugUtilsObjectNameEXT`). wgpu turns them on
   by itself in debug builds, so a developer's first run would have crashed.
3. **The window asks for the keyboard to stay hidden**, and the centre button opens it.

## 4. The edge of the screen

tvOS reports a safe area of 80 points at the sides and 60 above and below. Android TV
reports none, so the library has to keep its own margin there. Core 5.6 gives its size
(`room.safe`): 96 by 60 points as shown, no less than what tvOS keeps.

## 5. Not run

- **Stick-class devices**: their graphics, memory and overscan. Both runs used this
  Mac's graphics processor. Beta testers have them on their list.
- **VoiceOver on a television.** It needs a device.
- **Play/Pause, and swipes on the remote's touch surface.**
- Android TV before version 16.
