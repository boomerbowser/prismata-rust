# Prismata Rust: handoff entries

21 December 2026, remade against `@prismata/core` 4.0.0. The entries of
2 December are kept in
[`superseded/handoff-entries-2026-12-02.md`](superseded/handoff-entries-2026-12-02.md),
with every Status line as it was written; the table at the foot maps each to
this file. Entries keep their ids. Work done under the old plan stands unless
an entry here says what must be redone and why.

Each entry is one unit of work, with a goal, what it reads, what it does, what
it produces, a checkable done-when, what it waits on and what not to do.
"Design" means the files in `docs/design/`. "Core" means `@prismata/core`
4.0.0: the npm tarball for what it publishes, and core's repository at tag
`v4.0.0` (read through `git show v4.0.0:<path>`) for the baseline, the
registers and CONTRACT. In paths, `pkg/` is `packages/npm/` in the repository
and the package root in the tarball.

Before any entry, read [`development-plan.md`](development-plan.md) (§13 and
§14 above all), [`core-4.0-gap.md`](core-4.0-gap.md), `libraries/CONTRACT.md`,
design 00, and `baseline/handoff/README.md`, and look at the boards for the components the entry
touches in `core/baseline/exports/v49/` on this Mac (not in git; never copied).
"The baseline's pictures" means the 34 conformance pictures in core's git where
one covers the entry, and these boards otherwise. The web's
screenshots in `prismata-preview` are no longer the standard.

---

## M · Mandate

### M-0 · The rulings

- Status: **Done, 2 December 2026.** D-1 to D-11 ruled as recommended and
  recorded in `requirements.md`; the repository created by Meridian; all 24
  crate names on crates.io, each checked against the registry's API.

---

## U · Core 4.0 adoption

Every U entry is about what already exists in this repository or its design;
none writes a component. U-0 and U-1 come first; nothing above
`prismata-core` is worked until both are merged.

### U-0 · Pin core 4.0.0 and regenerate

- Status: **Done, 21 December 2026**, with U-1 in one pull request: pinning
  4.0.0 regenerates the vectors in the same step (`cargo xtask generate`), so
  U-0 cannot be green before U-1's ports. The integrity was read from the
  registry again on the day and matches `core-4.0-gap.md` §3. The codegen reads
  the DTCG `shadow` type and `rgba` colours, keeps the prose and plain values
  4.0 puts inside groups, and lists the seed-shaped data it does not type
  (`DTCG_SKIPPED`: `control`, `light`, `floors.rules`, `atmosphere.kinds`). It
  types the motion fields `tracks`, `partWay`, `parts`, `timing`, `arrival` and
  `added`, with an unknown key still failing. `prismata.json` and
  `surfaces.json` are generated whole as static JSON trees (`data.rs`,
  `stacking.rs`). Review against `baseline/handoff/01-changes.md`: 393 flat
  values changed. 365 are palette values (handoff 07, R-33); `motion.spatial`
  and `motion.exit` doubled (R-42); `status` follows the listed signal colours;
  the four removed values are the old Mirage recipe (R-17 to R-20, R-61). No
  changed value is outside the handoff. `verify-generated` passes on 4.0.0 and
  fails on a planted stale byte; the one-colour check passes.
- Goal: `prismata-core` is generated from the published 4.0.0, and builds.
- Reads: `core-4.0-gap.md` §2 and §3; F-02's Status (superseded file);
  `pkg/tokens/prismata.tokens.json`, `prismata.json`, `motion-recipes.json`,
  `surfaces.json`, `surface-recipes.json` in the 4.0.0 tarball.
- Does:
  - Pins `[workspace.metadata.prismata.core]` to version `4.0.0` and the
    integrity recorded in `core-4.0-gap.md` §3, read again from the registry on
    the day. `cargo xtask fetch` refuses any other bytes.
  - Teaches `prismata-codegen` 4.0's shapes: the DTCG `shadow` type; the
    motion fields `tracks`, `partWay`, `parts`, `timing`, `arrival` and
    `added`; the new tokens (`floors`, `atmosphere`, `control`, `light`,
    `elevation`, the overlays, `frostDepth`, `frostDistortion`, `resinDepth`,
    `resinDistortion`, `glassBrightness`); `surfaces.json` `stacking`;
    `surface-recipes.json`'s 25 records and `fidelity.baseline.bend`;
    `motion.timingRules`; the eight palettes. A field the generator does not
    know still fails the build.
  - Removes every use of the values 4.0 dropped (`MIRAGE_BLUR`,
    `MIRAGE_FALLBACK_OPACITY`, `mirageSaturation`, `mirageBrightness`) in
    favour of 4.0's overlay values, as `pkg/assets/prismata.js` does.
  - Regenerates `src/generated/`, and reviews the diff against
    `baseline/handoff/01-changes.md`: each changed value should be one that
    file lists.
- Produces: a pull request with the regenerated code, the codegen changes
  and the review of the diff.
- Done when: `cargo xtask ci` is green; `verify-generated` is green on
  4.0.0 and fails on a planted stale byte; the one-palette-colour check of F-02
  still changes exactly that colour's lines; `lint-tokens` passes.
- Do not: hand-edit generated code; keep a 3.2.1 value "for compatibility";
  read core from a checkout's files instead of the pinned tarball.

### U-1 · Re-port the changed modules and regenerate the vectors

- Status: **Done, 21 December 2026.** `resolve()` is ported again from
  4.0's `prismata.js` (atmosphere drain in OKLab, floors, the five overlays and
  their opaque forms, glass brightness, depth and distortion, resting shadows
  from elevation data, and `stateTokens`). It reads `prismata.json` as data, as
  the JavaScript does. Preferences gain `overlay`; presets gain `overlay` and
  `overlay-out`; `state` gains `overlayFor`, `STATE_FAMILIES` and
  `stateFamilyFor`; `presets` gains `materialFrames`, `partWayFrame` and the
  shadow functions they use. `palette.js` and `fidelity.js` changed only in
  comments and browser-only code, and their ports pass unchanged. Vectors per
  file: fidelity 160, modality 14 + 90, palette 60 + 60, preferences 80 + 80,
  presets 90 + 40 + 12 + 131 + 131 + 40 + 40 + 81 + 74, resolver 80 + 80,
  spring 60 + 66, state 60 + 50 + 60 + 120 + 355 + 1: 2,251 cases in 26 files.
  The new files are appended at the generator's end, so the shared seeded
  stream leaves earlier files' inputs alone. A planted bug in each changed
  port fails its file. `prismata-core` builds for `thumbv7em-none-eabihf`.
- Goal: every port agrees with 4.0.0's JavaScript.
- Waits on: U-0.
- Reads: `core-4.0-gap.md` §3; F-03's Status (superseded file);
  `pkg/assets/core/{state,palette,preferences,fidelity,presets}.js` and
  `pkg/assets/prismata.js` at 4.0.0; `crates/prismata-core/vectors/gen-core-vectors.mjs`.
- Does:
  - Points the vector generator at the pinned 4.0.0 tarball and regenerates
    every vector file. `spring.js` and `modality.js` are byte-identical in 4.0:
    their vectors are regenerated and must come out the same.
  - Updates the ports of `state` (with `stateFamilyFor`, `STATE_FAMILIES` and
    `overlayFor`), `palette` (eight palettes), `preferences` (atmosphere
    clamped to 15–100; the `overlay` choice), `fidelity`, `presets` (with
    `materialFrames` and `partWayFrame`) and `resolve()` (the overlays, glass
    brightness, and the depth and distortion values).
  - Adds vectors for the new functions, in the existing format.
- Done when: `verify-conformance` passes every 4.0.0 vector on a hosted
  target and builds for a `no_std` one; a planted bug in each changed port
  fails it; the count of vectors per module is recorded in the Status line.
- Do not: loosen a tolerance to make a vector pass. A disagreement is a
  finding, recorded in the ledger.

### U-2 · Revise the design against core 4.0

