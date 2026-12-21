> **Superseded on 21 December 2026** by [`../handoff-entries.md`](../handoff-entries.md), remade against `@prismata/core` 4.0.0 on Meridian's instruction (`../requirements.md`, "Revising the plan for core 4.0"). This file read core 3.2.1 and the web screenshots as the baseline. It is kept as the record of what was planned and done; the new plan cites its Status lines.

# Prismata Rust: handoff entries

Each entry is one unit of work, with a goal, what it reads, what it does, what
it produces, a checkable done-when, what it waits on and what not to do.
"Design" means the files in `docs/design/`. Paths starting with `core/` or
`libraries/` are in `prismata-design-system`. The entries of 29 November
(`../HANDOFF.md`) are superseded; the table at the foot maps each to its
successor.

Before any entry, read `libraries/CONTRACT.md`, design 00, and look at the four
approved baseline images (`prismata-preview/website/reference/approved-crystal/`).

---

## M · Mandate

### M-0 · The rulings

- **Status:** the rulings were given on 2 December 2026, all eleven as
  recommended, and are recorded in `docs/requirements.md`. Meridian created
  the repository the same day; this folder was pushed to it, `main` got its
  branch rules, and the 24 placeholder crates of `reserve/` are being
  published with Meridian's token (2 December 2026). crates.io allows about one
  new name every ten minutes after the first five, so the last appear about
  three hours after the first. **Done (2 December 2026):** all 24 names are
  on crates.io (the last, `cargo-prismata`, at 20:42 UTC), each checked
  against the registry's API. **M-0 is closed.**
- **Goal:** Meridian's decisions on D-1 to D-11 (design 00 §6), so that nothing
  is built on a reading Meridian did not give.
- **Does:** presents the supersession register (design 00 §2) and the eleven
  decisions; records each ruling in `docs/requirements.md`, dated, in the words
  given; claims the repository and the crate names (`prismata`,
  `prismata-core` and the rest of design 01 §2), now that D-4 is ruled.
- **Done when:** every decision is ruled or explicitly left to proceed, and the
  crate names are reserved on the registry by a person with Meridian's account.
- **Do not:** create the repository before D-2 and D-4. Both are now ruled.

---

## S · Spikes

No component is written in this phase. Spike code is thrown away. Each spike
produces a file in `docs/spikes/` with captures, measurements and a one-line
verdict per question, using the labels **stated**, **reported** and
**unknown**. S-01 to S-10 and S-14 run in parallel.

### S-01 · The desktop host and its three answers

- **Evidence (plan §12, ruled 2 December 2026):** Windows and Linux have no host. macOS runs here in full (E4; VoiceOver only with the user's leave). Windows and Linux run at E2 on CI runners: the AccessKit tree and the platform adapters' own tests, composition through scripted input-method events. Narrator, NVDA and Orca walk-throughs, the WinUI and GTK embedding check and real per-monitor scaling become the first beta's checklist. **Done when** is met at those tiers; the walk-throughs are not waited for.

- **Goal:** prove, on Windows 11, GNOME and KDE under Wayland, and macOS, that
  a hosted library answers the three questions of design 00 §4.
- **Reads:** `docs/spikes/H-02-toolkit.md` (its test screen and its findings are
  reused), design 01 §4, 08 §3–§4.
- **Does:** one window with a text field, a list, a button and a dialog, drawn
  by a throwaway renderer over winit and wgpu, with an AccessKit tree. Records:
  what Narrator, NVDA, Orca and VoiceOver announce for each control (role,
  name, state, relations), read through Accessibility Insights, Accerciser and
  the Accessibility Inspector; Japanese and Arabic composition, including where
  the candidate window appears and whether mixed-direction text edits
  correctly; the same screen embedded as a child surface in a WinUI host and a
  GTK host, with what each host's accessibility tree then reports; per-monitor and fractional scaling at 100% to 200% with no blurred
  text; which desktop settings the windowing crate exposes and which the
  backend must read itself.
- **Produces:** `docs/spikes/S-01-desktop-host.md`.
- **Done when:** each of the three answers is **stated** per system, or its
  shortfall is written up with a decided fallback.
- **Do not:** choose on a demo. Choose on the screen readers' output (H-02's
  rule).

### S-02 · The phone and tablet host

- **Evidence (plan §12, ruled 2 December 2026):** No iPhone or iPad host. iOS and iPadOS run in the simulator (E3): the native-view embedding, keyboards, insets, suspend and resume, and the tree through the Accessibility Inspector. Android runs on the Pixel 6 Pro (E4) with TalkBack. VoiceOver speech on hardware, dictation and one-time codes become TestFlight checklist items. The decision between branches 1 and 2 of design 08 §3 is taken from E3 and E4 evidence.

- **Goal:** the same three answers on iOS, iPadOS and Android.
- **Does:** the S-01 screen inside a native view on a current and an older
  device of each system, once through the windowing crate and once through a
  hand-written native view. Records: VoiceOver and TalkBack output; the state
  of the accessibility adapters for both systems, read from their repositories
  on the day, including text editing; soft-keyboard entry, autocorrection,
  dictation, one-time-code offers and the edit menu; safe-area and keyboard
  insets; suspend and resume with the surface lost.
