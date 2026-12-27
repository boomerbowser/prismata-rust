# Spike ledger — plan: ../development-plan.md (entries in ../handoff-entries.md)

The spikes' own code was removed on 27 December 2026, when all of those that had any
were done, because their build output filled the disk (Meridian). Commit `0cbdcd5` is the
last that has it. The findings are beside this file.

Progress record for the spike phase, kept so work survives a lost context. One
line per finished step; every deviation from an entry is a `Ruling:` line with
what it costs if wrong. This folder is not a git repository (no repository may
be created before M-0), so this file stands in for commit history.

Pre-flight: S-06 and S-07 share `prismata-core`'s spring and resolver
interfaces; S-07 reuses S-06's vector format and maths backend. No conflict.

- 2026-12-02 Ruling: spike code lives in `spikes/<entry>/` as standalone Cargo
  workspaces, not at the root — the root becomes the library's workspace at
  M-0/F-01, and spike code may not be carried into it — cost if wrong: none;
  the code is throwaway by rule.
- 2026-12-02 Ruling: no `git init` here — M-0 says a person at Meridian creates
  the repository; this ledger replaces commits — cost if wrong: no history of
  intermediate states.
- 2026-12-02 S-06: vectors generated (`vectors/gen-vectors.mjs`, seed
  0x5eed0006): 610 cases over 9 functions plus 3,600 maths cases.
- 2026-12-02 S-06 Ruling: the ports take a `JsValue` and reproduce
  JavaScript's coercions, so that hostile inputs can be replayed; the typed
  API a library would expose sits on top (`Preferences`, `GeneratedPalette`)
  — cost if wrong: the coercion layer is spike-only work; the finding asks
  core to state which coercions are contract (X-2).
- 2026-12-02 S-06 Ruling: comparison rule = bit-exact, except finite numbers
  within 2 ulp count as "within tolerance" and are reported; strings and
  quantised outputs have no tolerance — because V8's own `pow` is the
  platform's (matches macOS libm 1,200/1,200) and so is not portable — cost if
  wrong: a 2-ulp drift could flip a rounding boundary in a quantised output on
  some input not in the vectors; none did in 610 cases on either backend.
- 2026-12-02 S-06 Ruling: values that exist only in core's JavaScript are
  carried in files marked `// lint-tokens: ported-constants`, cited by line,
  and reported by the lint — the alternative (no port) fails F-03 — cost if
  wrong: none for a spike; the finding asks core to publish them (X-2).
- 2026-12-02 S-06: conformance 610/610 on `libm` (4 numbers within 2 ulp) and
  610/610 bit for bit on std maths (`cargo test -p s06-core [--features std-math]`).
- 2026-12-02 S-06: Clippy clean with design 09 §2's lints as errors on both
  maths backends; `cargo fmt --check` clean; codegen formats its own output so
  `cargo fmt` cannot make `verify-generated` stale.
