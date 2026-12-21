> **Superseded on 21 December 2026** by [`../development-plan.md`](../development-plan.md), remade against `@prismata/core` 4.0.0 on Meridian's instruction (`../requirements.md`, "Revising the plan for core 4.0"). This file read core 3.2.1 and the web screenshots as the baseline. It is kept as the record of what was planned and done; the new plan cites its Status lines.

# Prismata Rust: development plan

2 December 2026. For Meridian Digital's development team. This replaces
`implementation-plan.md` of 29 November, which planned a Windows and Linux
library on one toolkit and is kept, marked superseded.

**Goal:** build Prismata Rust, a hosted component library that implements
Prismata's contract on Windows, Linux, macOS, iOS, iPadOS, tvOS, Android and
Android TV, to the design in `docs/design/`.

**Architecture:** one Cargo workspace of layered crates. `prismata-core` holds
generated data and ported arithmetic. Motion, scene, text, renderer and
accessibility engines sit above it; components above them; platform backends
and hosts at the edge. The library owns its tree, layout, paint and
accessibility tree, and a host supplies a surface, input and platform services.

**Stack:** Rust (edition 2024); wgpu; a maintained 2D content renderer chosen
in S-05; Taffy; Parley; AccessKit; ICU4X; winit in the standalone shell; the
`objc2`, `jni`/`ndk` and `windows` binding crates; a small Kotlin shim and a
Swift package for embedding. Versions and licences are read and pinned by F-00.

**Spec:** [`design/00-overview.md`](design/00-overview.md) to
[`design/09-robustness-and-quality.md`](design/09-robustness-and-quality.md),
[`disposition.md`](disposition.md) and [`export-needs.md`](export-needs.md).
The entries are in [`handoff-entries.md`](handoff-entries.md). An entry is
written so that an engineer, or an agent, can carry it out with the entry and
the design in front of them and nothing else.

## Global constraints

Every entry's requirements include these.

- **No value is typed in.** Colours, lengths, durations, alphas, frequencies
  and levels come from generated code. `lint-tokens` fails a literal.
- **Nothing new without core.** A catalogue entry, recipe, tier, sound or
  haptic that core has not published is not built (`export-needs.md`). The
  interim is the nearest existing recipe, named in design 03 §11, and recorded.
- **A device form is part of its entry**, not something new (design 05 §1). The
  sheet a `Select` raises, a list's swipe actions and a time field's wheel are
  built with their entries in the C slices, on existing surfaces and interim
  recipes, once S-12 has ruled the forms. Only the standalone public component
  waits on core.
- **One material implementation, one motion engine.** Components wear them.
  A platform's native material may render a surface where a reviewed mapping
  exists (design 02 §11, ruled 2 December 2026); Prismata's own
  implementation is always built and always available beneath it.
- **The approved baseline is the acceptance standard**
  (`prismata-preview/website/reference/approved-crystal/`). Departing from it
  needs Meridian's approval.
- **No panic, on any input.** The lints of design 09 §2 are errors.
- **Focus rings only for keyboard, remote, switch and programmatic focus.**
- **Nothing moves, sounds or draws at rest.**
- **Sound is off unless the product turns it on**, and haptics follow the
  system.
- **Published releases only.** No git or forked dependency unless its change is
  under upstream review (Q-5). No paid or copyleft licence (Q-3).
- **Unsafe code only in** `prismata-render`, `-platform`, `-embed` and
  `-sound`, each block with its invariant.
- **Evidence from release builds, at the strongest tier in hand** (§12, ruled
  2 December 2026). Meridian has no hosts for most of the matrix. Work is
  developed for every system without devices, closes on the evidence
  available in hand, and never waits for beta testers. Every claim names its
  tier; a simulator or a software renderer is never reported as a device.
- **Nothing simulated.** No stubbed component or service is presented as
  working (AGENTS.md).
- **Core and Prismata React are not edited from this repository.** Requests go
  through P-1 as one pull request, reviewed by core's maintainer.

## Review focus

The five conditions the design implies, no single entry owns, and a person
using the library is most likely to meet. Each has a test added to the entry
named.

1. **The GPU device is lost while a sheet is half-dragged and a field holds
   composed text.** Expected: one missed frame, the sheet under the finger, the
   text intact. Test in F-06 (renderer) and F-11 (text input), run by
   `verify-faults`.
2. **The window is resized across a size-class boundary while a menu is
   open.** Expected: the menu becomes a sheet or the reverse without losing its
   selection or focus. Test in F-09 (forms of a component) and slice I.