- Status: **Done, 21 December 2026.** All ten design files carry the banner,
  in five pull requests (#22 to #26), and the reading page is rebuilt. The old
  names (`approved-crystal`, `prismata-preview`, `3.2.1`) appear in
  `docs/design` as history only, and `surface-recipes.json` only as the web's
  register or the adapter's input. No ruling was changed.
- Goal: the design files describe 4.0 and the Sketch baseline, so later
  entries can be built from them.
- Waits on: U-0 (so the design cites names that exist).
- Reads: each design file in full; `core-4.0-gap.md`; the baseline handoff
  `01` to `07`; `baseline/REVIEW.md` for the rulings each section touches;
  CONTRACT at 4.0.
- Does: one pull request per design file, or per pair, each adding a banner
  `Revised against core 4.0.0 (21 December 2026)` and changing only what 4.0
  made wrong:
  - 00: the supersession register gains the 4.0 rows; the standard is the
    Sketch baseline; Q-1 and Q-9 answered, Q-2 and Q-3 moot for the baseline
    tier, Q-6 settled by CONTRACT §8.
  - 01: generated data from 4.0's files; the adapter (B-13) and its
    retirement at X-1; the component model consumed as generated code.
  - 02: materials drawn to the baseline's values; the five overlays,
    Glimmer the default; glass brightness and refraction (`fidelity.baseline.bend`,
    Vello per `02-mechanisms.md`); neumorphic depth; framing and stacking;
    encoded-sRGB blending (B-6); the register's techniques in place of design
    02 §11's own table; dark mode drawn for itself.
  - 03: the recipes' tracks and parts; `partWay`; timing; T-1 to T-5 and how they are
    checked; the doubled small timings.
  - 04: each system's settings and services as register `technologies`.
  - 05: components from the model (role, parts, patterns, layout, state
    families, motion, availability); 44pt controls; the floors; icons from the
    record's set; R-28 for anything new.
  - 06: blocks and screens from the model.
  - 07: sound and haptics as U-8 designs them for the baseline (plan §13.3,
    ruling 1).
  - 08: semantics from the register's roles, proposed until ruled.
  - 09: conformance against the baseline's pictures; native tolerances,
    proposed first (B-7, plan §13.3 ruling 3); the new gates `verify-timing`, `verify-floors`,
    `verify-appearance`.
- Done when: every design file carries the banner; a search of `docs/design`
  for `approved-crystal`, `prismata-preview`, `Amethyst` and `3.2.1` finds only
  history; `surface-recipes.json` appears only as the web's register or the
  adapter's input; Rust's own `tools/build-proposal.mjs` rebuilds the page.
- Do not: change a ruling. Where 4.0 seems to contradict one of D-1 to
  D-11 or a later ruling, stop and ask Meridian (plan §14).

### U-3 · The disposition against the component model

- Status: **Done, 21 December 2026.** `tools/build-disposition.mjs` reads the
  pinned 4.0.0 tarball by default and core's component model beside the
  catalogue; it fails when the two disagree on the entries, or when a model
  availability is not a B-8 value. Each row shows the entry's role. Every
  ruled disposition is mapped into B-8 terms per system (`build` and
  `re-expressed` → `prismata`, the delegated `native-select` →
  `native-substitute`, `not-applicable` → `not-applicable`, a room form ruled
  "not offered" → `not-applicable` on `tv`). The model says `prismata` for all
  284 on every system, so 87 differences are listed for P-3, each with its
  ruling: 36 for the six not-applicable entries, 6 for `native-select`, 45
  for the television forms (S12-3). No ruled disposition was changed. Since P3-3 (23
  December) 16 television forms are left out, so 58 differ.
- Goal: every model entry has its availability on each of Rust's systems
  in the contract's terms (B-8), with S-12's rulings carried over.
- Waits on: U-0.
- Reads: `applicability.md` (S-12's rulings); `tools/disposition.txt`;
  Rust's `tools/build-disposition.mjs`; `pkg/tokens/components/`; the six
  registers.
- Does: teaches Rust's own disposition builder the component model: it
  reads each entry's role and its `availability` for `windows`, `linux`,
  `macos`, `ios`, `android` and `tv`, and records beside each row the B-8 value
  (`prismata`, `native-styled`, `native-substitute`, `platform-only`,
  `not-applicable`) that S-12's ruled disposition amounts to. A row whose value
  differs from the model's is listed as a register entry to propose (P-3),
  citing its S-12 ruling. Regenerates `disposition.md` with its "Core read"
  line on 4.0.0.
- Done when: the builder passes against 4.0.0's 284 entries; every
  departure from the model is listed with its ruling; the status tool reports
  the design read 4.0.0.
- Do not: change a ruled disposition. Mapping it into B-8 terms is
  bookkeeping; changing it is Meridian's.

### U-4 · Export needs against core 4.0

- Status: **Done, 21 December 2026.** `export-needs.md` reads 4.0.0: X-14,
  Q-1, Q-6 and Q-9 answered with their evidence; X-9, X-10, X-13, X-15, X-16,
  Q-5 and Q-8 restated by what is still missing; X-11 extended to every file
  4.0 added; Q-4 rewritten for the five overlays; X-17 added; X-3 to X-8 and
  Q-7 marked as additions to the baseline, drawn in U-8.
- Goal: `export-needs.md` says what 4.0 answered and what is still owed.
- Waits on: U-0. Takes S-13's goal for the rows 4.0 touched.
- Reads: `core-4.0-gap.md` §4; `export-needs.md`.
- Does: marks X-14, Q-1, Q-6 and Q-9 answered, with the 4.0 evidence;
  restates X-9, X-10, X-13, X-15, X-16, Q-5 and Q-8 by what is still missing;
  extends X-11 to the files 4.0 added (the component model, `states.json`,
  `surfaces.json`, the shader manifest, the record and the reference pictures);
  rewrites Q-4 for the five overlays; adds X-17, conformance pictures
  covering every model entry (the board exports are not in git); marks X-3 to X-8 and Q-7 as additions to
  the baseline (R-28), drawn by U-8 (plan §13.3, ruling 1). Updates the "Core
  read" line.
- Done when: every row cites a 4.0 file, or a spike file for what 4.0 left
  open; no row asks for what 4.0 publishes.

### U-5 · The scene and motion on 4.0

- Status: **Done, 21 December 2026.** The scene reads 4.0's 25 records
  (U-0, U-1) and gains `overlay` (the five overlays, `overlay_for`, and the
  paint each takes under every fallback and tier, CONTRACT §2) and `stacking`
  (`surfaces.json`'s rules, with the framing material); a test holds the
  scene's Resin rule and core's stacking data to the same answer. Motion
  gains `material` (each recipe's tracks as a shadow per keyframe, equal to
  `presets.materialFrames` for every recipe in four themes, and each part's
  clock) and `timing` (core's `motion-rules.cjs` ported). `cargo xtask
  verify-timing` passes all 69 recipes and finds a planted violation of each
  rule; it runs in `cargo xtask ci`. Review focus 5 has its first,
  scene-level test (`prismata-scene/tests/review_focus_5.rs`).
- Goal: `prismata-scene` and `prismata-motion` run on 4.0's data.
- Waits on: U-0, U-1.
- Reads: F-04's and F-05's Status (superseded file); design 02 and 03 as
  revised by U-2 where it has landed, else `core-4.0-gap.md` §2.
- Does: the scene reads 4.0's 25 surface records and the overlays; Resin
  never containing Resin is checked against `surfaces.json` `stacking` as well
  as the scene's own structural check, and a disagreement fails a test (X-16).
  Motion plays a recipe's `tracks`, `parts` and `partWay` beside its keyframes
  and computes the shadow per keyframe as `presets.materialFrames` does.
  Adds `cargo xtask verify-timing`: every recipe meets T-1 to T-5 as
  `motion.timingRules` states them.
- Done when: the existing tests and round trips pass on 4.0's data;
  `verify-timing` passes, and fails on a planted violation of each rule; the
  Review-focus test 5 has a first, scene-level form.

### U-6 · States and the component model as code

- Status: **Done, 21 December 2026.** `tokens/components/` and
  `tokens/states.json` are generated whole (`generated/model.rs`,
  `generated/states.rs`, one value per line) and read through typed views in
  `prismata_core::model`: components, parts, patterns and their variants,
  each state's family and what it changes per part, motion ids,
  availability, the control recipes and the resolved layers. The codegen
  refuses a field core's schema does not have. A test walks all 284 entries
  and finds one family for each of the 1,012 states, the same in the model,
  `states.json` and the port of `stateFamilyFor`; it also checks that every
  motion, surface and component an entry names exists. `verify-generated`
  covers both files, and changes one entry in a copy of core on every run to
  check that only that entry's lines change. Finding: the dialog's `overlay`,
  `overlay-out` and `dismiss` are presets in `presets.js`, not recipes (X-9).
- Goal: the model and the states exist as typed, generated Rust that F-08
  and the C slices build on.
- Waits on: U-0, U-1.
- Reads: `pkg/tokens/components/` (and `schema.json` in
  `baseline/record/components/`), `pkg/tokens/states.json`, CONTRACT §4.
- Does: generates the component model (entries; parts and patterns with their
  variants, layout, the state family of each state, motion ids, availability)
  and `states.json` (families, the 1,012-state map, the control recipes, the
  resolved layers per palette and mode) into `prismata-core`, read through
  typed views as the surface recipes are.
- Done when: `verify-generated` covers the new modules; a test walks all
  284 entries and resolves each state to a family; changing one entry in a
  copy of core changes only its generated lines.

### U-7 · Conformance against the baseline

- Status: **Done, 21 December 2026.** Meridian ruled that the proposed
  values are used now and ruled at M2, on measured renders (N-2). `cargo xtask verify-appearance` fetches the 34 conformance
  pictures at the pinned tag, checks each against core's hashes (and the hash
  list against its own pin), and holds two comparisons: level, for glass,
  overlays and fills, and depth, as `read-depth.mjs` reads it. It plants a
  damaged picture, a step past the level tolerance and a sunk half on every
  run and fails if one passes. The tolerances are data
  (`docs/conformance/native-tolerances.json`), `proposed`, with their basis;
  the file may not say `ruled` without naming a ruling. `evidence-plan.md` §4
  has the method and the review step for an entry no picture covers. It
  compares no scene yet: F-06 draws them. No baseline picture is in this
  repository.
- Goal: a gate that compares the library's drawing with the baseline's
  pictures, and an evidence plan that says so.
- Waits on: U-0.
- Reads: `evidence-plan.md` (S-11); `baseline/handoff/04-verification.md`;
  `baseline/record/reference/` and `reference-hashes.json` at `v4.0.0`;
  `proposals/2026-12-20-web-conformance-report.md` (how the web measured its
  tolerances; its numbers are not used here).
- Does: re-bases `evidence-plan.md` from the web's screenshots to the
  baseline's pictures; defines `verify-appearance`: fetch the pictures at the
  pinned tag, check their hashes, render the matching conformance scenes, and
  compare per quality (values exactly; depth by `read-depth`'s signs; glass and
  overlays by level). Proposes a native value per quality first (plan §13.3,
  ruling 3), starting from the baseline's own noise floor
  (`04-verification.md` §4), not from the web's numbers, and revises it from
  S-04, S-14 and M2's measurements. The gate runs on the proposed values,
  marked `proposed`, until Meridian rules them, and each difference also goes
  to Meridian as a side-by-side. The values go to core as a proposal, the way
  the web's conformance report did, on Meridian's yes; builds the fetch and the comparison in `xtask` with a planted
  difference. For an entry no conformance picture covers, defines the review
  step on this Mac against its v49 board: a side-by-side, the measured
  differences with their sizes, recorded in `evidence/`, the board itself not
  copied. The scenes themselves are drawn when F-06 can draw them.
- Done when: `evidence-plan.md` cites only the baseline as the appearance
  standard; `verify-appearance` fails on a planted difference and on a picture
  whose hash does not match; the native values are put to Meridian; no baseline picture is committed to this
  repository.
- Do not: commit a picture, or tune a tolerance to pass.

### U-8 · Baseline additions for native systems, television, sound and haptics

- Status: **Done, 22 December 2026**: drawn, and ruled whole (`requirements.md`,
  U8-1 to U8-12). The native entries, blocks and motion, the sounds, the select's threshold
  and the television are approved as drawn. The third sound set is the
  approved one (U8-6). The device profiles are approved (U8-8). The five Sketch documents, the page that plays the cues, and the
  notes are in core's `baseline/Prismata Native/` and `baseline/native/`. The
  baseline's ten documents, builder and record are unchanged. The gentle library and
  the haptic patterns are approved (U8-11, U8-12), and core's pull request 95
  carries all of U-8. Core's own release of the entries, recipes and room
  tokens follows it. S-10 hears the sounds on phones and televisions and S-09 confirms the haptic
  mappings.
- Goal: what this library needs that the baseline lacks is designed and drawn
  in Sketch, approved by Meridian, and ready for the record and core.
- Ruled: plan §13.3, ruling 1 (21 December 2026): "The agent designs and
  draws them as part of the realignment step, or has the core session draw
  them."
- Waits on: U-2 (design 05 §5, 06 §3 and 07 revised against 4.0) and U-4
  (which of X-3 to X-8 and Q-7 are additions to the baseline).
- Reads: the baseline's handoff README and `REVIEW.md` at `v4.0.0`; the ten
  documents and the v49 exports for the language the additions must match;
  design 05 §5, 06 §3 and 07; `export-needs.md` X-3 to X-8 and Q-7.
- Does: designs each addition in the baseline's own language (materials,
  floors, motion rules, dark mode designed for itself): the native entries
  and blocks, the native motion recipes, the room scale and television focus,
  the sound cues and the haptic patterns. Sound and haptics, which a board
  cannot play, are drawn as specimen boards that give each cue's or pattern's
  parameters. Draws them as new boards, Sketch-first, through the baseline's
  own way of adding boards; R-64 allows that only for a change Meridian has
  asked for, as this one is. Either draws them itself or hands the brief to
  core's session, whichever is working core's baseline at the time, one
  writer at a time. Puts the boards to Meridian as one batch. Once approved,
  the record carries them and core publishes them, through a pull request to
  core opened on Meridian's yes, as P-1 is.
- Done when: every addition of X-3 to X-8 and Q-7 is drawn and Meridian has
  ruled on it; the approved ones are in the record and requested in core.
- Do not: change an existing board, value or record entry; commit the
  documents except at a build Meridian approves; build N, T or A on a drawing
  before core releases it; copy a board into this repository.

### U-9 · Core 5.0.1: the renames

- Status: **Done, 21 December 2026.** Pinned to 5.0.1 (`v5.0.1`, `52818ff`),
  regenerated, and the ports and vectors moved with it.
- Goal: the library takes the names core released after Meridian's ruling that
  Prismata never names outside platform materials (c52z8, N-1).
- What changed in core: `acrylicBlur` and `acrylicSaturation` became
  `frostBlur` and `frostSaturation`; `micaInactive` became `plasticInactive`;
  the `--pr-acrylic-*` and `--pr-mica-inactive` properties, the `acrylic` panel
  name in `overlayFor` and the `inspiration` fields are gone. No token value,
  motion recipe, surface recipe or baseline picture changed, so the design
  files' reading of 4.0 stands.
- Done when: `cargo xtask ci` is green on 5.0.1, and no hand-written file
  outside history and S-14's evidence names an outside material.

---

## S · Spikes

No component is written in this phase. Spike code is thrown away. Each spike
produces a file in `docs/spikes/` with captures, measurements and a one-line
verdict per question, using the labels **stated**, **reported** and
**unknown**. Every "Evidence" paragraph reads through plan §12. Where an entry
says "beside the baseline", it means the baseline's pictures for the same board
(U-7).

### S-01 · The desktop host and its three answers

- Status: **Done, 22 December 2026.** Findings in
  [`spikes/S-01-desktop-host.md`](spikes/S-01-desktop-host.md). winit and AccessKit
  stay for all three. NVDA, Orca (GNOME and KDE) and VoiceOver read every control.
  On macOS a dialog announces its own question (F-11), and text entry on macOS and
  Windows needs the library's own bridge (F-07, F-11).
- Evidence: Windows and Linux at E2 on CI runners (the AccessKit tree, the
  adapters' tests, composition through scripted input-method events); macOS at
  E4. Narrator, NVDA and Orca walk-throughs, the WinUI and GTK embedding check
  and real per-monitor scaling are the first beta's checklist.
- Goal: prove, on Windows 11, GNOME and KDE under Wayland, and macOS, that a
  hosted library answers the three questions of design 00 §4.
- Reads: `docs/spikes/H-02-toolkit.md`, design 01 §4, 08 §3–§4; the
  `roles` of `platforms/windows.json`, `linux.json` and `macos.json`.
- Does: one window with a text field, a list, a button and a dialog, drawn
  by a throwaway renderer over winit and wgpu, with an AccessKit tree. Records
  what each screen reader announces for each control, against the role mapping
  the register proposes; Japanese and Arabic composition; the same screen
  embedded in a WinUI and a GTK host; scaling at 100% to 200%; which settings
  the windowing crate exposes.
- Produces: `docs/spikes/S-01-desktop-host.md`, and the evidence P-3 needs
  for the three desktop registers' roles.
- Done when: each of the three answers is **stated** per system, or its
  shortfall is written up with a decided fallback.
- Do not: choose on a demo. Choose on the screen readers' output.

### S-02 · The phone and tablet host

- Status: **Done, 22 December 2026.** Findings in
  [`spikes/S-02-mobile-host.md`](spikes/S-02-mobile-host.md). Phones and tablets use
  a native view the library writes, and not winit: iOS 27 stops a winit application
  as it opens. AccessKit's adapters are ready on both systems, so neither branch of
  design 08 §3 is needed. TalkBack reads every control. F-07 draws Android's
  selection handles; F-11 announces dialogs and adds headings and list positions there.
  The same screen ran on the Pixel 6 Pro. Not run: VoiceOver on a device, TalkBack on
  the Pixel, and an older version of each system.
- Evidence: iOS and iPadOS in the simulator (E3); Android on the Pixel 6 Pro
  (E4) with TalkBack. VoiceOver speech on hardware, dictation and one-time codes
  are TestFlight checklist items.
- Goal: the same three answers on iOS, iPadOS and Android.
- Does: the S-01 screen inside a native view on a current and an older
  device of each system, once through the windowing crate and once through a
  hand-written native view. Records VoiceOver and TalkBack output against the
  roles `platforms/ios.json` and `android.json` propose; the state of the
  accessibility adapters for both systems, read from their repositories on the
  day, including text editing; soft-keyboard entry, autocorrection, dictation,
  one-time-code offers and the edit menu; safe-area and keyboard insets;
  suspend and resume with the surface lost.
- Produces: `docs/spikes/S-02-mobile-host.md`, the decision between
  branches 1 and 2 of design 08 §3, and P-3's evidence for those registers.
- Done when: a path to an accessible, text-capable view exists on both
  systems with its cost.

### S-03 · The television host

- Status: **Done, 23 December 2026.** Findings in
  [`spikes/S-03-television-host.md`](spikes/S-03-television-host.md). Both systems are a
  go, on the library's own view. On tvOS each control is one object that takes the
  focus and speaks (design 08 §3, branch 2); AccessKit's adapter cannot follow the
  focus there. On Android TV the remote, the keyboard and TalkBack all work. Not
  run: stick-class devices, VoiceOver on a television.
- Evidence: tvOS in its simulator, Android TV in the emulator (E3), remote
  keys included. Stick-class limits and overscan from beta testers.
- Goal: prove the library runs and can be operated by a remote on tvOS and
  Android TV.
- Does: confirms the Rust target's support level and toolchain needs for
  tvOS; runs the S-01 screen on a current Apple TV and a stick-class Android TV
  (simulator and emulator first); records remote key delivery, the root Back
  rule, VoiceOver and TalkBack on television against `platforms/tv.json`'s
  roles, overscan, and the GPU backend and features each device reports.
- Produces: `docs/spikes/S-03-television-host.md`.
- Done when: a go or no-go for each television system, with what a
  stick-class device cannot do.

### S-04 · The materials, against the baseline

- Status: **Done, 25 December 2026**, with the phone's rule provisional. Findings in
  [`spikes/S-04-materials.md`](spikes/S-04-materials.md). All five materials and
  five overlays are drawn, 254 of 256 regions within 1.5 levels of 255. Design 02
  is corrected: each pane blurs its own pixels. The Pixel draws the same pictures as
  Metal and is too slow at `baseline` with nothing cached, so F-06 settles its rule. The
  single-pane fallbacks have no board and go to F-06.
- Evidence: E4 on this Mac (Metal) and the Pixel 6 Pro (Vulkan, OpenGL ES);
  E2 through WARP and lavapipe.
- Goal: prove the strata compositor draws the five materials, the five
  overlays and the four fallbacks to the baseline, and set the budgets of
  design 02 §8.
- Reads: design 02 (revised by U-2 if landed); the record's material
  values; `surface-recipes.json` through the adapter; CONTRACT §2;
  `baseline/handoff/02-mechanisms.md`; the baseline's boards for materials and
  overlays, and for nesting and hierarchy in `baseline/exports/v49/` and `exports/review/`.
- Does: draws the baseline's stack: the materials, the five overlays under
  a dialog, Glimmer by default; Haze and Stone framed on Frost; glass
  brightness and refraction; raised and dipped depth; a Frost panel over a
  scrolling list; a Frost menu over a Resin toolbar; every fallback from the
  system's own settings; `lite`; 100% to 200% scaling, in both modes and at
  least two palettes. Measures frame time and memory per device class.
- Produces: `docs/spikes/S-04-materials.md`: each capture beside the
  baseline's picture, the numbers, the measured differences (input to U-7's
  native tolerance proposal), and Q-4 restated for the overlays.
- Done when: every material and overlay is drawn or is an export need, each
  difference from the baseline is measured, and each device class has a
  fidelity rule that holds its frame rate.
- Do not: tune a value to match a picture. A mismatch is a finding.

### S-05 · The content renderer

- Status (3 December 2026): `vello_gpu` with `vello_cpu`; Q-S05-1 ruled
  (option 3; glyph tests (a) and (b) a known deviation, linebender/vello#2036
  followed, its drafted comment unposted). Findings in
  [`spikes/S-05-content-renderer.md`](spikes/S-05-content-renderer.md). Stands
  under 4.0: nothing in 4.0 changes the criteria. **Done, 25 December 2026:** the
  Pixel draws the same pictures. Its Vulkan driver crashes on `vello_gpu`'s shaders
  (`open-issues.md` N-8), so it runs there through OpenGL ES.

### S-06 · Tokens, generation and the ports

- Status: **Done (2 December 2026) against 3.2.1**, and taken over by U-0 and
  U-1 for 4.0. Its findings ([`spikes/S-06-generation.md`](spikes/S-06-generation.md))
  stand as the method.

### S-07 · The motion engine

- Status (2 December 2026): the engine agrees with `spring.js` on all 117
  cases; retargeting leaves no jump; the WGSL caustics leave the rest frame
  identical on Metal. `spring.js` is unchanged in 4.0, so this stands. **Open:**
  the per-class budgets, Direct3D 12 and Vulkan, and the 4.0 tracks, which U-5
  takes.

### S-08 · The view model

- Status: **Done, 22 December 2026.** Findings in
  [`spikes/S-08-view-model.md`](spikes/S-08-view-model.md). Closures stay the base;
  components are erased so that deep screens compile; `build` and `rebuild` are
  handed the state so that a list describes only the rows in view. F-08 builds it.
- Unchanged by 4.0, except that the 200-view screen is
  built from component-model entries (U-6) so the measurement covers the
  model's shape.
- Goal: settle the `View` trait's shape and its compile cost.
- Does: the same screen three ways (closures over state, messages,
  signals); clean and incremental build time, binary size, and one changed row
  in a 10,000-row list.
- Produces: `docs/spikes/S-08-view-model.md`, and design 01 §5 corrected.
- Done when: the three measurements exist for all three styles and the
  trait's final shape is in the design.

### S-09 · Platform services

- Status: **Done (23 December 2026).**
  Findings in [`spikes/S-09-platform-services.md`](spikes/S-09-platform-services.md).
  Every service asked for exists where design 04 §4 says, with five corrections made
  there. Opened panels on macOS and Windows are on the beta checklist. Scrolling on
  macOS, iOS and Android has formulas that match each system's own view.
- Evidence: macOS and Android at E4; iOS, iPadOS, tvOS and Android TV at
  E3; Windows and Linux at E2 where a runner has the service.
- Goal: confirm every binding in design 04, or replace it, as the
  `technologies` each register will list.
- Does: from a running build on each system, calls each service of design
  04 §4 once: settings and their change notices, insets, window chrome,
  haptics, pickers, sharing, notifications, the macOS menu bar, biometrics,
  media session, attitude. Compares each scroll-physics model with the
  system's own scroll view.
- Produces: `docs/spikes/S-09-platform-services.md`: one row per service per
  system, **stated** or replaced, with store-review implications, in the shape
  of a register `technologies` entry (P-3).
- Done when: no row of design 04 §4 is unconfirmed.

### S-10 · Sound

- Status: not started. Sound's place in the baseline is drawn by U-8 (plan
  §13.3, ruling 1); the listening sessions need Meridian's designers.
- Goal: find out whether the sound set of design 07 is good, by ear.
- Does: synthesises candidate recipes for the fifteen cues; plays them
  through a phone speaker, a laptop, a television and headphones, in a quiet
  room and with music playing; measures latency from input to sound on each
  device class; holds two listening sessions with Meridian's designers.
- Produces: `docs/spikes/S-10-sound.md`, candidate recipe values for X-7,
  and a recommendation per voice: synthesised or recorded.
- Done when: Meridian's designers have signed the listening record, and each
  voice is marked synthesised or recorded.
- Do not: treat the candidates as tokens. They become values only when core
  publishes them.

### S-11 · The evidence plan

- Status: **Done (2 December 2026)**: floors and beta accounts ruled (S11-1
  to S11-5); [`evidence-plan.md`](evidence-plan.md). Its appearance standard is
  re-based by U-7.

### S-12 · The applicability pass

- Status: **Done (2 December 2026)**: every disposition and form ruled
  (S12-1 to S12-4); [`applicability.md`](applicability.md). Its rulings are
  mapped into the model's availability terms by U-3.

### S-13 · Export needs

- Status: **Done (23 December 2026)**, read again at core 5.11.0 on 26 December. Five rows are left
  that block nothing, and X-3 waits for a core release.
- Goal: `export-needs.md` made final.
- Does: confirms or drops the remaining rows with evidence from S-01 to
  S-14; hands the file to P-1.
- Done when: every row cites a 4.0 file or a spike file, and P-1 is ready
  to put to Meridian.

### S-14 · Native materials

- Status: **Done for Apple's systems (23 December 2026).**
  Findings in [`spikes/S-14-native-materials.md`](spikes/S-14-native-materials.md).
  Nothing fits over the library's own drawing. Over content it cannot read, the thin
  blur under Prismata's paint is proposed. Windows waits for a tester's pictures and
  the second layer's cost for a phone. **Re-based on 4.0:** the result is a register
  `technique` per material per system (B-9), judged against the baseline.
- Reads: design 02 §11 (revised by U-2), 04 §4.8, CONTRACT §2, the
  registers' `materials`, the baseline's material boards.
- Does: for each candidate of design 02 §11.2, a Frost sheet, a Resin
  control and a menu on the native path and on the Prismata path, side by side
  with the baseline's picture, in both modes and two palettes; the adjustments
  of §11.4; the frame split's cost; alignment through `drawer-in`.
- Evidence: Liquid Glass on macOS (E4) and in the simulators (E3);
  `NSVisualEffectView` (E4); Mica and Acrylic on Windows 11 are beta items.
- Produces: `docs/spikes/S-14-native-materials.md`: each mapping with its
  captures and a proposed technique (`native`, `native-adjusted`, or
  `prismata`) for P-3; the frame cost; measured differences for U-7's native
  tolerance proposal.
- Done when: every candidate has a reviewed proposal for the versions in
  hand, or waits for a tester's captures.
- Do not: use a native material anywhere its register entry is not ruled.

---

## P · Shared entries

### P-1 · The core export request

- Status: **handed over (23 December 2026).** Most of it was answered in core 5.1 to 5.6
  through the native libraries' joint request. What is left went to the Core & Baseline
  session as needs: X-11, X-12, X-13, X-16 and X-17.
- Waits on: S-13; Meridian's yes to the pull request (plan §14).
- Does: one proposal to core for what is not an addition to the baseline:
  X-1 (the typed Rust export, which the baseline's own sequence names), X-2
  (vectors for the JavaScript-only logic), X-5, X-9, X-10, X-11, X-12, X-13,
  X-16, and the contract and `rust/PARITY.md` text for 4.0. Opened in core
  through a new worktree from `origin/main`, never touching `baseline/`.
- Done when: the proposal is open in core with Meridian's yes, and each
  row of `export-needs.md` it carries cites it.
- Do not: add a value to this library while it is open; merge it without
  Meridian's word.

### P-2 · The status record

`libraries/status/rust.json` in core, in the shape of `web.json`, generated
from a build, with availability as the registers rule it. **Done when**
`tools/build-catalogue.cjs` merges it and `parity.json` shows the library.
Same rules for opening it as P-1.

### P-3 · Register entries for Rust's systems

- Status: **ruled (23 December 2026, P3-1 to P3-3)** and handed to the Core & Baseline
  session: [`register-proposal.md`](register-proposal.md). Done when core has it.
- Waits on: S-01, S-02, S-03, S-09, S-14, U-3. Ruled (plan §13.3, ruling 2):
  this entry proposes them.
- Does: proposes, for `windows`, `linux`, `macos`, `ios`, `android` and
  `tv`: each role's semantics from the hosts' screen-reader evidence; each
  material's technique from S-14; each component whose availability differs
  from `prismata` (from U-3), with its S-12 ruling; each technology from S-09.
  Put to Meridian as one batch, then opened in core on their yes. Shared with
  the other libraries that read the same registers: their proposals are read
  first.
- Done when: the entries are ruled and in core's registers.

---

## F · Foundation

Every F entry ends with its gates running in CI. Where an entry's Status
records work done against 3.2.1, U-0 and U-1 carry it to 4.0; the entry's own
remaining work is what is listed.

### F-00 · Dependencies

- Status: **Done (2 December 2026)** ([`dependencies.md`](dependencies.md),
  `deny.toml`, `verify-supply` green). Advisories since updated (#17).
  GStreamer is ruled out (N-3, 21 December 2026): Q-3 stands.

### F-01 · The workspace and CI

- Status: **Done (2 December 2026).** Lints as errors, `xtask` with
  `lint-tokens`, `lint-panics`, `verify-supply`, `verify-gates` and `ci`, each
  with an evidence stamp; CI on Linux, Windows and macOS, the MSRV and every
  target.

### F-02 · `prismata-core`: generated data

- Status: done against 3.2.1 (2 December; the surface recipes and key
  order, #12); re-pinned to 4.0.0 by U-0; the model and states added by U-6.
- **Handed to core (27 December 2026).** The crate is core's now, generated and checked there and
  published to crates.io. This repository follows it from 5.14.0 by exact version, and
  its generator, its copy and `verify-generated` are removed. The entry is closed. From 5.15.0 the
  crate carries Manrope, the grain and the catalogue too, so the copies here and `verify-font`, which
  compared them, are gone. Only the icons still come from npm, for a test.

### F-03 · `prismata-core`: the ports

- Status: every module a library uses was ported against 3.2.1 (four
  slices, 1,131 vectors plus `resolve()`'s); U-1 carries them to 4.0.
- **Handed to core (27 December 2026)** with F-02: the ports, their vectors and
  `verify-conformance`. Native fidelity signals (X-12) are still wanted from core.

### F-04 · `prismata-motion`

- Status: first slice done against 3.2.1 (closed-form motion, retargeting,
  finger release, reduced motion, the ceiling); tracks and timing rules added
  by U-5.
- Waits on: nothing. Core 5.10 published the tiers, their channels, the device classes and
  the native recipes, and all are generated here; the budgets are measured by this entry.
- Does: design 03 in full: closed-form springs, tracks and channels, the
  four tiers, budgets, gesture drive, presence, stagger, layout and
  shared-element motion, the `Pending` guard, the shared indicator phase.
- Done when: the checks of design 03 §12 and `verify-timing` pass against a
  virtual clock, and Review-focus test 5 passes.

### F-05 · `prismata-scene`

- Status: **Done against 3.2.1 (3 December 2026)**: an immutable display
  list; surfaces by recipe reference and branch; Resin never containing Resin
  refused at construction; strata; hit testing; a debug form that round-trips;
  29 tests and eleven planted bugs. Carried to 4.0 by U-5.

### F-06 · `prismata-render`

- Status: **in progress (started 27 December 2026)**, in six slices, each a pull request but the
  fourth, which is two.
  1. **Done: the materials.** `Look` reads the five materials and the five overlays from core's
     crate, for any palette and mode, and hands out plates. `Compositor` draws them with wgpu,
     asking for no more than OpenGL ES 3.0 has.
     - All 228 plates of the baseline's boards that are a material or an overlay have the
       builder's own numbers, in eight palettes and both modes. No value is typed here and no
       CSS is read, but for the width in front of a rim's colour.
     - On this Mac, 152 regions of core's twenty overlay pictures are compared: the mean is 0.37 of a
       level of 255, 115 are within the proposed 0.5 and 151 within 1. The worst is 1.11, inside
       Reverie in dark. `verify-appearance` draws them on every run.
     - The loader's arc is left out, with what it would be seen through. The controls on the boards have the builder's values until
       the components draw them.
     - Frost's grain is worked out from core's own SVG description of it. No picture is
       bundled. Its mean and spread are those of the baseline's.
     - A group is finished first and then faded, which S-04 had wrong. A pane's reduced picture
       has a pixel more on every side, because S-04's was up to 2.8 levels off in a
       wide blur's last pixels.
  2. **Done: words and icons** (27 December 2026), through Vello 0.5. `Content` holds them, and
     `Paint` puts it between the plates, in groups too.
     - Each layer of them is drawn on a picture of its own before the plates and then laid where
       it goes. Vello has one set of buffers, so two layers in one submission would both show
       the second's. Slice 4 keeps those pictures until their words change.
     - `vello_gpu` draws them. `vello_cpu` does where the graphics are only imitated, where a letter
       is a picture (0.5.0 panics on an emoji there), and where the other cannot. It is the
       feature `software`, which is on unless an application turns it off; without it such
       letters are left out and `Compositor::trouble` says so. The two agree to 3 levels of 255
       in Latin, Arabic and Japanese at six scales.
     - The boards' words are set in the library's own styles. All 878 fit the room
       Sketch gave them. In the pictures, 100 are not covered by anything: their ink and
       their sharpness are the baseline's to 2 per cent, and they stand within 0.6 of a pixel
       of it across and, since 28 December 2026, 0.03 in height, but for the kerning, which is ruled on (X-23).
     - Glass with words beneath it is compared now: 136 more regions, with a mean of 0.48 of a
       level, 80 within 0.5, 123 within 1 and a worst of 1.64. The 152 without words are as they were.
     - An icon is drawn from core's own path data, with lines that are as wide at every size. All 1,066 were
       drawn at 16, 24 and 32 points: each reaches as far as its path says, to a pixel. The boards
       that are compared have no icon. Core's set is in its crate since 5.16.0, and `icon` puts one of it on a screen.
     - S-05's figures are those of Vello 0.4. In 0.5 a curve is still followed to a quarter of a pixel, so
       Q-S05-1's known deviation stands. Speed is measured again in slices 4 and 6.
  3. **Done: from the element tree to a window** (27 December 2026).
     - `Root::stage` writes the screen as a `Scene`: the window's Plastic, each surface in its material,
       words, fields, what scrolls and what floats. `picture::draw` turns that into paint. The
       shell's `Renderer` puts it on the window, and is what draws one unless an application
       brings its own `Painter`.
     - A view says what a surface is made of (`Surface::material`). Glass on glass follows
       CONTRACT §2 by itself: Resin on Resin samples nothing, and a dialog comes over the overlay of
       its theme. A part with a palette of its own is drawn in it.
     - Words wait while what comes next does not touch them, so a page of cards has one layer of
       them. Forty scenes of overlapping glass and words were drawn both ways and agree to
       2 levels of 255.
     - The windows of an application share one graphics processor, asked for no more than
       OpenGL ES 3.0 has. They keep it until the application ends: `wgpu` cannot be let go of while a
       thread ends, and the first test on a real window crashed there.
     - The release application draws on an iPhone simulator, an Android emulator and this Mac.
       At rest on the Mac it draws nothing, and works for less than a hundredth of a second in ten. The renderer makes a
       program about 6 MB larger: 13.1 MB on a Mac, 12.5 MB on an iPhone and 13.9 MB on Android. The sizes
       in F-12's table are from before it. On a phone the ground still ends at the safe area (C-D).
     - Icons came with core 5.16.0 (28 December 2026). An icon is written into the scene as paths, in the
       colour of the text around it, with core's small drawing at 16 points and under. A program
       that uses none does not carry the set.
     - **Not drawn yet:** an icon turned round in right-to-left (X-26), what is selected in a field (X-24), the fade where
       something scrolls, Android's stretch, pictures, the focus ring and a component's states.
       The last two come with the components. `Renderer::trouble` says when a scene has
       something that there is no way to draw.
  4. **Done: what is kept from frame to frame, `lite` and the four fallbacks** (28 December 2026).
     - **Outer shadows.** A picture holds how much there is of each shadow, one in each channel, and the plate's
       shader gives it its colour. The straight part of a side is left out, so all plates with the
       same corners share one, wherever they are and in every theme. It is made when a
       shadow is met a second time, so a button that grows fills nothing. By itself a plate
       is never more than one level of 255 from one that keeps nothing.
     - **Blurs.** A pane is blurred again only when something under it changed, through as many
       panes as there are. It is kept from the second frame that it stays the same. While things
       move, all panes share one set of textures as before.
     - **Words.** A layer is drawn again when its words, colours or clip change, and not when it moves by whole
       pixels.
     - What a frame has no use for is let go of, but for shadows, which stay for 120 frames and
       have a limit of 16 MB. `Compositor::made` and `keeps` say what was drawn and what is held.
     - The baseline's boards are now compared with everything kept: the means are the same, 0.37 and 0.48.
     - In motion, at S-04's window size on this Mac: nine Resin cards that scroll take 7.4 ms and took
       9.8, a card that moves in an application 3.4 and 4.7, and a word that changes in a dialog 4.5 and 7.0.

     - **The four fallbacks.** The renderer reads each branch of core's recipe: which layer goes, and which
       colour fills a surface and draws its edge. A test fails when core says something there that is not
       read. `Theme::resolution` picks the branch from the person's settings and the product's. A contrast
       theme has its own two colours, which Windows gives (`SystemSettings::contrast`); no other system
       has one. Nothing picks `noBackdropFilter` before the software path (slice 5).
     - **`lite`** paints the ground again under Frost, under a dialog and under Resin that stands by itself, and
       blurs nothing. On bare Plastic such a pane is within a level of 255 of one that is seen
       through. A product asks for it (`Local::fidelity`). No device takes it by itself yet: that
       rule waits for the Pixel's timing, which Meridian sees first (slice 6).
     - The baseline has no board of a single pane in any of these. What was drawn was looked at, in
       light, dark and contrast, with a dialog and without. Core's words and its recipe differ about the
       edge when the system asks for less transparency (X-27).
     - **Not drawn:** the `full` tier, and the atmospheres other than Aurora.
  5. **Done: a lost graphics processor, short memory, and no graphics processor at all**
     (28 December 2026).
     - Where the graphics processor is lost, `Renderer` finds one again and draws the same picture, in the same
       call, up to three times. No host knows of it. The real-window test destroys the device of
       every window between two pictures and is not told, and both windows are drawn. A window that
       refuses its next picture is the first sign. `wgpu` says that a device is gone only when it is asked,
       and only once all that it had to do is done, which on Windows' imitated graphics was a picture too late.
     - A lost graphics processor holds on to its window until what it had begun is done, and on Windows no other
       can have the window meanwhile. So it is given up to a second. A window that cannot be made ready is
       never asked for a picture, because `wgpu` ends the application then.
     - An error of the graphics' that nobody asked about ended the application, which is what `wgpu` does by
       itself. Now `Renderer::trouble` says it. Where there was no memory for something, what is
       kept is let go of before the next picture.
     - `Painter::spare_memory` is called when an iPhone, an iPad, an Apple TV or Android says that
       memory is short. The probes on an iPhone and an Apple TV simulator and on the Android
       emulator hear it. Windows, macOS and Linux do not say it.

     - **Without a graphics processor** (`software::Software`) glass is a solid surface, in core's own
       branch for whoever cannot blur, and everything else is as it was. The plates are worked out by
       the shader's own arithmetic on every core, and Vello's `vello_cpu` draws the words. Only the part of
       the picture that changed is drawn again.
     - Beside the graphics processor's picture of the same twelve screens, in light, dark and contrast, it is 2
       levels of 255 off at the most and 0.07 on average.
     - A window of a desktop's takes it where there is no graphics processor, where the processor only
       imitates one, and where a lost one is not found again (`Renderer::by`). The system is handed the
       pixels through `softbuffer`. A phone or a television has no such way, and none was found
       without a graphics processor.
     - On this Mac, at S-04's window size and 2x, a whole window that scrolls takes 46 ms and one card that changes
       18. S-04 measured 285 ms and 2.1 seconds for one picture at 1x on imitated graphics.
  6. OpenGL ES on the Pixel, and its timing.

  The tolerance for glass is still proposed. The shaders (`.wgsl`) are not read by
  `lint-tokens`; every value of the design reaches them as a number from core.
- Waits on: S-04, S-05, U-5, U-7.
- Does: the vello backends; the compositor of design 02 §3–§4; the five
  materials and five overlays to the baseline; glass brightness and refraction;
  depth; all four fallbacks; the fidelity tiers; the optical layer in WGSL; the
  software path; device-loss recovery; the frame split and `MaterialSource`
  for native techniques, with the Prismata path always built.
- From S-04: a pane blurs its own part of the scene, reduced first; outer shadows
  are cached; a pane's plain middle takes a shader with no edge in it; a group
  with an opacity is faded as one picture; the single-pane fallbacks are drawn
  here, from the scene's branch.
- From the Pixel (S-04 §8, S-05 §10): on a Mali GPU it asks for OpenGL ES, once the
  library's view is shown to work with it. Outer shadows are cached first, then blurs and
  each stratum's content. No shader calls `textureLoad` on a texture passed as an argument,
  and a check says so. The phone is then timed again at `baseline` and `lite`, and
  Meridian sees both on it before its rule is fixed.
- Done when: `verify-materials` and `verify-appearance` are green on Metal
  (E4), and on Direct3D 12 through WARP and Vulkan through lavapipe (E2); the
  Pixel's Vulkan and OpenGL ES at E4; M2's captures are taken beside the
  baseline's pictures; the Review-focus device-loss test passes.

### F-07 · `prismata-platform`

- Status: **built on every system (26 December 2026)**, with what is left named here. Built: `SystemSettings` and how it lies over the
  product's preferences, `Watcher`, `Panel` with its answers and refusals, `Capabilities`,
  `NullPlatform`, and macOS's settings with their notices, compared with what the Mac's own
  `defaults` says. Built on 26 December: core's haptic cues for every system
  (`prismata_core::haptics`); the Mac's trackpad, its menu bar, and its panels for files,
  folders, sharing, printing, leave to notify and confirming the person. The Mac's tests
  show nothing: the panels are set up and answered without opening. Left on the Mac: the
  photo picker, and each panel opened once and looked at, which needs Meridian's yes. Left
  elsewhere: the keyboard menu of an iPad; sensors; printing words and pictures on Linux,
  whose portal takes a PDF only, so it waits for F-06 to draw one. Linux is built. Its test
  answers as the portals do, on a bus of its own, in every pull request;
  `tools/linux-desktop.sh` checks the settings against GNOME's and KDE's own portals in a
  container. No real desktop's file, print or open panel was pressed. Windows is built, and its test
  runs on GitHub's machine in every pull request: six settings changed, the file panels
  opened and pressed, and words, a picture and a PDF printed. Its sharing, its print panel
  and Windows Hello need a person's own PC. Its touch feedback waits for F-11, because
  Windows plays it on the pen or finger that touched. Android and Android TV
  are built, and `tools/emulator.sh` checks them; folders, photos and a finished print were
  pressed through by hand. Its vibration envelopes (API 36) wait for a phone that
  has them: core's waveform plays meanwhile. iPhone, iPad and Apple TV are built: settings, touch and panels, checked by
  `tools/simulator.sh` in simulators of its own. The iPhone's panels were pressed through
  (S-09 §3) and the iPad's were looked at. An Apple TV's settings are read there and not
  changed, because `simctl` cannot.
- A chosen file or folder is a `Document`, with a path or, on Android, an address. It is
  read, written and listed through `Platform`, which works for both.
- Needs a real iPhone: core's patterns felt; writing to a file saved outside the
  application, because a simulator does not hold an application to its own files; Face ID.
  The Pencil's two canvas patterns wait for its input (F-11).
- Waits on: S-09.
- Does: the traits of design 04 §5; `NullPlatform`; the five backends for
  settings, window services, haptics, pickers, sharing, notifications, menus,
  authentication, sensors; the Java shim. Each system setting maps to a
  core preference (reduced motion, reduced transparency, contrast, mode, text
  size, direction), and atmosphere and overlay are product settings.
- Done when: each service's test passes at the strongest tier in hand per
  system, and every component test passes with every capability off.

### F-08 · `prismata-ui`: the runtime

- Status: **done (26 December 2026),** but for what is named at the end. Built: `View`, `AnyView`, several views in a row,
  keyed views, the element tree with what about each element has changed, the comparison,
  and the guard. Its tests go from 4,000 random screens through six changes each, and eight
  planted bugs were caught. Then layout: Taffy over the element tree itself, only where
  something changed, in core's spacing steps. Room under a floor is raised to it and reported
  (core's S-10), and an audit measures the finished layout (S-13). In 6,000 random screens at
  both densities and four text sizes no floor is crossed, and in 2,500 more, laying out what
  changed ends where laying out everything does. Read here, not ruled: core's `smallUnder`
  grows with enlarged text, as the floors do (S-11). (Ruled otherwise on 26 December 2026,
  RS-1, and so since core 5.12.0: the floors stay as they are when text is enlarged. `Apart` has
  core's five steps between things by what they are to each other, `Columns` how many a
  container has room for, and a component whose rule moves its parts has core's step
  between them. The pin input's own rule, `Below::Shrink`, is built with it in C-G.) Then the theme scope: `Theme` holds the
  product's choices with the person's on top, `themed` changes some of it for a part, and
  `reads` describes a view again only for the axes it read. No part can give movement or
  transparency back to somebody who asked for less. In 4,000 random screens with six changes
  of state or theme each, the result is as if made anew. `motion_tier` and `feedback` join
  with what uses them. Then the overlay layer: `floating` opens a menu, a dialog or a sheet
  from the view it belongs to. It turns to the side with room, stays in the window, follows
  its trigger and closes once that has left the view (core's `floating` rule). Back closes
  the topmost, and nothing beneath a modal part can be reached. It keeps core's floor from
  the window's edges, 16 or in compact 8, and a sheet, which is attached to the foot and both sides, from the top (S-14). Its overlay is painted by F-06's scene, its entrance and exit wait for motion on
  elements, and one taller than its room scrolls with F-09. Then core's sizing contract
  (CONTRACT §10): a group takes a component's own `sizing` from the model, and layout does
  the six kinds, the named minimums and maximums, and `stack`, `reflow`, `wrap` and `grow`.
  Nothing is clipped: a minimum rises to what the parts need, and a maximum gives way to
  them. `by_room` describes a view for the width it gets, for the rules that turn one
  component into another (`select`, `collapse`, `simplify`). `scroll` came with F-09. `truncate`
  is the rule of one component alone, whose text says how many lines it has (`lines`, F-10). All 284 components, holding a label and two fields, stay inside
  core's smallest screen, and 200,000 random screens of nine sizings keep every floor. A
  thousand rows (6,001 elements) are laid out in 14 ms and one changed word in 0.5 ms, on
  this Mac. Then long lists: `list` has the rows in view and half a
  screen to either side, so a million cost what thirty do. It hangs on a row that is in view,
  so nothing there moves when rows above it are measured, arrive or leave. A row that has the
  focus is kept, and one that was never seen can be brought into view. On this Mac a scroll
  of 40 points through a million rows takes 0.02 ms, and 0.26 ms at worst. Last, `needs_frame`
  says whether anything is to be laid out or painted, and ten seconds at rest ask for none.
  Left to the entries that bring what they need: `verify-idle` on each host (F-12); for
  `verify-floors`, the `mark` floor (S-8), `fieldRim` and a page's gutter (S-12), with the
  components; and scrolling by hand, by wheel and by key (F-09).
- Waits on: S-08, U-6.
- Does: `View`, the element tree and its diff, the frame of design 01 §6,
  the theme scope with every axis (palette, mode, density, effects, atmosphere,
  fidelity, overlay), layout over Taffy with the floors, the overlay layer,
  virtualisation, the callback guard.
- Done when: the property tests for the diff and layout pass, and
  `verify-idle` and `verify-floors` are green.

### F-09 · `prismata-ui`: input, focus, gestures, scroll, forms

- Status: **done (26 December 2026).** `Root::input` takes what a host tells of fingers, pointers,
  keys, remotes, wheels and trackpads, and when. Focus is one engine for all of them: Tab
  in reading order, arrows through a part that is one stop, and a remote to what is nearest
  on the screen. It is kept as a place and not as an element, so a menu that becomes a sheet
  keeps it (Review focus 2). The ring follows the last input (c80r2). Scroll areas and lists
  move as each system's own view does, held to S-09's recordings, and what reaches its end
  moves nothing around it. A finger's drag, menu, double tap and pinch are the library's
  own. A component's form follows the window's width, the last input and the distance,
  while the application runs, and a theme can pin it for a part. `on_grip` is the remote's
  hold of P3-3. `look` gives the one state a component is drawn in, with core's family for
  it, and the rise across a room. It never gives one that core's model does not have for
  that component (X-19). `Walk::of_pattern` is the way through each of core's keyboard
  patterns (`Component::keyboard`); what the 14 rules say besides, as that Backspace removes
  the last chip, is their slices'. `PrismataForm` checks, sends once, and puts a server's
  answer on the same field as a rule's; the first field that is wrong has the focus.
  `verify-focus`, `verify-keyboard`, `verify-touch` and `verify-remote` work one test
  component with one input alone, on four classes of device, and find what is planted. Each
  component's slice hands its own screens to `operable::missed`.
  On random screens nested four deep a remote misses something on one in about 7,500, so
  no real screen goes without that check.
  Left to the entries that bring what they need: drawing the states, the scrollbar, the
  fading edge and Android's stretch (F-06); movement of the focus and of what is brought
  into view (`focus-move`; no recipe scrolls by key, because the baseline draws none);
  editing in a field (F-10, F-11); each host's own events, the predictive back's progress
  and the spawner that runs a form's `Mutation` (F-12, F-11).
- **To ask with the menu's slice:** core rules that a checkbox item toggles and the menu stays
  open, and that a disabled item can have the focus. A Mac's own menus close when an item is
  chosen and pass a disabled one by. Whether Prismata's menu on a desktop follows core or the
  system there is Meridian's to say.

- Does: input routing; the modality tracker; the focus engine; gesture
  recognisers; scroll physics per system and CONTRACT §9; `Form::Auto`; the
  `PrismataForm` model; states drawn by family (`states.json`) on the material.
- From P3-3: a remote's hold. Select takes hold of an edge, a divider, a handle or a dragged row, the
  arrows step it, Select lets go, Back undoes. Six television forms and every reorder use it.
- Reads: `Component::keyboard` and `composite_rule` (core 5.7, CONTRACT §16): how
  14 composite components answer the keyboard, what a disabled item does, and when
  a floating part closes. The 14 are ruled for the web libraries. The desktop forms
  here follow them too, unless the system's own habit differs; then ask.
- Done when: `verify-focus`, `verify-keyboard`, `verify-touch` and
  `verify-remote` run on a test component, and Review-focus test 2 passes.

### F-10 · `prismata-text`

- Status: **done (26 December 2026).** `Fonts` has Manrope and the system's faces. `Fonts::block`
  sets words in lines, and `Fonts::runs` gives their glyphs on a screen of any scale. The
  golden set passes in Latin, Arabic and Japanese at 100, 125, 150, 175 and 200 per cent.
  Lines are broken in points, so a text breaks in the same places on every screen, and each
  baseline is on a whole pixel. A letter may stand between two pixels across: rounding that as
  well would change the distances the typeface gives. Manrope is core's own file, from
  its crate since 5.15.0, and is the one the baseline is drawn with.
  A text can be cut to a number of lines by whole letters, or balanced, and its figures can all
  be as wide. `Editor` is a field's words: selecting, typing, composing, undoing, and passwords. The
  caret, the arrow keys and the selection are the library's own, because Parley's lose a
  line read from the right that another follows.
  In `prismata-ui` a view says `text("Save").step(Step::Label)`, and `Fonts` is the `Measure`
  that layout asks. A theme has a language, because Chinese, Japanese and Korean draw the same
  letter differently.
  On this Mac a text new to it takes 16 us in three rooms and one seen before 4 us, a key in a
  text of 20,000 letters about 1.5 ms, and reading the system's fonts 54 ms once.
- The weights and the `label` step are core's own since 5.21.0 (X-20).
- Left to the entries that bring what they need: drawing, with strokes thickened where a face
  has no weight that heavy (`Run::embolden`) and hinting on Windows (F-06); the systems'
  keyboards, and what a screen reader is told of a text (F-11); reading the
  fonts beside the first frame and not before it (F-12); the person's language from the system,
  which the application gives until then; several styles in one text, for a link or a
  highlight (the typography slice). A field that is one line long and longer than its room has
  to follow its caret (F-11).
- For upstream, if Meridian agrees to report it: in Parley 0.14.0 `Cursor::geometry`,
  `next_visual`, `previous_visual` and `from_point` give the next line for a caret at the
  edge of a line that is read from the right and ends with a return. A test here holds two of
  them, and fails when Parley mends it (`parleys_caret_loses_a_line_read_from_the_right`).
- Does: shaping, bidirectional layout, editing and selection; Manrope and
  system fonts with fallback; glyph placement at fractional scales.
- Done when: the text golden set passes at five scale factors in three
  scripts.

### F-11 · Text input and accessibility

- Status: **done (27 December 2026)**: the tree and the field, which are the same on every
  system; macOS; iOS, iPadOS and tvOS; Android and Android TV; Windows; Linux. The walk-through is
  in `evidence/0.1.0-alpha.0/walkthroughs/s-01.md`.
- **The tree is done.** `prismata-a11y` says what a thing is (`Is`), and each is of one of
  the model's twelve roles. In `prismata-ui` a component says `says(view, Is::Switch)`, and its
  words, its state and what can be done with it are read off the screen itself. `Root::read`
  gives an adapter what differs from last time, and `Root::act` does what comes back.
  `Root::announce` says something aloud.
  - What is written on a button is its name, and is not read a second time. What can be used
    by itself inside something pressed comes after it, because an iPhone reaches nothing in
    there.
  - Beneath a modal dialog there is nothing. A dialog says its title and question once.
  - A list says how long it is and which row is which, for the rows that are not there too.
  - A node's place is told as its place in what holds it, so scrolling tells of what scrolls and
    not of everything in it.
  - `verify-a11y` finds a missing name, a name without the words that are seen, a gesture
    with no action, an error that is not said, a number out of its range and a hidden
    button. Each component's slice hands its own screens to `access::unheard`.
  - Provisional: `Is`, which is finer than core's twelve roles, and what two of those are told as
    (X-21).
  - 500 rows take 0.9 ms on this Mac, and nothing while no screen reader is there.
- **The field is done.** `field(&s.name, |s, words| ..)` is a view that a person types in. The
  words are the application's: it is told all of them after each change, and what it
  puts in their place is shown. What is selected, composed and can be undone is kept with
  the element.
  - `prismata_text::Typing` is what a system's keyboard asks, whichever system it is: the
    words, the selection, what is composed, and where a letter stands. `Change` is all it can
    do. A bridge to a system knows those and nothing else, and `Watch` says what the system
    has to be told, because a keyboard that is told of its own typing starts again.
  - An application that changes what is typed (capitals, digits alone) waits until a composition
    is finished. Taking a letter away in the middle would break it off.
  - `Shared` holds the root for both a host and a keyboard. A question that comes while the
    library is at work has no answer, and does no harm.
  - Composed text outlives everything that is drawn (Review focus 1, the half that is
    here): new typefaces, another window and another theme leave it as it was. F-06 tests the same with
    a real device that is lost.
  - Each system has its own keys (`change_of`). A mouse selects by letters, words and
    paragraphs, a finger taps and rests, and a line longer than its room follows its caret.
  - A password is dots to a keyboard, a clipboard, a screen reader and a log. When a person asks
    to see it they can read it, copy it and hear it, and the other two still have dots.
  - Left to the component's slice (C-F): the label, the edge, and the drawing of the caret, the
    selection and the line under what is composed.
- **macOS is done**, and VoiceOver was heard on it (`tools/voiceover.sh`). `MacKeyboard` is a clear view over the window's own that the
  system types into while a field has the focus, so it works in any window, whoever made it.
  `MacReader` is what VoiceOver reads and works. Both are tried in a real window that is never
  shown, by calling what the system calls.
  - What S-01 found lost or wrong is right: emoji and dictation in a field where nothing
    was composed, and a held accent takes the letter's place.
  - A person's own key bindings mean in a field what they mean elsewhere on the Mac. What
    is around the field, as a list it opens, hears the key first.
  - The keys of a password are kept from other applications while its window has the keyboard,
    and no longer than that. `AppleClipboard` is the system's clipboard.
  - Not done: a real input method and dictation, which need the Mac's screen, and so Meridian's yes.
- **iOS, iPadOS and tvOS are done**, but for hearing them. `tools/simulator.sh` puts the screen
  of S-01, made with the library, in an iPhone, an iPad and an Apple TV, and asks what each
  system would ask.
  - `TouchKeyboard` is a clear view over the field that has the focus. The system corrects,
    composes, dictates and offers what it has kept, and draws its own caret, handles, loupe and
    menu. So nothing here draws those, and the library leaves the selecting by finger in that
    field to the system. By hand on 27 December: "Teh" became "The", a double tap gave the handles and
    the menu, and the system's own inspector read the whole screen right.
  - `TvBridge` makes each thing on the screen one object that the focus comes to and that is
    read, because `AccessKit`'s are not focus items (S-03). A field is announced as one of the
    system's own, and a list is a container. The library's focus follows the system's, and leads
    it into a dialog. The middle button on a field opens the system's screen for typing. Of a
    password nothing is given to it, so that is typed anew. Back that closed a dialog is not also the system's.
  - What can be done with something by its name reaches VoiceOver on all four of Apple's
    systems. No adapter passes it on (Windows, Linux and Android neither), which the first
    pull request missed. On a Mac the adapter's object is made to say that it has them. VoiceOver
    on a Mac says that there are actions, and names Remove.
  - `accesskit_ios` is built on older bindings than the library is. All that stands between
    the two is in `apple/old.rs`, and goes when the adapter moves on.
  - Not done: VoiceOver's speech, dictation, one-time codes and Scribble, which need a device
    (TestFlight's list). A remote's hold is not tried on tvOS: no component has one yet.
- **Android and Android TV are done.** An application's Prismata is in one Java view,
  `PrismataView`, which hands everything on and keeps no words. `AndroidView` is its Rust half.
  - A keyboard's calls become `Change`s directly. The spike kept a second copy of the text in
    Java, which would have lost undoing and what an application puts instead.
  - The handles, the magnifier and the menu are Android's own, so nothing had to be drawn for
    them in the baseline.
  - A key of a keyboard goes first to what is around the field, as on a Mac. On a television
    passing over a field opens nothing, and the middle button opens the keyboard.
  - `tools/emulator.sh AVD screen` asks what a keyboard and TalkBack would ask, and
    `tools/emulator.sh AVD talkback` turns TalkBack on and reads what it says. That found three faults: an
    empty password was read as "8 characters", a field with words in it was not named, and a
    status was read again when a dialog over it closed. The last would have been so on
    every system, and is mended in `prismata_a11y::Reader`.
  - Erasing around a composition ended it, against Android's contract. It goes on now.
  - Not done: the store of names and passwords, which comes with the forms (C-H); TalkBack's
    words for a tab, a link and something partly checked before Android 16, which come with
    those components; TalkBack on the Pixel, which changes the phone's settings.
- **Windows is done, but for hearing it.** `WindowsKeyboard` gives Text Services the field that
  has the focus, as a text store of the library's own: composing, corrections, the emoji
  panel, handwriting and voice typing all come through it. Letters that no such keyboard took
  come in through `letter`, from `WM_CHAR`. A password has no keyboard that composes.
  `WindowsReader` and `WindowsClipboard` are the other two.
- **Linux reads.** `LinuxReader` tells AT-SPI. What is asked comes on another thread and waits for
  the application's (`deliver`). `accesskit_unix` 0.24.2 needs `zbus` 5; zbus 5.19.3 and 6.12.0 have
  RUSTSEC-2026-0724 and RUSTSEC-2026-0740 mended, so `deny.toml` accepts no advisory. Typing and the clipboard came with the window in F-12.
- On Windows and Linux what can be done by name is a button inside the thing, because neither
  has a place for it (`prismata_a11y::Plain`).
- `tests/windows_window.rs` plays the part of a Text Services keyboard, and reads the screen
  through UI Automation from another thread. `tests/linux_window.rs`
  reads it through AT-SPI on a bus of its own.
- Left out by the adapters themselves, as read in their source on 26 December: only Windows and
  iOS tell whether something is open or closed, none tells that a field is wrong, and
  macOS still has S-01's wrong name for a heading. So what is wrong with a field is told as its
  description, and each host adds what its adapter leaves out where it can.
- Waits on: S-01, S-02; P-3 for ruled role mappings (until then the
  proposed ones, labelled provisional).
- Does: the input-method bridges of design 08 §4; `prismata-a11y`, mapping
  each model role through the register; the adapter wiring per host; the iOS
  and tvOS branch S-02 chose.
- Done when: `verify-a11y` is green; the S-01 screen's walk-through is
  recorded at the tiers of plan §12; composed text survives device loss.

### F-12 · `prismata-shell`

- Status: **in progress (started 27 December 2026)**, in three pull requests: the shell and the
  desktop's windows; the phones, tablets and televisions; `verify-bundled`.
- **The desktop is built.** `App::new()?.window(Window::new("Inbox", state,
  inbox)).run()` is an application.
  - `Pane` is one window's life with no window in it, so it is tried on every system and every
    host drives the same one. It says when there is a frame to draw, when to wake, and
    otherwise that there is nothing to do. The loop sleeps on that, and an idle window costs
    nothing.
  - `Proxy` changes a window's state from any thread, and `Spawner` runs futures beside it, with
    no runtime. An application may use its own instead.
  - A window is drawn by a `Painter`, which is given the tree and a surface that any graphics library
    takes. Unless an application brings one, it is the library's own `Renderer` (F-06).
  - Each window is joined to its system's settings, keyboard, screen reader and clipboard before it is
    shown, because Windows asks for what is read as a window comes and not again.
  - On a Mac winit hears no key while a field has the focus. The shell reads those itself, so
    Tab still leaves a field.
  - `App::behind` never comes to the front, for tests.
  - Linux's input methods and clipboard are winit's. An input method is told of the words around the
    caret, so it can correct one that is there, which S-01 found broken in winit 0.30. The
    clipboard answers in its own time, and what is pasted is typed in as it comes.
    `tools/linux-desktop.sh` types into a real window on Wayland and on X11, with an input method
    and with other programs' clipboards.
  - winit's beta has no clipboard on Wayland for a computer without a mouse. What was copied
    is then kept in the application, and nothing can be pasted from another one.
  - Left to the component that needs it: content in the title bar. The baseline draws no window
    buttons, and on Windows and Linux an application that takes the title bar has to draw them.
  - Not tried: an input method on X11; a panel over a Wayland window, which stands by itself
    because the window has no name to give; and a Windows keyboard that composes, in a window
    of winit's. winit turns the older input-method manager off for its windows, and whether
    Text Services minds is to be seen on a Windows machine.
- **The phones, tablets and televisions are built**, from the same source: `App`, `Window` and
  `Opener` are written once, and each system has a host beneath them.
  - Apple's have a scene for each window, and Android an activity, each with one view that the library
    draws in. An application names no class on an iPhone. On Android its manifest names
    `prismata.shell.PrismataActivity`, and `prismata_shell::android!(begin)` makes the function that
    `main` calls elsewhere the beginning of it.
  - What a window holds outlives what it is shown in. iOS takes a scene away from an application in the
    background, and Android makes another activity when a device is turned; both find the
    window again by the number the system keeps for it.
  - The display's clock runs only while there is a frame to draw. Whatever happens starts it, and the
    first tick with nothing to draw stops it.
  - Android takes a window's surface away when it is not seen. Its painter is dropped before Android
    has the surface back, and is asked for again with the next one.
  - The view stays clear of the system's bars and of its keyboard. What is outside it has the
    system's own colour. Plastic runs beneath those edges once `Screen` insets itself (`safe-area`, C-D).
  - Android 13 and later ask beforehand whether Back does something. It does while something floats or
    is held, and otherwise the system shows what is behind.
  - A second window opens on an iPad and an Android tablet. A phone and a television have one.
  - `tools/shell.sh iphone|ipad|tv` and `tools/shell-android.sh AVD phone|tv` run the probe as an
    application: it types, turns, goes dark, leaves, comes back with what it held, and in ten seconds at rest
    draws no frame and works for no more than a few hundredths of a second, which is `verify-idle` there. On
    Android a finger presses a button.
  - Android loses a key now and then in the moment that its keyboard comes back, from a field of its
    own as well: one of 24 there and two of 24 here.
  - Not tried: a scene that iOS has taken away and gives back; a finger on an iPhone and an iPad, which
    `simctl` cannot be; a mouse, a trackpad and a pencil on an iPad and on Android; a hardware keyboard on an
    iPad; a second window on an Android tablet; and real devices.
- **Beside the first frame.** `Fonts::new` has Manrope at once and reads the system's fonts on another
  thread. Only a text with a letter that Manrope lacks waits for them, so nothing is laid out twice and
  nobody sees an empty box. Core's Manrope has 583 characters since 5.24.0, so Polish, Greek
  and Russian are Manrope from the first frame. Vietnamese is not in it, and waits.
- **The person's language** comes from the system (`Settings::language`). It chooses how the letters are
  drawn that Chinese, Japanese and Korean share, where nothing says what the words are in. A screen
  reader is not told of it, or it would read an English application aloud in Japanese.
- **Found in Japanese:** a word still being composed when an Android device was turned was replaced
  by the next letter, because the new activity's keyboard took the composition for its own. What
  is composed is finished now when its view goes (`Pane::unseat`).
- **`verify-bundled`** is `tools/bundled.sh SYSTEM`. It packages the crates, unpacks them, builds
  `tools/bundled` against those alone in release mode, launches it and waits for its first
  frame. On a desktop it then rests for ten seconds with no frame and next to no work (`verify-idle`),
  and ends by itself. 27 December 2026:

  | System | Launched on | The program |
  |---|---|---|
  | macOS | this Mac, unseen | 7.1 MB |
  | Linux | Debian in a container, X11 | 14.3 MB |
  | Windows | GitHub's runner (`bundled.yml`) | 7.0 MB |
  | iPhone, iPad | simulators, iOS 27.3 | 6.5 MB |
  | Apple TV | simulator, tvOS 27.3 | 6.3 MB |
  | Android | emulator, Android 17 | 6.8 MB |
  | Android TV | emulator, Android 16 | 6.8 MB |

- **Still to do in this entry:** the same on the Pixel, when it is connected. Of design 04 §4.7, a
  memory warning empties what the renderer keeps (F-06), and nothing is kept for an application whose
  process has ended. Before the first release each package needs the licences' texts in it, which
  they do not have yet.
- Does: windows, the event loop, lifecycle, multiple windows, window
  chrome, the local spawner.
- Done when: `verify-bundled` builds a release application for all eight
  systems (E1) and launches it on macOS, the Pixel, the simulators, the emulator
  and the Windows and Linux runners.

### F-13 · `prismata-testkit` and the gates

- Status: **in progress (started 1 January 2027)**, in slices.
  1. **Done: the helpers.** `prismata-testkit` has the virtual clock, the simulated host
     over `Root` (keys, typing, pointer and touch, drags, throws, wheels, and settling on
     the virtual clock), the fault-injecting platform and panic log, accessibility-tree
     snapshots, and golden pictures drawn on the software renderer and compared with a
     tolerance in levels of 255. Its tests find a planted tree change, a planted picture
     change and a contained callback panic, and pass once each is removed. The kept outline
     and PNG are under `crates/prismata-testkit/tests/golden/`. The gates follow in later
     slices.
  2. **Done: the gates that can run now.** `cargo xtask verify-behaviour`,
     `verify-theme`, `verify-idle`, `verify-floors`, `verify-materials` and
     `verify-faults` run in `ci`. Each runs an exact test named for its gate and
     finds its planted faults: a deformation that compresses, a tier without
     `state`, a motion that has not arrived in the input's frame; a theme
     labelled with the wrong axis, a reader that reads another axis, a part that
     does not keep its own choice; a frame drawn at rest on the element tree,
     the simulated host and a window's pane; a layout measured against another
     density's floors; a plate without its recipe's layers and a fallback that
     does nothing; a native mapping that fails foreground clarity, order or a
     fallback; and a fault-injection script whose tree stops answering.
     `verify-faults` plants service refusals and callback panics through a
     random input script; device loss, surface loss and short memory are
     F-06's renderer tests. `verify-idle` checks the element tree, the
     simulated host (`Host`) and
     `Pane` across the device classes and feels. `verify-materials` draws every
     material and all four fallbacks through Prismata's own path on the
     software renderer for every palette and mode, on the graphics processor
     where one is present, and runs the automatic checks of design 02 §11.3
     for the reviewed native mappings in core's registers. `verify-floors`
     covers S-1 to S-7; field rims (R-41, R-46, R-50), the mark floor (S-8) and
     the page gutter (S-12) stay with the components, as F-08 notes. The native
     host that draws a mapped material waits on F-06's `MaterialSource`, so the
     automatic checks read the values core publishes. The remaining gates
     wait on the entries that bring what they test: `verify-catalogue` and
     `verify-targets` on F-14, `verify-bend` and `verify-room` on the
     components, `verify-feedback` on S-10, `verify-bundled` on F-12 and
     `verify-semver` on a published version.
- Waits on: U-7.
- Does: the virtual clock, simulated host, fault-injecting host,
  golden-image and tree-snapshot helpers; every gate of design 09 §6 as an
  `xtask`, with `verify-appearance`, `verify-timing` and `verify-floors`.
- Done when: each gate fails on a planted defect and passes when it is
  removed.

### F-14 · The catalogue application and the beta programme

- Status: **in progress (started 2 January 2027)**, in slices.
  1. **Done: the application shell.** `apps/catalogue` is the workspace member
     `prismata-catalogue`, launched through `prismata-shell` on a desktop. It
     lists all 284 entries of core's component model in core's order, searches
     them by id, name, category and role, and shows the chosen entry's id,
     category, role, states, motion, parts and availability per system. Theme
     controls preview palette, mode, overlay, density, font, atmosphere and its
     style, translucency, elevation, radius, reduced effects, reduced motion,
     motion speed, fidelity, form, direction and text size. An applied theme
     panel reads back the effective values, and Reset returns to core's
     defaults. `Local` and `Theme::with` now carry direction and text size for a
     part, so a scope can preview them; F-13's `verify-theme` still passes and a
     test covers the two new local axes. `cargo test -p prismata-catalogue`
     covers the entry list, search, the simulated host's search and selection,
     every control's own axis, and the controls applying to the page.
  2. **Done: the system wrappers.** `apps/catalogue/android/AndroidManifest.xml`
     names `prismata.shell.PrismataActivity` and the `prismata_catalogue`
     library, and `prismata_shell::android!(begin)` makes its entry point.
     `apps/catalogue/ios/Info.plist` and `apps/catalogue/tvos/Info.plist`
     describe the iPhone/iPad and Apple TV bundles. The CI target check
     compiles `prismata-catalogue` for every supported system target; the iOS
     simulator, tvOS simulator and Android targets pass here. The simulator and
     emulator launches wait for those runtimes and the Android SDK on this
     machine.
  3. **Still to do.** A specimen screen for every entry and every form; the
     baseline board name beside each entry (needs core data, X-28); motion tier
     and feedback controls, which wait on F-04's tier resolver and S-10's sound;
     the device panel's rule-by-rule why, which needs the tier resolver and
     feedback profile; the wrapper launches on simulators and emulators; the
     nightly run on the devices in hand; and the beta build with its checklist
     and report bundle.
- Does: the application of design 05 §6, with its iOS, tvOS and Android
  wrappers, showing each entry beside the name of the baseline board it is
  judged against; the nightly run on the devices in hand; the beta build with
  its checklist and report bundle.
- Done when: M3's components appear in every form at the tiers of plan §12,
  captured, and the first beta build is out.

**F's exit gate is M3.**

---

## C · Component slices

Slice letters are the programme's. Each entry owes the eight things of design
05 §3.2 for every model entry in the slice, in every form `disposition.md`
gives it, renders the entry from the component model (U-6), and is compared
with the baseline's pictures for it.

| Entry | Slice | Entries | Notes for this library |
|---|---|---|---|
| C-D | D: utility and layout | 39 | `safe-area` behaviour inside `Screen`; `portal` is the overlay layer; `resizable`, `drag-handle` and `toolbar` weigh more with a pointer |
| C-E | E: typography and actions | 26 | Text scaling to the largest system size in every golden set; the button's variants and loading slot from `patterns.json` and `states.json` |
| C-F | F: inputs, part one | 26 | Input methods and content types in every text input; `native-select` as its availability rules |
| C-G | G: inputs, part two | 26 | Date and time on ICU4X; the wheel is the compact form of these entries; the public `WheelPicker` waits on U-8's drawing and core's release of it; the knob's pointer points at the value, though its board draws it upright (28 December 2026) |
| C-H | H: forms | — | Design 01 §5 and F-09's model across the inputs; system autofill |
| C-I | I: navigation and overlays | 28 | The `Navigation` model; `menubar` to the macOS menu bar; overlays that leave the window, each behind its capture review; the five overlays, Glimmer the default; `dialog-in` and `dialog-out`; a rail's entry is never a second raised pill: its hover and its press are 4 pt inside the row (`stateInset`) |
| C-J | J: data display | 36 | `list` and `data-table` with full keyboard models, virtualised |
| C-K | K: charts | 24 | Drawn through the scene from core's chart tokens; the chart role's semantics from the register |
| C-L | L: feedback | 15 | Announcements by design 08 §7, balanced with comfort; `notification` mirrors to the system only when the product opts in |
| C-M | M: media | 5 | The system's playback engines; video as an external texture |
| C-N | N: commerce | 24 | `payment-method` hands off to the wallet and never collects card data |
| C-O | O: screens | 15 | Safe areas, Back and system states (design 06 §4) |
| C-P | P: blocks | 20 | Compositions of built entries only |

`rich-text-surface` and `editor-block` are sized apart (R-12) and may trail
their slices.

---

## N · Native slices

**Wait on:** U-8's drawing of each entry, Meridian's approval of it, and
core's release of it (R-28).

### N-A · Native components

The entries of design 05 §5 that the baseline and core have published, made
public. Most are the crate-private presenters the C slices already built.
**Done when** each published entry meets the eight things of design 05 §3.2
and matches its baseline picture.

### N-B · Native blocks

The blocks of design 06 §3 that the baseline and core have published, each
built only from built entries.

---

## T · The television pass

**Waits on:** S-03; U-8 for the room scale (X-6) and the television focus
pictures (Q-7), approved and released by core. D-9 is confirmed.

- Evidence: both television systems at E3, with remote input scripted.
- Does: the room form of every entry that has one; `focus-shelf`,
  `focus-grid` and `remote-hints` once published; the television profile for
  motion and feedback; `verify-remote` on every component.
- Done when: the catalogue application is fully operable with a remote on
  both television systems, with the walk-through recorded.

---

## A · Sound

**Waits on:** S-10, U-8, X-7, X-8. D-8 is confirmed.
Optional: the library ships without it.

- Does: `prismata-sound` as design 07 §5; the cue bindings; the per-class
  profiles; the settings row.
- Done when: `verify-feedback` is green and the listening record is signed
  off.

---

## H · Hosts

### H-1 · `prismata-embed` for Apple

At E3 and on this Mac; walk-throughs on hardware from TestFlight testers. The C
ABI; the Swift package with `PrismataView` for UIKit, AppKit and SwiftUI; a
sample inside a SwiftUI application. **Done when** the sample passes the
accessibility and text-input walk-throughs and the store's validator.

### H-2 · `prismata-embed` for Android

On the Pixel 6 Pro (E4). The AAR with `PrismataView` for views and Compose, and
the same sample and criteria.

### H-3 · `prismata-embed` for Windows and Linux hosts

At E2 on CI runners; walk-throughs inside each host from beta testers. A child
window for Win32 and WinUI, and for GTK and Qt. A host that does not pass is not
shipped as tier 1 until a tester's report passes.

### H-4 · Islands

`prismata-bevy`, `prismata-egui` and `prismata-iced`, each with its
`IslandCapabilities` from measurement, and `unaccessible-island` where the host
has no tree. **Done when** each sample runs and the catalogue application lists
it as tier 2.

---

## Q · Documentation

As PD-5: rustdoc on docs.rs with an example on every public item; the catalogue
application as the live reference; guides under Platforms on Prismata React's
documentation site, as PD-5 ruled; `llms.txt` and a generated component
manifest. **Done when** every public item has an example that
compiles as a doctest, and every model entry has a screen and a manifest
record.

---

## R · Release evidence

The full matrix of design 09 §7 on release builds, compared with the baseline;
the assistive-technology walk-throughs; the listening record if A ships; the
unsafe review; the complete status record; the bill of materials. **1.0 is
Meridian's call.**

---

## The 2 December entries, and where each went

| 2 December entry | Now |
|---|---|
| M-0 | M-0, done |
| S-01 to S-03, S-08 to S-10 | The same ids, against the registers |
| S-04 | S-04, re-based to the baseline's pictures and the five overlays |
| S-05, S-07 | The same, standing; S-07's tracks go to U-5 |
| S-06 | Done; carried to 4.0 by U-0 and U-1 |
| S-11 | Done; re-based by U-7 |
| S-12 | Done; mapped into availability terms by U-3 |
| S-13 | S-13, after U-4 |
| S-14 | S-14, producing register techniques |
| P-1 | P-1 (core export request) and P-3 (register entries); additions to the baseline go through U-8 |
| P-2 | P-2 |
| F-00, F-01 | Done |
| F-02, F-03 | Done against 3.2.1; U-0, U-1 and U-6 carry them; their remaining work stays |
| F-04, F-05 | Carried by U-5; F-04's remaining work stays |
| F-06 to F-14 | The same ids, judged against the baseline |
| C-D to C-P | The same, rendered from the component model |
| N-A, N-B, T, A | The same, waiting on the baseline route |
| H-1 to H-4, Q, R | The same |
| — | New: U-0 to U-7, P-3 |