- 2026-12-02 S-06 Ruling: `lint-tokens` accepts a same-line
  `// lint-tokens: allow(<reason>)`, counted and printed — the clean run had 4
  non-design literals (ECMA-262's 1e21, radix 16, two CSS `rgba(` templates) —
  cost if wrong: an allowance could hide a design value; each is printed for
  review, as design 09 §2 counts allowances.
- 2026-12-02 S-06: gates against planted defects — lint-tokens (float, hex
  string, hex integer, unit string: all caught, exit 1), verify-generated
  (one byte in tokens.rs: stale, exit 1), verify-conformance (one vector
  output changed: 1 of 60 differ, fails); each passes again once removed.
- 2026-12-02 S-06: `no_std` proven by building for thumbv7em-none-eabihf; MSRV
  1.98.1 (stable minus two) builds and passes 9/9. Not in CI: no repository.
- 2026-12-02 S-06: one palette colour changed in a copy of core → one value
  line changed in tokens.rs and one in flat.rs, plus the provenance banner;
  incremental rebuild 0.19 s debug, 0.70 s release; clean build of the crate
  0.38 s (this Mac, M-series, deps cached).
- 2026-12-02 S-07: spring vectors from `spring.js` (57 recipes × 41 times,
  plus 60 hostile springs, incl. three exact ζ = 1 cases): conformance 117/117
  on `libm` and on std maths.
- 2026-12-02 S-07 Ruling: spring displacement compares within 1e-12 of the
  travel as well as within 2 ulp — `spring.js` is ill-conditioned near ζ = 1
  (its over-damped branch divides by `b − a`) and `selection-travel` and
  `mark-in` have ζ = 1 + 1e-7, so a 1-ulp `exp` difference shows as up to
  1.7e-13; cancellation in `1 − x` at small t shows as 16 ulp of a small value
  — cost if wrong: none visible (1e-12 of a 1000 px travel is 1 nm); every use
  of the tolerance is counted in the test output.
- 2026-12-02 S-07: the engine's general solution draws spring.js's curve to
  6e-14 on all 57 springs; retargeting at ten points of every recipe changes
  position by 0 and velocity by exactly 0; 60/90/120 Hz agree bit for bit;
  reduced motion and resume-after-300 s are at rest with no frame requested;
  drawer-in released at 0.5/2/6 travel/s overshoots 0.38/0.40/1.26% and rests
  in 963/937/834 ms. `cargo test` in spikes/S-07: 9 tests, both backends;
  bare-metal build and MSRV 1.98 pass.
- 2026-12-02 S-07: engine cost on the M2 Pro, release: 9.2/17.4/21.7 µs a
  frame for 50 surfaces at 2/4/5 channels (≤0.26% of a 120 Hz frame).
- 2026-12-02 S-07: resin-caustics in WGSL on Metal via wgpu 30.0.2: rest frame
  0/81,920 pixels differ from no shader; moving frame 964 pixels, max 51/255.
  wgpu's default uncaptured-error handler panicked on a validation error
  (design 09 finding for F-06).
- 2026-12-02 S-07 Ruling: no comparison against the web's WebGL render of the
  same shader — the S-07 entry asks only for rest frame against no shader on
  each backend; the appearance match is F-06's `verify-appearance` — cost if
  wrong: the port could differ from the GLSL in a way only a side-by-side shows.
- 2026-12-02 Final verification (both spikes, both maths backends): fmt clean,
  Clippy 0 findings, S-06 9/9 suites, S-07 9/9 tests, verify-generated
  current, lint-tokens 0 literals. Proposal page republished as Version 5.
- 2026-12-02 Final review: self-review (no reviewer subagent: the user did not
  ask for subagents, so none was spawned); an advisor review follows.
- 2026-12-02 Review fixes (advisor review): (1) S-07 gained a retarget test
  that can fail (same-target retarget from three start velocities, 57 springs
  plus exact-critical and over-damped ones) and a velocity-derivative test;
  both fail on planted bugs (dropped velocity; critical-branch sign) and pass
  once removed. (2) S-06's five behaviours cited by vector case; RangeError
  path recorded as uncovered (none in 20,000 further random tries).
  (3) Authored hex is mixed case (196 upper, 176 lower); resolver comment
  corrected; finding added for F-03/X-1. (4) `pow` relabelled inferred: V8 is
  correctly rounded in 1,198/1,200 and shares macOS's two near-halfway
  misroundings. (5) Engine-cost tiers tied to design 03 §4's channels; the
  unmeasured television estimate removed. MSRV: both workspaces build on
  1.98.1 with all crates and targets.
- 2026-12-02 Ruling recorded (Meridian): develop without test devices; beta
  testers of release binaries cover systems with no host; development does not
  wait. Carried into plan §12 (tiers E1–E5), M1/M2 rows, CI, risks R-15/R-16,
  18 entries' evidence lines, design 00/04/09, README. Spike crates
  cross-compile for all 12 targets (tvOS std is prebuilt on Rust 1.100).
- 2026-12-02 M-0: Meridian created the repository and ran `cargo login`.
  Prepared locally only: LICENSE-MIT/-APACHE, `reserve/` with 24 placeholder
  crates (all pass `cargo publish --dry-run`), `git init` and one local commit
  (author set per-repo to match prismata-react, replacing a host-derived
  address). Nothing pushed, nothing published.
- 2026-12-02 S-11/S-12 decisions written to docs/s11-s12-decisions.md and put
  to Meridian. Page republished as Version 6; page.json records its address.
- 2026-12-02 Ruling recorded (Meridian): "Yes" to the push and the 24
  placeholders; native materials give Prismata a native flair, adjusted or
  replaced when too far outside the specification; Prismata renders every
  material itself everywhere. Carried into design 00 (S-5, S-6, D-3, §5),
  02 §1/§7 and new §11, 04 §4.8 and §5, 09 gates, plan constraint, M1, sizing,
  R-17/R-18, new spike S-14, F-06 note, X-15 and Q-9, README. Page Version 7.
- 2026-12-02 Meridian: "Let you merge". Merged #1 (S-11/S-12 rulings) and #2
  (F-00, F-01) by rebase. #2's CI had never started (GitHub registered no
  workflow while it lived only on a branch); after the merge the workflow is
  registered on main. F-02 opened as #3: prismata-codegen from the pinned npm
  package of @prismata/core 3.2.1 (integrity-checked), verify-generated with a
  permanent one-colour-change check.