3. **The system's text size is at its largest and the locale is right-to-left
   and long-worded.** Expected: nothing clips, no target shrinks, layouts
   reflow. Test in every slice's golden set, enforced by `verify-targets`.
4. **A platform service is absent**: no haptics, no share surface, no file
   dialog (a television, a sandbox, a minimal Linux session). Expected: the
   control is not offered or takes its alternative; nothing crashes or hangs.
   Test in F-07 against `NullPlatform` with every capability off.
5. **The application is suspended mid-motion and resumed minutes later.**
   Expected: every motion is at its target, no indicator is spinning for work
   that ended, and no frame is requested at rest. Test in F-04 and F-12.

## 1. Phases

```
M  Mandate ─────────────► rulings on D-1 … D-11 (given 2 Dec 2026); names reserved
S  Spikes  ─────────────► evidence; export needs; go or no-go          (no component is written)
        └─► P-1  one core proposal ─► core release
F  Foundation ──────────► the workspace, engines, hosts, catalogue app  (waits on P-1 for generated data)
C  Component slices D–P ► the catalogue's 284
N  Native slices ───────► the 30 native entries, 16 native blocks       (waits on P-1's X-3, X-4)
T  Television pass ─────► room forms, focus, the television matrix       (waits on X-6)
A  Sound ───────────────► prismata-sound                                 (waits on X-7; optional)
H  Hosts ───────────────► embedding packages, islands
Q  Documentation
R  Release evidence ────► 1.0
```

- **S runs in parallel** across four pairs and is the only phase allowed to
  write throwaway code. Nothing from a spike is carried into the workspace
  without going through an F entry.
- **F starts before P-1 lands** on everything that does not need core's new
  exports: the workspace, CI, the renderer, the shell, the platform backends.
  It reads core's existing JSON through `prismata-codegen` meanwhile.
- **C slices start when F's exit gate is green on the desktop systems**, at the
  tiers of §12 (macOS in hand; Windows and Linux on CI runners). Mobile and
  television hosts finish behind them in simulators, emulators and the Pixel 6
  Pro; device captures for systems with no host come back from beta testers
  and are never waited for.

## 2. Milestones

| # | Milestone | Exit criteria |
|---|---|---|
| M0 | **Mandate** | Meridian has ruled D-1 to D-11: **done, 2 December 2026, all as recommended**. Repository: **created by Meridian, 2 December 2026** (`boomerbowser/prismata-rust`, empty). Crate names: **not yet claimed** |
| M1 | **Spikes complete** | S-01 to S-14 each have a written finding with captures, at the strongest tier of §12 in hand; what only a device can show is written as a beta checklist, not waited for. Every **unknown** in the design is now **stated** or has a decided fallback. `export-needs.md` is final and P-1 is open. A go or no-go on each host and device class is recorded |
| M2 | **First light** (re-based by §12) | The baseline's material stack (Plastic, Frost, Resin, Haze, Stone, Mirage under a dialog, a Frost panel over a scrolling list, every fallback) drawn by `prismata-render` on one device of every system, captured beside the approved baseline, with frame times |
| M3 | **Foundation alpha** | F's exit gate: `Button`, `TextInput`, `Select`, `Dialog`, `List` and `Navigation` work in all their forms in the catalogue application on Windows, Linux and macOS, with every gate of design 09 §6 running in CI. Published as `0.1.0-alpha` |
| M4 | **Desktop beta** | Slices D to P `implemented` on Windows, Linux and macOS in the status record |
| M5 | **Phone and tablet beta** | The same on iOS, iPadOS and Android, with the native slices; assistive-technology walk-throughs recorded |
| M6 | **Television beta** | The room forms on tvOS and Android TV |
| M7 | **1.0** | Release evidence complete (R); the unsafe review done; Meridian's call |

## 3. Sizing

These are estimates for planning a team, not commitments. They assume
engineers fluent in Rust, at least two with GPU experience and one per mobile
platform, and they are re-based at M1, when the spikes have replaced the
unknowns. A week is one engineer for one week.

