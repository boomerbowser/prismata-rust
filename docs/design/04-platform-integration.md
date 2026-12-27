# 04 · Platform integration

> **Revised against core 4.0.0 (21 December 2026).** Core 4.0 gives each
> system a register, `platforms/<os>.json` (B-8, B-9), where a library records
> the platform technologies and native techniques it uses. This file's
> services and materials are mapped to it below. Only what 4.0 made wrong was
> changed.

Requirements 3 and 10: design for native device integration, and use native
device APIs wherever possible. This file names the devices, the inputs, and
every operating-system facility the library calls, system by system.

Each API named below is the intended binding. Spike S-09 confirms each one from
a running build at the strongest evidence tier in hand (`development-plan.md`
§12: a device, a simulator or a CI runner; beta testers for the rest of the
matrix) and records it **stated** (it ran) or
replaces it. A service that a system lacks returns `Unsupported` (01 §10); it
is never emulated with something that looks similar and behaves differently.

## 1. Systems and targets

| System | Device classes | Windowing | GPU through wgpu | Notes |
|---|---|---|---|---|
| Windows 10, 11 | Desktop, tablet (touch and pen) | Win32 | Direct3D 12 | The guide's first target |
| Linux: GNOME, KDE Plasma | Desktop | Wayland first, X11 supported | Vulkan; OpenGL ES where there is no Vulkan | The guide's second target |
| macOS | Desktop | AppKit | Metal | Was "tolerated" (guide, decision 5); now a target (S-1) |
| iOS | Phone | UIKit | Metal | |
| iPadOS | Tablet | UIKit, resizable windows | Metal | Pointer, keyboard and Pencil are first-class |
| tvOS | Television | UIKit | Metal | Builds on stable Rust and runs in the simulator (S-03) |
| Android | Phone, tablet, foldable | Activity with a native surface | Vulkan; OpenGL ES fallback | |
| Android TV, Google TV, Fire TV | Television | Activity | OpenGL ES 3 class on most sticks | The weakest GPUs in the matrix |

Minimum versions follow PD-2 where it already ruled (iOS and iPadOS 17, macOS
14, Android API 26). Because the library draws its own blur, Android's live
materials do not wait for API 31 as Compose's do; what an old device may render
is decided by fidelity rules, not by API level. Meridian ruled the other floors
on 2 December 2026 (S-11): Windows 10 22H2 and Windows 11, x64 and Arm64;
Linux with glibc 2.34 or later, Wayland with `xdg-shell` or X11, and a Vulkan
1.1 or OpenGL ES 3.0 driver, else the software path; tvOS 17.

Out of scope: visionOS (PD-2: "no visionOS for now"), watches, cars, the web
(PD-3's reasoning: the web is Prismata React's), and game consoles. The
architecture does not prevent any of them.

## 2. Device class is not layout

Three independent facts describe where a view is, and components key their
form off the facts, not off the operating system's name.

| Fact | Values | Comes from |
|---|---|---|
| **Size class** | `compact`, `medium`, `expanded`, `large`: the window's inline size against core's `sm`, `md` and `lg` breakpoints, by name | The window, live. A foldable opening, an iPad window being resized and a desktop window being narrowed all change it |
| **Modality** | `touch`, `pointer`, `pen`, `keyboard`, `remote`: how the *last* input arrived | The port of core's `modality.js` |
| **Viewing distance** | `hand`, `desk`, `room` | The device class |

`DeviceClass::{Phone, Tablet, Desktop, Tv}` exists to choose *defaults*: the
motion profile (03 §5), the fidelity rules, the feedback profile (07) and the
viewing distance. It never chooses a layout. A phone unfolded to `expanded`
shows the expanded form; a desktop window dragged to phone width shows the
compact one.

**Room distance** needs larger type, spacing and targets than core's desk-scale
tokens give. That is a value, so it is core's: `export-needs.md` X-6 asks for a
published scale. Until it exists the television catalogue screens are built at
the authored scale and marked not ready for evidence.

