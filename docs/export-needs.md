# Export needs: Prismata Rust

In the shape of `../archive/prismata-sister-libraries/EXPORT-NEEDS-TEMPLATE.md`. This is
the **design-time draft**: it lists what the design of 2 December 2026 asks of
core. Plan entry S-13 confirms or drops each row with evidence from the spikes
and hands the file to P-1. Until core publishes a row, the library does not
build what depends on it and types no value in its place.

**Core read:** `@prismata/core` 4.0.0, tag `v4.0.0` at `4c3769c` (20 December
2026), re-based by plan entry U-4 on 21 December 2026. What 4.0 answered is in
the first table, with its evidence; what it left is restated below. Since 4.0
an addition is drawn in the Sketch baseline first, approved, then carried into
the record and core (R-28, B-10): rows X-3 to X-8 and Q-7 are such additions,
drawn by the agent in plan entry U-8 (plan §13.3, ruling 1).

**At 5.4.0** (22 December 2026; the library is generated from 5.8.0 since 23 December, and 5.6 answered X-6): each row
below that says "**At 5.4:**" was read again in the published package. A row that is
answered stays in the table with its answer, and blocks nothing.

**Ruling:** on 2 December 2026 Meridian accepted the native entries and blocks
(D-6), the motion tiers and recipes (D-7) and the sound and haptic recipes
(D-8) as proposals for core. That does not publish them: every row below is
still **missing** until core's own release carries it.

## Needed and already supplied

| Need | Supplied by | Used for | Found in |
|---|---|---|---|
| Tokens in DTCG form | `@prismata/core/tokens` | Generating typed Rust (until X-1) | design 01 §9 |
| Palettes, modes and roles | `@prismata/core/flat` | The palette tables | design 01 §9 |
| Surface recipes, with fallbacks, variants and the `fidelity` record | `@prismata/core/surface-recipes` | Each surface's structure through the adapter (B-13); the `lite` measurements; the bend (`fidelity.baseline.bend`) | design 02 |
| The surfaces and the stacking rules | `tokens/surfaces.json` `stacking` | Which material may sit on which; framing | design 02 §2 |
| The component model: role, parts, patterns, layout, the family of each state, motion, availability per system | `@prismata/core/components` (`tokens/components/`) | Every component; the disposition | design 05, `disposition.md` |
| States: ten families, the family of each catalogue state, the control recipes, the resolved layers per palette and mode | `@prismata/core/states` (`tokens/states.json`); `stateFamilyFor`, `STATE_FAMILIES`, `overlayFor` in `core/state.js` | Drawing each state; **answers X-14** (variants in `patterns.json`) | design 05 §4.1 |
| Elevation, control and light as data, with a DTCG `shadow` type | `prismata.json`, `prismata.tokens.json` | Shadows; the control states (`stateTokens`) | design 02 §4.3 |
| The five overlays | `prismata.json` `overlay`; `surface-recipes.json` `overlay` and `mirage` records | Dialogs | design 02 §3 |
| Spacing floors, atmosphere (15 to 100) and the timing rules T-1 to T-5 | `floors`, `atmosphere`, `semantic.motion.timingRules` | `verify-floors`, the resolver, `verify-timing` | design 03 §1, 09 §6 |
| Motion material tracks, parts, part-way frames, timing intention | `motion-recipes.json`; `presets.materialFrames`, `partWayFrame` | The motion engine | design 03 §3 |
| Platform registers | `platforms/{windows,linux,macos,ios,android,tv}.json` | Availability and technique per system (B-8, B-9); P-3 | design 04 §4 |
| The icons with their paths and 16pt variants | `@prismata/core/icons`; the record's `icons.json` (IC-1) | Icons | design 05 §3.3 |
| Motion recipes with springs, signatures, materials, stagger and policies | `@prismata/core/motion-recipes` | The motion engine | design 03 |
| The catalogue, with surface, motion and parity per entry | `@prismata/core/catalogue` | The disposition, the catalogue application, the status record | `disposition.md` |
| The shader manifest, with `u_radius` | `@prismata/core/shaders/manifest.json` | The WGSL uniform block and `degradesTo` | design 02 §10 |
| The shader sources | `@prismata/core/shaders/*` | Reference for the WGSL port | design 02 §10 |
| Icons | `@prismata/core/icons` and `assets/icons/` | Path data | design 01 §9 |
| Manrope | `assets/fonts/` | Bundled typeface | design 08 §5 |
| The resolver, preferences, palette, state, spring, modality and fidelity modules | `@prismata/core/resolver`, `/core/*` | Reference for the ports | design 01 §2.1 |
| The contract and the Rust guide | `libraries/CONTRACT.md`, `libraries/rust/PARITY.md` | The rules | design 00 |

