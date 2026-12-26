# 09 · Robustness and quality

> **Revised against core 4.0.0 (21 December 2026).** Appearance is checked
> against the Sketch baseline's pictures (§5.1), with native tolerances
> proposed first (plan §13.3, ruling 3); `verify-timing`, `verify-floors` and
> `verify-appearance` join the gates. Only what 4.0 made wrong was changed.

Requirement 9: robust and fully functional, so that developers can use it
without worrying about app-breaking bugs coming from this crate.

## 1. What "app-breaking" means, and the promise

An application is broken when it crashes, hangs, stops taking input, shows
nothing, loses what the person typed, or grows until the system kills it. The
library's promise is that **none of those originates in Prismata Rust, for any
input, on any supported system**, and each clause below is held by a gate, not
by intention.

| The library never… | Held by |
|---|---|
| panics, on any input or sequence of inputs | §2, fuzzing, the no-panic gate |
| aborts or exhibits undefined behaviour | §4, Miri and sanitizers on the unsafe crates |
| blocks the UI thread on I/O, a lock held by another thread, or a platform call that can wait | §3, the stall gate |
| stops responding to input while something animates | 01 §6, the motion gates |
| leaves a blank window after a GPU fault | §3, device-loss injection |
| loses text being edited across a suspend, a rotation, a resize or a device loss | §3, the lifecycle gate |
| grows without bound | §5, the soak gate |
| draws frames at rest | The idle gate |
| breaks an application that updates a patch or minor version | Semver checks |

## 2. No panics

- **Lints, as errors, in every crate:** `unwrap_used`, `expect_used`, `panic`,
  `unreachable`, `todo`, `unimplemented`, `indexing_slicing` and
  `arithmetic_side_effects`, with Clippy pedantic. A place that truly cannot
  fail states its invariant in an `#[allow]` with a reason, and those are
  counted and reviewed at each release.
- **Types before checks.** A value that could be invalid has a constructor
  that returns `Result` and a type that cannot be invalid afterwards. Lengths
  are non-negative by type. Indices into the element tree are generational
  handles: a stale handle yields `None`, never the wrong element.
- **Floating point is fenced.** Layout and motion clamp and reject NaN and
  infinity at their inputs; a spring given a non-finite target holds its last
  value.
- **The application's own code may panic; the library contains it.** A
  callback or a `view` function runs inside a guard. If it panics in a debug
  build, the panic propagates so the developer sees it. In a release build the
  library keeps the last good tree on screen, reports the failure to the
  application's error hook, and carries on. The application chooses the policy
  (`OnPanic::{Propagate, Contain}`).
- **No panic crosses a foreign boundary.** Every entry point of the C ABI and
  every callback from the operating system catches unwinding and turns it into
  an error code.
- **Re-entrancy is impossible by type.** A callback receives the application's
  state, not the tree; it cannot mutate the tree it is being called from.

## 3. Failures, and what happens instead

