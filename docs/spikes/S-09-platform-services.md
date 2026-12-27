# S-09 · Platform services

**Entry:** `handoff-entries.md` S-09. **Run:** 22 and 23 December 2026.
**Spike code** (throwaway): [`spikes/S-09/` at commit `0cbdcd5`](https://github.com/boomerbowser/prismata-rust/tree/0cbdcd5/spikes/S-09/).

| System | Where | What was done |
|---|---|---|
| macOS 27.3 | This Mac | Asked once, from a process with no window. Nothing was opened or changed, because the Mac was in use |
| iOS 27.2 | iPhone 17 simulator | Asked, five settings changed under the running application, five panels opened |
| Android 17 | Phone emulator | Asked, nine settings and states changed, eight panels opened |
| Windows Server | GitHub's `windows-latest` | Asked, four settings changed. No panel was opened |
| Debian trixie, GNOME 48 and KDE 6.3 portals | GitHub's `ubuntu-latest`, in a container | Asked, settings changed. No panel was opened |

## Verdict

Every service in design 04 §4 that was asked for exists where the design says, with the
corrections in §1. Scrolling on macOS, iOS and Android can be drawn to match the system's
own, frame by frame (§6). **Open:** the rows of §5.

## 1. What the design had wrong

| Design 04 §4.1 said | What the system does | Now |
|---|---|---|
| Windows: a screen reader is running when UI Automation has clients | `UiaClientsAreListening` said **yes** with no screen reader running | `SPI_GETSCREENREADER` |
| Android: contrast is high-contrast text | There is also a contrast level from 0 to 1 (`UiModeManager.getContrast`), with its own notice | Both are read |
| Linux: reduced motion from the portal where present | Neither desktop's portal has it (version 1.20.3) | GNOME's `enable-animations` and KDE's `AnimationDurationFactor`, both read **through the portal** |
| Linux: `contrast` from the portal | GNOME has it. KDE answers "not found" | "Not found" means normal |
| Linux: power saving from the power-profiles service | The portal has its own `PowerProfileMonitor` on both desktops, so a sandboxed application can read it | The portal |

As the design said, Android has nothing for reduced transparency: SDK 37 has no such setting.

## 2. Settings, and being told of a change

| Setting | macOS | iOS | Android | Windows | GNOME | KDE |
|---|---|---|---|---|---|---|
| Light or dark | Read | Told | Told | Told | Told | Read |
| Reduced motion | Read | Told | Told | Told | Told | Read |
| Reduced transparency | Read | Told | None | Told | None | None |
| Contrast | Read | Told | Told | Read | Told | None |
| Text size | Not asked | Told | Told | Told | Told | Not asked |
| Accent colour | Read | Read | Read | Read | Told | Read |
| Screen reader | Read | Read | Read | Read | Changed, and read again | Changed, and read again |
| Power saving | Read | Read | Told | Read | Offered | Offered |
| Heat | Read | Read | Told | Not asked | Not asked | Not asked |
| Language and direction | Read | Read | Told | Read | Not asked | Not asked |

**Told** means the setting was changed while the program ran, and it was told and read
the new value. **Read** means it was asked once.

How each system tells is untidy, and one rule covers all of it: **on any notice, read
every setting again and compare.**

- iOS sends the text-size and contrast notices *before* the new value can be read. It
  can be read when the traits change, a moment later. The transparency notice came twice.
- Windows sent `AdvancedEffectsEnabledChanged` when that setting had not changed.
  `TextScaleFactorChanged` and `AnimationsEnabledChanged` never came, and
  `WM_SETTINGCHANGE` did each time. The test wrote the text size to the registry itself.
- Windows tells a changed setting to a top-level window only. One made for messages alone
  hears nothing, so the library makes a window it never shows (F-07).
- An Android TV of version 16 sent no notice when animations were turned off, and Android
  before 13 has none, so the library watches that setting itself (F-07).
- Android closed the activity and made a new one while battery saver was coming on, so
  an application's state has to outlive its view.

## 3. The system's own panels

| Panel | iOS | Android |
|---|---|---|
| Open a file | Opened | Opened. Back gives "cancelled" |
| Save a file | Opened by F-07 | Opened, the same |
| Choose a folder | Opened by F-07 | Opened, the same |
| Choose photos | Opened, after more than 11 seconds the first time | Opened, the same |
| Share | Opened | Opened |
| Print | Opened | Opened, with a preview |
| Leave to notify | Asked | Asked. Back gives "refused" |
| Confirm it is you | Opened by F-07, asking for the passcode | Refused at once: nothing is enrolled |

F-07 pressed through the iPhone's panels on 26 December 2026. Two photos came back as files in
the order chosen; the saved file could be written; a file panel pulled down with a finger was
a cancel. Two rules came with it:

- **iOS moves a file and does not name a place for one to come.** So the library makes an
  empty one, has it moved, and the application writes to where it went.
- **An application that asks for a face without saying why is refused as undeclared** by the
  library, before the system can stop it.

On macOS the panels' classes and methods are there. On Windows the file dialogs, the
share and print contracts and the media controls were made for a hidden window. The
portals offer the file chooser, printing, notifications and opening an address.

Three rules:

1. **Try, and handle a refusal.** On Android, asking whether a panel exists answered
   "nobody" for the file picker until the manifest declared the question. It was
   there all along.
2. **A panel may take seconds to appear.** The trigger shows that it is working until then.
   On a Mac the wait for a file panel holds the main thread, so the trigger has to be drawn
   as working **before** the panel is asked for. If the wait is too long there is no panel at
   all, which is a refusal (F-07, 26 December 2026).
3. **What a system says in its refusal is in the application's own language.** The library
   passes on the reason as a kind, and never shows the system's sentence as its own.

## 4. What an application has to declare

The library declares no permission itself. Its documentation lists these for the
components that need them:

| Need | iOS | Android |
|---|---|---|
| Notifications | The person is asked | `POST_NOTIFICATIONS`, and the person is asked |
| Confirming it is you | `NSFaceIDUsageDescription`, a sentence in the property list | `USE_BIOMETRIC`. Without it even asking whether it is possible fails |
| Choosing photos or files | Nothing | Nothing |

## 5. Not known yet

- **KDE's notice of a change: found (F-07, 26 December 2026).** Its portal tells a changed
  colour scheme and not a changed length of its animations. KDE's own `ConfigChanged`
  signal tells that, so the library listens to both.
- **Haptics, attitude and Face ID on iOS.** The simulator has none of them.
- **Payment on Android.** Neither the emulator nor the Pixel 6 Pro has the wallet
  application the test asks for.
- **Panels on macOS and Windows, opened.** Beta testers' checklist.
- **Inertia after two fingers leave a touchpad on Linux.** No desktop with a touchpad was
  in reach.

## 6. Scrolling, against each system's own view

Each system's scroll view was moved and every frame written down. A formula was then
held against the recording (`spikes/S-09/scroll/`). On iOS the fingers were the
simulator's and on Android the emulator's own scroller and edge effect were called
directly. On macOS the events were handed to a view in a window that was never shown.

| System | Movement | Formula | Furthest from the system's own |
|---|---|---|---|
| iOS 27.2 | A fling | Speed keeps 0.998 of itself each millisecond (0.99 for the fast rate), and stops below 10 points a second | 2.0 points over 1,800, thrown at 3,613 a second; under 1 point at 1,400 |
| iOS 27.2 | Pulled past the edge | `H · (1 − 1 / (0.55·x/H + 1))`, for a finger that moved `x` in a view `H` tall | A third of a point, the size of a pixel |
| iOS 27.2 | Coming back, or a fling into the edge | `(x₀ + v·t) · e^(−10.9·t)`, with `x₀` the offset and `v` the speed at that moment | 0.4 to 1.7 points in four of five; 4.8 of 243 in the fifth |
| macOS 27.3 | A fling | None. The system sends the inertia as events that get smaller | |
| macOS 27.3 | Pulled past the edge | The iPhone's, with 0.075 in place of 0.55, after the first 28 points | 0.6 points of 151 |
| macOS 27.3 | Coming back, or a glide into the edge | The iPhone's, at 12.5 in place of 10.9 | 1.2 points |
| Android 17 | A fling | The platform's spline: its length and time come from the speed, a friction of 0.015 and the screen's density | 0.9 pixels up to 8,000 a second; 2.7 of 17,331 at 20,000 |
| Android 17 | Coming back, or a fling into the edge | A spring at 24.657 with damping 0.98. A fling enters it at 13 times its speed over the view's height, and at full stretch the speed is dropped | 0.009 of the full stretch; 0.1 for one frame at 15,000 a second |
| Android 17 | The stretched picture | Each row reads from `1/(1+o) − (1−p)/(1+o·(0.3 + 0.7·(1−p)))`, `p` being its place in the view and `o` at most 0.032 | 0.02 pixels, on 22 bars |

What follows for the library:

1. **The end of a fling is known when the finger leaves.** On iOS it is
   `y + (10 − v)/(1000·ln 0.998)` for a downward speed `v` in points a second, and on
   Android the spline's length. That is what decides which stop a sheet or a carousel goes to (S-07 left it open).
2. **On macOS a fling that reaches the edge keeps receiving events.** The library has to
   stop reading them at the edge and play the spring, as the system's view does.
3. **Android's stretch is a map over the finished picture.** The scroll area is drawn
   into a texture and read back through it, so nothing inside is laid out again.
4. **The constants are the systems' own.** They go into `prismata-ui` as named physics
   and never into Prismata's tokens.

**On a Pixel 6 Pro**, at 120 Hz and a density of 3.5, the Android rows hold. Flings were within
1.4 pixels of the model up to 20,000 a second, and the stretched picture within 0.02. The
spring was within 0.009 of the full stretch, apart from one frame the phone showed late at
the start of each fling into the edge.

The phone also answered the services. It has haptic primitives, amplitude control, and the
tick and the thud, but no haptic envelopes (API 36). So the Android backend plays core's
primitives and waveforms and does not count on envelopes.

Not seen: the finger's speed on a real phone, which the simulator estimates from a
few points. The third row's fifth case is the one where that estimate was least steady.