## Needed and missing

| # | Need | Why the library cannot meet it from what is published | Evidence | Proposed shape | Blocks |
|---|---|---|---|---|---|
| X-1 | A typed Rust token export | CONTRACT §1 requires a generated export; there is none for Rust, and the Swift and Kotlin ones carry strings such as `"40px"` (O-2). **At 4.0:** not answered (CONTRACT §1 still says there is none). B-13 ruled that Rust reads core's files through an adapter until the generators read the record **At 5.4:** **answered** by `exports/prismata-tokens.rs`. This library keeps its own generator, which also emits the model, the states and the surfaces. | `core/exports/` holds `.ts`, `.swift`, `.kt` only; guide, open decision 3 | `exports/prismata-tokens.rs` from `tools/build-tokens.cjs`: constants typed as colour, length, duration and ratio; palette roles included | F-02 |
| X-2 | Conformance vectors for the JavaScript-only logic | CONTRACT §1 says to reuse the resolver's arithmetic; it exists only in JavaScript (O-3). A port with nothing to be checked against will drift. **At 4.0:** not answered; the new functions (`materialFrames`, `partWayFrame`, `stateFamilyFor`, `overlayFor`) have none either. This repository generates its own from the pinned package meanwhile (U-1: 2,251 cases) **At 5.4:** **answered** by `tokens/conformance/`. Its cases and this repository's are the same in all 26 files. Two more, `fidelity.bendAt` and `palette.actionRoles`, are for functions not ported yet. | `assets/prismata.js`, `core/preferences.js`, `palette.js`, `state.js`, `spring.js`, `fidelity.js`, `presets.js` | `tokens/conformance/*.json`: inputs and outputs generated by core for `normalisePreferences`, `resolveDuration`, the elevation-scaled shadows and composites, `generatePalette`, `actionRoles`, `contrast`, the state transitions, `sampleSpring` with settle time and overshoot per recipe, and `resolveFidelity` | F-02, F-04 |
| X-3 | 30 native catalogue entries and 16 native blocks | The guide says device things outside the catalogue are proposed upstream so every platform weighs them. **At 4.0:** not answered (still 284 entries). An addition to the baseline, drawn in U-8 **At 5.4:** drawn and approved, and not in the catalogue yet. Each entry now carries `classes`. **At 5.8:** still so. | design 05 §5, 06 §3 | Entries in `tokens/catalogue/`, each with anatomy, states, an existing surface, geometry, semantics and motion; a `classes` field saying which device classes an entry applies to | Slices NA, NB |
| X-4 | 11 motion recipes for native interactions | No existing recipe is authored for a sheet's detents, a swipe's reveal and commit, a pull to refresh, a focus move at room distance, a preview lift, an expanding detail or keyboard tracking. Using a neighbour is the interim, and is recorded as such. **At 4.0:** not answered; `window-resize` and `popover-reposition` may serve in part. Drawn in `03 Motion` in U-8, each meeting T-1 to T-5 **At 5.4:** drawn and approved, and not in `motion-recipes.json` yet. **At 5.8:** still so. | design 03 §11 | Recipes in `motion-recipes.json` with fitted springs, using existing signatures and materials | Slices NA, T |
| X-5 | Motion tiers and device profiles as data | The tiers, the channel of each track, the budgets and the per-class defaults are values a designer must be able to change, so they are core's. **At 4.0:** not answered. Drawn in U-8 **At 5.4:** drawn and approved, and not published yet. **At 5.8:** still so. | design 03 §3–§5 | `tokens/motion-profiles.json`: the four tiers and their channel masks; a `channel` on each recipe track; per-class defaults, rules and budgets; the per-class feedback profile | F-04 |
| X-6 | A room-distance scale | Core's type, spacing, target and travel tokens are authored for desk distance. A television needs larger ones, and a library may not invent them. **At 4.0:** not answered. Drawn in U-8 **At 5.4:** drawn and approved. **At 5.6: answered** by `room` in `prismata.json`: the grid, the safe inset, the target, the focus rise and each type role's size. S-03 compared the inset with what tvOS keeps, and it is no less. | design 04 §2 | Tokens under `semantic.scale.room` for type, spacing, minimum target and travel, and an overscan-safe inset | Slice T |
| X-7 | Sound recipes | Requirement 8. A sound is a value; a library that typed it in would be the only one that played it. **At 4.0:** not answered. Drawn in U-8 as specimen boards giving each cue's parameters **At 5.4:** **answered** by `tokens/sounds.json` and the recordings. The `select` cue was redrawn in 5.5. Slice S reads them. | design 07 §4 | `tokens/sound-recipes.json` in the fields of design 07 §4.3; the materials' constants, the pieces, the loudness target and the peak ceiling | Slice S |
| X-8 | Haptic patterns | The same, for the hand. **At 4.0:** not answered. Drawn in U-8 as specimen boards **At 5.4:** **answered** by `tokens/haptics.json`. F-07 reads it. | design 07 §3 | A `haptic` block per cue mapping to each platform's own patterns; a minimum-spacing token for repeated cues | F-07 |
| X-9 | The material presets as data | **At 4.0, partly:** `dialog-in`, `dialog-out` and the overlays are data. The presets (`overlay`, `overlay-out`, `dismiss` and the material presets) still compute their keyframes in `core/presets.js`, which this repository ports **At 5.4:** **answered** by `tokens/presets.json`, with numeric frames. | `presets.js`; the model's `dialog` motion | The presets as records in `motion-recipes.json`, or a sibling file, with tracks and springs | Slice I |
| X-10 | Typed motion tracks | Keyframes are CSS strings (`scale(1.0549,0.9479)`, `inset(0 0 100% 0 round 24px)`). Every native library must parse CSS to use them, and two parsers will disagree. **At 4.0, partly:** the material tracks are data; keyframes are still CSS text **At 5.4:** **answered** for the numbers: every recipe has `frames`, typed here as `Frame`. The channel of each track waits on X-5. | `motion-recipes.json`, any recipe | Each keyframe also emitted as numbers per property, with the property's channel (X-5) | F-04 |
| X-11 | The specification bundle carries what CONTRACT tells native libraries to read | O-1. **At 4.0:** not answered. `prismata-spec-4.0.0.zip` carries the DTCG and flat tokens, the catalogue, motion recipes, the three exports, `parity.json`, `libraries.json` and CONTRACT. It omits the component model, `states.json`, `surfaces.json`, `surface-recipes.json`, the shader manifest and sources, the icons, Manrope, the record and the conformance pictures **At 5.8, partly:** the bundle has gained the Rust export, the icons, the sounds and the haptics. It still omits the component model, `states.json`, `surfaces.json`, `surface-recipes.json`, the presets, the registers, the shaders, Manrope and the conformance vectors. This library reads the npm tarball, so nothing waits on it. | `publish.yml` at `v4.0.0`, "Build the specification bundle" | Add them | F-02 |
| X-12 | Native fidelity signals | O-5: `collectSignals()` reads browser signals. Native rules need native ones. **At 4.0:** not answered **At 5.8:** not answered. This library adds native signals of its own in the same shape (F-05). | `core/fidelity.js` | The rule vocabulary extended with adapter type, device class, power saving and thermal state, with vectors (X-2). Also: rules' regular expressions should be limited to a stated dialect (no look-arounds or back-references) so that every platform's engine agrees; F-03 found Rust's accepts the patterns core's rules use but not those | F-05 |
| X-13 | Contract and registry text | The scope changed (design 00 §2). **At 4.0, partly:** CONTRACT §6 and §7 name Rust on every system; §1 still says Windows and Linux; `rust/PARITY.md` still says planned and says nothing of the model, the registers, the overlays or the timing rules **At 5.8, partly:** CONTRACT §1 still names three exports and not Rust's. The guide still says planned, with no repository. | `CONTRACT.md` §1, §2, §5, §6, §7; `rust/PARITY.md`; `libraries.json`; `parity.json` | §1 names the Rust export; §2 maps `forcedColors` per platform (O-6); §5's matrix names forms, fidelity and motion tiers; §6 and §7's Rust rows name all eight systems; a new section on feedback; the guide rewritten for the new scope; the registry's name set to "Prismata Rust" (D-4, confirmed 2 December 2026). **Part opened** as [prismata#16](https://github.com/boomerbowser/prismata/pull/16) on 2 December 2026: the guide, the registry name and the §6 and §7 row labels. The rest of this row is still owed | M-0, P-2 |
| X-15 | Material conformance tolerances | Meridian ruled on 2 December 2026 that a native material is used unless it falls "too far outside" Prismata's material specification. How far is too far is a value per quality, and a library that typed one in would be the only one judging that way. **At 4.0, partly:** the web's were ruled (P-51 A); none for native (B-7). Ruled 21 December 2026 (plan §13.3, ruling 3): native values are proposed first, from measurement, by U-7, and go to core on Meridian's yes **At 5.8:** still waits on M2, where Meridian rules the values on measured renders. | `requirements.md`, "Native materials"; design 02 §11.3 | Per material, a tolerance for each CONTRACT §2 quality a capture can measure (diffusion, colour transmission, perimeter definition, elevation, tint), in `surface-recipes.json` beside the fallbacks, with the measuring method named | Turns 02 §11.3's capture review into a gate |
| X-16 | Which surfaces are Resin planes, as data | **At 4.0, partly:** `surfaces.json` gains `stacking`; no record carries a plane field. "Resin never contains Resin" is enforced structurally here (F-05): no Resin plane may open inside the stratum another opened. The library derives the planes from the data (a record made of Resin whose recipe names a backdrop blur): `resin`, `resin-panel`, `field`, `compact`, `dialog` (since 4.0), `status`, `table`, `dock`, `group`. The stylesheet drops a nested control's backdrop filter inside `.pr-resin`, `.pr-glass`, `.pr-resin-haze`, `.pr-dock` and `.pr-group` only, so `field`, `status` and `table` are Resin planes by the data that the stylesheet does not treat as one. This comes from reading `prismata.css` for the rules that set `backdrop-filter: none`. No browser check was made, and core says controls inside such surfaces wear `.pr-bare`, so in practice a sampling control there may never occur **At 5.8:** not answered. The planes derived here are the same. | `surface-recipes.json`; `prismata.css`, `:is(.pr-resin,.pr-glass,.pr-resin-haze) :is(button,…)`; `crates/prismata-scene/tests/resin.rs`, `the_resin_planes_are_those_core_s_data_describes` | A `plane: true` (or a `contains` rule) per record, and the stylesheet's nested-control rule generated from it, so the two cannot drift | F-05 (derived meanwhile; a core release that changes the set fails the test, as 4.0's `dialog` did) |
| X-17 | Conformance pictures covering every model entry | The baseline is the standard, and only 34 conformance pictures are in core's git; the board exports in `baseline/exports/v49/` are not in git or any release (core ignores `exports/`). An entry with no picture can only be reviewed on Meridian's Mac **At 5.8:** still 34. | `baseline/record/reference/`, `reference-hashes.json`; `baseline/.gitignore` | A conformance picture, hashed, for every model entry in each palette and mode the boards draw, in the release bundle (X-11) | `verify-appearance` for most entries (U-7) |

**What is left, 23 December 2026 (S-13).** X-1, X-2 and X-6 to X-10 are answered. X-3, X-4 and
X-5 are drawn and approved, and wait for a core release: slices NA, NB and T need them, and
nothing before those does, except that X-5 also holds the motion tiers of F-04. X-15 waits on this library's own measurements at M2. X-11,
X-12, X-13, X-16 and X-17 block nothing here. They are handed to the Core & Baseline session as
needs, which is how P-1 is carried since 22 December (c75t3).

## Observations confirmed or dropped

| Observation | Status here |
|---|---|
| O-1, the specification bundle | **Confirmed**: X-11 |
| O-2, exports carry strings and no palette roles; the banner's version | **Confirmed**: X-1 |
| O-3, the resolver exists only in JavaScript | **Confirmed**: X-2. A port held to vectors is recommended over embedding a JavaScript engine, which would add an interpreter to every application and to a television stick |
| O-4, no React Native rows in CONTRACT §6 and §7 | **Not applicable** to this library |
| O-5, fidelity signals are browser signals | **Confirmed**: X-12 |
| O-6, `forcedColors` on platforms that do not force a palette | **Confirmed**: X-13, with the mapping proposed in design 04 §4.1 |

## Questions for core

| # | Question | Why it matters |
|---|---|---|
| Q-1 | May a native renderer blend in linear light, or is the web's encoded-sRGB blending part of the approved appearance? | **Answered:** encoded sRGB, for every platform (B-6, 4 December 2026). Design 02 §5 |
| Q-2 | May the specular highlight follow the device's attitude while nothing else is in motion? | Concerns the `full` tier only: the baseline draws no specular (B-4). Design 02 §6 says no, reading CONTRACT §8 strictly |
| Q-3 | May a specular exceed display white on a high-dynamic-range panel? | Concerns the `full` tier only (B-4). Design 02 §5 says no: it would be a new appearance |
| Q-4 | A dialog above an overlay, on a renderer that samples the true scene: should a surface above the overlay diffuse the scene the overlay produced? | Rewritten for 4.0's five overlays (R-17 to R-20). Design 02 §3 samples the composited scene; S-04 compared it with the baseline's overlay boards: the dialog is within 1.5 levels of 255 on all five, so the composited scene is what the baseline draws |
| Q-5 | Is a compositor's own blur acceptable under a Prismata surface that has left the window, as a recorded compromise? | **Partly:** a register can record such a technique (`degraded`), unruled; P-3 proposes it. Meridian confirmed the use in principle (D-3); each capture is compared with the baseline in S-04 |
| Q-6 | `motion-recipes.json` carries an `ambientPolicy` describing a capability tier, while CONTRACT §8 says ambient motion is deferred. Which governs? | **Answered:** CONTRACT §8; ambient motion is withdrawn. Design 03 §7 |
| Q-7 | Does a television's focus treatment (the ring plus a rise) need its own baseline drawing? | **Answered:** drawn in U-8 and approved on 22 December 2026 (U8-3): the ring, a rise of 8 and the hover swell, with no enlargement |
| Q-8 | Should the catalogue record, per entry, which device classes it applies to? | **Answered at 5.1:** every catalogue entry has `classes`. Before that, the model gave availability per system, not per device form. The disposition's "not offered" cells are this library's proposal only |
| Q-9 | Does the native-materials ruling of 2 December 2026 hold for Prismata SwiftUI, Compose and React Native too? | **Answered:** yes, for every library (B-9); each records its technique in its register |