- 2026-12-02 Ruling recorded (Meridian): move forward while GitHub Actions is
  down. PRs merge on the local equivalent of every CI job, listed in the PR.
  #3 local: xtask ci pass; verify-supply clean; 1.98 tests pass; 12/12 target
  checks (after adding the targets to the pinned 1.100.1 toolchain).
- 2026-12-02 F-03 first slice: ports into prismata-core (libm only; std-math
  dropped as a spike measurement), vectors generated by core's own JS from the
  pinned npm package and committed (identical to the spikes'), verify-conformance
  gate. Ruling: vectors are committed beside the tests so `cargo test` needs no
  Node; their freshness is checked exactly only where engine and platform match
  the recorded ones (S-06: V8 maths is platform-dependent) — cost if wrong: on a
  different host a stale vector file goes unnoticed until the matching host runs.
- 2026-12-02 Merged on local gates: #5 (F-02 motion recipes, F-04 first
  slice: prismata-motion), #6 (F-03 modality, presets), #7 (F-03 fidelity).
  Rulings: rest is read as a fraction of each motion's travel (spring.js's
  definition; the spike used absolute thresholds) — cost if wrong: rest
  timing differs from the spike's by tens of ms; the motion-speed ceiling uses
  "at rest for good", not first-at-rest — cost if wrong: a slightly faster
  minimum speed than strictly needed; rule regexes compile with
  regex-automata (no look-arounds/back-references) — cost if wrong: a core
  rule using them throws here where a browser accepts it (X-12).
