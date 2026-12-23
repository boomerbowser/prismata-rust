# Prismata Rust: design proposal

> **Revised against core 4.0.0 (21 December 2026).** Written on 2 December
> 2026 against core 3.2.1; entry U-2 of the development plan changed only what
> core 4.0.0 (`v4.0.0`, `4c3769c`) made wrong. The acceptance standard is now
> the Sketch baseline in core's `baseline/` (R-58), not the web's screenshots.
> What changed is in [`../core-4.0-gap.md`](../core-4.0-gap.md), and the
> register of §2 gains rows S-12 to S-17 for it. The repository now exists and
> the crate names are reserved (plan entry M-0); the opening paragraph below
> describes 2 December.

2 December 2026. For Meridian Digital. Design only: there is no repository,
crate or line of library code. **Meridian confirmed all eleven decisions of §6
on 2 December 2026**; the ruling is recorded in
[`../requirements.md`](../requirements.md). Every claim about a third-party crate carries the
confidence label the H-02 paper pass introduced (**stated**, **reported**,
**unknown**), and every unknown is closed by a named spike in the development
plan before anything is built on it.

"Ready to ship" here means the design is complete: every component, material,
motion, sound, platform service and gate has a decided shape. It does not mean
verified. Verification is the development plan's first phase.

## Read in this order

| # | File | What it settles |
|---|---|---|
| 00 | this file | The brief, what it supersedes, the approach, the decisions Meridian ruled |
| 01 | [`01-architecture.md`](01-architecture.md) | Crates, layers, the host contract, the view model, threading, errors |
| 02 | [`02-materials-and-rendering.md`](02-materials-and-rendering.md) | The materials and the five overlays on a native GPU, the frame graph, fidelity |
| 03 | [`03-motion.md`](03-motion.md) | The redesigned animation library and its four tiers |
| 04 | [`04-platform-integration.md`](04-platform-integration.md) | Device classes, input, and every native API the library calls |
| 05 | [`05-components.md`](05-components.md) | How a component is designed here, and the native additions |
| 06 | [`06-screens-and-blocks.md`](06-screens-and-blocks.md) | Screens and blocks in device formats |
| 07 | [`07-sound-and-haptics.md`](07-sound-and-haptics.md) | The optional sound library, and haptics |
| 08 | [`08-accessibility-and-text.md`](08-accessibility-and-text.md) | The accessibility tree, text, input methods, internationalisation |
| 09 | [`09-robustness-and-quality.md`](09-robustness-and-quality.md) | The no-crash design, testing, gates and evidence |
| — | [`../disposition.md`](../disposition.md) | Generated: all 284 entries of core's component model, each with its Rust type, device forms and availability per system |
| — | [`../export-needs.md`](../export-needs.md) | Everything this design asks of `@prismata/core` |
| — | [`../development-plan.md`](../development-plan.md) | Phases, milestones, gates, risks; remade against core 4.0 |
| — | [`../handoff-entries.md`](../handoff-entries.md) | Every work entry, in handoff form |

## 1. The brief (2 December 2026)

Meridian asked for the design and development plan of Prismata's sister library
**Prismata Rust**, with ten requirements. Each is answered in the file named.

| # | Requirement, in short | Answered in |
|---|---|---|
| 1 | As framework-agnostic as possible, so apps can target any platform | 01 §2–§4 |
| 2 | A comparable number of components to Prismata React | 05, `disposition.md` |
| 3 | Designed for native device integration; not copies of web components | 05 §1–§3, 04 |
| 4 | Full use of native capability for the materials and the aesthetic | 02 |
| 5 | A redesigned animation library in tiers, per device type | 03 |
| 6 | A core crate, for the reasons React has `@prismata/core` | 01 §2.1 |
| 7 | Blocks and screens in formats familiar to device users | 06 |
| 8 | An optional sound library | 07 |
| 9 | Robust: no app-breaking bugs from this crate | 09 |
| 10 | Native device APIs wherever possible | 04 §4 |