| Work | Entries | Estimate |
|---|---|---|
| Spikes | S-01 to S-14 | 44 to 61 weeks, across four pairs: about 7 to 8 calendar weeks (S-14 adds 4 to 6) |
| Foundation: workspace, codegen, core, motion | F-00 to F-04 | 30 to 40 |
| Foundation: scene, renderer, materials, optics | F-05, F-06 | 35 to 50 |
| Foundation: platform backends, five systems | F-07 | 40 to 55 |
| Foundation: UI runtime, layout, focus, gestures, scroll | F-08, F-09 | 35 to 45 |
| Foundation: text, input methods, accessibility | F-10, F-11 | 35 to 50 |
| Foundation: shell, testkit, catalogue app, CI | F-12 to F-14 | 25 to 35 |
| Component slices D to P | C-D to C-P | 150 to 200 (about three days an entry, charts and the editor more) |
| Native slices | N-A, N-B | 30 to 40 |
| Television pass | T | 15 to 20 |
| Sound | A | 8 to 12 |
| Embedding hosts and islands | H-1 to H-4 | 25 to 35 |
| Documentation | Q | 15 to 20 |
| Device evidence and walk-throughs | R, and within each slice | 35 to 45 |
| **Total** | | **About 520 to 700 weeks** |

With the eighteen engineers of §4 that is roughly 10 to 13 calendar months to
M7. It does not divide evenly: the spikes and the foundation gate everything
else, and only the component slices run three squads wide. The largest
uncertainty is the
foundation's accessibility and text-input work on iOS and tvOS (design 08 §3),
which S-02 sizes.

## 4. Team

Meridian confirmed the shape on 2 December 2026 (D-11): one foundation squad
first, then three squads on component slices. The foundation squad works as two
halves, engine and platform. The headcounts below were not put for ruling and
are the plan's estimate.

| Squad | Phase | People | Owns |
|---|---|---|---|
| **Foundation: engine** | S, F | 4 | Core, codegen, motion, scene, renderer |
| **Foundation: platform** | S, F, H | 4 | Platform backends, text input, accessibility, shell, embedding. One person each for Apple, Android, Windows and Linux |
| **Components A** | F, C | 3 | UI runtime, layout, inputs, forms, typography |
| **Components B** | C, N | 3 | Navigation, overlays, data display, feedback, screens, blocks, the native slices |
| **Components C** | C | 2 | Charts, media, commerce, editor |
| **Quality** | all | 2 | Testkit, gates, CI, the simulators and in-hand devices, the beta programme (§12), captures, walk-through records |
| **Design** | all | 2 | Form reviews against the baseline, the television treatment, the sound set, the catalogue application's content |

Each squad has one reviewer from another squad on every pull request, and the
Quality squad owns the gates so that no squad can relax its own.

## 5. The repository

Created by the team at M0, as `prismata-rust` beside the other repositories.
This planning folder becomes its start.

```
prismata-rust/
  Cargo.toml                  workspace; lints as errors; shared versions
  rust-toolchain.toml         the pinned toolchain; MSRV checked separately
  deny.toml                   licences, advisories, sources (Q-3, Q-5)
  crates/
    prismata/                 facade
    prismata-core/
      src/generated/          committed, never edited (verify-generated)
      src/{resolver,palette,state,spring,fidelity,tier,device}.rs
      tests/conformance.rs    core's vectors
    prismata-motion/          spring, track, channel, tier, budget, gesture, presence, layout, shared
    prismata-scene/           strata, surface nodes, shapes, text runs, images
    prismata-text/            shaping, editing, fonts
    prismata-render/
      src/content/            the ContentRasterizer trait and its backend
      src/compositor/         strata, pyramid, surface pass, shadows, focus, fade
      src/shaders/*.wgsl      materials, lens, and the four optical shaders
      src/software/           the CPU path
    prismata-a11y/
    prismata-platform/
      src/{apple,android,windows,linux,null}/
      android/                the Kotlin shim, built into the AAR
    prismata-ui/
      src/{view,element,layout,focus,input,gesture,scroll,overlay,form,intl}/
      src/components/<category>/<entry>.rs      one file per catalogue entry
    prismata-charts/  prismata-media/  prismata-commerce/  prismata-editor/  prismata-blocks/
    prismata-sound/
    prismata-shell/
    prismata-embed/           C ABI; swift/ (Swift package); android/ (AAR); windows/
    prismata-bevy/  prismata-egui/  prismata-iced/
    prismata-testkit/
    prismata-codegen/
  apps/
    catalogue/                the catalogue application, with ios/, android/, tvos/ wrappers
  xtask/                      every gate, as `cargo xtask <gate>`
  templates/                  what `cargo prismata new` writes
  docs/                       this folder
  fuzz/                       targets and corpora
  evidence/                   captures and walk-through records, by release
```

One file per catalogue entry keeps a slice's work reviewable one entry at a
time, and lets `verify-catalogue` map files to entries mechanically.