## 3. Input

### 3.1 Events

Every host delivers the same `InputEvent`s. Pointer events carry a device kind
(mouse, touch, pen, trackpad), pressure, tilt and hover where the hardware
reports them. Key events carry a physical code, a logical key and the text an
input method produced.

### 3.2 The state machine

Hover, focus, press, drag, disabled and selected come from the port of
`state.js`, held to core's vectors. A component never tracks "is pressed"
itself.

### 3.3 Focus, and when the ring shows

Focus is one engine for keyboard, remote, game controller and switch access.

- **Order** follows reading order and is the same for Tab and for the
  accessibility tree. What floats comes after what it floats beside, and going on
  past its end closes it. Tab past the last stop is handed back to what is around
  the library.
- **Direction.** A remote moves the focus to the nearest thing in that direction,
  in the part it is in first. Parts remember what had the focus last, so
  returning to a shelf lands where the person left it. A keyboard's arrows go
  through a part that is one stop, as a menu or a radio group is (CONTRACT §16),
  and otherwise scroll, as they do on every desktop.
- **The ring** is CONTRACT §4's, and it shows only when the last input was a
  keyboard or a remote, or there was none yet. A click, a tap or a pen press never
  draws it, and neither does focus the program moves after one: a dialog opened
  with a finger has the focus and no ring (Meridian, 17 November 2026 and c80r2).
  It is a gate (09 §6).
- **The focus outlives its element.** A list row made anew, or a menu that becomes
  a sheet, has other elements. The focus is kept as a place, by a name the
  component gives or by the way to its view, and is found again after every change.
  Where the thing is gone, someone with keys is at what is next to it, and someone
  who points has no focus.
- **Focus is never trapped** except in a modal, and a modal returns focus to
  what opened it.

### 3.4 Television focus (D-9)

On a television, focus is the pointer. Two things show it:

1. the contract's focus ring, unchanged;
2. the focused element rising toward the viewer, by the proposed `focus-move`
   recipe, within the travel policy.

The second is what every television platform's users expect, and it uses no
value core has not published. It is still an appearance decision, so it was put
to Meridian as D-9 and confirmed on 2 December 2026. Since 4.0 an addition is
drawn in the baseline first (R-28, B-10): the focus treatment and `focus-move`
are drawn in plan entry U-8 (`export-needs.md` Q-7, X-4), approved, and then
published by core. Until then the room form plays the interim recipe of 03 §11.

Remote keys map to semantics, not to components: Select presses, Back pops or
dismisses, Play/Pause reaches the nearest media scope, and the Menu or Home key
is left to the system. At the root of the application, Back leaves the
application, as each platform requires.

### 3.5 Gestures

Recognisers are the library's own, so a gesture can hand its velocity to the
motion engine (03 §6): tap, double tap, long press, pan, edge pan, swipe,
pinch, rotate and hover. A finger that is down may mean several of them. The first
it does enough for has it, the innermost view first, and it means nothing else
until it is up. A swipe is a pan and its speed at the end. How far and how long
"enough" is, each system says itself: UIKit's 10 points and half a second, Android's
8 and 0.4. Where the system owns a gesture, the library asks it
and does not compete:

| Gesture | System | How the library takes part |
|---|---|---|
| Back from the leading edge | iOS, iPadOS | The view stack's own edge pan; system edges are not deferred |
| Predictive back | Android 13 and later | The platform's back callback reports progress; the view stack plays `view-push-out` against it |
| Home, app switcher, notification shade | iOS, Android | Never intercepted. Sheets and docks keep out of the system's gesture insets |
| Trackpad pinch, rotate, smart zoom, two-finger swipe | macOS, Windows precision touchpads, Wayland | Delivered as gestures with the system's own phases |
| Pencil double tap and squeeze, pen barrel button | iPadOS, Windows | Delivered as commands to the focused tool scope |

### 3.6 Scrolling

