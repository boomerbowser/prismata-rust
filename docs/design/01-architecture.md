# 01 · Architecture

> **Revised against core 4.0.0 (21 December 2026).** Generated data now comes
> from 4.0's files, the component model and `states.json` included; the
> adapter (B-13) carries the reading until core publishes a typed Rust export
> (X-1). Only what 4.0 made wrong was changed.

## 1. Principles

1. **Core draws nothing.** Tokens, recipes and arithmetic are usable with no
   window, GPU, clock or allocator beyond `alloc`.
2. **One implementation of each material and each motion.** Components wear
   them; none paints its own (R-28).
3. **The host supplies three things**: a surface, input and platform services.
   Everything else is the library's.
4. **Maintained primitives below the components.** The library writes
   components and a material compositor. It does not write a windowing layer, a
   GPU abstraction, a text shaper, a layout algorithm or an accessibility
   protocol.
5. **No value is typed in.** Generated Rust carries core's values; a literal
   colour, length, duration, frequency or amplitude in library source fails the
   lint.
6. **Every boundary is fallible and none panics** (09).

## 2. The workspace

One Cargo workspace, `prismata-rust`. Crates are published together at one
version. An application depends on `prismata` and turns on features.

### 2.1 Layer 0: data and arithmetic

| Crate | Holds | Notes |
|---|---|---|
| **`prismata-core`** | Generated tokens (typed, not strings); the eight palettes and both modes; surface recipes and the stacking rules; motion recipes with their tracks, parts and timing; the component model and the state families (`states.json`); the catalogue; sound and haptic recipes once core publishes them; the resolver (preferences normalisation, elevation-scaled shadows, composites, scaled durations); the palette generator and contrast checks; the interaction state machine; spring mathematics; the fidelity and motion-tier resolvers; the device-class model | `#![no_std]` with `alloc`. `#![forbid(unsafe_code)]`. No dependency that draws, opens a file or reads a clock. Optional `serde` feature |

This is requirement 6. It exists for the reason `@prismata/core` exists: so that
anything can render Prismata correctly from it with no renderer attached. A game
engine, an embedded display, a command-line tool that exports a theme, or a
team's own toolkit can depend on this crate alone.

It is **generated and ported, never authored**. Values come from core's JSON
through `prismata-codegen` (§9). Logic that exists only in core's JavaScript
(`prismata.js`, `preferences.js`, `palette.js`, `state.js`, `spring.js`,
`fidelity.js`, `presets.js`, `modality.js`) is ported and held to conformance vectors core generates
(programme observation O-3; `export-needs.md` X-2). Until core publishes them,
this repository generates the vectors itself, from the JavaScript in the pinned
package (`crates/prismata-core/vectors/`). A port that disagrees with a vector
fails the build.

### 2.2 Layer 1: engines

| Crate | Holds | Depends on |
|---|---|---|
| **`prismata-motion`** | The animation engine (03): springs in closed form, tracks, timelines, gesture drive, presence, layout and shared-element motion, tiers and budgets | `prismata-core` |
| **`prismata-scene`** | The paint model: a display list in strata, with material surfaces as first-class nodes. No GPU types | `prismata-core` |
| **`prismata-text`** | Shaping, bidirectional layout, line breaking, editing and selection, over a maintained text stack; Manrope bundled; system fonts through the platform | `prismata-core` |
| **`prismata-render`** | The reference renderer on wgpu: content rasterisation delegated to a maintained 2D renderer, and Prismata's own material compositor and WGSL optical layer (02). Feature `software` adds the CPU path | `prismata-scene`, `prismata-text` |
| **`prismata-a11y`** | The element tree expressed as AccessKit nodes; the announcement policy | `prismata-core` |

`prismata-motion` has no renderer and no tree. An application on any toolkit can
drive its own widgets with Prismata's recipes and tiers.

### 2.3 Layer 2: components

