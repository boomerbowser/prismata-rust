# Prismata Rust: development plan

21 December 2026. Remade against `@prismata/core` 4.0.0 on Meridian's
instruction of the same day (`requirements.md`, "Revising the plan for core
4.0"). It replaces the plan of 2 December 2026, which read core 3.2.1 and the
web's screenshots as the baseline, and is kept in
[`superseded/development-plan-2026-12-02.md`](superseded/development-plan-2026-12-02.md).
Sections 1 to 12 keep their numbers, so references such as "plan §12" still
hold. A separate agent works through this plan (§14).

**Goal:** build Prismata Rust, a hosted component library that draws the Sketch
baseline on Windows, Linux, macOS, iOS, iPadOS, tvOS, Android and Android TV,
renders every entry of core's component model, and meets the library contract,
to the design in `docs/design/`.

**Architecture:** unchanged. One Cargo workspace of layered crates.
`prismata-core` holds generated data and ported arithmetic. Above it sit the
engines (motion, scene, text, rendering, accessibility); components above
them; platform backends and hosts at the edge. The library owns its tree and
layout, its paint and its accessibility tree; a host supplies the surface and input,
plus platform services.

**Stack:** Rust (edition 2024); wgpu; `vello_gpu` with `vello_cpu` as the content
renderer (S-05); Taffy; Parley; AccessKit; ICU4X; winit in the standalone shell;
the `objc2`, `jni`/`ndk` and `windows` binding crates; a small Java shim and a
Swift package for embedding. Versions and licences are in
[`dependencies.md`](dependencies.md) (F-00).

**Spec:** the Sketch baseline first (§13.1), then core 4.0.0, then the design in
[`design/00-overview.md`](design/00-overview.md) to
[`design/09-robustness-and-quality.md`](design/09-robustness-and-quality.md),
[`disposition.md`](disposition.md) and [`export-needs.md`](export-needs.md). The
design was written against 3.2.1; entry U-2 revises it, and until a design file
carries its "Revised against core 4.0.0" banner, the baseline and core win
wherever it disagrees with them. What changed is in
[`core-4.0-gap.md`](core-4.0-gap.md). The entries are in
[`handoff-entries.md`](handoff-entries.md); each is written so that an agent
can carry it out with the entry, the design and the sources it names in front
of it and nothing else.

**Core read:** `@prismata/core` 4.0.0, `v4.0.0` at `4c3769c` (20 December
2026). The library is generated from 5.11.0 since 26 December 2026, and was first from
5.0.1 (`v5.0.1` at `52818ff`) since entry U-9: 5.0 only renames, so what this plan says of 4.0 holds.

## Global constraints

Every entry's requirements include these.

- **No value is typed in.** Colours, lengths, durations, alphas, frequencies
  and levels come from generated code. `lint-tokens` fails a literal.
- **The Sketch baseline is the acceptance standard.** Appearance is compared
  with the baseline's pictures (§13.1): the 34 conformance pictures in core's
  git, and the board exports, which exist on this Mac only. The library
  draws what the baseline draws, with as few compromises as each platform
  allows; whatever it cannot match is listed with the size of the difference
  (R-60). Following the baseline is never a question. A deliberate departure
  (a native material, an availability other than the model's, a missing
  state) needs Meridian's ruling.
- **The baseline is read, never changed (R-64).** Nothing in this repository
  edits or rebuilds core's `baseline/`. No baseline picture is copied into this
  repository or a crate: gates fetch them at the pinned tag and check them
  against `reference-hashes.json`.
- **The component model is the specification of every component.** An entry
  renders `pkg/tokens/components/` (role, parts, patterns, layout, the state
  family of each state, motion, availability); the catalogue record adds
  anatomy and semantics, with the benchmarks. A state is drawn by its family from
  `states.json`, on the material.
- **Nothing new without the baseline and core.** A component, recipe, tier,
  scale, sound or haptic that core has not published is not built
  (`export-needs.md`). Additions are drawn in the baseline first, then carried
  into core, then here (R-28, B-10). The interim is the nearest existing recipe,
  named in design 03 §11, and recorded.
- **Registers decide availability and technique.** Each system's
  `platforms/<os>.json` says how a material is drawn and which entries differ
  from `prismata`. A role mapping or technique marked `proposed` is not ruled
  and is not built on as settled.
- **A device form is part of its entry** (design 05 §1), built with the entry on
  existing surfaces and interim recipes. Only the standalone public component
  waits on core.
- **One material implementation, one motion engine.** Components wear them. A
  native material may render a surface only where the system's register
  records a reviewed technique (B-9; design 02 §11); Prismata's own rendering
  is always built and always available beneath it.
- The rules the baseline carries hold: the five overlays (Glimmer the
  default; Mirage is only the family's name); Haze and Stone never on Plastic,
  and on Frost only inside a frame; controls at 44pt; the spacing floors;
  icons from the record's set; dark mode drawn for itself; motion that stays
  visible and meets T-1 to T-5.
- **No panic, on any input.** The lints of design 09 §2 are errors.
- **Focus rings only for keyboard, remote, switch and programmatic focus.**
- **Nothing moves, sounds or draws at rest.** Ambient motion is withdrawn
  (CONTRACT §8).
- **Sound is off unless the product turns it on**, and haptics follow the
  system.
- **Published releases only.** No git or forked dependency unless its change is
  under upstream review (Q-5). No paid or copyleft licence (Q-3).
- **Unsafe code only in** `prismata-render`, `-platform`, `-embed` and
  `-sound`, each block with its invariant.
- **Evidence from release builds, at the strongest tier in hand** (§12). Every
  claim names its tier; a simulator or a software renderer is never reported as
  a device.
- **Nothing simulated.** No stubbed component or service is presented as
  working.
- **Core, its baseline and Prismata React are not edited from this
  repository.** Requests go through P-1 and P-3; a pull request to core is
  opened only after Meridian says yes to it.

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
   and long-worded.** Expected: nothing clips, no target shrinks below 44pt, no
   floor is crossed, layouts reflow. Test in every slice's golden set, enforced
   by `verify-targets` and `verify-floors`.
4. **A platform service is absent**: no haptics, no share surface, no file
   dialog (a television, a sandbox, a minimal Linux session). Expected: the
   control is not offered or takes its alternative; nothing crashes or hangs.
   Test in F-07 against `NullPlatform` with every capability off.
5. **The product changes its palette and atmosphere, and picks another
   overlay, while a dialog is arriving, and the application is then suspended mid-motion.** Expected: the
   dialog arrives on the new values without a jump, every motion is at its
   target on resume, no indicator spins for work that ended, and no frame is
   requested at rest. Test in F-04, F-06 and F-12.

## 1. Phases

```
M  Mandate ─────────────► rulings D-1 … D-11 (2 Dec 2026); names reserved     (done)
U  Core 4.0 adoption ───► pinned to 4.0.0; codegen, ports, vectors, scene and motion
                          on 4.0; design, disposition, export needs and evidence plan re-based
S  Spikes  ─────────────► evidence; go or no-go                               (no component is written)
        └─► P-1 core export request ─► core release
        └─► P-3 register entries for six systems ─► Meridian's rulings
        └─► U-8 baseline additions (native, television, sound, haptics) ─► Meridian's approval
F  Foundation ──────────► the workspace, engines, hosts, catalogue app
C  Component slices D–P ► the model's 284
N  Native slices ───────► native entries and blocks, once drawn in the baseline and in core
T  Television pass ─────► room forms, focus, the television matrix
A  Sound ───────────────► prismata-sound                                       (optional)
H  Hosts ───────────────► embedding packages, islands
Q  Documentation
R  Release evidence ────► 1.0
```

- **U comes first.** Nothing else is worked on until U-0 and U-1 are merged,
  because every crate above `prismata-core` reads what they generate. U-2 to
  U-8 may run in any order after them; each entry they gate says so.
- **S runs alongside F.** Open spikes (S-01 to S-04, S-08 to S-10, S-14) are
  the only work allowed to write throwaway code. Nothing from a spike is
  carried into the workspace without going through an F entry.
- **F does not wait on P-1** for anything core already publishes. It reads
  core 4.0's files through `prismata-codegen` (the adapter, B-13) and switches
  to typed exports when X-1 lands.
- **C slices start when F's exit gate is green on the desktop systems**, at the
  tiers of §12. Mobile and television hosts finish behind them.

## 2. Milestones

| # | Milestone | Exit criteria |
|---|---|---|
| M0 | **Mandate** | **Done, 2 December 2026.** D-1 to D-11 ruled; the repository created; all 24 crate names on crates.io |
| M0.4 | **On core 4.0** | U-0 to U-8 merged: generated from 4.0.0, every port's vectors from 4.0.0, the scene and motion on 4.0's data, the design files bannered "Revised against core 4.0.0", the disposition and export needs re-based, the conformance gate defined against the baseline's pictures, with native tolerances proposed; the baseline additions drawn and put to Meridian (U-8) |
| M1 | **Spikes complete** | S-01 to S-14 each have a written finding at the strongest tier in hand; what only a device can show is a beta checklist. Every **unknown** in the design is **stated** or has a decided fallback. P-1 and P-3 are open. A go or no-go on each host and device class is recorded |
| M2 | **First light** | The baseline's material stack (Plastic, Frost, Resin, Haze, Stone, the five overlays under a dialog, a Frost panel over a scrolling list, every fallback) drawn by `prismata-render`, compared with the baseline's pictures, with frame times, at the tiers of §12.5 |
| M3 | **Foundation alpha** | F's exit gate: `button`, `text-input`, `select`, `dialog`, `list` and the navigation entries work in all their forms in the catalogue application on Windows, Linux and macOS, with every gate of design 09 §6 running in CI. Published as `0.1.0-alpha` |
| M4 | **Desktop beta** | Slices D to P `implemented` on Windows, Linux and macOS in the status record |
| M5 | **Phone and tablet beta** | The same on iOS, iPadOS and Android, with the native slices that core has published; assistive-technology walk-throughs recorded |
| M6 | **Television beta** | The room forms on tvOS and Android TV |
| M7 | **1.0** | Release evidence complete (R); the unsafe review done; Meridian's call |

## 3. Sizing

The 2 December plan sized the work for a team of eighteen
([superseded](superseded/development-plan-2026-12-02.md) §3). This plan is
worked by an agent (§14), so those weeks do not apply. The size of the work is
stated by entries: 9 U entries, 11 spikes not yet closed, 3 shared entries, 15 foundation
entries, 13 component slices covering 284 model entries, and the N, T, A, H, Q
and R phases. Meridian ruled on 21 December that the agent completes the plan
itself (§13.3, ruling 4), so no team size or weeks are estimated.

## 4. Team

On 21 December 2026 Meridian ruled: "the agent is expected to complete this
task themselves." The agent works every entry, in the order of §14, one at a
time, through to the release evidence of R; 1.0 itself is Meridian's call
(M7). What only a person can do stays with a person. That covers captures on
devices the agent cannot reach and S-10's listening sessions. Anything that
needs Meridian's accounts stays with them too. The squad shape of 2 December (D-11) applies only if a
team joins later.

## 5. The repository

`boomerbowser/prismata-rust`, created by Meridian on 2 December 2026. The
workspace holds `prismata-core`, `prismata-codegen`, `prismata-motion`,
`prismata-scene` and `xtask`; the rest of the layout below is added by the
entry that builds each crate.

```
prismata-rust/
  Cargo.toml                  workspace; lints as errors; shared versions; the pinned core release
  rust-toolchain.toml         the pinned toolchain; MSRV checked separately
  deny.toml                   licences, advisories, sources (Q-3, Q-5)
  crates/
    prismata/                 facade
    prismata-core/
      src/generated/          committed, never edited (verify-generated)
      src/{resolver,palette,state,spring,fidelity,modality,presets,preferences}.rs
      tests/vectors/          core's behaviour, generated from the pinned release
    prismata-motion/          spring, track, channel, tier, budget, gesture, presence, layout, shared
    prismata-scene/           strata, surface nodes, shapes, text runs, images
    prismata-text/            shaping, editing, fonts
    prismata-render/
      src/content/            the ContentRasterizer trait and its vello backends
      src/compositor/         strata, pane blurs, surface pass, shadows, focus, fade
      src/shaders/*.wgsl      materials, refraction, the optical shaders
      src/software/           the CPU path
    prismata-a11y/
    prismata-platform/
      src/{apple,android,windows,linux,null}/
      android/                the Java shim, built into the AAR
    prismata-ui/
      src/{view,element,layout,focus,input,gesture,scroll,overlay,form,intl}/
      src/components/<category>/<entry>.rs      one file per model entry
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
  evidence/                   captures and walk-through records, by release (never baseline pictures)
```

One file per model entry keeps a slice's work reviewable one entry at a time,
and lets `verify-catalogue` map files to entries mechanically.

## 6. Continuous integration

| Pipeline | Runs on | Does |
|---|---|---|
| **Commit** | Linux, Windows and macOS runners | Format; lints as errors; build every supported crate and feature combination; unit, property, conformance, golden-image, accessibility-snapshot and input-script tests on the software renderer; `lint-tokens`, `lint-panics`, `verify-generated`, `verify-conformance`, `verify-timing`, `verify-supply`, `verify-semver` |
| **Pull request** | The above, plus runners with GPUs | The renderer suite on Direct3D 12, Vulkan and Metal with validation layers; `verify-appearance` against the baseline's pictures; the fault-injection suite; a timed fuzz run; the performance thresholds; cross-compilation for every mobile and television target; the catalogue application built for the iOS and tvOS simulators and the Android emulator, launched, and its smoke script run |
| **Nightly** | This Mac, the Pixel 6 Pro, the simulators and emulators (§12) | The catalogue application installed in release mode; captures; the soak run; long fuzzing; Miri and sanitizers on the unsafe crates |
| **Release** | All | `verify-bundled` from the packaged crates for every target; the bill of materials; the status record generated from this build; publication |
| **Follow core** | On core's release | Fetch the new release by version and integrity, regenerate, regenerate the vectors, open a pull request, run everything. Adopting a major version is a U phase of its own, planned before it is merged |
| **Beta** | The release pipeline, at the end of every slice from the first alpha (M3) on | Release binaries of the catalogue application for every system, to Meridian's beta testers (§12.3), each with its slice's checklist and the report bundle (§12.4) |

The conformance pictures are fetched at the pinned core tag from core's
repository, checked against `baseline/record/reference-hashes.json`, and held
in the CI cache only. Until core's release bundle carries them (X-11), that
fetch is the one place this repository reads core outside the npm package. The
board exports in `baseline/exports/v49/` are not in git (core ignores
`exports/`): they exist on this Mac only, are read there for review at E4, and
never enter CI or this repository.

## 7. Definition of done, for an entry

A component entry is `implemented` when the eight things of design 05 §3.2
exist and pass from a release build, and its appearance matches the baseline: its
conformance picture within the native tolerance once Meridian rules the values
U-7 proposes (§13.3, ruling 3), and until then by a side-by-side Meridian
sees, as `04-verification.md` says, where one
exists, otherwise its board in the v49 exports, reviewed on this Mac. A
difference is listed with its size, and Meridian has seen it. A foundation entry is done when
its "done when" is met and every gate it enables runs in CI. Nothing is done on
a developer's machine alone.

## 8. Working agreements

- **`main` is linear** and always releasable. Work is on one short branch per
  entry (or per slice of an entry) behind a pull request, rebased, never
  force-pushed once shared.
- **Each pull request** names its entry, shows before and after captures for
  anything visible beside the baseline's picture, and passes CI before merging.
- **A defect is recorded** in `docs/open-issues.md` when it is noticed, not
  when it is fixed.
- **A gap in core** is added to `export-needs.md`, and the entry that needs it
  waits or takes the recorded interim. The value is never copied.
- **The status record** (`libraries/status/rust.json` in core, P-2) is
  generated from a build, never written by hand.
- **Rulings** from Meridian are written into `docs/requirements.md` with their
  date, in the words given, before anything is built on them.
- **Progress** is kept in the entry's Status line and in `docs/spikes/LEDGER.md`
  (one line per finished step, every deviation a `Ruling:` line with its cost
  if wrong), so work survives a lost context.

## 9. Risks

The Owner column names the area of the work. Under §13.3's ruling 4 the agent
owns every risk.

| # | Risk | Likelihood | Impact | Mitigation | Owner |
|---|---|---|---|---|---|
| R-1 | **Closed.** The accessibility adapter is ready for iOS (S-02) and does not serve tvOS, where the library writes its own elements (S-03) | Medium | Phone and television builds cannot be called accessible | S-02 decides early; the fallback is designed (design 08 §3) and sized into F-11 | Platform |
| R-2 | **Closed by S-02.** Soft-keyboard text input through the windowing crate is insufficient, and phones use the library's own view | Medium | Text fields on phones | The platform backend's own bridge is the designed path for `prismata-embed`; S-02 measures the shell | Platform |
| R-3 | ~~No single content renderer meets all five criteria~~ Settled by S-05 (`vello_gpu` + `vello_cpu`, Q-S05-1), the Pixel's runs included | Low | Text quality | `ContentRasterizer` stays a trait | Engine |
| R-4 | The material stack, now with glass refraction and depth, is too slow on stick-class televisions and low-end phones | High | Those devices | They resolve to `lite` by rule. On the Pixel 6 Pro `lite` holds 60 Hz only with outer shadows cached (S-04 §8), so F-06 builds the caches first | Engine |
| R-5 | **Closed by S-08.** The view model's generics make builds slow; deep screens did not compile without erasure at each component | Medium | Developer experience | S-08 measures; type erasure at component boundaries | Components |
| R-7 | P-1 is slow, or core declines a row | Medium | The final form of F-02 to F-04 | The adapter (B-13) carries F; a declined row's dependants take the recorded interim | Lead |
| R-8 | A dependency's licence or maintenance changes | Medium | One crate | Every dependency is behind one wrapping crate; `verify-supply` on every commit | Quality |
| R-9 | Parity drifts from the baseline while everything stays green | Medium | The product's identity | `verify-appearance` compares with the baseline's pictures, never with tokens; every slice's captures are put beside them | Design |
| R-11 | Scope: 284 entries on eight systems, plus whatever the baseline adds | High | Schedule | Slices are independently shippable; the alpha, beta and 1.0 stages each have a stated subset | Lead |
| R-12 | A rich-text engine comparable to React's does not exist in Rust | High | `rich-text-surface`, `editor-block` | The editor is its own optional crate, sized apart; its Markdown variant first | Components |
| R-13 | Synthesised sound is judged not good enough | Medium | The sound set | The engine plays recorded buffers too | Design |
| R-14 | Stores reject an application for a private API or a missing declaration | Low | Adopters | Only public APIs are bound; templates carry the declarations | Platform |
| R-15 | A defect only a real GPU driver, screen reader or television shows is found late, by a beta tester | High | Systems with no host | Software paths and simulators on every commit; a beta build every slice; a patch release within the next slice | Quality |
| R-16 | Beta coverage is thin: a system gets no report in a release | Medium | That system's evidence | Each release lists the reports per system; a system with none is `built` or `verified-simulated`, never more | Quality |
| R-17 | Compositing a native material between GPU layers costs frames, or drifts in motion | Medium | Native materials | S-14 measures it; a per-window limit; the Prismata path past it | Engine |
| R-18 | A vendor restyles its material in a new system version | High | The native flair on that system | Mappings are reviewed per major version in the register | Design |
| R-19 | **New.** Core's typed exports (X-1) and its release bundle (X-11) do not arrive, and the adapter around 4.0's CSS-shaped files grows | Medium | Codegen upkeep; every follow-core | The adapter is one module of `prismata-codegen` with its own tests; P-1 asks for both | Engine |
| R-20 | **New.** Additions for native systems, television, sound or haptics now go through the baseline before core (R-28), so N, T and A start later | Medium | Those phases | Ruled (§13.3, 1): the agent designs and draws them in U-8, or has core's session draw them; the C slices build forms on existing surfaces until Meridian approves the drawings and core publishes them | Lead |
| R-21 | **New.** The register's role mappings stay `proposed`, so accessibility semantics are built on unruled mappings | Medium | F-11 and every slice | Ruled (§13.3, 2): P-3 proposes them from S-01, S-02, S-09 and S-14 evidence as one pull request to core; semantics built before Meridian rules it are labelled provisional | Platform |
| R-22 | **New.** No tolerance is ruled for native conformance (B-7), so "matches the baseline" cannot fail a build | High | Every appearance claim | Ruled (§13.3, 3): U-7 proposes native values first, from measurement; the web's numbers are not a stand-in. Until Meridian rules, the gate runs on the proposed values, marked `proposed`, and each difference also goes to Meridian as a side-by-side | Quality |

R-6 and R-10 were closed on 2 December 2026 and are in the superseded plan.

## 10. Releases

- Every crate in the workspace is published together at one version.
- `0.1.0-alpha` at M3; alphas per slice; `0.x` betas at M4 to M6; `1.0.0` at
  M7.
- The names are reserved (M-0). Releases come from CI on a tag; no one
  publishes by hand.
- The Swift package and the Android AAR are versioned with the crates and
  published from the same tag.
- A core patch or minor release is adopted by the follow pipeline within a
  day, once the captures have been compared with the baseline again. A core
  major release is a U phase.

## 11. Not done, and not to do

- No component is written before F's exit gate.
- No spike's code is merged into the workspace.
- Nothing in `export-needs.md` is built ahead of core's release.
- Nothing is added to the baseline, core or Prismata React from here.
- No version number, licence or capability of a third-party crate is taken
  from this document; F-00 reads them on the day.
- The comment drafted for linebender/vello#2036 stays unposted unless
  Meridian asks for it ("Not now", 4 December 2026).

## 12. Evidence without devices (ruled 2 December 2026)

**Narrowed by Meridian on 21 December 2026** (`requirements.md`, "Testing on
this Mac until 1.0"). Until 1.0, checks run on this Mac, with the simulators
and emulators on it, and on the Pixel 6 Pro. Beta testers start once the first
alpha is released (M3), so no beta build goes out for a slice before then.
Meridian sets up virtual test environments after 1.0. Where a passage below or
in §6 says otherwise, this paragraph wins.

Meridian does not have the hosts of the device matrix, and ruled that the
library is developed for them anyway: beta testers of release binaries test
the systems that have no test-ready host, and **development does not wait for
them** (`requirements.md`, "Development without test devices"). This section
is how each entry, milestone or gate reads that ruling. Where an entry says
"on a device", read it through this section.

### 12.1 The evidence tiers

| Tier | Where it runs | What it can show | What it cannot | In hand |
|---|---|---|---|---|
| **E1 · Built** | Cross-compilation from one Mac for every target of every system | The code compiles for that system | Anything about running | Yes |
| **E2 · Headless** | CI runners for Linux, Windows and macOS, and Linux containers on the Mac. The software renderer; Direct3D 12 through WARP; Vulkan through lavapipe and OpenGL ES through llvmpipe | Behaviour, layout, conformance, golden images, accessibility-tree snapshots, input scripts, fault injection, each GPU API's code path | A real GPU's driver, a real screen reader's speech, a real screen | Yes (F-01) |
| **E3 · Simulated** | Xcode's iOS, iPadOS and tvOS simulators; the Android emulator's phone, tablet, foldable and television images | Lifecycle, safe areas, keyboards, forms, focus and remote navigation, the tree as the system's inspector reads it, TalkBack in the emulator | Real GPU timing, VoiceOver speech on iOS and tvOS, haptics, real sensors | Yes |
| **E4 · Device in hand** | This Mac (macOS, Metal, VoiceOver); the Pixel 6 Pro (Android phone, Vulkan and OpenGL ES, TalkBack, haptics) | Everything, for those two systems | Other systems | Yes |
| **E5 · Beta** | Meridian's beta testers, on release binaries | Real devices of every class | Timing: it arrives after the code | Supplied by Meridian |

### 12.2 The rules

1. **Nothing waits for E5.** An entry is done when its checks pass at the
   strongest tier in hand for each system. Its E5 checklist is written and
   ships with the next beta build.
2. **Every claim carries its tier:** `verified-device`, `verified-simulated`,
   `verified-headless`, `built`, and `beta-reported` when a tester's report has
   come back. Nothing claims more than its tier.
3. **A beta finding is a defect.** It goes into `docs/open-issues.md` with its
   report, the entry it belongs to and its severity, and is fixed in the next
   beta. A crash, an accessibility blocker or an illegible surface blocks the
   next stage of §10, not the slices in flight.
4. **The Sketch baseline rules appearance.** Captures from E4 and E5 are
   compared with the baseline's pictures for the same board, in the same palette and mode.
   E2's software renderer is compared with its own goldens and with the
   baseline's pictures for structure, never presented as appearance evidence on
   its own.

### 12.3 Binaries for beta testers

| System | Binary | Channel | What Meridian supplies |
|---|---|---|---|
| Windows 10 and 11 (x64, Arm64) | Zip of the catalogue application; MSIX later | Download | A code-signing certificate before 1.0 |
| Linux | Tarball and AppImage | Download | Nothing |
| macOS | Notarised application | Download | Apple Developer Program membership |
| iOS, iPadOS, tvOS | TestFlight builds | TestFlight invitation | Apple Developer Program membership; testers' Apple IDs |
| Android phone, tablet, television | Signed APK; Play internal testing if wanted | Download or Play | A Play Console account only if Play is used |

These accounts were ruled on 2 December 2026 (S11-4); a person with Meridian's
accounts sets them up.

### 12.4 What a tester does

The catalogue application carries the slice's checklist and a **report
bundle** it can export: device, system version, GPU and fidelity resolved,
frame-time log, the captures the checklist asks for, and the tester's notes.
The library sends nothing anywhere (design 09 §8). A screen-reader walk-through
follows the script of design 08 §3.

### 12.5 The milestones, re-based

| Milestone | At |
|---|---|
| M2 First light | Metal on this Mac (E4); Vulkan and OpenGL ES on the Pixel 6 Pro (E4); Direct3D 12 through WARP and Vulkan through lavapipe on CI (E2). The first beta brings Direct3D 12 and desktop Vulkan hardware captures |
| M3 Foundation alpha | E2 for Windows and Linux, E4 for macOS; the alpha binaries go to beta testers |
| M4 Desktop beta | The same, with beta builds out for each slice |
| M5 Phone and tablet beta | iOS and iPadOS at E3, Android at E4; walk-throughs on iOS and iPadOS come from testers |
| M6 Television beta | Both at E3; betas to testers |
| M7 1.0 | Meridian's call. A system reaches 1.0 only with a beta report from one current and one older device and no open blocker; otherwise it ships labelled preview (S11-5) |

## 13. Core 4.0

### 13.1 What is read, and where

| What | Where it is read | Pinned by |
|---|---|---|
| Tokens, flat values, the component model, states, motion recipes, surfaces, surface recipes, the catalogue, icons, fonts, shaders, the core JavaScript the ports mirror | The npm tarball of `@prismata/core` 4.0.0 | Version and SHA-512 integrity in the root manifest (`cargo xtask fetch`) |
| The record and the 34 conformance pictures, where the tarball lacks them | Core's repository at tag `v4.0.0`, through git objects | The tag's commit, and `reference-hashes.json` for the pictures |
| The board exports, for the entries no conformance picture covers | `core/baseline/exports/v49/` on this Mac only (not in git, not in any release) | Read for review at E4; never copied, never in CI. X-17 asks core for conformance pictures covering every model entry |
| The registers, CONTRACT and `rust/PARITY.md` | Core's repository at `v4.0.0` | The tag's commit |

`surface-recipes.json` is the web's register entry, written in CSS terms. The
codegen keeps reading it through the adapter Meridian ruled for Rust (B-13),
because 4.0 publishes no typed Rust export (X-1). Its values are resolved from
the token files, never from the CSS text, and the adapter is retired when X-1
lands (entry F-02).

### 13.2 What changed, and which entry takes it

[`core-4.0-gap.md`](core-4.0-gap.md) has the evidence. In short:

| Change | Entry |
|---|---|
| The pin, the codegen's refusals, the removed Mirage values, the new tokens | U-0 |
| Six of the eight ported modules changed; the vectors are 3.2.1's | U-1 |
| The design reads 3.2.1 and the web's screenshots | U-2 |
| Availability per system in the component model; the disposition's vocabulary | U-3 |
| Export needs: X-14, Q-1, Q-6 and Q-9 answered; X-9, X-10, X-13, X-15, X-16, Q-5, Q-8 in part | U-4 |
| The scene's records and stacking, with the overlays; motion's tracks and parts, with the timing rules | U-5 |
| States by family; the component model as code | U-6 |
| Conformance against the baseline's pictures; tolerances not ruled for native | U-7 |
| Registers for six systems | P-3 |

### 13.3 Rulings on the questions

Put as one batch in the hand-over of PR #19 and ruled by Meridian on
21 December 2026. Their words are in `requirements.md`, "Rulings on this
brief".

| # | Question | Ruled | Carried into |
|---|---|---|---|
| 1 | Who draws the additions for native systems, television, sound and haptics (X-3 to X-8, Q-7) in the baseline, and when | "The agent designs and draws them as part of the realignment step, or has the core session draw them." The plan reads the realignment step as the U phase: U-8. The drawings still stop for Meridian's approval before the record, core or this library build on them | U-8, U-4, S-10, C-G, N, T, A, R-20 |
| 2 | Who proposes the six registers' role mappings and techniques | The recommendation: P-3, from S-01, S-02, S-09 and S-14 evidence, as one pull request to core for Meridian to rule | P-3, F-07, F-11, R-21 |
| 3 | Which tolerance native conformance uses (B-7) | "Propose native values first". Meridian's reason: native systems give direct GPU access and better tooling, so the baseline is easier to reproduce there than on the web. The web's P-51 A numbers are not used as a stand-in | U-7, U-2 (09), S-04, S-14, §7, R-22 |
| 4 | Sizing and headcount | "The agent is expected to complete this task themselves." Sized by entries; no team | §3, §4, §9 |

## 14. How the agent works this plan

The agent that works this plan reads, before its first entry: this file,
`requirements.md` to its end, `core-4.0-gap.md`, `libraries/CONTRACT.md` and
`AGENTS.md` at `v4.0.0`, the baseline's handoff README, and the entry.

**Order.** U-0, then U-1. Then U-2 to U-8, each before the entries it gates.
Then the open spikes and F in the order of `handoff-entries.md`, then C and
the rest. Within a phase, an entry starts only when its `Depends on` is met.

**One entry at a time.** For each:

1. Read the entry, the design sections it names, and the core and baseline
   files it cites, at the pinned version.
2. Branch from `main` (`u0/pin-4.0`, `f06/compositor` and the like).
3. Do the work. Write the Status line as it goes, and a ledger line per
   finished step.
4. Run `cargo xtask ci` and the entry's own gates. Planted-defect checks are
   part of done, as in F-01 to F-05.
5. Open a pull request naming the entry and showing the evidence. Merge it
   (rebase) once CI is green and the done-when is met.

**Stop and ask Meridian**, with a multiple-choice question and a
recommendation, before:

- anything that departs from the baseline or an earlier ruling;
- opening a pull request to core (P-1, P-2, P-3), or anything in core's
  repository;
- what §13.3's rulings leave to Meridian (U-8's drawings, P-3's pull
  request and its mappings, U-7's tolerance values);
- posting anything upstream (the vello#2036 comment included);
- publishing a release, claiming a name, or spending money or an account.

**Never:** edit core, its baseline or Prismata React, with one exception:
U-8 draws the additions §13.3 ruling 1 names in the baseline, the one change
to the baseline Meridian has asked for (R-64's own exception), and touches no
existing board; copy a baseline picture
into this repository; type a value in; present a simulated result as a device
result; merge an entry whose done-when is not met; skip a gate to get green.

**Where it records:** rulings in `requirements.md`; progress in each entry's
Status and `docs/spikes/LEDGER.md`; defects in `open-issues.md`; gaps in
`export-needs.md`.