CONTRACT §9 holds: containment, a stable gutter, Prismata's scrollbar by
surface, the edge fade, and the tab-stop rule. What differs by system is the
feel at the limits, and device users notice it at once, so it is the
platform's:

| System | Deceleration | At the limit |
|---|---|---|
| iOS, iPadOS | The system's inertial curve: 0.998 of the speed kept each millisecond | Rubber-band, then a critically damped spring at 10.9 |
| macOS trackpads | The system's own events, which carry the inertia | A stiffer rubber-band, then the same spring at 12.5 |
| Android | The system's fling spline | Stretch over-scroll: a map over the drawn scroll area, and a spring at 24.657 |
| Windows, Linux | Wheel and precision-touchpad deltas as delivered | No over-scroll with a wheel; the touchpad's own inertia where the system supplies it |
| Television | Focus-driven: the list scrolls to keep the focused row inside the safe area | None |

What reaches its end stays there, by finger, trackpad and wheel alike: none of it
goes on to what is around it. Keys scroll where they mean nothing else: an arrow by
one touch target, a page by the view less its fade. No recipe moves them, because the
baseline draws none.

The curves are the platforms' constants, implemented as named physics models.
S-09 §6 has each formula, and how far it is from the system's own view: under
2 points on iOS and macOS and under 3 pixels on Android, but for one case of 4.8
points. They are behaviour, not Prismata tokens. On Linux a compositor says when
the fingers left the touchpad and sends no inertia (**reported**), so what the
library does there is open until a desktop with a touchpad is in reach.

## 4. Platform services

`prismata-platform` exposes each service as a trait method that returns a
`Result`. `Platform::capabilities()` reports what exists, so a component can
choose a form before it tries.

**In core's registers.** Since 4.0 each system Prismata Rust supports has a
register in core (`windows`, `linux`, `macos`, `ios`, `android`, `tv`). Each
has `materials` (every one `prismata` at 4.0), `components` and `technologies`
(both empty at 4.0) and twelve accessibility `roles`, all `proposed`. Each
service below is a `technologies` entry this library proposes for its system,
and each native material of §4.8 a `materials` technique. P-3 proposes them
from the evidence of S-01, S-02, S-09 and S-14, as one pull request to core
that Meridian rules (plan §13.3, ruling 2). Until a register entry is ruled,
what is built on it is labelled provisional.

### 4.1 Settings the person chose

Read at start and observed for change. These feed the theme scope (01 §5.3).

| Setting | Windows | macOS | iOS, iPadOS, tvOS | Android | Linux |
|---|---|---|---|---|---|
| Light or dark | The app theme setting | The effective appearance | The trait collection's interface style | The configuration's night mode | The portal's `color-scheme` |
| Reduced motion | "Animation effects" (`SPI_GETCLIENTAREAANIMATION`) | The workspace's reduce-motion flag | `UIAccessibility` reduce motion | The animator duration scale at zero | The portal's reduced-motion setting where present; neither desktop had it at 1.20.3 (S-09). GNOME's `enable-animations` and KDE's `AnimationDurationFactor` at 0, both read through the portal |
| Reduced transparency | "Transparency effects" | The workspace's reduce-transparency flag | `UIAccessibility` reduce transparency | None; the product's `effects` setting | None portable; the product's setting (guide) |
| Forced colours | Contrast themes: system colours, no shadow, no blur | Not a forced palette. Increase Contrast maps to `reducedTransparency` plus `--pr-outline` boundaries (O-6) | As macOS | High-contrast text, and the contrast level from 0 to 1, map as macOS (O-6) | The portal's `contrast`; "not found", as on KDE, means normal |
| Text size | The text scale factor | None system-wide; the product's setting | Dynamic Type's content size category | The configuration's font scale | GNOME's text scaling factor |
| Screen reader running | `SPI_GETSCREENREADER`. UI Automation reports clients with no screen reader running (S-09) | VoiceOver | VoiceOver, Switch Control | TalkBack, Switch Access | The AT-SPI bus's status |
| Locale, calendar, first weekday, 12 or 24 hours, direction | The user's locale settings on each system, passed to ICU4X | | | | |
| Power saving, thermal state | Energy saver status | Low Power Mode, thermal state | Low Power Mode, thermal state | Power-save mode, thermal status | The portal's power-profile monitor |
| Refresh rate | The monitor's | The screen's maximum | The display link's range | The display's rate | The compositor's presentation feedback |
| Accent colour | The system accent | The control accent | The tint | Dynamic colour | The portal's `accent-color` |