| Crate | Holds | Optional |
|---|---|---|
| **`prismata-ui`** | The view model and element tree (§5–§6); layout; the focus engine; input routing and gesture recognisers; scroll physics; overlays; virtualisation; forms; the components of catalogue categories layout, navigation, actions, inputs, data display, feedback, overlays, typography and utility | no |
| `prismata-charts` | Category charts (24 entries) | feature `charts` |
| `prismata-media` | Category media, over the platform's playback engines | feature `media` |
| `prismata-commerce` | Category commerce | feature `commerce` |
| `prismata-editor` | `rich-text-surface` and its Markdown and document variants | feature `editor` |
| `prismata-blocks` | Screens and blocks (06) | feature `blocks` |

The split follows React's (`@prismata/react`, `/blocks`, `/editor`) and keeps
compile time and binary size proportional to what an application uses.

### 2.4 Layer 3: the platform

| Crate | Holds |
|---|---|
| **`prismata-platform`** | The service traits of 04 §4 and one backend per operating system, selected by `cfg`: Apple (iOS, iPadOS, tvOS, macOS), Android, Windows, Linux, and `null` for tests and unsupported systems |
| `prismata-sound` | The optional sound engine (07). Feature `sound` |

### 2.5 Layer 4: hosts

| Crate | Tier | What it is |
|---|---|---|
| **`prismata-shell`** | 1 | The standalone application shell: event loop, windows, lifecycle, multi-window. On a maintained windowing crate on the desktop; on phones and tablets, a scene or an activity around `prismata-embed`'s view (S-02) |
| **`prismata-embed`** | 1 | A Prismata view for a native host. A C ABI, a Swift package (`PrismataView` for UIKit, AppKit and SwiftUI), an Android library (`PrismataView` for views and Compose), and a Win32 and WinUI wrapper |
| `prismata-bevy`, `prismata-egui`, `prismata-iced` | 2 | Render-to-texture islands, each feature-gated in its own crate so their dependencies never reach other users |

### 2.6 The facade and the tools

| Crate | What it is |
|---|---|
| **`prismata`** | Re-exports the above behind features. `default = ["shell"]`. The crate name ruled in PD-8 |
| `prismata-codegen` | Reads `@prismata/core`'s published files and writes the generated Rust. Run by maintainers and by CI's freshness check, never by a consumer's build |
| `prismata-testkit` | A virtual clock, simulated input, golden-image and accessibility-tree snapshot helpers, for the library's tests and for applications' own |
| `prismata-catalogue` | The catalogue application: a screen for every component in every form, on every device class |
| `cargo-prismata` | `new` (project templates per host), `doctor` (checks the toolchain for each target), `catalogue` (runs the catalogue application on a device) |

### 2.7 The graph

```mermaid
graph TD
  core[prismata-core<br/>no_std, no unsafe]
  motion[prismata-motion] --> core
  scene[prismata-scene] --> core
  text[prismata-text] --> core
  a11y[prismata-a11y] --> core
  render[prismata-render] --> scene
  render --> text
  platform[prismata-platform] --> core
  ui[prismata-ui] --> motion
  ui --> scene
  ui --> text
  ui --> a11y
  ui --> platform
  sound[prismata-sound] --> platform
  ui -. feature sound .-> sound
  charts[charts · media · commerce · editor · blocks] --> ui
  shell[prismata-shell] --> ui
  shell --> render
  embed[prismata-embed] --> ui
  embed --> render
  islands[bevy · egui · iced islands] --> ui
  islands --> render
  facade[prismata] --> shell
  facade --> embed
  facade --> charts
```

`prismata-ui` does not depend on `prismata-render`. Components paint into a
`Scene`, and a host pairs the tree with a renderer. A product with its own
renderer can implement `SceneRenderer` and still pass every gate that does not
photograph pixels.

## 3. Naming

- The library is **Prismata Rust**. The crate an application adds is
  **`prismata`**.
- Types take no prefix: `prismata::Button`, as `std` types take none. The web's
  `pr-` prefix exists because CSS has one global namespace, and Rust does not.
- A component's type is its name in core's component model, in upper camel
  case: `date-picker` is `DatePicker`. `disposition.md` lists all 284.