## 6. Continuous integration

| Pipeline | Runs on | Does |
|---|---|---|
| **Commit** | Linux, Windows and macOS runners | Format; lints as errors; build every crate and feature combination that is supported; unit, property, conformance, golden-image, accessibility-snapshot and input-script tests on the software renderer; `lint-tokens`, `lint-panics`, `verify-generated`, `verify-supply`, `verify-semver` |
| **Pull request** | The above, plus runners with GPUs | The renderer suite on Direct3D 12, Vulkan and Metal with validation layers; the fault-injection suite; a timed fuzz run; the performance thresholds; cross-compilation for every mobile and television target; the catalogue application built for the iOS and tvOS simulators and the Android emulator, launched, and its smoke script run |
| **Nightly** | This Mac, the Pixel 6 Pro, the simulators and emulators (§12) | The catalogue application installed on each device of the matrix in release mode; captures; the soak run; long fuzzing; Miri and sanitizers on the unsafe crates |
| **Release** | All | `verify-bundled` from the packaged crates for every target; the bill of materials; the status record generated from this build; publication |
| **Follow core** | On core's release dispatch | Regenerate from the new core, open a pull request, run everything. The same automation Prismata React uses (`follow-prismata.yml`) |

There is no device lab (ruled 2 December 2026, §12). The nightly run uses
what is in hand: this Mac (macOS on Metal, and the iOS, iPadOS and tvOS
simulators), the Android emulator's phone, tablet, foldable and television
images, and the Pixel 6 Pro over the debug bridge. The **Beta** pipeline
below takes the rest of the matrix of design 09 §7 to testers.

| Pipeline | Runs on | Does |
|---|---|---|
| **Beta** | The release pipeline, at the end of every slice | Release binaries of the catalogue application for every system; distributed to Meridian's beta testers (§12.3); each carries the checklist for its slice and the report bundle (§12.4) |

## 7. Definition of done, for an entry

A component entry is `implemented` when the eight things of design 05 §3.2
exist and pass, from a release build. A foundation entry is done when its
"done when" is met and every gate it enables runs in CI. Nothing is done on a
developer's machine alone.

## 8. Working agreements

- **`main` is linear** and always releasable. Work is on short branches behind
  pull requests; force-pushing shared branches is not part of any flow.
- **Each pull request** names its entry, shows before and after captures for
  anything visible, and has a reviewer from another squad.
- **A defect is recorded** in `docs/open-issues.md` when it is noticed, not
  when it is fixed.
- **A gap in core** is added to `export-needs.md`, and the entry that needs it
  waits or takes the recorded interim. The value is never copied.
- **The status record** (`libraries/status/rust.json` in core, P-2) is
  generated from a build, never written by hand.
- **Rulings** from Meridian are written into `docs/requirements.md` with their
  date, in the words given.

## 9. Risks