- 2026-12-02 M-0 closed: all 24 placeholder crates published (17:31 to
  20:42 UTC, paced by crates.io's new-crate limit), each confirmed through the
  registry's API. GitHub Actions recovered; the backlog's last run on main
  (67f4239) passed the gates on Linux, Windows and macOS; #9 adds
  workflow_dispatch and its run passed Linux, Windows, MSRV and supply (macOS
  jobs stopped at 15m01s with no error from the jobs; re-run requested).
- 2026-12-03 Found and fixed: the generator emitted every JSON object in
  sorted key order (serde_json without `preserve_order`), so palettes, the
  ENTRIES tables and anything walking them were not in core's order; the
  conformance comparison ignored key order, so 1,131 cases passed anyway.
  Fixed by `preserve_order` and an order-sensitive comparison (a planted swap
  in resolve() now fails 77 cases). Surface recipes generated as a static
  Json tree with typed views. Ruling: recipe values stay core's CSS text
  until core publishes a structured model (X-14) — cost if wrong: the
  renderer parses CSS values itself in the meantime.
- 2026-12-03 F-05 first slice: prismata-scene. Rulings:
  - "Resin never contains Resin" is a rule about strata, not about nesting materials. A surface is drawn either opening a stratum or nested in one, and only a Resin plane opening inside a stratum another Resin plane opened is refused. The verdict is taken from the tree, never from the branch in force. Cost if wrong: a component that should have been refused builds, though it cannot sample twice.
  - Resin planes are derived from the data (made of Resin, names a blur); three differ from the stylesheet's list (X-16). Cost if wrong: the field shell, status and table refuse a sampling control the web would allow.
  - Strata are shared by surfaces that sample and do not come within the renderer's `reach` of anything earlier in the stratum. Cost if wrong: an extra pyramid, never a wrong picture.
  - Text runs carry their source text for the debug form and snapshots. Cost if wrong: memory per run.
- 2026-12-03 S-05 started (the content renderer). Rulings, written before
  any output was looked at:
  - Candidates are the published releases of 3 December 2026: `vello` 0.12.0 (compute), `vello_gpu` 0.4.0 (the hybrid renderer; `vello_hybrid` 0.2.0 is its old name, last released in August, still on wgpu 29), `vello_cpu` 0.4.0 (the software path) and `skia-safe` 0.158.0. Shaping is Parley 0.14.0 for all, so only rasterisation differs. Cost if wrong: a fifth candidate (tiny-skia, femtovg) goes unmeasured; neither is named by 01 §7.
  - Skia is measured on its CPU raster backend and uploaded. Its GPU backends need its own GPU context sharing textures with wgpu, which takes `unsafe` handle interop that the library's crates forbid. Cost if wrong: Skia's GPU frame time is not in the table; its glyphs are the same rasteriser either way.
  - Fonts: Manrope (core's family, decompressed from core's woff2), Noto Sans Arabic and Noto Sans CJK, from Debian trixie's packages (versions and hashes in the finding). The Mac's system fonts cannot travel to the container or CI. Cost if wrong: none for the measurement; the library will use system fallback for Arabic and CJK.
  - **Glyph-quality rule.** The reference is the exact-area coverage of the same unhinted outlines (256 point samples per pixel, non-zero), black over white, composited glyph by glyph in encoded sRGB. A candidate passes a script at a scale when, over the pixels either image inks: (a) the mean absolute difference is at most 6 levels of 255; (b) at most 2% of those pixels differ by more than 32 levels; (c) total ink is within 0.92–1.08 of the reference's (no emboldening or thinning); and (d) partly covered pixels number at most 1.15 times the reference's (no blur). Each of the five scales and three scripts must pass. Cost if wrong: thresholds tighter than the eye would fail a renderer people would accept. The numbers are recorded, so a different rule can be applied to them later.
  - Frame times on this Mac rank the candidates; they cannot pass the "low-end phone" budget, which needs the device.
- 2026-12-03 S-05 measured (Mac, a Linux container, CI); findings in
  `docs/spikes/S-05-content-renderer.md`. The entry stays open.
  - Found and discarded: the container's first "OpenGL ES 3.0" rows ran on desktop OpenGL 4.5 with compute shaders. wgpu-hal 30 opens desktop OpenGL whenever EGL offers it, so `MESA_GLES_VERSION_OVERRIDE` had nothing to act on. Rerun with `MESA_GL_VERSION_OVERRIDE=3.0` as well, which makes wgpu fall back to OpenGL ES 3.0 (the adapter string says so). On it, `vello` refuses ("no compute shaders") and `vello_gpu` runs, with glyphs equal to Metal's.
  - Found and corrected: the first E1 target check used the superseded `vello_hybrid` probe. Rerun on `vello_gpu` and on a new probe linking `vello_gpu` and `vello_cpu` together: both pass on all 11 targets.
  - Checked, not assumed: Skia's lighter dark-on-light text (11–23% less ink, on Core Text and FreeType alike) is its default text contrast and gamma. With contrast 0 and gamma 1, ink is within 1.5%. It is no longer a reason against Skia; tvOS and `unsafe` interop remain.
  - Result under the glyph rule as written: no candidate passes (a) and (b); the Vello family passes (c) and (d). Cause: `vello_common` flattens at a fixed, private 0.25 px. Against a 0.25 px reference `vello_cpu` passes all four. The rule is not amended; Q-S05-1 asks Meridian.
  - WARP (CI, Windows): `vello` ends in a segmentation fault in every task (native code; not investigated). `vello_gpu` draws correctly but takes 2,345 ms a frame, against `vello_cpu`'s 10.9 ms on the same runner. Without a usable GPU, Windows content takes the software path (for F-06).
  - Leading choice, provisional on the Pixel (Q-S05-1 since ruled, below): `vello_gpu` (GPU) plus `vello_cpu` (software path) behind one adapter. Cost if wrong: F-06 re-adapts to another renderer behind `ContentRasterizer`; the trait is the hedge.
- 2026-12-03 Q-S05-1 ruled by Meridian: "Accept option 3" (`docs/requirements.md`).
  - The glyph rule above is not amended. For the Vello family, (c) and (d) meet criterion 2; (a) and (b) are recorded as a known deviation (the 0.25 px tolerance).
  - Upstream: linebender/vello#2036 already asks for the setting (a maintainer agreed to a `RenderSettings` parameter on 3 November; no pull request on 3 December). A comment with these measurements is drafted in `docs/upstream/`, posted only on Meridian's word. Cost if wrong: none; the choice does not depend on it.
  - S-05 stays open on the Pixel's runs only; F-06 may build on the choice.
- 2026-12-21 U-0 and U-1: core pinned to 4.0.0 (`4c3769c`, integrity read again from the registry); codegen, resolver and the changed ports on 4.0; 2,251 vector cases in 26 files pass.
  - Ruling: U-0 and U-1 go in one pull request as two commits. `cargo xtask generate` writes the vectors with the code, so U-0 alone cannot be green. Cost if wrong: none; the commits stay apart.
  - Finding: `modality.modalityForKey`'s inputs changed though `modality.js` is byte-identical, because every vector file draws from one seeded stream. The port passes both 3.2.1's and 4.0.0's files. New files are appended after the old ones so this does not recur.
  - Finding: 4.0 makes `dialog` a Resin record that samples its backdrop, so the derived Resin planes gain `dialog` (for U-4's X-16 row and U-5).
  - Finding: since 4.0 Resin samples its backdrop on `::before` and `::after`; `Branch::removes_backdrop` reads the layers too.
  - Ruling (Meridian, I-3, "No CI runner"): the macOS gates ran on this Mac; the pull request does not wait on a hosted macOS runner.
- 2026-12-21 S-04 run on Metal; findings in `docs/spikes/S-04-materials.md`.
  - The boards are drawn from the baseline builder's own functions, with Sketch replaced by plain objects (Prismata SwiftUI's method). Cost if wrong: a board could be misread, but it is compared with its own exported picture.
  - Found: one blur shared by a stratum cannot draw the baseline (up to 8 levels off). Ruling: each pane blurs its own pixels, reduced first. Design 02 §3 corrected. Cost if wrong: a few small passes a pane.
  - Found: an inner layer's sigma is half its blur, not 0.435 of it. Design 02 §4.3 corrected.
  - Found: outer shadows, not blurs, are most of a heavy frame, so `lite` saves little here. F-06 caches them.
  - Ruling: S-04 stays open on the Pixel's runs, as S-05 does. F-06 may build on what is stated. Cost if wrong: a phone or television needs another rule or a cheaper path.
  - llvmpipe (Vulkan, OpenGL) and WARP (Direct3D 12) draw the overlay boards slightly closer to Sketch than Metal does (mean 0.49 against 0.67). F-06 weighs 16-bit targets on Metal. Neither is fast enough to use: no GPU means the software path.
- 2026-12-22 S-01 run on macOS, Windows and Linux; findings in `docs/spikes/S-01-desktop-host.md`.
  - Ruling: `prismata-shell` stays on winit and AccessKit; the library writes its own text-input bridge for macOS and Windows. Cost if wrong: the bridge is work `prismata-embed` needs anyway.
  - The macOS window is never shown and takes no focus, because the Mac is in use (Continuity c65g4). Cost: VoiceOver's speech is not heard. S-01 stays open on it.
  - Found and corrected: Orca's first silence was the container's missing sound card, its second an unfocused window, and only the third (the status line) a fault of the tree. NVDA's "blank" was arrow keys that never reached the window.
  - Found and corrected: winit's source reads as if macOS always dropped text with nothing composed. It does so in a fresh field only; after one composition its flag is never cleared, and the text arrives.
- 2026-12-22 S-01 closed: VoiceOver read twice, with Meridian's leave ("Yes, run VoiceOver now"). It says "Keep button" when the dialog opens and not the question. Ruling: the library announces it on macOS. Cost if wrong: it is said twice.
- 2026-12-22 S-02: one screen in a hand-written view on iOS, iPadOS and Android, and through winit on iOS.
  - Ruling: phones and tablets use the library's own view and not winit. Cost if wrong: small, since `prismata-embed` needs that view anyway.
  - Android ran in the emulator without a window, because the Pixel was not attached. Its first run drew in software and stalled the system; with `-gpu host` it did not. Cost: no reading from a real phone.
  - Found and corrected: a white first picture on iOS was the application still starting; a missing suggestion strip and menu on Android were the slow emulator; "teh" left uncorrected is that keyboard's own behaviour, seen in Settings too.
  - Found and corrected: drawing on each keyboard call hung the Android application. It now draws once a frame.
  - Swipes sent with `adb shell input` never reach TalkBack. The emulator's console does (`event mouse`).
- 2026-12-22 S-03, first half: the S-02 view moved through with a remote on Android; the tvOS host compiles.
  - Ruling: televisions use the library's own view. Cost if wrong: small, for S-02's reason.
  - The Apple TV simulator and the Android TV image wait on Meridian's access and download. The phone emulator stands in for the remote, and proves nothing about a television's own system.
  - Found and corrected: keys sent faster than a loaded emulator answers ran together. Each step now waits for the last one.
- 2026-12-22 S-08: one screen from core's component model in three styles, a 10,000-row list, and components nested 12 to 96 deep.
  - Ruling: closures as the base, erased at each component. Cost if wrong: a tenth more code on wide screens.
  - Ruling: the state is handed to `build` and `rebuild`. Cost if wrong: one unused argument.
  - Build times are the least processor time of several rounds, because other sessions kept the Mac busy (loads of 40 to 200).
  - Found and corrected: the first screen was only wide, and said erasure was pointless. Depth showed why it is there.
- 2026-12-23 S-03 closed: tvOS in its simulator and Android TV 16 in its own image, with Meridian's leave to download it.
  - Ruling: on tvOS the library writes its own accessibility elements. Cost if wrong: about 40 lines in the spike, more when finished.
  - Found and corrected: the application crashed on Android TV, and the remote's keys then went to the television's home screen and opened a film's page. No account was signed in and nothing was bought. A key is now sent only while the test application is in front.
- 2026-12-23 S-09, the services: macOS, iOS, Android, Windows, GNOME and KDE, with settings changed under a running program.
  - Ruling: on any notice every setting is read again. Cost if wrong: a dozen cheap reads.
  - macOS was asked and never changed or opened, because Meridian was using it. Cost: its notices are read, not seen.
  - Found and corrected: Android's "nobody" for the file picker was the test's missing declaration. KDE's portal needed a compositor, a capability, PipeWire and a restart before it answered.
  - A key the test wrote itself (`reduce_transparency`) was told to it, which proves nothing. SDK 37 has no such setting.
- 2026-12-23 S-09 closed, scrolling: the system's own scroll view on macOS, iOS and Android, recorded and fitted.
  - Ruling: the formulas live in `prismata-ui` as each system's, never as tokens. Cost if wrong: none, they are the systems' constants.
  - macOS ran in a window that was never shown, with events handed to the view. Its newer path reads the Mac's real event queue, so the test asks for the older one. Cost: the newer path is not measured.
  - Found and corrected: a "66 point" difference on iOS was the simulator skipping 0.7 seconds of frames. Android's distance was read a frame late. A full-screen notice covered the first pictures of the stretch.
- 2026-12-23 S-14: the systems' own materials on iPadOS, tvOS and macOS, in place of Frost and Resin, against the baseline's board.
  - Ruling: every material is proposed as `prismata`, with the thin blur under Prismata's paint over content the application cannot read, as Meridian ruled for Prismata SwiftUI. Cost if wrong: P-3 is where Meridian rules it.
  - macOS ran in a window behind every other one, never active. Cost: an active window's glass is not seen.
  - The scene is Prismata SwiftUI's spike, read from its git history and not changed. Its own path is within 2.5 levels here, which is this rig's floor.
- 2026-12-24 F-07 started: the platform crate's types, its test platform and macOS's settings.
  - Ruling: one `Panel` for every panel the system draws, in place of a trait for each, because S-09 found that they behave alike. Cost if wrong: a panel that needs more splits off.
  - macOS's test compares with `defaults` and changes nothing. Three planted faults were caught. Cost: a setting that was never touched on this Mac compares "off" with "no key".
- 2026-12-25 S-04 and S-05 closed on the Pixel 6 Pro, with S-02's screen and S-09's services and scrolling.
  - Ruling: OpenGL ES on Mali, in place of a patched `vello_gpu` on Vulkan. Cost if wrong: the ES surface fails in the library's view, and the rewritten shaders are carried instead.
  - Ruling: the phone's `lite` is provisional until F-06 has caches. Cost if wrong: one more run on the phone.
  - Found and corrected: Arabic had drawn nothing, because the phone's font has another name than the one asked for. The spring's fit assumed a 60 Hz frame. Times without the GPU's clock had made Vulkan look slower cool than hot.
  - The phone's USB link drops now and then, so the retakes ran from a script on the phone. Everything was removed from it afterwards.
- 2026-12-26 F-07, the Mac's haptics.
  - Ruling: core names two of the Mac's patterns for four cues and no time between them. The second comes at the strongest tap of core's own pattern after its first beat (62 to 190 ms), so no number is typed in. Cost if wrong: one function, `Cue::mac`.
  - Ruling: a new cue drops what an older one has still to play. Cost if wrong: one line in `MacHaptics::play`.
- 2026-12-26 F-07, the settings and touch of iPhone, iPad and Apple TV.
  - Ruling: both are made for a view, not for the application, because two windows of one iPad application may differ. Cost if wrong: one argument.
  - Ruling: light or dark, text size and contrast are heard from the view's traits, which change once the new value is in force (S-09). The bindings lack the method, so it is called by name.
  - Ruling: each hum of a pattern has a player of its own, as Prismata SwiftUI does, because a curve bends everything in its pattern.
- 2026-12-26 F-07, the panels of iPhone and iPad.
  - Ruling: a file or folder outside the application stays reachable until the application ends, because a path cannot say when it is done with. Cost if wrong: `Outcome::Files` carries a handle that ends it.
  - Ruling: a photo that cannot be written out is left out, and only when none can is it a failure. Cost if wrong: one line in `load`.
- 2026-12-26 F-07, Android's settings and touch.
  - Ruling: the half that Android needs in the JVM is Java and not Kotlin, as design 04 §5 had it. It then needs no library but Android's own, and Kotlin calls it the same way. Cost if wrong: one file rewritten.
  - Ruling: where the application has not declared `VIBRATE`, the view's own constant plays, which needs no permission. Cost if wrong: one branch of `play`.
  - The emulator's record of vibrations shows core's times and strengths. It has no hand: the patterns were felt on the Pixel in U-8, through the web.
- 2026-12-26 F-07, Android's panels.
  - Ruling: `Outcome::Files` and `Item::File` carry a `Document` in place of a path, on every system, because Android has no path to give. Cost if wrong: two conversions at each use.
  - Ruling: what an activity comes back with is heard by a fragment of the library's own, so an application forwards nothing. The class is deprecated and works up to Android 17. Cost if wrong: the application forwards two calls.
  - Ruling: printed words keep an inch from the edge of the paper, about what a Mac leaves by itself, because "Save as PDF" asks for none. Cost if wrong: one number in `Printing.java`.
  - A chooser answers "cancelled" whatever was done, so sharing is done once an application was chosen. Whether it was then sent, Android does not say.
- 2026-12-26 F-07, Windows.
  - Ruling: a panel opens from the thread's message queue and not inside `open`, because a file dialog runs the thread's messages until it closes. Cost if wrong: one call.
  - Ruling: `Capabilities.confirm_person` and `share` are false with no window, because Windows shows both only over one.
  - Ruling: the library draws what is printed, with Windows' own font, picture reader and PDF reader, because the print panel gives back a printer to draw on and nothing more. A PDF is drawn at 288 dots to the inch. Cost if wrong: one number.
  - The settings and panels are changed and pressed only where `CI` is set, so a person's own PC is never touched by the test.
  - Found by looking at the pages: each line was measured with its line's end, so pages were half full. The test now counts pages.
- 2026-12-26 F-07, Linux.
  - Ruling: `zbus` alone, and not `ashpd` as design 01 had it. Seven calls do not need a second crate over the first. Cost if wrong: one module.
  - Ruling: the settings are kept by a thread and read from memory, because a desktop that does not answer would hold the application for seconds. `LinuxPlatform::new` waits half a second at most. Cost if wrong: one number.
  - Ruling: sharing is one link or one file, handed to an application the person picks. Linux has no panel for it. Words are refused, and the component copies them (design 04 §4.5).
  - Ruling: "no preference" for light or dark reads as light, which is what both desktops then show.
  - Leave to notify is always given: the portal asks nobody.
- 2026-12-26 F-08 started: views, the element tree and the comparison.
  - Ruling: keyed views that share a key show the first and leave out the others, because an event could not tell them apart. Cost if wrong: a report in a debug build as well.
  - Ruling: where the comparison of two screens panics and that is contained, the elements are made anew, from the new description if it can be built and from the last one if not. Half of a changed tree is never shown. Cost if wrong: one function, `Root::refresh`.
  - A press goes to the innermost view that wants it, and to no other.