The brief is recorded verbatim in [`../requirements.md`](../requirements.md).

## 2. What this brief supersedes

The folder this proposal sits in already held a plan, "Prismata for Rust", built
on core's `libraries/rust/PARITY.md` and on rulings of 28 and 29 November 2026.
The new brief contradicts parts of it. The latest direction wins, and each
contradiction is listed here so that none is settled silently. Items marked
**confirmed** changed something Meridian or the user had ruled on. Meridian
confirmed each of them on 2 December 2026, under the decision named beside it
(§6).

| # | Recorded before | The new brief | This proposal's reading | Status |
|---|---|---|---|---|
| S-1 | The library is for desktop **Windows and Linux**; macOS is tolerated (guide, "What it is for") | Mobile, desktop, tablet and TV (requirement 5), "whatever platform developers may need" (1) | All four device classes on Windows, Linux, macOS, iOS, iPadOS, tvOS, Android and Android TV | **confirmed** (D-1) |
| S-2 | Apple platforms belong to Prismata SwiftUI, Android to Prismata Compose, both to React Native (PD-1 to PD-4) | Rust reaches the same devices | The libraries overlap on purpose. Rust is the choice for a product written in Rust, or one that wants a single codebase across all eight systems. SwiftUI and Compose stay the choice for a product native to one vendor. Parity on a shared device is judged against the same Sketch baseline, not against each other | **confirmed** (D-1) |
| S-3 | One toolkit, chosen in H-02 from egui, Masonry, iced and GPUI (Q-1) | Framework-agnostic | No toolkit is chosen. The library owns its tree, layout, paint and accessibility tree, and is *hosted* (§4). H-02's findings are reused as evidence, and its test screens become the host spikes | **confirmed** (D-2) |
| S-4 | "Writing a toolkit is a different programme" (old plan §2.1); CONTRACT §3, "wrap a maintained primitive" | Requirements 1, 3 and 9 cannot be met inside any one toolkit | The library owns components. It still wraps maintained primitives for everything below them: windowing, GPU, text, layout, the accessibility protocol, internationalisation, and the operating system's own controls where one exists (01 §6). This is the Q-1 branch Meridian was told to expect | **confirmed** (D-2) |
| S-5 | "No system backdrop in Prismata's place": never the system's window backdrop or compositor blur (old plan §6, H-00) | Requirements 4 and 10 | The six materials are still drawn by Prismata's own renderer. System facilities are used in three bounded places only: wallpaper influence under Plastic, diffusion for a surface that leaves the window, and window activation (02 §7). Each is compared with the Sketch baseline before it ships. Widened on 2 December 2026: a native material may also render a whole Prismata surface, within the limit of 02 §11, with Prismata's own rendering always available | **confirmed** (D-3); widened (ruled 2 December 2026) |
| S-6 | A platform's own material is not Prismata (programme rule 3) | Unchanged | Was kept. **Changed by Meridian on 2 December 2026:** the systems' own materials are used to give Prismata's materials a native flair; one that falls too far outside Prismata's specification is adjusted or replaced by Prismata's own; Prismata renders every material itself on every device (02 §11) | **changed** (ruled 2 December 2026) |
| S-7 | The name is "Prismata for Rust", crate `prismata` (PD-8) | "Prismata Rust", with a core crate | The library is named **Prismata Rust**, matching Prismata React. The ruled crate name `prismata` stays as the crate an application depends on, and the core crate is `prismata-core` (01 §2). Core's registry and React's Platforms page still say "Prismata for Rust" | **confirmed** (D-4) |
| S-8 | Anything beyond the catalogue goes upstream first (programme §2, R-28) | Native components, motion tiers, sound, haptics | Kept. Everything new is designed here and listed in `export-needs.md` for one core proposal. Nothing new is built until core publishes it, and no value is typed into the library | kept |
| S-9 | Ambient motion is deferred; nothing moves at rest (CONTRACT §8) | A redesigned animation library | Kept. No tier adds motion at rest. The engine has no way to express a loop that is not tied to pending work (03 §7) | kept |
| S-10 | Forks only while under upstream review (Q-5); no paid or copyleft licence (Q-3) | Unchanged | Kept, and extended to every dependency in every crate | kept |
| S-11 | Evidence on Windows 10 and 11, GNOME and KDE (guide, "Evidence") | Four device classes | The matrix grows to phones, tablets and televisions. PD-6's rule holds: a current and an older device per platform (09 §7) | **confirmed** (D-10) |
| S-12 | The approved appearance is the web's screenshots (`approved-crystal` in `prismata-preview`) | Core 4.0.0 (20 December 2026) | The Sketch baseline and its record in core's `baseline/` are the acceptance standard (R-58, B-1, B-3). The screenshots are a historical record. Appearance is compared with the baseline's pictures (09 §5) | core 4.0 |
| S-13 | The catalogue record is each component's specification | Core 4.0.0 | Core's component model (`tokens/components/`) is: role, parts, patterns, layout, the state family of each state, motion and availability per system. The catalogue record adds anatomy and semantics (05) | core 4.0 |
| S-14 | One darkened overlay, Mirage | Core 4.0.0 | Five overlays, Glimmer the default, Reverie, Oasis, Aura and Sky; Mirage is the family's name only (R-17 to R-20, R-61). A Frost panel never sits on Reverie (R-21) (02 §3) | core 4.0 |
| S-15 | A native material or an availability other than core's is this library's own proposal | Core 4.0.0 | Each system's register, `platforms/<os>.json`, records how a material is drawn and which entries differ (B-8, B-9). A mapping marked `proposed` is not ruled; P-3 proposes Rust's (plan §13.3, ruling 2) | core 4.0 |
| S-16 | Additions go to core as one export proposal | Core 4.0.0 | Additions are drawn in the Sketch baseline first, approved, then carried into the record and core (R-28, B-10). The agent draws the native, television, sound and haptics additions in plan entry U-8 (plan §13.3, ruling 1) | core 4.0 |
| S-17 | The first platform to reach conformance proposes the tolerances every library uses (B-7) | Core 4.0.0; Meridian, 21 December 2026 | Native tolerances are proposed first, from measurement, not borrowed from the web's P-51 A (plan §13.3, ruling 3; 09 §5) | ruled 21 December 2026 |