- **Produces:** `docs/spikes/S-02-mobile-host.md`, and the decision between
  branches 1 and 2 of design 08 §3.
- **Done when:** a path to an accessible, text-capable view exists on both
  systems with its cost in weeks.

### S-03 · The television host

- **Evidence (plan §12, ruled 2 December 2026):** No television host. **Stated 2 December 2026:** Rust 1.100 ships a prebuilt standard library for `aarch64-apple-tvos` and its simulator, and the spike crates build for both. tvOS runs in its simulator and Android TV in the emulator's television image (E3), remote keys included. Stick-class GPU limits and overscan on real panels come from beta testers; the go or no-go is given at E3 and revisited on the first reports.

- **Goal:** prove the library runs and can be operated by a remote on tvOS and
  Android TV.
- **Does:** confirms the Rust target's support level and toolchain needs for
  tvOS; runs the S-01 screen on a current Apple TV and a stick-class Android TV;
  records remote key delivery, the root Back rule, VoiceOver and TalkBack on
  television, overscan, and the GPU backend and features each device reports.
- **Produces:** `docs/spikes/S-03-television-host.md`.
- **Done when:** a go or no-go for each television system, with the list of
  what a stick-class device cannot do.

### S-04 · The materials on real machines

- **Evidence (plan §12, ruled 2 December 2026):** Captures at E4 on this Mac (Metal) and the Pixel 6 Pro (Vulkan, OpenGL ES), and at E2 through WARP and lavapipe. Each is beside the approved baseline. The fidelity rule per device class is proposed from E4 numbers and E2 instruction counts, and confirmed or corrected by beta frame-time logs. Real Direct3D 12 hardware and stick-class televisions are beta items.

- **Goal:** prove the strata compositor draws the six materials and four
  fallbacks to the approved baseline, and set the budgets of design 02 §8.
- **Reads:** `surface-recipes.json`, CONTRACT §2, `core/docs/materials.md`,
  design 02.
- **Does:** draws the baseline's stack: all six materials under a dialog; the
  R-37 case, both readings; Resin's Haze content fill; a Frost panel over a
  scrolling list; a Frost menu over a Resin toolbar and a toast over the dock;
  every fallback from the system's own settings; the `lite`
  measurements; the `full` lens from `fidelity.full.lens`; the focus ring; 100%
  to 200% scaling. Captures both blending modes of design 02 §5. Tries the
  three system-backdrop uses of design 02 §7. Measures frame time and memory on
  every device of the proposed matrix.
- **Produces:** `docs/spikes/S-04-materials.md`: each capture beside the
  approved baseline, the numbers, and answers to `export-needs.md` Q-1, Q-4 and
  Q-5 for Meridian to rule.
- **Done when:** every recipe field is drawn, or is an export need, or is a
  recorded compromise awaiting Meridian; and each device has a fidelity rule
  that holds its frame rate.
- **Do not:** tune a recipe's numbers to match a capture. A mismatch is a
  finding.

### S-05 · The content renderer