| # | Risk | Likelihood | Impact | Mitigation | Owner |
|---|---|---|---|---|---|
| R-1 | The accessibility adapter for iOS and tvOS is not ready when the phone slices need it | High | Phone and television builds cannot be called accessible | S-02 decides early; the fallback is designed (design 08 §3) and sized into F-11 | Platform |
| R-2 | Soft-keyboard text input through the windowing crate is insufficient | Medium | Text fields on phones | The platform backend's own bridge is the designed path for `prismata-embed` anyway; S-02 measures the shell | Platform |
| R-3 | No single content renderer meets all five criteria on every backend | Medium | Text quality or television support | `ContentRasterizer` is a trait: two backends may ship, chosen per target | Engine |
| R-4 | The material stack is too slow on stick-class televisions and low-end phones | High | Those devices | Expected: they resolve to `lite` by rule. S-04 confirms `lite` holds the frame rate there | Engine |
| R-5 | The view model's generics make builds slow | Medium | Developer experience | S-08 measures; type erasure at component boundaries is designed in | Components A |
| R-6 | ~~Meridian declines D-2, the hosted approach~~ | — | — | **Closed:** D-2 was confirmed on 2 December 2026 | Lead |
| R-7 | P-1 is slow, or core's review drops a native entry Meridian accepted in D-6 | Medium | N, T and A phases | The C slices do not wait: forms are built with their entries on interim recipes. A declined entry's public type is not exported; a declined form falls back to the regular form | Lead |
| R-8 | A dependency's licence or maintenance changes | Medium | One crate | Every dependency is behind one wrapping crate; `verify-supply` on every commit | Quality |
| R-9 | Parity drifts from the approved baseline while everything stays green | Medium | The product's identity | `verify-appearance` compares with the baseline, never with tokens (R-13); a designer reviews each slice's captures | Design |
| R-10 | ~~The device lab is not ready~~ Replaced on 2 December 2026: there is no device lab (§12) | — | — | See R-15 and R-16 | Quality |
| R-17 | Compositing a native material between two GPU layers costs frames, or the layers drift apart in motion | Medium | Native materials on Apple systems and Windows | S-14 measures it; a per-window limit on native surfaces (design 02 §11.5); the Prismata path takes over past it | Engine |
| R-18 | A vendor restyles its material in a new system version | High (Apple did in 2025) | The native flair on that system | Mappings are reviewed per major version; an unreviewed version takes the Prismata path until its review (design 02 §11.3) | Design |
| R-15 | A defect that only a real GPU driver, a real screen reader or a real television shows is found late, by a beta tester | High | Systems with no host: Windows and Linux GPUs, iPhone and iPad hardware, Apple TV, Android TV | Software paths and simulators on every commit; a beta build every slice; the beta report bundle (§12.4); a patch release within the slice that follows; fidelity fallbacks that degrade instead of failing | Quality |
| R-16 | Beta coverage is thin or irregular: a system gets no report in a release | Medium | That system's evidence | Each release lists, per system, which reports came back; a system with none is labelled `built` or `verified-simulated`, never more; Meridian is told before M7 | Quality | Quality |
| R-11 | Scope: 314 entries on eight systems | High | Schedule | Slices are independently shippable; the alpha, beta and 1.0 stages each have a stated subset | Lead |
| R-12 | A rich-text engine comparable to React's does not exist in Rust | High | `rich-text-surface`, `editor-block` | The editor is its own optional crate, sized apart, built on the text stack; its Markdown variant first | Components C |
| R-13 | Synthesised sound is judged not good enough | Medium | The sound set | The engine plays recorded buffers too; the recipe can point at a sample core ships (design 07 §4.4) | Design |
| R-14 | Stores reject an application for a private API or a missing declaration | Low | Adopters | Only public APIs are bound; templates carry the declarations; `verify-bundled` runs the stores' own validators where they exist | Platform |

## 10. Releases

- Every crate in the workspace is published together at one version.
- `0.1.0-alpha` at M3; alphas per slice; `0.x` betas at M4 to M6; `1.0.0` at
  M7.
- The first publication of each crate name is done by a person at Meridian
  with the registry account, as the npm packages were. Later releases come
  from CI on a tag.
- The Swift package and the Android AAR are versioned with the crates and
  published from the same tag.
- After a core release, the follow pipeline opens the adoption pull request
  within the hour; a core release that changes a recipe is adopted in a patch
  release once the captures have been re-reviewed.

## 11. Not done, and not to do

- The repository exists, empty (created by Meridian on 2 December 2026). No
  crate name is claimed, and no manifest or line of library code is in it.
  The first push and the names are M-0's remaining steps.
- Nothing in `prismata-design-system` or `prismata-react` was changed by this
  plan.
- No spike's code is merged into the workspace.
- No component is written before F's exit gate.
- Nothing in `export-needs.md` is built ahead of core's ruling.
- No version number, licence or capability of a third-party crate is taken
  from this document. F-00 reads them on the day.

## 12. Evidence without devices (ruled 2 December 2026)

Meridian does not have the hosts of the device matrix, and ruled that the
library is developed for them anyway: beta testers of release binaries test
the systems that have no test-ready host, and **development does not wait for
them** (`requirements.md`, "Development without test devices"). This section
is how every entry, milestone and gate reads that ruling. Where an entry
elsewhere says "on a device", read it through this section.

### 12.1 The evidence tiers