Files of the old plan are kept and marked superseded at the top. Nothing was
deleted.

## 3. Three ways to build it

**A. Style one toolkit.** This is the old plan: pick egui or Masonry and wear
Prismata on its widgets. It is the least work per component. It fails
requirement 1 outright, since an application must adopt that toolkit. It also
inherits the toolkit's gaps: H-02 found no candidate that meets all four needs,
and none lets a widget read what is drawn beneath it (N-1), which Frost, Resin
and the overlays all require. H-02 assessed the candidates on Windows and Linux
only; what any of them does on a phone or a television is **unknown**.

**B. A headless core with one adapter per toolkit.** Behaviour and tokens are
shared, and each toolkit gets a skin. This looks agnostic, but the work is the
catalogue multiplied by the number of toolkits, and every adapter is capped by
its toolkit's weakest point. Where a toolkit has no accessibility tree (iced,
**stated** in H-02), the adapter cannot be made accessible from outside. The
materials could differ in every adapter, which is the drift CONTRACT §1 exists
to prevent.

**C. A hosted library.** Prismata Rust owns the component tree, layout, paint
and the accessibility tree, and asks a *host* for only three things: a surface
to draw on, a stream of input, and the platform's services. It runs alone in a
window, inside a native view of an existing Swift, Kotlin or C# application, or
as a texture inside another Rust renderer. This is the model Flutter's embedders
and Compose Multiplatform use, and it is how egui is embedded in engines today.