- **Status (3 December 2026):** run on the Mac (Metal), in a Linux container
  (lavapipe; llvmpipe on OpenGL 4.5 and OpenGL ES 3.0) and in CI (x86_64,
  WARP); findings in
  [`spikes/S-05-content-renderer.md`](spikes/S-05-content-renderer.md).
  Leading choice: `vello_gpu` plus `vello_cpu`. `vello` fails the OpenGL ES 3.0
  class and crashes on WARP; Skia fails tvOS. `vello_gpu` on WARP takes 2.3 s a
  frame, so a Windows machine without a usable GPU needs the software path
  (F-06). **Q-S05-1 ruled 3 December 2026 (option 3):** glyph tests (c) and (d)
  meet criterion 2; (a) and (b) are a known deviation (the fixed 0.25 px
  flattening tolerance), and a tolerance setting is pursued upstream
  (linebender/vello#2036). **Open:** the Pixel's Vulkan and OpenGL ES runs; the
  low-end phone's frame time (S-04).
- **Evidence (plan §12, ruled 2 December 2026):** Measured at E4 (Metal, the Pixel's Vulkan and OpenGL ES) and E2 (WARP, lavapipe, the software path).

- **Goal:** choose the `ContentRasterizer` backend by the five criteria of
  design 02 §4.1.
- **Does:** the reference scene's paths, glyphs and images through each
  candidate, on each backend, at five scale factors in Latin, Arabic and CJK.
- **Produces:** `docs/spikes/S-05-content-renderer.md`: a table of the five
  measurements per candidate per backend, and the choice (possibly two).
- **Done when:** one candidate, or one per target, meets all five criteria on
  every backend in the matrix, with the numbers recorded.

### S-06 · Tokens, generation and the ports

- **Status (2 December 2026):** run on one Mac; findings in
  [`spikes/S-06-generation.md`](spikes/S-06-generation.md). Generation typed
  all 434 tokens; the ports agree on 610 of 610 hostile cases; the lint fails on
  planted literals; the MSRV (1.98) builds locally. **Open:** the MSRV and the
  gates in CI, which wait on M-0's repository.
- **Goal:** prove core's values reach Rust generated and typed, and that the
  ports match core.
- **Does:** generates typed Rust from core's JSON; ports `normalisePreferences`,
  the elevation-scaled shadow, `resolveDuration`, `generatePalette` and the
  state transitions, and compares with core's JavaScript on fifty inputs each
  (the shape X-2's vectors will take); writes the literal lint; sets the MSRV;
  measures what a palette change rebuilds.
- **Produces:** `docs/spikes/S-06-generation.md` and the proposed vector
  format.
- **Done when:** all fifty comparisons agree for each port, the lint fails on a
  planted literal, and the MSRV builds in CI.

### S-07 · The motion engine

- **Status (2 December 2026):** run on one Mac; findings in
  [`spikes/S-07-motion.md`](spikes/S-07-motion.md). The port agrees with
  `spring.js` on all 117 vector cases; retargeting at ten points of all 57
  springs leaves no jump; the WGSL caustics leave the rest frame identical on
  Metal. **Open:** the per-class budgets (devices), and Direct3D 12 and
  Vulkan (Windows and Linux machines).
- **Goal:** prove the closed-form engine matches `spring.js`, retargets without
  a seam, and that the tiers cost what design 03 §4 says.
- **Does:** evaluates an `inertia`, a `feather` and a critically damped recipe
  against `spring.js` at the same times; retargets each at ten points and plots
  position and velocity; drives `drawer-in` from a finger and releases at three
  velocities; measures a screen of fifty moving surfaces at each tier on each
  device class, to set the budgets; ports `resin-caustics.frag` to WGSL and
  compares the rest frame with and without it on each backend; confirms that
  under reduced motion every state still changes.
- **Produces:** `docs/spikes/S-07-motion.md`, with the budget numbers.
- **Done when:** samples match `spring.js` at every sampled time, retargeting
  shows no jump in position or velocity, and each device class has a budget.
- **Evidence (plan §12, ruled 2 December 2026):** Budgets per class are proposed from E4 measurements and set from beta frame-time logs; see `spikes/S-07-motion.md`.


### S-08 · The view model

- **Goal:** settle the `View` trait's shape and its compile cost.
- **Does:** writes the same 200-view screen three ways (closures over state,
  messages, signals); measures clean and incremental build time, binary size,
  and rebuild time for one changed row in a 10,000-row list.
- **Produces:** `docs/spikes/S-08-view-model.md`, and design 01 §5 corrected to
  what was found.
- **Done when:** the three measurements exist for all three styles and the
  trait's final shape is written into the design.

### S-09 · Platform services

- **Evidence (plan §12, ruled 2 December 2026):** Each service is called at the strongest tier in hand: macOS and Android at E4, iOS, iPadOS, tvOS and Android TV at E3, Windows and Linux at E2 where a runner has the service. A service only real hardware has (haptics on an iPhone, biometrics, attitude) is **reported** from the vendor's documentation until a tester's report states it.

- **Goal:** confirm every binding named in design 04, or replace it.
- **Does:** from a running build on each system, calls each service of design
  04 §4 once: settings and their change notices, insets, window chrome,
  haptics, pickers, sharing, notifications, the macOS menu bar, biometrics,
  media session, attitude. Compares each scroll-physics model with the system's
  own scroll view.
- **Produces:** `docs/spikes/S-09-platform-services.md`: one row per service
  per system, **stated** or replaced, with the store-review implications of
  each API.
- **Done when:** no row of design 04 §4 is still unconfirmed.

### S-10 · Sound

- **Evidence (plan §12, ruled 2 December 2026):** The listening sessions need no test-ready host: Meridian's designers listen on their own phones, laptops, headphones and a television, through an audition page. Latency is measured on this Mac and the Pixel 6 Pro (E4) and taken from beta report bundles elsewhere.

- **Goal:** find out whether the sound set of design 07 is good, by ear.
- **Does:** synthesises candidate recipes for the fifteen cues; plays them
  through a phone speaker, a laptop, a television and headphones, in a quiet
  room and with music playing; measures latency from input to sound on each
  device class; holds two listening sessions with Meridian's designers.
- **Produces:** `docs/spikes/S-10-sound.md`, candidate recipe values for X-7,
  and a recommendation per voice: synthesised or recorded.
- **Done when:** Meridian's designers have signed the listening record, and
  each voice is marked synthesised or recorded.
- **Do not:** treat the candidates as tokens. They become values only when
  core publishes them.

### S-11 · The evidence plan

- **Status (2 December 2026):** floors and beta accounts ruled (S11-1 to S11-5, as recommended); the gates, stamps, covering set, walk-through record and beta bundle are defined in [`evidence-plan.md`](evidence-plan.md). **Done.**
- **Evidence (plan §12, ruled 2 December 2026):** Also defines the beta programme of plan §12: the report bundle, the per-slice checklists and the tier labels. The floors and the beta accounts are put to Meridian as S11-1 to S11-5.

- **Goal:** define every gate of design 09 §6: its command, its pass condition
  and how it proves which build it tested (R-12).
- **Does:** proposes the device matrix and the floors for Windows, Linux and
  tvOS; defines the covering set for device captures; defines the
  walk-through record's format.
- **Produces:** `docs/evidence-plan.md`.
- **Done when:** the gates are defined against the matrix Meridian confirmed
  on 2 December 2026 (D-10), and Meridian has approved the proposed floors for
  Windows, Linux and tvOS.

### S-12 · The applicability pass

- **Status (2 December 2026):** every disposition and form ruled as written (S12-1 to S12-4); recorded in [`applicability.md`](applicability.md). **Done.**
- **Goal:** Meridian's ruling on every row of `disposition.md`.
- **Does:** presents the six `not-applicable` proposals with their reasons and
  the "not offered" cells per form. The 46 native proposals of design 05 §5 and
  06 §3 were accepted for core on 2 December 2026 (D-6) and are listed for
  reference only.
- **Produces:** `docs/applicability.md`, kept until P-2 creates the status
  record.
- **Done when:** every row has Meridian's ruling: the disposition, and each
  form.

### S-13 · Export needs

- **Goal:** `export-needs.md` made final.
- **Does:** confirms or drops X-1 to X-15 and Q-1 to Q-9 with evidence from
  S-01 to S-12; hands the file to P-1.
- **Done when:** every row cites a spike file, and P-1's pull request is open.

### S-14 · Native materials (added 2 December 2026)

- **Goal:** Meridian's native-materials ruling (`requirements.md`, design 02
  §11): find which platform materials can render which Prismata materials
  within the specification, and what it costs.
- **Reads:** design 02 §11, 04 §4.8, CONTRACT §2, `surface-recipes.json`, the
  approved baseline.
- **Does:** for each candidate of design 02 §11.2: draws a Frost sheet, a
  Resin control and a menu on the `Native` path and on the Prismata path,
  side by side, in both modes and two palettes; tries the adjustments of §11.4
  in order; runs the automatic checks of §11.3; measures the cost of splitting
  the frame around a native layer (§11.5) and whether a moving sheet and its
  glass stay aligned through `drawer-in`.
- **Evidence (plan §12):** Liquid Glass on macOS here (E4) and in the iOS,
  iPadOS and tvOS simulators (E3); `NSVisualEffectView` on this Mac (E4);
  Mica and Acrylic on Windows 11 are beta items (E5), so Windows takes the
  Prismata path until a tester's captures are reviewed.
- **Produces:** `docs/spikes/S-14-native-materials.md`: each mapping with its
  captures, its adjustment, and a proposed verdict (fits, fits when adjusted,
  too far) for Meridian's designers to review; the frame cost; the proposed
  tolerances for `export-needs.md` X-15.
- **Done when:** every candidate has a reviewed verdict for the system
  versions in hand, or is recorded as waiting for a beta tester's captures.
- **Do not:** use a native material anywhere a review has not passed, or let
  it replace the Prismata path in `verify-materials`.

---

## P · Shared entries with the programme

### P-1 · The consolidated export request

As `../prismata-sister-libraries/README.md` §5 defines it: one pull request to
`prismata-design-system`, reviewed by core's maintainer before Meridian rules.
Rust's file is now far larger than the other libraries' and should not be held
for them: it goes as its own proposal if theirs are not ready. **Do not** merge
it yourself, and do not add a value to the library while it is open.

### P-2 · The status record

`libraries/status/rust.json`, in the shape of `web.json`, and the registry
record in `core/tokens/libraries.json`, under the name ruled in D-4. Generated from a
build. **Done when** `tools/build-catalogue.cjs` merges the record and
`adoption.md`'s generated table shows the library.

---

## F · Foundation

Every F entry ends with its gates running in CI.

### F-00 · Dependencies

- **Status (2 December 2026):** every candidate of design 01 §7 and the gate tools read from crates.io and recorded in [`dependencies.md`](dependencies.md); `deny.toml` written; `verify-supply` green. **Open for Meridian:** GStreamer's own LGPL-2.1 licence against Q-3, before slice M.
- **Does:** reads the current release, licence, maintenance state and MSRV of
  every candidate in design 01 §7 from the registry on the day; pins them;
  writes `deny.toml`.
- **Produces:** `docs/dependencies.md`, dated.
- **Done when:** `verify-supply` is green.

### F-01 · The workspace and CI

- **Status (2 December 2026):** the workspace (`Cargo.toml`, `rust-toolchain.toml` at 1.100.1, MSRV 1.98), design 09 §2's lints as errors with reasons required on every allowance, an empty `prismata-core`, and `xtask` with `lint-tokens`, `lint-panics`, `verify-supply`, `verify-gates` and `ci`, each writing an evidence stamp. `verify-gates` proves the done-when: a crate under the workspace's lints fails for an `unwrap`, a literal colour and an undocumented public item, and passes once they are removed; removing `unwrap_used` from the lints makes `verify-gates` fail. CI: `.github/workflows/commit.yml` on Linux, Windows and macOS, the MSRV, the supply check and every system's target.
- **Does:** the layout of plan §5; lints as errors; the commit and pull-request
  pipelines; `xtask`.
- **Done when:** an empty crate fails CI for an `unwrap`, a literal colour and
  an undocumented public item.

### F-02 · `prismata-core`: generated data

- **Status (2 December 2026):** `prismata-codegen` (from spike S-06) generates `prismata-core/src/generated/` from the **published** `@prismata/core` 3.2.1, pinned in the root manifest by version and npm integrity. `cargo xtask fetch` downloads it and refuses it unless its SHA-512 matches. `cargo xtask verify-generated` fails on any stale byte (checked by editing one byte) and, every run, regenerates from a copy of core with one palette colour changed and requires exactly that colour's two lines to change. The output equals S-06's from the design-system checkout, byte for byte apart from the allowance reasons. **Final form waits on** X-1, X-2 and X-11 (P-1). **Since:** the 60 motion recipes are generated too (`generated::motion`): `Signature` and `Material` from core's values, each recipe's spring with its SwiftUI and Compose parameters, keyframes as core's CSS text (typed tracks wait on X-10), continuous loops, stagger, and the policies. **Then:** the surface recipes (`generated::surfaces`, the whole file as a static `Json` tree, read through `surfaces::SurfaceRecipe` views: named fields, haze, layers, the four fallbacks, atmosphere and fidelity variants, conditions, alternatives, tokens), and a fix: objects had been generated in sorted key order, because `serde_json` sorts without `preserve_order`; every table is now in core's order, and the conformance comparison checks key order.
- **Waits on:** S-06; X-1, X-2, X-11 for the final form.
- **Does:** `prismata-codegen` and the generated modules of design 01 §9.
- **Done when:** `verify-generated` is green, and a change in core's JSON
  changes the generated Rust and nothing else.

### F-03 · `prismata-core`: the ports

- **Status (2 December 2026), first slice:** `prismata-core` carries the ports of spikes S-06 and S-07: `preferences` (`normalisePreferences`, `resolveDuration`), `resolver` (`normalize`, the shadows, `rgba` composites and scaled durations of `resolve()`), `palette` (`generatePalette`, `checkPalette`, `actionRoles`, `contrast`), `state` and `spring`, on `libm` (the same bits on every system). `cargo xtask verify-conformance` checks that the committed vectors are what the pinned core's own JavaScript produces (exactly, where the engine and platform match the ones that wrote them; reported as skipped elsewhere), then replays all 727 cases: every one agrees. A planted wrong output fails. **Second slice:** `modality` (`modalityForKey`, `isTextEntry`, over a typed key press and target) and `presets` (every material preset's keyframes; its geometry exists only in core's JavaScript, X-9), held to 244 more vectors (971 in all); planted bugs in each fail them. **Third slice:** `fidelity` (`resolveFidelity` with device rules, `"/source/flags"` patterns through `regex-automata` under `no_std`, and JavaScript's `<=`/`>=` semantics for the bounds), 160 more vectors (1,131 in all) reaching every branch and three throws; planted bugs fail them. `lensMap` draws to a canvas, so it moves to `prismata-render` with the `full` tier. **Fourth slice:** the whole of `resolve()`, every custom property in core's order, held to vectors of its complete output (80 inputs, 14,248 values, three throws); the generator now emits ordered tables (spacing, the type scale, layout, status) and each palette's roles as written. Planted bugs (the density factor, a legacy alias) fail them. **F-03 now ports every module of core's JavaScript that a library uses.** **Waits on core:** the tier and device-class models (X-5), and native fidelity signals (X-12). A typed theme for the renderer is built over `resolve()` when F-05 and F-06 need it. **Not yet run on a `no_std` target:** the crate builds for one (E1); running the vectors there needs an emulator.
- **Does:** the resolver, preferences, palette generator, state machine,
  spring, fidelity and tier resolvers, and the device-class model, `no_std`.
- **Done when:** `verify-conformance` passes every vector, on a `no_std`
  target as well as a hosted one.

### F-04 · `prismata-motion`

- **Status (2 December 2026), first slice:** `prismata-motion` carries S-07's closed-form `Motion`: any start position and velocity, retargeting without a seam, finger release, reduced motion, `Motion::for_recipe` over the generated recipes (the three continuous indicators cannot be started this way), the person's speed factor clamped to core's range and never past the five-second ceiling, and fenced floating point. Rest is read as a fraction of each motion's own travel, as `spring.js` defines it. 12 behaviour tests over core's 57 springs plus exactly critical and over-damped ones; planted bugs in retargeting, the critical branch and the ceiling each fail them. **Waits on core:** tiers, channels, budgets and device profiles (X-5), typed tracks (X-10).
- **Waits on:** S-07; X-5 and X-10 for the final form.
- **Does:** design 03 in full: closed-form springs, tracks and channels, the
  four tiers, budgets, the tier resolver, gesture drive, presence, stagger,
  layout and shared-element motion, the `Pending` guard, the shared indicator
  phase.
- **Done when:** the checks of design 03 §12 pass against a virtual clock, and
  the Review-focus test for suspend and resume passes.

### F-05 · `prismata-scene`

- **Status (3 December 2026):** `prismata-scene` (`no_std`, no unsafe code) is a scene as an immutable display list:
  - **Nodes:** groups (transform, rounded clip, opacity), shapes (rounded rectangles and paths, filled and stroked), shaped text runs (with their source text and box), images, external textures and hit regions.
  - **Surfaces:** a surface carries a recipe by reference (a record, an `also` part or an alternative), its form (*opening* a stratum, or *nested* in one), and the branch in force (fallback, fidelity tier and atmosphere style, chosen in design 02 §2's order; an accessibility fallback lowers the tier to baseline, as `fidelity.js` does). It never carries the recipe's values. Floating point is fenced at construction.
  - **Resin never contains Resin** is refused when a surface is built: no Resin plane may open inside the stratum another Resin plane opened. The check looks through groups, Haze wells and nested surfaces, stops at an overlay that opens its own stratum, and gives the same verdict under every branch.
  - **Strata** follow the paint order of the surfaces that sample. Panels that do not come within the renderer's `reach` of each other share a stratum. The three-pyramid budget is left to F-06.
  - **Hit test:** returns the topmost region, honouring transforms, clips and rounded corners. The flattened items F-06 draws (each with its composed transform, clip chain and opacity) are tested for composition order.
  - **Debug form:** `Display` writes the scene as text and `Scene::parse` reads it back through the same constructors, so text cannot build a Resin-in-Resin scene either. Numbers are the shortest digits that read back to the same bits. A scene nested deeper than 256 levels prints but does not read back.
  - **Tests (29):**
    - Round trips: the reference scene, every record and part by reference, and 1,000 generated scenes (extreme, subnormal and non-finite floats; text with quotes, newlines, bidirectional controls and NUL) all round-trip exactly.
    - Hostile input: every prefix of a dump, every line removed and 5,000 seeded corruptions return a result without panicking; hostile counts and depths are refused.
    - Planted bugs: eleven (float digits, the refusal, a nested surface hiding a plane, ground-stratum sampling, overlap, escapes, `noBackdropFilter`, clips, swapped transform composition, a dropped opacity product) each fail the tests.
  - **Both "done when" lines are met.** The tests ran on a hosted target (E2 in CI). The `no_std` build is checked for an embedded target, but only built (E1). What F-06 adds to the scene (a typed theme over `resolve()`, the shadow and blur reach it passes to `strata`) belongs to F-06.
  - **Recorded:** X-16 (which records are Resin planes, as data); the stylesheet treats three of the data's eight as planes differently.
  - **Added to `prismata-core`:** `Branch::conditions` (core nests two branches in `variants.fidelity.full`), `Branch::removes_backdrop` and `Tier::from_name`.
- **Does:** strata, surface nodes carrying a `SurfaceRecipe` and its resolved
  branch, shapes, text runs, images, external textures, hit regions.
- **Done when:** a scene round-trips through its debug form, and a Resin node
  inside a Resin node is refused at construction.

### F-06 · `prismata-render`

- **Native materials (ruled 2 December 2026):** builds the frame split of
  design 02 §11.5 and the `MaterialSource` resolver, with the Prismata path
  always built; waits on S-14 for which mappings ship.
- **Evidence (plan §12, ruled 2 December 2026):** **Done when**, re-based: `verify-materials` green on Metal (E4) and on Direct3D 12 through WARP and Vulkan through lavapipe (E2); the Pixel's Vulkan and OpenGL ES at E4. Hardware Direct3D 12 captures come from the first beta.

- **Waits on:** S-04, S-05.
- **Does:** the content backend; the compositor of design 02 §3–§4; all four
  fallbacks; the three fidelity tiers with the lens; the optical layer in WGSL;
  the software path; device-loss recovery.
- **Done when:** `verify-materials` is green on Direct3D 12, Vulkan and Metal;
  M2's captures are taken; the Review-focus device-loss test passes.

### F-07 · `prismata-platform`

- **Evidence (plan §12, ruled 2 December 2026):** **Done when**, re-based: each service's test passes at the strongest tier in hand per system (plan §12), and every component test passes with every capability off.

- **Waits on:** S-09.
- **Does:** the traits of design 04 §5; `NullPlatform`; the Windows, Linux,
  macOS, iOS and Android backends for settings, window services, haptics,
  pickers, sharing, notifications, menus, authentication and sensors; the
  Kotlin shim.
- **Done when:** each service's test passes on a device of each system, and
  every component test passes with every capability turned off.

### F-08 · `prismata-ui`: the runtime

- **Waits on:** S-08.
- **Does:** `View`, the element tree and its diff, the frame of design 01 §6,
  the theme scope, layout over Taffy, the overlay layer, virtualisation, the
  callback guard of design 09 §2.
- **Done when:** the property tests for the diff and for layout pass, and
  `verify-idle` is green.

### F-09 · `prismata-ui`: input, focus, gestures, scroll, forms

- **Does:** input routing; the modality tracker; the focus engine with
  direction and scopes; the gesture recognisers; scroll physics per system and
  CONTRACT §9; `Form::Auto` and the three facts; the `PrismataForm` model
  (validation trait, submission states, `async` mutation, server errors).
- **Done when:** `verify-focus`, `verify-keyboard`, `verify-touch` and
  `verify-remote` run on a test component, and the Review-focus resize test
  passes.

### F-10 · `prismata-text`

- **Does:** shaping, bidirectional layout, editing and selection; Manrope and
  system fonts with fallback; glyph placement at fractional scales.
- **Done when:** the text golden set passes at five scale factors in three
  scripts.

### F-11 · Text input and accessibility

- **Evidence (plan §12, ruled 2 December 2026):** **Done when**, re-based: `verify-a11y` green; the S-01 screen's walk-through recorded on macOS (VoiceOver) and Android (TalkBack) at E4, through the Accessibility Inspector on iOS and tvOS at E3, and as a tree snapshot on Windows and Linux at E2. Screen-reader walk-throughs elsewhere come from testers.

- **Waits on:** S-01, S-02.
- **Does:** the input-method bridges of design 08 §4; `prismata-a11y`; the
  adapter wiring per host; the iOS and tvOS branch S-02 chose.
- **Done when:** `verify-a11y` is green; the S-01 screen passes its
  walk-through on every system; composed text survives device loss.

### F-12 · `prismata-shell`

- **Evidence (plan §12, ruled 2 December 2026):** **Done when**, re-based: `verify-bundled` builds a release application for all eight systems (E1) and launches it on macOS, the Pixel, the simulators and the emulator, and on the Windows and Linux runners (E2 to E4).

- **Does:** windows, the event loop, lifecycle, multiple windows, window
  chrome, the local spawner.
- **Done when:** `verify-bundled` builds and launches a release application on
  all eight systems.

### F-13 · `prismata-testkit` and the gates

- **Waits on:** S-11.
- **Does:** the virtual clock, simulated host, fault-injecting host,
  golden-image and tree-snapshot helpers; every gate of design 09 §6 as an
  `xtask`.
- **Done when:** each gate fails on a planted defect and passes when it is
  removed.

### F-14 · The catalogue application and the beta programme

- **Evidence (plan §12, ruled 2 December 2026):** There is no device lab (plan §12). The catalogue application runs nightly on this Mac, the simulators, the emulator and the Pixel 6 Pro, and ships to beta testers each slice with its checklist and the report bundle. **Done when** M3's six components appear in every form at those tiers and the first beta build is out.

- **Does:** the application of design 05 §6, with its iOS, tvOS and Android
  wrappers; the lab that installs, drives and captures it nightly.
- **Done when:** M3's six components appear in every form on every device of
  the matrix, captured.

**F's exit gate is M3.**

---

## C · Component slices

Slice letters are the programme's. Each entry owes the eight things of design
05 §3.2 for every entry in the slice, in every form `disposition.md` gives it.

| Entry | Slice | Entries | Notes for this library |
|---|---|---|---|
| C-D | D: utility and layout | 39 | `safe-area` behaviour inside `Screen`; `portal` is the overlay layer; `resizable`, `drag-handle` and `toolbar` weigh more with a pointer |
| C-E | E: typography and actions | 26 | Text scaling to the largest system size in every golden set |
| C-F | F: inputs, part one | 26 | Input methods and content types in every text input; `native-select` delegates |
| C-G | G: inputs, part two | 26 | Date and time on ICU4X, checked against `@internationalized/date`'s behaviour; the wheel is the compact form of these entries and is built here; the public `WheelPicker` waits on X-3 |
| C-H | H: forms | — | Design 01 §5 and F-09's model across the inputs; system autofill |
| C-I | I: navigation and overlays | 28 | The `Navigation` model; `menubar` to the macOS menu bar; overlays that leave the window (design 02 §7.2), as D-3 confirmed, each behind its capture review; the R-37 case in every overlay; needs X-9 for the dialog's recipes |
| C-J | J: data display | 36 | `list` and `data-table` with full keyboard models, virtualised, with the stacked-record form |
| C-K | K: charts | 24 | Drawn through the scene from core's chart tokens; `mark-in` entry |
| C-L | L: feedback | 15 | Announcements by design 08 §7; `notification` mirrors to the system only when the product opts in |
| C-M | M: media | 5 | The system's playback engines; video as an external texture |
| C-N | N: commerce | 24 | `payment-method` hands off to the wallet and never collects card data |
| C-O | O: screens | 15 | Safe areas, Back and system states (design 06 §4) |
| C-P | P: blocks | 20 | Compositions of built entries only |

`rich-text-surface` and `editor-block` are sized apart (risk R-12) and may trail
their slices.

---

## N · Native slices

**Wait on:** P-1's rulings on X-3 and X-4.

### N-A · Native components

Twenty-seven of the 30 entries of design 05 §5, in three groups (the three
television entries are in T): touch (`sheet`,
`action-sheet`, `context-preview`, `swipe-actions`, `pull-to-refresh`,
`keyboard-accessory`, `wheel-picker`, `page-control`); desktop (`window`,
`window-chrome`, `sidebar`, `inspector`, `tray-item`, `shortcut`); system
(`share`, `file-dialog`, `print-dialog`, `system-notification`, `app-badge`,
`biometric-gate`, `credential-field`, `wallet-button`, `now-playing`,
`picture-in-picture`, `route-picker`, `safe-area`, and the cues). Most are
the crate-private presenters the C slices already built, made public.
**Done when** each accepted entry meets the eight things of design 05 §3.2.

### N-B · Native blocks

The 16 blocks of design 06 §3, each built only from built entries. **Done
when** each accepted block has a catalogue screen on every class it names and
passes the gates.

---

## T · The television pass

- **Evidence (plan §12, ruled 2 December 2026):** Both television systems at E3 (simulator and emulator), with remote input scripted. Real-panel overscan and stick-class performance are beta items.

**Waits on:** S-03, X-6. D-9 is confirmed.

- **Does:** the room form of every entry that has one; `focus-shelf`,
  `focus-grid` and `remote-hints`; the four television blocks; the television
  profile for motion and feedback; `verify-remote` on every component.
- **Done when:** the catalogue application is fully operable with a remote on
  both television systems, with the walk-through recorded.

---

## A · Sound

**Waits on:** S-10, X-7. D-8 is confirmed. Optional: the library ships without it.

- **Does:** `prismata-sound` as design 07 §5; the cue bindings in components;
  the per-class profiles; the settings row.
- **Done when:** `verify-feedback` is green and the listening record is signed
  off.

---

## H · Hosts

### H-1 · `prismata-embed` for Apple

- **Evidence (plan §12, ruled 2 December 2026):** At E3 and on this Mac; walk-throughs on hardware from TestFlight testers.

The C ABI; the Swift package with `PrismataView` for UIKit, AppKit and SwiftUI;
a sample that puts a Prismata screen inside a SwiftUI application. **Done
when** the sample passes the accessibility and text-input walk-throughs and the
store's validator.

### H-2 · `prismata-embed` for Android

- **Evidence (plan §12, ruled 2 December 2026):** On the Pixel 6 Pro (E4).

The AAR with `PrismataView` for views and Compose, and the same sample and
criteria.

### H-3 · `prismata-embed` for Windows and Linux hosts

- **Evidence (plan §12, ruled 2 December 2026):** Windows and Linux hosts at E2 on CI runners; the screen-reader and composition walk-throughs inside each host come from beta testers. The rule that a host which does not pass is not shipped now reads: not shipped as tier 1 until a tester's report passes.

A child window for Win32 and WinUI, and for GTK and Qt. **Done when** the
embedded test screen passes the screen-reader and composition walk-throughs
inside each host. A host that does not pass is not shipped.

### H-4 · Islands

`prismata-bevy`, `prismata-egui` and `prismata-iced`, each with its
`IslandCapabilities` stated from what was measured, and the
`unaccessible-island` feature where the host has no tree. **Done when** each
adapter's sample runs, its capabilities are recorded from measurement, and the
catalogue application lists it as tier 2.

---

## Q · Documentation

As PD-5: rustdoc on docs.rs with an example on every public item; the catalogue
application as the live reference; guides under Platforms on Prismata React's
documentation site (installation per system, theming, forms, motion tiers,
feedback, embedding, accessibility); `llms.txt` and a generated
`component-manifest.json` in React's shape; the templates. **Done when**
every public item has an example that compiles as a doctest, and every
catalogue entry has a screen and a manifest record.

---

## R · Release evidence

The full matrix of design 09 §7 on release builds; the assistive-technology
walk-throughs; the listening record; the unsafe review; the complete status
record; the bill of materials. **1.0 is Meridian's call.**

---

## The old entries, and where each went

| 29 November entry | Now |
|---|---|
| H-02, the toolkit | S-01, S-02, S-03 (the same test screen, hosted) |
| H-00, the materials on real machines | S-04, extended to all device classes |
| H-01, the applicability pass | S-12, from the generated `disposition.md` |
| H-03, theme, tokens and the resolver | S-06 |
| H-04, motion and WGSL | S-07 |
| H-05, the evidence plan | S-11 |
| H-06, export needs | S-13 |
| H-10, slice C: foundation | F-00 to F-14 |
| H-11 to H-23, slices D to P | C-D to C-P |
| H-24, documentation | Q |
| H-25, release evidence | R |
| — | New: M-0, S-05, S-08, S-09, S-10, N-A, N-B, T, A, H-1 to H-4 |