| Failure | Detection | Response | What the person sees |
|---|---|---|---|
| The GPU device is lost (driver update, sleep, external GPU removed, the system reclaiming memory in the background) | The device-lost callback; a surface error on acquire | Drop GPU resources, recreate the device and surface, rebuild caches from the retained tree, redraw | At most one missed frame |
| The device cannot be recreated | Three attempts fail | Switch to the software path (02 §9) for the session; report through the error hook | The same interface, opaque materials |
| No GPU adapter at all | Start-up | Software path | As above |
| The surface is outdated or zero-sized (resize, minimise, rotation) | Acquire error; size check | Reconfigure and skip the frame; never draw to a zero surface | Nothing |
| A shader fails to compile on a driver | Pipeline creation error | That effect takes its declared `degradesTo`; the material itself never depends on it | No optical layer |
| Texture or buffer allocation fails | Allocation error | Empty caches, step fidelity down one tier at the next rest, retry | A simpler tier |
| The system warns of low memory | The platform's notice | Empty the blur textures, the glyph atlas beyond the visible set, decoded images off screen | Nothing |
| A font is missing or corrupt | Load error | The system face; never an empty label | A different typeface |
| An image fails to decode | Decode error | The component's error slot with its accessible name | A placeholder |
| A platform service is absent or refuses | `Err(Unsupported)` or the service's own error | The component's documented alternative form, or the action is not offered | The control is absent, not dead |
| The accessibility adapter fails to start | Adapter error | Report it loudly through the error hook; keep running | The UI works; the application is told it is not accessible |
| No audio device, or it disappears | Stream error | Silence (07 §5) | Nothing |
| A layout that cannot converge | An iteration bound | Use the last pass; log once with the element's path | A stable, possibly imperfect layout |
| A collection of a million rows | — | Virtualised by default; no element is created off screen | Smooth scrolling |
| A motion that would never settle | The five-second ceiling | Snapped to its target at the ceiling | The final state |
| The clock jumps or runs backwards | Frame-time sanity check | The step is clamped to one display interval | No leap |
| Events arrive in an order no device should produce (a release with no press, two presses) | The state machine's own transitions | Ignored transitions are no-ops | Nothing |
| Suspend or kill in the background | Lifecycle events | Editing text and navigation state are handed to the application's restoration hook before suspension completes | The same place on return |
| A monitor is unplugged, or the scale factor changes mid-drag | Window events | Re-layout and re-rasterise at the new scale; the drag continues | A crisp window |
| The application panics in a callback | §2 | Contain or propagate, by policy | The last good frame, or the developer's panic |

## 4. Unsafe code

Forbidden in five crates (01 §11). In the four that need it:

- every `unsafe` block carries a `SAFETY:` comment naming the invariant and who
  upholds it;
- foreign pointers are wrapped at the boundary in types that own or borrow
  correctly, and nothing past that boundary sees a raw pointer;
- the crates' tests run under Miri where no foreign call is involved, and the
  whole suite runs under AddressSanitizer and ThreadSanitizer on Linux and
  macOS;
- the lock-free queue to the audio thread is model-checked for interleavings;
- an external review of the four crates is a release criterion for 1.0.

## 5. Tests

| Layer | What it covers | Tooling | Runs |
|---|---|---|---|
| Conformance | The ports of core's resolver, palette generator, state machine and state families, presets and material frames, spring and fidelity resolver against vectors generated from core's own JavaScript in the pinned package | Generated fixtures | Every commit |
| Unit | Each component's states, forms, callbacks and feedback against `NullPlatform`; each recipe's channels and budgets | `cargo test` | Every commit |
| Property | Layout never overlaps what it must not and never returns non-finite boxes; the tree diff applied to any two view trees yields the second; any sequence of edits to a text field keeps a valid selection; any retarget keeps position continuous | Property testing | Every commit |
| Fuzz | Event sequences into a tree; theme and recipe data; text editing with composition; the C ABI | Coverage-guided fuzzing, with a corpus kept in the repository | Nightly, and for a fixed time on each pull request |
| Golden images | Every component, every state, every form, both modes, both densities, both directions, on the software renderer | `prismata-testkit` | Every commit |
| Accessibility snapshots | The tree of every component in every form | `prismata-testkit` | Every commit |
| Input scripts | Keyboard-only, touch-only and remote-only operation of every component, on a simulated host | `prismata-testkit` | Every commit |
| Renderer | The reference scene on each GPU backend with validation layers on; the rest frame with and without shaders | Runners with GPUs | Every pull request |
| Fault injection | Device loss, surface loss, allocation failure, service refusal and callback panics, injected at random points of the input scripts | A fault-injecting host | Every pull request |
| Soak | Hours of random interaction per device class: memory flat, no frame at rest, no panic | The catalogue application in soak mode | Nightly, on devices |
| Performance | Frame time, start-up time, binary size and clean build time against recorded thresholds | Benchmarks | Every pull request |
| Device | §6 | People with the devices in hand, the simulators and emulators, and beta testers for the rest (plan §12) | Each slice, and each release |

### 5.1 Conformance against the baseline

The Sketch baseline is the acceptance standard (R-58). Two kinds of picture
stand for it, and neither is ever copied into this repository:

- **The conformance pictures** in core's `baseline/record/reference/` (34 at
  4.0), hashed in `reference-hashes.json`. `verify-appearance` fetches them at
  the pinned tag into the CI cache, checks their hashes, renders the matching
  conformance scenes and compares.
- **The board exports** in core's `baseline/exports/v49/`, which exist on
  Meridian's Mac only. An entry no conformance picture covers is reviewed there:
  a side-by-side and the measured differences with their sizes, recorded in
  `evidence/`, the board itself not copied. Core is asked for pictures that
  cover every model entry (`export-needs.md` X-17).

Each quality is compared its own way, as the baseline's `04-verification.md`
describes: values exactly; depth by `read-depth`'s signs and lightness;
glass and overlays by level. The tolerance for each is proposed for native
systems first, from the baseline's own noise floor and from S-04, S-14 and
M2's measurements (plan entry U-7; §13.3, ruling 3). The web's P-51 A values
are not used as a stand-in. Until Meridian rules the native values, the gate
runs on the proposed ones, marked `proposed`, and each difference also goes to
Meridian as a side-by-side. What a platform cannot match is listed with the
size of the difference (R-60).

## 6. Gates

Each gate is one command (`cargo xtask <gate>`), has one pass condition, and
proves it ran against the sources in front of it by stamping its report with
the commit and a hash of the built artefact (R-12). React's nine are kept by
name; the rest are this library's.

| Gate | Pass condition |
|---|---|
| `lint-tokens` | No colour, length, duration, frequency or level literal outside generated code |
| `lint-panics` | The lints of §2 are clean; every `allow` has a reason |
| `verify-generated` | Regenerating from the pinned core release changes nothing |
| `verify-conformance` | Every vector passes |
| `verify-catalogue` | Every `build` entry has a catalogue screen for each form it declares (R-18) |
| `verify-targets` | Every target meets the minimum at 100% to 200% scale and at the largest text size, measured in the running application (R-10) |
| `verify-behaviour` | Springs match core; volume is conserved; states change in the frame of the input under every tier |
| `verify-timing` | Every recipe meets the timing rules T-1 to T-5 as `motion.timingRules` states them, and the gate fails on a planted violation of each (03 §1) |
| `verify-bend` | In a running application, every animation of every component changes its material's shading between its first and last frame, in both modes; fails on a planted component that moves with a still edge (N-3) |
| `verify-room` | Every component state that adds a sub-element widens the component while it is there and gives the room back, with frames in between; fails on a planted overlay (N-4) |
| `verify-floors` | No text, icon or indicator crosses a spacing floor for its density, and every field keeps its rim (R-41, R-46, R-50), at every scale factor and text size |
| `verify-idle` | With no input and no pending work, zero frames are drawn over ten seconds, on every host |
| `verify-focus` | No focus ring after a pointer or touch press; none when the program moves the focus after one; a ring after keyboard and remote |
| `verify-keyboard`, `verify-touch`, `verify-remote` | Every component is fully operable by that input alone |
| `verify-theme` | Each axis changes what it should and nothing else, per scope |
| `verify-materials` | Every surface draws its recipe's layers and all four fallbacks, on each backend, through Prismata's own path on every system; every reviewed native mapping passes the automatic checks of 02 §11.3 |
| `verify-appearance` | Renders and captures match the baseline's pictures within the native tolerance, `proposed` until Meridian rules it; a picture whose hash does not match fails (§5.1) |
| `verify-a11y` | Tree snapshots match; visible labels equal accessible names; every gesture has an action |
| `verify-faults` | The fault-injection suite ends with a responsive tree and no panic |
| `verify-feedback` | Silence when gated; cues in the frame of their state change; loudness within target |
| `verify-bundled` | A consumer application built in release mode from the packaged crates, for every target, renders a themed screen |
| `verify-semver` | No breaking change without a major version |
| `verify-supply` | Licences, advisories and sources are clean; no git or forked dependency outside Q-5 |

## 7. Evidence on devices (D-10)

CONTRACT §5 asks for every component across eight palettes, both modes, both
densities, full and reduced effects and both directions, with real device
review. Programme rule 7 proposes adding atmosphere styles and fidelity tiers.
This library adds forms and motion tiers.