S-09 asked for each of these on a running system. **On any notice the library reads
every setting again and compares**: iOS sends two of its notices before the new value
can be read, and Windows sends one for a setting that did not change.

Three rules on these:

- **The accent colour is an input a product may opt in to**, as a seed for
  `Palette::generate`. It never replaces a named palette by default, and it
  never touches a status colour (the Independent Status Rule).
- **Text size scales type and the layouts that hold it**, up to the platform's
  largest accessibility size, with no clipped label and no target under the
  minimum (programme §2, "greater"). Compact density never reduces reading
  size.
- **O-6 is a question, not a decision.** The mapping of Increase Contrast and
  high-contrast text above is this design's proposal, carried to P-1.

### 4.2 The window and the screen

| Facility | What the library does with it | Systems |
|---|---|---|
| Safe-area and system-bar insets, cut-outs, rounded corners | `SafeArea` layout; docks and sheets inset themselves; Plastic runs edge to edge beneath | iOS, iPadOS, tvOS, Android |
| Software keyboard inset and its animation | Content follows the keyboard's own curve (`keyboard-track`, 03 §11) | iOS, iPadOS, Android |
| Title bar | `WindowChrome`: content extends into the title bar; the system's own window buttons stay where the system puts them (traffic lights on macOS; caption buttons, with snap layouts, on Windows 11; client-side decorations or the server's on Linux) | Desktop |
| Drag and resize regions | Declared by the chrome, hit-tested by the system | Desktop |
| Window activation | Plastic's inactive state (02 §7.3) | Desktop |
| System backdrop | The bounded uses of 02 §7 | Windows 11, macOS, Wayland |
| Native materials | Rendering a Prismata material on the `Native` path (02 §11) | Apple systems 26 and later, macOS, Windows 11, Wayland |
| Multiple windows | `Window` views; a document, an inspector and a settings window are separate windows where the platform expects it | Desktop, iPadOS |
| Scale factor | Per monitor, fractional, changing while the window moves | All |
| Fold and posture | A fold is a layout boundary; a `SplitView` puts its divider on it | Android foldables |
| Orientation | Layout by size class; no component assumes portrait | Phone, tablet |
| Full screen, picture in picture | `prismata-media` | All that have it |
| Display sleep | Held off while media plays | All |

### 4.3 Sensors

| Sensor | Use | Systems | Rule |
|---|---|---|---|
| Device attitude | The direction of the specular highlight on the `full` tier (02 §6) | iOS, iPadOS, Android | Sampled only while a motion is in flight. Never recorded, never left running. Off under reduced motion and power saving |

No other sensor is read. The library never asks for a permission on its own; a
component that needs one (a camera for a scanner a product builds) receives the
product's result.

### 4.4 Feedback

Haptics and system sounds: 07.

### 4.5 Interactions the system owns

Where the operating system provides the whole interaction, the component is a
Prismata trigger and a typed result, and the system draws the rest. Users know
these surfaces, they carry the system's privacy guarantees, and imitating them
would be worse on every count.

The library opens a panel and handles a refusal. It does not ask first whether the
panel exists, because Android answers "nobody" until the manifest declares the question
(S-09 §3). The trigger shows that it is working until the panel appears.