**C is the recommendation, and the rest of this proposal designs it.** It costs
more at the foundation than A, and the foundation is where the risk sits (09,
and the plan's spike phase). In return there is one implementation of every
material, the backdrop problem disappears because the library reads its own
frame, and the same component reaches every device class. Part of B survives
inside C: the core and motion crates have no renderer, so an application on any
toolkit can still take Prismata's tokens, recipes, springs and state machines
(the "data" tier below).

## 4. Hosts, and the three questions every host must answer

A host is first-class only if it answers all three of the constraints that
sank the toolkits in H-02. The proposal states the answer for each host and does
not claim more.

| Tier | Host | Who supplies the pixels behind a surface | Who owns the accessibility tree | Who owns the text-input session |
|---|---|---|---|---|
| **1** | `prismata-shell`: Prismata owns the window | Prismata. It drew them, in its own frame graph (02 §3) | Prismata, through AccessKit's window adapters. Windows, macOS and Linux: **stated** (H-02). iOS, iPadOS and Android: **stated** (S-02), through the library's own view. tvOS and Android TV: **stated** (S-03) | Prismata, through the platform backend's input-method bridge (08 §4). Desktop composition through winit: **stated** by S-01, with the library's own bridge on macOS and Windows for what winit drops. Soft keyboards: **stated** by S-02, through the library's own view |
| **1** | `prismata-embed`: a Prismata view inside a native application. UIKit and Android views: **stated** (S-02), and SwiftUI and Compose place that same view. AppKit's bridge is S-01's. Win32, WinUI, GTK and Qt hosts are **unknown** until S-01's embedding check, and count as tier 1 only if H-3's gate passes | Prismata, inside its own view. What the host drew *outside* the view is not readable, so the view's ground is Plastic, or the bounded system backdrop of 02 §7 | Prismata, with the platform adapter attached to the native view the host placed | Prismata's view implements the platform's text-input protocol itself |
| **2** | A texture inside another Rust renderer: Bevy, egui (`egui_wgpu::Callback`, **stated**), iced (`shader` widget, **stated**) | Prismata, inside its rectangle. The host's pixels are readable only if the host hands over a texture of them | The host. Prismata supplies an AccessKit subtree to graft. Where the host has no tree, the island is not accessible and the adapter says so at compile time (01 §4.3) | The host forwards composition events and places the candidate window |
| **3** | Data only: any toolkit, any renderer, any language binding | Not applicable: nothing is drawn | Not applicable | Not applicable |

Tier 1 is what "Prismata Rust" means and what the evidence covers. Tier 2 is a
convenience with stated limits. Tier 3 is `prismata-core` and `prismata-motion`
on their own: an application built that way is informed by Prismata, and is not
a Prismata library in CONTRACT's sense.

## 5. The design in one page

- **One workspace, layered crates.** `prismata-core` holds data and arithmetic
  and draws nothing. Above it sit motion, scene, renderer, components, platform
  services and hosts. `prismata` is the crate an application names.
- **Materials are drawn, not approximated.** The renderer composites in strata,
  so a Frost panel samples the real pixels beneath it, Resin and Frost bend
  them at their rims, and an overlay diffuses the real scene. Where a platform's own
  material fits Prismata's specification, it renders the surface with a
  native flair; Prismata's own rendering is always there as the fallback
  (02 §11). The web cannot do the
  second of those outside Chromium, and cannot do it by sampling at all in a
  shader.
- **Components are designed per form, not per platform.** Each catalogue entry
  declares how it presents for a compact touch screen, a regular pointer window
  and a room-distance focus screen. A `Select` is a menu, a sheet or a focus
  list. Where the operating system owns the interaction (a file dialog, a share
  sheet, a payment sheet, the macOS menu bar), the component delegates to it.
- **Motion is one engine with four tiers**: `still`, `essential`, `standard`
  and `expressive`. A tier chooses which *channels* of a recipe run. It never
  changes a spring, so the material signatures survive on every device.
- **Feedback is one event.** A state change fires motion, an optional haptic
  and an optional sound from the same recipe, at the same instant.
- **Sound is optional and off by default**, synthesised from recipes, gated by
  the system's own settings.
- **Nothing here crashes an application.** No panics on any input, device loss
  recovered, every platform call fallible, and a software path when there is no
  GPU.

## 6. Decisions for Meridian

These are the choices this proposal made that were Meridian's to confirm.
**Meridian confirmed all eleven as recommended on 2 December 2026** ("Confirm
all"; recorded in [`../requirements.md`](../requirements.md)). The fallbacks
are kept in the table as a record of what was not chosen.

| # | Decision | Recommended | If it had been declined | Ruling |
|---|---|---|---|---|
| D-1 | S-1 and S-2: the platform scope and the overlap with SwiftUI, Compose and React Native | All eight systems, overlap accepted | Desktop only: the mobile and TV backends, forms and blocks are dropped from the plan; the architecture is unchanged | **Confirmed** |
| D-2 | S-3 and S-4: a hosted library that owns its components | Yes | Return to H-02 and choose a toolkit; requirements 1 and 4 are then met only in part | **Confirmed** |
| D-3 | S-5: the three bounded uses of system backdrops | Yes, each behind its own capture review | Plastic stays a fixed atmosphere, and menus stay inside their window | **Confirmed**; widened on 2 December 2026 by the native-materials ruling (02 §11) |
| D-4 | S-7: the name Prismata Rust and the crate family | `prismata` plus `prismata-*` | Keep "Prismata for Rust"; only copy changes | **Confirmed** |
| D-5 | The licence of the crates | `MIT OR Apache-2.0`, the Rust ecosystem's norm; Prismata React is MIT | MIT alone | **Confirmed** |
| D-6 | The native catalogue entries of 05 §5 and the native blocks of 06 | Accept into core's catalogue for every platform to weigh | A declined entry's public type is not exported. Device forms of existing entries are a separate ruling (S-12) and are unaffected (05 §1) | **Confirmed** |
| D-7 | The motion tiers and the new recipes of 03 §11 | Accept into `motion-recipes.json` | The engine ships with core's 60 recipes only, and native gestures reuse the nearest existing recipe | **Confirmed** |
| D-8 | Sound and haptic recipes as core data (07) | Accept | The sound crate is not built; haptics fall back to the platform's three generic patterns | **Confirmed** |
| D-9 | The television focus treatment (04 §3.4) | The contract's focus ring plus a lift within the travel policy | The ring alone | **Confirmed** |
| D-10 | Device matrix for evidence (09 §7) | As proposed | Meridian's own set | **Confirmed** |
| D-11 | Who owns the library (PD-7) | One foundation squad, then three slice squads (plan §4) | — | **Confirmed** |

**What the ruling leaves open.** It covers these eleven items as presented.

- D-6, D-7 and D-8 accept the proposals; nothing new is built until core
  publishes it (`export-needs.md` X-3 to X-8, plan entry P-1).
- D-10 approves the device matrix. The minimum versions for Windows, Linux and
  tvOS were ruled on 2 December 2026 (S11-1 to S11-3: Windows 10 22H2, glibc
  2.34, tvOS 17). On 2 December
  2026 Meridian also ruled that the matrix is covered by beta testers of
  release binaries, and that development does not wait for them
  (`development-plan.md` §12).
- D-11 confirms the team's shape. The headcount, sizing and timeline of the plan
  remain its estimate.
- The device forms of existing entries and the six "not applicable" entries
  were ruled as written on 2 December 2026 (S-12, `applicability.md`).
- The questions for core, Q-1 to Q-9, stayed open on 2 December. Core 4.0
  answered Q-1 (encoded sRGB, B-6) and Q-9 (native materials for every
  library, B-9); CONTRACT §8 settles Q-6. Q-2 and Q-3 concern only the `full`
  tier's specular, which the baseline does not draw (B-4). The rest are
  restated in `export-needs.md`.
- No repository exists and no crate name is reserved. That is an action for a
  person with Meridian's account (plan entry M-0).