**How the matrix is covered.** The full product of those axes runs as golden
images on the software renderer, which is cheap and exact. On devices, where
the renderer and the screen are what is being judged, each component is
captured in a covering set chosen so that every pair of axis values appears at
least once, plus the default configuration of every palette in both modes.

**Device matrix,** by PD-6's rule of a current and an older device per
platform, plus a tablet. Meridian confirmed it on 2 December 2026 (D-10). The
minimum system versions for Windows, Linux and tvOS were ruled on 2 December
2026 (S-11): Windows 10 22H2, glibc 2.34, tvOS 17 (design 04 §1).

**Who holds the devices (ruled 2 December 2026).** Meridian has no hosts for
most of this matrix. The matrix is the set **beta testers** cover with release
binaries; development does not wait for them. In hand are this Mac (macOS,
and the iOS, iPadOS and tvOS simulators), the Android emulator's images and a
Pixel 6 Pro. Every piece of evidence names its tier, from E1 (built) to E5
(a beta tester's report), as `development-plan.md` §12 defines them.

| System | Current | Older or weaker |
|---|---|---|
| Windows | Windows 11, discrete GPU, a 150% display | Windows 10, integrated graphics, a 100% display |
| Linux | GNOME on Wayland, integrated graphics | KDE Plasma on Wayland with fractional scaling; one X11 session |
| macOS | A current Apple-silicon notebook | The oldest machine macOS 14 supports |
| iOS | A current iPhone | The oldest iPhone iOS 17 supports |
| iPadOS | A current iPad with keyboard and Pencil | The oldest iPad iPadOS 17 supports |
| tvOS | The current Apple TV | The oldest Apple TV tvOS 17 supports |
| Android phone | A current flagship | Pixel 6 Pro (already in hand); one device with 3 GB of memory |
| Android tablet, foldable | A current tablet | A book-style foldable |
| Android TV | A current streaming box | A stick-class device with an OpenGL ES 3 GPU |

**Assistive-technology walk-throughs** are recorded per component, per system
(08 §3), as a record a reviewer can read.

**Release builds only.** Every capture and walk-through is taken from a
release build of the packaged crates (R-0, D-38), whether it is taken here or
by a beta tester.

**Compromises are recorded.** Where a device cannot reach the baseline (the
compositor's blur under an out-of-window menu, 02 §7.2; a stick that resolves
to `lite`), the capture and the reason are filed and reviewed, as CONTRACT §5
requires.

## 8. Diagnostics, with no network

The library sends nothing anywhere. It offers hooks the application may
connect to its own logging:

| Hook | Reports |
|---|---|
| `on_error` | Contained panics, device loss, adapter failures |
| `on_fallback` | Each fidelity or motion-tier step taken, and why |
| `on_frame` | Frame time, dropped frames, strata and blurs drawn |
| `on_unsupported` | A platform service asked for and absent, once per service |

The catalogue application's device panel (05 §6) shows the same information
live.

## 9. Supply chain and privacy

- Dependencies are permissive, published releases, pinned by a lock file in
  the catalogue application and the templates, audited for advisories on every
  commit, and listed in a generated software bill of materials with each
  release.
- New dependencies are reviewed against a written bar: maintained, licensed,
  necessary, and not replaceable by fifty lines.
- The library reads no personal data. The one sensor it samples (attitude) is
  used in the frame and discarded (04 §4.3). Templates include each store's
  required privacy declarations for the APIs the library calls.

## 10. Stability

| Stage | Meaning | Exit |
|---|---|---|
| `0.x` alpha | The foundation and the first slices. APIs change | Every gate green on the desktop systems |
| `0.x` beta | Every `build` entry implemented on desktop and phone | Every gate green on all eight systems at the strongest evidence tier in hand (plan §12); beta builds out on every system; the unsafe review done |
| `1.0` | The API is stable; breaking changes need a major version | Meridian's call, on the release evidence |

After 1.0, each minor release supports the two most recent major versions of
each operating system and the Rust versions of 01 §11, and follows core's
releases through the same automation Prismata React uses.