| Component or behaviour | Windows | macOS | iOS, iPadOS | Android | Linux |
|---|---|---|---|---|---|
| Open and save files, choose a folder (`file-input`, `upload`, `dropzone`) | The common item dialog | Open and save panels | The document picker | The storage access framework | The file-chooser portal |
| Choose photos and video | The file dialog | The photo picker | The photo picker | The photo picker | The file-chooser portal |
| Share | The share contract | The sharing picker | The activity view | The share sheet | The open-URI portal, else copy |
| Print | The print dialog | The print panel | The print interaction controller | The print framework | The print portal |
| System notifications | Toast notifications | User notifications | User notifications | Notification channels | The notification portal |
| Menu bar (`menubar`) | Drawn in the window | **The system's global menu bar**, built from the same menu model | The iPad's hardware-keyboard menu | Not shown | Drawn in the window |
| Status item, tray | The notification area | A status item | — | — | Status notifier, where the desktop has one |
| App badge and progress | Taskbar overlay and progress | Dock tile | Icon badge | Notification dot | The launcher API, where present |
| Home-screen and launcher shortcuts | Jump list | Dock menu | Quick actions | App shortcuts | Desktop-file actions |
| Biometric confirmation | Windows Hello | Local authentication | Face ID, Touch ID | The biometric prompt | `Unsupported` |
| Passwords, passkeys, one-time codes | Field content types, and the platform's credential interface | | | | Content types only |
| Payment (`payment-method`) | — | Apple Pay | Apple Pay | The device's wallet interface, as an optional adapter | — |
| Text edit menu, spell check, autocorrect, dictation, handwriting | The system's text services, through the input-method bridge (08 §4) | | | | |
| Clipboard, drag and drop between applications | The system pasteboard and drag sessions, with typed payloads | | | | |
| Open a URL, a mail or a map | The system's opener | | | | |

`payment-method` keeps the old plan's rule: it styles a field and hands off to
the system's sheet; the library never collects or stores card data.

### 4.6 Media

| Need | Windows | Apple | Android | Linux |
|---|---|---|---|---|
| Decode and play video and audio | Media Foundation | AVFoundation | Media3 | A player the application supplies (N-3) |
| Lock-screen and system transport, remote commands | System media transport controls | Now Playing and remote commands | A media session | MPRIS |
| Picture in picture | A compact overlay window | The picture-in-picture controller | Activity picture in picture | — |
| Send to another device | — | The route picker | The media router, optional adapter | — |
| Decode images, including formats the system knows and a bundled decoder does not | The imaging component | Image I/O | The image decoder | Bundled decoders |

Video frames reach the scene as an external texture, so a Frost transport
floating over a film diffuses the film itself. This is the device-native form of
`video-player`.

### 4.7 Lifecycle

| Event | The library's response |
|---|---|
| Suspend, background, window occluded | Motions are completed at their targets, indicators stop, the display link stops, the audio stream closes |
| Resume | Settings are re-read; a lost surface is recreated (09 §3) |
| Memory warning or trim | Caches are emptied (02 §8) |
| State restoration | Navigation paths, scroll positions and sheet detents are serialisable on request; the application chooses where they are stored |

### 4.8 Native materials (ruled 2 December 2026)

The platform's own materials, used to render a Prismata material on the
`Native` path of 02 §11. Each binding is **reported** from the vendor's
documentation and confirmed by spikes S-09 and S-14. A material's vendor name
appears in code and in S-14's evidence only, never as a description of
Prismata's materials (ruling N-1, 21 December 2026). A binding is used only
once the system's register records it as a ruled technique (B-9). A system or version
without one answers `Unsupported`, and the surface takes the Prismata path.

| System | Facility | Prismata material it may render |
|---|---|---|
| iOS, iPadOS, tvOS 26 and later | The system's glass material: SwiftUI's glass effect, UIKit's glass visual effect, with tint and the regular and clear variants | Frost, Resin |
| macOS 26 and later | The system's glass material, through AppKit's glass effect view | Frost, Resin |
| macOS before 26 | `NSVisualEffectView` materials (menu, popover, sidebar, window background) | Plastic (02 §7.1), Frost |
| Windows 11 | The system's window backdrop and its translucent in-window material, through the system-backdrop controllers and their tint and luminosity parameters | Plastic (02 §7.1), Frost |
| Android | None that renders an application's own surface; dynamic colour as a tint input only | Plastic's tint (02 §7.1) |
| Linux | A Wayland compositor's blur behind a surface (02 §7.2) | Frost, outside the window only |