| Tier | Where it runs | What it can show | What it cannot | In hand |
|---|---|---|---|---|
| **E1 · Built** | Cross-compilation from one Mac for every target of every system | The code compiles for that system | Anything about running | Yes. The spike crates already build for all twelve targets, tvOS included (`docs/spikes/S-06-generation.md`) |
| **E2 · Headless** | CI runners for Linux, Windows and macOS, and Linux containers on the Mac. The software renderer; Direct3D 12 through WARP on Windows runners; Vulkan through lavapipe and OpenGL ES through llvmpipe on Linux | Behaviour, layout, conformance, golden images, accessibility-tree snapshots, input scripts, fault injection, each GPU API's code path | A real GPU's driver, a real screen reader's speech, a real screen | Once the repository has CI (F-01) |
| **E3 · Simulated** | Xcode's iOS, iPadOS and tvOS simulators (27.2 installed); the Android emulator's phone, tablet, foldable and television images | Lifecycle, safe areas, keyboards, forms, focus and remote navigation, the services a simulator implements, the tree as the system's Accessibility Inspector reads it, TalkBack in the emulator | Real GPU timing, VoiceOver speech on iOS and tvOS, haptics, real sensors | Yes |
| **E4 · Device in hand** | This Mac (macOS, Metal, VoiceOver); the Pixel 6 Pro (Android phone, a real Vulkan and OpenGL ES GPU, TalkBack, haptics) | Everything, for those two systems | Other systems | Yes |
| **E5 · Beta** | Meridian's beta testers, on release binaries | Real devices of every class: appearance, frame time, screen-reader walk-throughs, remotes, speakers | Timing: it arrives after the code | Supplied by Meridian |

### 12.2 The rules

1. **Nothing waits for E5.** An entry is done when its checks pass at the
   strongest tier in hand for each system (E4 where there is a device, E3
   where there is a simulator, E2 otherwise). Its E5 checklist is written and
   ships with the next beta build.
2. **Every claim carries its tier.** The status record, the catalogue
   application's device panel and every evidence file record, per system:
   `verified-device`, `verified-simulated`, `verified-headless`, `built`, and
   `beta-reported` when a tester's report has come back. Nothing claims more
   than its tier (AGENTS.md: nothing simulated is presented as working on a
   device).
3. **A beta finding is a defect.** It goes into `docs/open-issues.md` with its
   report, the entry it belongs to and its severity, and is fixed in the next
   beta. A crash, an accessibility blocker or an illegible surface blocks the
   next stage of §10, not the slices in flight.
4. **The approved baseline still rules appearance.** Captures from E4 and E5
   are compared with it. E2's software renderer is compared with its own
   goldens, never presented as appearance evidence.

### 12.3 Binaries for beta testers

Built by the release pipeline from the packaged crates, never from a
developer's machine:

| System | Binary | Channel | What Meridian supplies |
|---|---|---|---|
| Windows 10 and 11 (x64, Arm64) | Zip of the catalogue application; MSIX later | Download | A code-signing certificate before 1.0 (optional for beta; unsigned builds show a SmartScreen warning) |
| Linux | Tarball and AppImage | Download | Nothing |
| macOS | Notarised application | Download | Apple Developer Program membership |
| iOS, iPadOS, tvOS | TestFlight builds | TestFlight invitation | Apple Developer Program membership; testers' Apple IDs |
| Android phone, tablet, television | Signed APK; Play internal testing if wanted | Download or Play | A Play Console account only if Play is used |

These accounts were ruled on 2 December 2026 (S11-4); a person with Meridian's accounts sets them up.

### 12.4 What a tester does

The catalogue application carries the slice's checklist and a **report
bundle** it can export: device, system version, GPU and fidelity resolved,
frame-time log, the captures the checklist asks for, and the tester's notes.
The bundle is a file the tester attaches to an issue. The library sends
nothing anywhere (design 09 §8). A walk-through with a screen reader follows the script of
design 08 §3 and is recorded in the bundle's template.

### 12.5 The milestones, re-based

| Milestone | Was | Now |
|---|---|---|
| M2 First light | The material stack on one device of every system | Metal on this Mac (E4); Vulkan and OpenGL ES on the Pixel 6 Pro (E4); Direct3D 12 through WARP and Vulkan through lavapipe on CI (E2). The first beta brings Direct3D 12 and desktop Vulkan hardware captures |
| M3 Foundation alpha | Windows, Linux and macOS in CI | Unchanged, at E2 for Windows and Linux and E4 for macOS; the alpha binaries go to beta testers |
| M4 Desktop beta | Slices implemented on the three desktops | The same at E2/E4; beta builds out for each slice |
| M5 Phone and tablet beta | iOS, iPadOS and Android, with walk-throughs | iOS and iPadOS at E3, Android at E4; TestFlight and APK betas; walk-throughs on iOS and iPadOS come from testers |
| M6 Television beta | tvOS and Android TV | Both at E3; betas to testers |
| M7 1.0 | Release evidence complete | Meridian's call. A system reaches 1.0 only with a beta report from one current and one older device and no open blocker; otherwise it ships labelled preview (S11-5, ruled 2 December 2026) |