- Materials are `Material::{Plastic, Frost, Resin, Haze, Stone}`, and the five
  overlays `Overlay::{Glimmer, Reverie, Oasis, Aura, Sky}` (Mirage is the
  family's name, R-61). Surfaces are `Surface::{Control, Field, Dock, …}`, one
  variant per record (25 in 4.0), generated.
- Motion recipes are `Recipe::{Press, Hover, MenuIn, …}`, generated from
  `motion-recipes.json`. A recipe that is not in core has no variant, so it
  cannot be played.

## 4. The host contract

### 4.1 What a host provides

```rust
/// Everything Prismata asks of where it runs.
pub trait Host {
    /// A drawable for this frame, and its size, scale factor and colour space.
    fn surface(&mut self) -> Result<SurfaceFrame<'_>, SurfaceError>;
    /// Ask for a frame. Called only when something will change (02 §8).
    fn request_frame(&self, at: FrameTime);
    /// The platform backend: settings, input method, haptics, pickers…
    fn platform(&self) -> &dyn Platform;
    /// Where the accessibility tree goes: what `Root::read` gives (08 §2).
    fn accessibility(&mut self) -> &mut dyn AccessibilitySink;
    /// What is behind this surface, if anything is readable.
    fn backdrop(&self) -> BackdropSource;
    /// Run a future to completion on the UI thread's executor.
    fn spawner(&self) -> &dyn LocalSpawner;
}

pub enum BackdropSource {
    /// Prismata draws the ground itself (Plastic).
    Own,
    /// The system composites something behind the window (02 §7).
    System(SystemBackdrop),
    /// A tier-2 host handed over a texture of what it drew.
    Texture(BackdropTexture),
    /// Nothing is readable: materials take their `noBackdropFilter` branch
    /// at the island's edge.
    Unreadable,
}
```

A host pushes input in as `InputEvent`s (04 §3) and calls `App::frame`. That is
the whole contract. It is small on purpose: a new host is a few hundred lines,
and the conformance suite in `prismata-testkit` tells its author whether it is
correct.

### 4.2 Tier 1: `prismata-shell` and `prismata-embed`

`prismata-shell` is for an application written in Rust from `main`. It creates
windows, runs the event loop, and wires the platform backend.

`prismata-embed` is for an application that already exists. The host
application creates a native view and gives it to Prismata:

| Host application | What it places | What Prismata does with it |
|---|---|---|
| SwiftUI, UIKit | `PrismataView` (`UIViewRepresentable` over a `UIView` with a Metal layer) | Draws into the layer, adopts `UITextInput`, attaches the accessibility adapter |
| AppKit | `PrismataView` (`NSView`) | The same, with `NSTextInputClient` |
| Jetpack Compose, Android views | `PrismataView` (`AndroidView` over a `SurfaceView`) | Draws into the surface, supplies an `InputConnection` and an accessibility node provider through a small Kotlin shim shipped in the library's AAR |
| WinUI, Win32 | A child `HWND` or a `SwapChainPanel` | Draws into the swap chain, registers with Text Services, attaches the UI Automation adapter. **Unknown** until S-01 has embedded the test screen in a WinUI host |
| GTK, Qt | A native child surface | Draws into it, uses the toolkit's input-method context. How the accessibility tree joins the host toolkit's own is **unknown**; S-01 tries it in a GTK host, and H-3 ships only what passes |

The embedding API is a C ABI with a handful of functions (create, resize, input,
frame, destroy) and one callback table. The Swift and Kotlin wrappers hide it.
State crosses the boundary as the application's own messages, serialised by the
application; the library does not impose a bridge format.

### 4.3 Tier 2: islands

An island renders the tree to a texture the host engine composites. Its limits
are part of its type:

```rust
/// A tier-2 host states what it can do. Missing capability is visible in code.
pub struct IslandCapabilities {
    pub backdrop: IslandBackdrop,        // Texture | Unreadable
    pub accessibility: IslandA11y,       // Grafted | None
    pub text_input: IslandTextInput,     // Forwarded | None
}
```

An island built with `IslandA11y::None` compiles only with the feature
`unaccessible-island` turned on, and the catalogue application refuses to list
it as a supported host. An inaccessible surface is allowed for a game's
overlay; it is never allowed by accident.

### 4.4 Tier 3: data only

`prismata-core` and `prismata-motion`, with `serde`, are the whole of tier 3.
The crate documentation shows the resolver feeding colours and springs to a
foreign toolkit. No gate covers what that toolkit then draws.

## 5. The view model

Requirement 1 also means the library must not dictate how an application holds
its state. Rust has three living styles: a message loop (Elm, iced), reactive
signals (Leptos, Floem), and state passed to closures (Xilem, SwiftUI). The
library takes the third as its base, because it needs no runtime of its own,
and offers the other two as thin adapters over it.

### 5.1 The base: views are values, state is yours

```rust
use prismata::prelude::*;

struct Inbox { messages: Vec<Message>, selected: Option<MessageId> }

fn inbox(state: &mut Inbox) -> impl View<Inbox> {
    Screen::new("Inbox")
        .toolbar(Button::primary("Compose").on_press(|s: &mut Inbox| s.compose()))
        .content(
            // Called for the rows in view, with the state as it is then.
            List::new(state.messages.len(), |s: &Inbox, i| {
                let m = &s.messages[i];
                let id = m.id;
                ListRow::new(&m.subject)
                    .supporting(&m.sender)
                    .selected(s.selected == Some(id))
                    .on_press(move |s: &mut Inbox| s.selected = Some(id))
                    .swipe_actions(|a| a.trailing(Action::danger("Delete", move |s: &mut Inbox| s.delete(id))))
            })
            .key(|s: &Inbox, i| s.messages[i].id)
            .on_refresh(|s: &mut Inbox| s.reload()),
        )
}

fn main() -> prismata::Result<()> {
    App::new(Inbox::load()?).theme(Theme::default()).run(inbox)
}
```

A view is a cheap description rebuilt when state changes. The library diffs it
against the retained element tree (§6) and changes only what differs. Callbacks
receive the application's state, typed, with no boxing of messages and no
global store. On a phone this list scrolls with the platform's physics, pulls to
refresh and swipes to delete; in a desktop window the same code shows a
selectable list with a context menu holding "Delete" (05 §2).

```rust
/// Implemented by every component. Applications compose views; they rarely
/// implement this.
pub trait View<S: 'static>: 'static {
    type Memo: 'static;
    fn build(&self, state: &S, cx: &mut BuildCx<'_>) -> (ElementId, Self::Memo);
    /// Returns the element: another one where the view had to be replaced.
    fn rebuild(&self, prev: &Self, state: &S, memo: &mut Self::Memo,
               cx: &mut BuildCx<'_>, element: ElementId) -> ElementId;
    fn teardown(&self, memo: &mut Self::Memo,
                cx: &mut BuildCx<'_>, element: ElementId);
    fn event(&self, memo: &mut Self::Memo, path: &[ViewId],
             event: ViewEvent, state: &mut S) -> EventOutcome;
}
```

Every component returns a type-erased `AnyView<S>` at its own boundary, and the
retained tree is not generic at all. Without that a screen is one nested type: at 48
components deep its release build took 2.6 times as long, and at 96 it did not compile
(S-08 §3). On a wide, shallow screen erasure saves no time and adds about a tenth to
the size.

The state is handed to `build` and `rebuild` because a list learns which rows are in
view after it is described. One changed row of 10,000 then costs 3 microseconds,
whichever style the application uses (S-08 §4). S-08 settled this shape.

### 5.2 The adapters

| Style | API | How it sits on the base |
|---|---|---|
| Messages | `Button::new("Save").on_press_msg(Msg::Save)`, `App::elm(init, update, view)` | A message is a closure that calls `update` |
| Signals | `Text::bind(signal)`, feature `signals` | A bound property updates its element directly and skips the rebuild |
| Retained | `ElementHandle<T>` with setters | The element tree itself, for hosts and for bindings to other languages |

### 5.3 Theme scope

`Theme` carries the axes `PrismataProvider` carries on `main`: palette (named
or generated), mode, density, radius, atmosphere intensity and style, Frost
tint, elevation, font, effects, fidelity, motion speed and reduced motion, plus
the two this library adds: `motion_tier` (03) and `feedback` (07). Scopes nest
with `themed(Local { density, ..}, child)`. Reading is per axis, inside
`reads(|state, theme| ..)` (`theme.palette()`, `theme.density()`), so a view that reads
the density is not described again when the mode changes. A change of theme does not
describe the application's state again at all. The system's settings feed the scope
through the platform backend (04 §4.1). They go on top of the product's choices in every
part, and can only take movement and transparency away.

## 6. The element tree and the frame

The retained tree is what persists. Each element owns its layout node, its
interaction state (from core's state machine), its motion values, its
accessibility node and its paint.

An element also knows what about it has changed (`Change`: its layout, its paint, or what
assistive technology reads), and whether anything under it has. So each stage below visits
the changed parts of the tree and no others. Its name carries a generation: the name of an
element that is gone finds nothing, even once its place is used again.

```
input ─► route ─► state ─► rebuild views ─► diff elements
                                               │
            ┌──────────────────────────────────┘
            ▼
         layout (incremental) ─► motion tick ─► paint to Scene
                                                   │
                           accessibility update ◄──┤
                                                   ▼
                                     composite (renderer) ─► present
```

- **Input is handled before anything animates.** A press changes state in the
  frame it arrives, whatever is in flight (CONTRACT §4).
- **Motion never rebuilds views.** It writes animated properties on elements
  and marks paint dirty. This is React's "zero re-renders" rule.
- **Layout runs only for dirty subtrees**, and a motion that does not change
  layout does not run it.
- **A long list has the rows in view and no others.** Where it is scrolled to is kept as a
  row and a distance from it, never as a distance from the top. So what is in view stays
  where it is while rows above it turn out taller than was thought, arrive or leave.
- **How a component takes width is core's to say** (CONTRACT §10). A component hands its
  `sizing` from the model to its group, and adds no width of its own. Core's minimums and
  maximums give way to what a component holds, because nothing is clipped, and a minimum
  gives way to a place that is narrower still.
- **Input says when it happened, and nothing reads a clock.** What scrolls by itself is a
  formula of that time, so a late frame lands where it should. A finger that rests costs no
  frames: the host is told when to look again.
- **No frame is drawn at rest.** When no input is pending, no motion is in
  flight and no indicator is reporting pending work, the library asks for no
  frame, and the GPU does nothing. The idle gate (09 §6) measures this.

## 7. The maintained primitives

CONTRACT §3 says to wrap a maintained primitive and not rebuild behaviour to get
a surface. Below the component layer the library wraps, and never writes, the
following. Candidates are named; versions and licences are read on the day by
plan entry F-00, as the old plan did, and every candidate is replaceable behind
the crate that wraps it.

| Need | Candidate | Wrapped in | What is known |
|---|---|---|---|
| Windows, event loop | winit 0.31 | `prismata-shell` | Desktop only. iOS 27 stops an application built on it, and on Android it passes no composed text (S-02). Not relied on in `prismata-embed` |
| GPU | wgpu | `prismata-render` | Direct3D 12 and Vulkan: **stated** (guide). Metal, and OpenGL ES where nothing else exists: **reported**; confirmed on devices by S-03 and S-04 |
| Content rasterisation (paths, glyphs, images) | Vello's GPU and hybrid renderers; Skia through `skia-safe` | `prismata-render::content` | Chosen by spike S-05 on five measured criteria (02 §4). Vello's blur is not needed: the compositor owns blur |
| Layout | Taffy (flexbox, grid, block) | `prismata-ui::layout` | Maintained by the Dioxus project |
| Text shaping, bidi, editing | Parley with Fontique | `prismata-text` | Text and AccessKit text properties: **stated** (H-02). Bidirectional editing: **unknown** (H-02), S-01 |
| Accessibility protocol | AccessKit | `prismata-a11y`, hosts | UI Automation, AT-SPI, macOS: **stated**. Android and iOS: **stated** (S-02) |
| Internationalisation | ICU4X: calendars, dates, numbers, plurals, collation, segmentation | `prismata-ui::intl` | Replaces `@internationalized/date` and `/number`; behaviour is checked against them (old plan, H-14) |
| Apple APIs | the `objc2` crate family | `prismata-platform::apple` | Generated bindings to UIKit, AppKit, Core Haptics and the rest |
| Android APIs | `jni`, `ndk`, plus the library's Java shim | `prismata-platform::android` | The shim exists because several APIs must be subclassed in the JVM |
| Windows APIs | the `windows` crate | `prismata-platform::windows` | Win32 and WinRT |
| Linux desktop | `zbus`, on which the portals are called directly, and Wayland protocol crates | `prismata-platform::linux` | Portal settings include colour scheme, accent colour, contrast and, newly, reduced motion (**reported**) |
| Audio output | cpal, or the platform's own audio session | `prismata-sound` | S-10 |
| Charts geometry | kurbo for paths; scales and layouts ported from the algorithms React uses | `prismata-charts` | The d3 modules React depends on are small, published algorithms |
| QR codes, syntax highlighting, Markdown | `qrcode`, `syntect` or tree-sitter, `pulldown-cmark` | their components | F-00 audits each |
| Video and audio playback | AVFoundation, Media3, Media Foundation; on Linux, a player the application supplies | `prismata-media` | The platform's engine, never a bundled codec. GStreamer is LGPL, so Q-3 rules it out (N-3) |

Two things the library **does** write, and why:

- **The components.** No maintained set of Rust components exists that runs on
  all four device classes with an accessibility tree. This is S-4.
- **The material compositor.** No maintained renderer draws a surface that
  blurs, saturates and lenses what is beneath it by Prismata's recipes. This is
  N-1.

## 8. Threads and async

- The element tree lives on the **UI thread**, which is the platform's main
  thread, because the operating system's UI APIs require it. Tree types are
  `!Send`, so the compiler refuses a cross-thread touch.
- Rendering may run on a **render thread** where the platform allows; the
  `Scene` it receives is an immutable snapshot.
- Background work reaches the UI through `Proxy<S>`, which is `Send + Clone`:
  `proxy.update(|s| s.messages = loaded)`.
- The library depends on **no async runtime**. A host supplies a
  `LocalSpawner`; `prismata-shell` ships a small one tied to the event loop, and
  an application may hand in Tokio or smol instead. Forms' `async` submission,
  image decoding and media loading are plain futures.
- Audio synthesis runs on the audio callback thread with no locks and no
  allocation (07 §5).

## 9. Generated code

`prismata-codegen` reads the files `@prismata/core` publishes, from the npm
tarball pinned by version and integrity, and writes Rust into
`prismata-core/src/generated/`. The generated files are committed, carry a
banner naming core's version and integrity, and are never edited. CI regenerates
them and fails on any difference, which is how a stale token is caught (R-12).

| Core file | Generated Rust |
|---|---|
| `tokens/prismata.tokens.json` | `Token` constants with real types: `Color`, `ColorA`, `Length`, `Ms`, `Shadow` (the DTCG `shadow` type, for the elevation levels). Not the strings the Swift and Kotlin exports carry (O-2). Seed-shaped data the file carries is listed, not dropped |
| `tokens/prismata.json` | `Palette`, `Mode` and the role tables, and the whole file as a static tree the resolver reads (`data`) |
| `tokens/surfaces.json` | The surfaces and the stacking rules (`allowed`, `conditional`, `never`, `framing`) |
| `tokens/surface-recipes.json` | The web's register entry for each surface, read through the adapter (B-13) for its structure, fallback and variant branches, and `fidelity.baseline.bend` |
| `tokens/motion-recipes.json` | `Recipe`, each with its spring, keyframes, material tracks, part-way frame, parts, timing intention, signature, material and reduced-motion note; the timing rules T-1 to T-5 come from the DTCG file |
| `tokens/components/` | The component model: each entry's role, parts, patterns, layout, the family of each state, motion and availability per system (plan entry U-6) |
| `tokens/states.json` | The ten state families, the family of every catalogue state, the control recipes and the resolved layers per palette and mode (U-6) |
| `tokens/catalogue.json` | `CatalogueEntry` records, used by the catalogue application and the status record |
| `assets/shaders/manifest.json` | The uniform block, in declared order, and the `degradesTo` table |
| `assets/icons/` | The icon set as path data, addressed by name |
| conformance vectors (X-2) | Test fixtures |

The preferred route is that core's own `tools/build-tokens.cjs` emits
`exports/prismata-tokens.rs` (the guide's open decision 3), and
`prismata-codegen` shrinks to the parts core does not export. 4.0 publishes no
Rust export, so B-13's adapter stands: the generator reads the JSON, resolving
values from the token files and never from the CSS text, and is retired when
X-1 lands.

## 10. Errors

- Every fallible public function returns `prismata::Result<T>`. `Error` is a
  `#[non_exhaustive]` enum with one variant per failure class (`Surface`,
  `Platform`, `Resource`, `Unsupported`, `Input`), each carrying a source.
- **`Unsupported` is ordinary.** A platform service that does not exist on this
  device (haptics on a desktop, a share sheet on a television) returns
  `Err(Unsupported)` or, for fire-and-forget feedback, does nothing. It never
  panics and never logs at error level.
- Constructors that take data validate it once and return a type that cannot
  be invalid afterwards (`Palette::generate(seed)?`, `Detents::new([…])?`).

## 11. Versions and stability

- **Edition 2024.** The minimum supported Rust version is stable minus two
  releases, set by spike S-06 and raised only in a minor release.
- **Semantic versioning, checked.** `cargo-semver-checks` runs on every pull
  request. Before 1.0 the crates are `0.x` and say so.
- **Licence:** `MIT OR Apache-2.0` (D-5, confirmed 2 December 2026). Every dependency is
  permissive; `cargo-deny` fails the build on a copyleft, paid or unknown
  licence, and on a git or forked dependency that is not under upstream review
  (Q-5).
- **Unsafe code** is forbidden in `prismata-core`, `-motion`, `-scene`,
  `-a11y` and `-ui`. It is allowed, each block documented with its invariant, in
  `-render` (GPU surface creation), `-platform` (foreign calls), `-embed` (the C
  ABI) and `-sound` (the audio callback), and those crates run under Miri and
  sanitizers where the tools reach (09 §4).

## 12. Decision records

| ADR | Decision | Alternatives weighed | Consequence |
|---|---|---|---|
| 001 | A hosted library that owns its components | One toolkit; an adapter per toolkit (00 §3) | A larger foundation; one implementation of everything above it |
| 002 | Closures over application state as the base view model | Messages; signals; immediate mode | No runtime imposed; the other styles are adapters. S-08: the three build and run alike, and components are erased so that deep screens compile |
| 003 | A scene of strata, with content rasterisation delegated and the material compositor owned | Extending one 2D renderer; drawing everything ourselves | The backdrop is always readable; the 2D renderer stays replaceable |
| 004 | Blend in encoded sRGB | Linear-light blending | Ruled for every platform (B-6, 4 December 2026): the baseline is drawn that way (02 §5) |
| 005 | Springs evaluated in closed form | Numerical integration | Frame-rate independent at 60, 90 and 120 Hz; matches `spring.js` exactly |
| 006 | Tiers select channels and never alter springs | A separate recipe set per tier | Signatures survive on every device; one recipe file |
| 007 | Platform services as fallible traits with a `null` backend | Direct calls behind `cfg` in components | Components are testable off-device; a missing service cannot crash |
| 008 | No async runtime dependency | Depend on Tokio | Works in any application; the host supplies a spawner |
| 009 | Generated code committed and checked for freshness | Generate in `build.rs` | Consumers need no Node, no network and no core checkout to build |
| 010 | Sound synthesised from recipes | Bundled recordings | No asset licences, a few kilobytes, tunable per palette of timbre; needs S-10's listening review |