On Apple's systems S-14 measured all of these and proposes one use: the thin blur
under Prismata's paint, for Frost and Resin over content the application cannot read
(02 §11.1). Text on Resin there needs a Haze or label fill beneath it in dark, and
muted text in light.

`Capabilities` reports which materials have a native facility, the system's
major version, and whether the register records a ruled technique for it
(02 §11.3).

## 5. The shape of the trait

```rust
pub trait Platform {
    fn capabilities(&self) -> Capabilities;
    fn settings(&self) -> &dyn Settings;                 // §4.1, observable
    fn haptics(&self) -> &dyn Haptics;                   // 07 §3
    fn menus(&self) -> &dyn SystemMenus;                 // §4.5: a menu bar outside the windows
    fn open(&self, panel: Panel, answer: Answer);        // §4.5: every panel the system draws
    // to come, each with the entry that builds it:
    // The keyboard is a bridge of its own for each window: 08 §4, F-11.
    fn media(&self) -> &dyn MediaServices;               // §4.6
    fn window(&self, id: WindowId) -> &dyn WindowServices; // §4.2, F-12
    fn sensors(&self) -> &dyn Sensors;                   // §4.3, F-07
    fn materials(&self) -> &dyn NativeMaterials;         // §4.8, F-06
}
```

- **One way to open a panel.** Files, photos, sharing, printing, leave to notify and
  confirming the person are all a `Panel`, tried and answered once with an `Outcome` or
  a `Refusal`. S-09 found that they behave alike: each may take seconds, be cancelled,
  or be refused, and none can be trusted to say beforehand whether it exists.
  Sharing takes the place that was pressed, because a Mac and an iPad open it beside that.
- **A file is a `Document`, and has no path on Android.** `open_file` and `list` work for a
  path and for an address, so an application is written once. To share files of its own on
  Android, an application declares the library's `Lender`, which lends one file to one
  application and nothing else.
- **A setting the system lacks is `None`**, and never "off". `SystemSettings::over` puts what
  the person asked for on top of the product's preferences, and can only take movement or
  transparency away.
- **`Watcher` tells a change from a notice** by reading everything again.
- **`NullPlatform`** implements every method with fixed, scriptable answers.
  Every component test runs against it, so no test needs a device to check
  that a `Select` becomes a sheet when the size class is compact and the
  modality is touch.
- **Backends call the system directly**, through the binding crates of 01 §7.
  No backend shells out, links a web view or bundles a second UI toolkit.
- **Linux comes home by a call.** Its portals answer on D-Bus in their own time, and Linux
  has no main thread that every toolkit shares. So the application gives `LinuxPlatform` a
  `wake`, and its loop then calls `deliver`.
- **Android's JVM side** is a small Java library in the published AAR, called from Kotlin
  as easily, and in Java so that an application takes on no Kotlin runtime with it. It
  holds only what must be a JVM class: the input connection, the accessibility
  node provider, activity-result launchers and the biometric prompt.

## 6. What an application developer does per system

`cargo prismata new` writes a project that builds for every system from one
crate, with a thin native wrapper where the system requires one:

| System | What the template contains |
|---|---|
| Windows, Linux, macOS | A `main.rs`; an application manifest and icon; packaging left to the team's existing tool |
| iOS, iPadOS, tvOS | An Xcode project with one Swift file that hosts `PrismataView`, the Rust static library, and the asset catalogue |
| Android, Android TV | A Gradle project with one activity, the library's AAR and the Rust shared library |

`cargo prismata doctor` checks that each target's toolchain, SDK and signing
set-up are present and says what is missing in one line each.
