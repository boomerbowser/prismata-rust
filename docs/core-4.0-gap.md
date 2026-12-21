# What core 4.0 changes for Prismata Rust

21 December 2026. A finding, read from core's repository at `v4.0.0`
(`b058a7f`; `origin/main`'s `34ae453` adds only two CI workflow changes)
through git objects, and from the npm registry. This
library read core 3.2.1 (`51e876c`) until now. The remade plan
([`development-plan.md`](development-plan.md)) cites this file; its U entries
close each item below. In the paths, `pkg/` is `packages/npm/` in core's
repository; inside the npm tarball the same files sit at the package's root.

Verification marks: **checked** means read twice, once in an independent pass;
**read once** means one pass, to confirm when the entry that uses it starts.

## 1. What is authoritative now

Core 4.0 follows the Sketch baseline (R-58). The web's screenshots in
`prismata-preview` are no longer the standard; they are a historical record.

| Source | Where | Note |
|---|---|---|
| The baseline's ten Sketch documents | `baseline/Prismata Baseline/` | Read, never edited or rebuilt (R-64) |
| Pictures of every board | `baseline/exports/v49/`; review pictures in `baseline/exports/review/` | On this Mac only: core's `baseline/.gitignore` excludes `exports/`, so they are in no commit or release. Read for review, never copied |
| Conformance reference pictures | `baseline/record/reference/` (34), hashed in `baseline/record/reference-hashes.json` | Not in the npm tarball or the release bundle (§4, X-11) |
| The record | `baseline/record/values.json`, `components/`, `icons.json`, `changes-from-3.2.2.json` | The neutral source core generates from. CONTRACT §2: what a native library reads first |
| Rulings, verbatim | `baseline/REVIEW.md` | |
| The handoff | `baseline/handoff/01` to `07` | `01-changes.md` lists every change from 3.2.2 with core's old value; `02-mechanisms.md` names Vello for Rust's refraction |

## 2. What 4.0 adds that the 2 December plan did not know (read once)

- The component model: `pkg/tokens/components/` (`index.json`, 15 category
  files, `patterns.json`), exported as `./components`. Each of the 284 entries
  has a role, parts, layout, a state family per state, motion ids and an
  availability per system. Source: `baseline/record/components/`.
- States: `pkg/tokens/states.json` (`./states`): ten families, the family of
  each of the 1,012 catalogue states, the control recipes and the resolved
  layers per palette and mode; `stateFamilyFor`, `STATE_FAMILIES` and
  `overlayFor` in `pkg/assets/core/state.js`. Answers X-14 in a new form.
- Platform registers: `platforms/{windows,linux,macos,ios,android,tv,web}.json`
  (B-8, B-9): `materials` (all `prismata`), `components` (empty), `technologies`
  (empty) and twelve `roles`, every one `proposed`. Rust answers to six.
- Motion: 69 recipes (60 before). New fields `tracks`, `partWay`, `parts`,
  `timing`, `arrival`, `added`. Timing rules T-1 to T-5 in
  `pkg/tokens/prismata.json` `motion.timingRules`. `presets.materialFrames` and
  `partWayFrame` in `pkg/assets/core/presets.js`. The small timings doubled.
- Overlays: five, Glimmer the default (`prismata.json` `overlay`;
  `surface-recipes.json` `overlay` and `mirage` records; CONTRACT §2). Mirage is
  the family's name only (R-61).
- **Atmosphere** 15 to 100, default 100 (`preferences.js` clamps to 100, not 90).
- Spacing floors: `floors` in the DTCG file and `prismata.json`.
- **Elevation, control and light as data** in `prismata.json`; a DTCG
  `$type: "shadow"`.
- Glass refraction: `surface-recipes.json` `fidelity.baseline.bend`.
- Icons: `./icons` → `pkg/assets/icons/manifest.json`; the record's
  `icons.json` holds each path and a 16pt variant (IC-1).
- Palettes: eight; Amethyst removed; Ember, Graphite and Fog added.
- Stacking: `surfaces.json` `stacking` (`allowed`, `conditional`, `never`,
  `framing`).
- **Spacing and layout rules** ruled since 3.2.1: controls keep 44pt (R-67);
  icons 1.5x (R-65, IC-1); Haze and Stone never on Plastic, on Frost only in a
  frame.

## 3. What breaks in this repository (checked, except the counts in the last bullet but one, read once)

- `prismata-codegen` refuses 4.0's motion recipes: its field list
  (`crates/prismata-codegen/src/main.rs`, about l.958) has no `tracks`,
  `partWay`, `parts`, `timing`, `arrival` or `added`. Its DTCG `$type` match
  (about l.391) has no `shadow`.
- `prismata-core/src/resolver.rs` (about l.541 to l.553) reads
  `flat::material::MIRAGE_FALLBACK_OPACITY` and `MIRAGE_BLUR`; 4.0 removed them
  (and `mirageSaturation`, `mirageBrightness`) and added `frostDepth`,
  `frostDistortion`, `resinDepth`, `resinDistortion` and `glassBrightness`.
- Every vector file in `crates/prismata-core/tests/vectors/` is pinned to
  3.2.1: Amethyst, the 90 clamp, the old preset timings.
- Of the JavaScript the ports mirror, `spring.js` and `modality.js` are
  byte-identical in 4.0; `state.js`, `palette.js`, `preferences.js`,
  `fidelity.js`, `presets.js` and `prismata.js` (the resolver) changed.
- Still parsing, but stale: `surface-recipes.json` (25 records, was 23; gains
  `fidelity.baseline`), `surfaces.json` (gains `stacking`), the DTCG file (882
  tokens, was 434).
- The root manifest pins 3.2.1. The 4.0.0 tarball's integrity is
  `sha512-bpj6TXhbvU+j8oWK9OfgiTdTmVWs3t0yPEly12hHpADU5l+GuAFzMPlwwqX2ZvnDWURr7HsGot5Mz5vD96MWCg==`
  (read from the registry, 21 December 2026).

## 4. The export needs against 4.0

| Row | At 4.0 | Evidence |
|---|---|---|
| X-1 Rust token export | Not answered (checked). CONTRACT §1 still says there is none; the Swift and Kotlin exports still carry CSS strings. B-13 ruled that Rust continues through an adapter until the generators read the record | `pkg/exports/`; proposal `2026-12-03-baseline-outside-the-web.md` B-13 |
| X-2 Conformance vectors | Not answered; new functions (`materialFrames`, `partWayFrame`, `stateFamilyFor`, `overlayFor`) have none | `pkg/assets/core/` |
| X-3 Native entries and blocks | Not answered: still 284 entries. Under R-28 and B-10 an addition is drawn in the baseline first | `pkg/tokens/catalogue/`, `libraries/parity.json` |
| X-4 Native motion recipes | Not answered; `window-resize` and `popover-reposition` may serve in part | `motion-recipes.json` |
| X-5 Tiers and device profiles | Not answered | |
| X-6 Room-distance scale | Not answered | |
| X-7 Sound, X-8 haptics | Not answered | |
| X-9 Presets and dialog recipes | Partly: `dialog-in`, `dialog-out` and the overlays are data; the presets remain JavaScript | `presets.js` |
| X-10 Typed tracks | Partly: material `tracks` are data; keyframes are still CSS strings | `motion-recipes.json` |
| X-11 The release bundle | Not answered (checked): `prismata-spec-4.0.0.zip` carries the DTCG and flat tokens, the catalogue, motion recipes, the three exports, `parity.json`, `libraries.json` and CONTRACT. Not the component model, `states.json`, `surfaces.json`, `surface-recipes.json`, the shader manifest, the record or the reference pictures | `.github/workflows/publish.yml` at `v4.0.0`, "Build the specification bundle" |
| X-12 Native fidelity signals | Not answered | `fidelity.js` |
| X-13 Contract and registry text | Partly: CONTRACT §6 and §7 name Rust on every system; §1 still says Windows and Linux; `rust/PARITY.md` still says planned | |
| X-14 Variants and per-state declarations | Answered by the component model and `states.json` | `patterns.json` `button.variants`; `states.json` |
| X-15 Material tolerances | Partly: the web's were ruled (P-51 A); native ones are not (B-7: "None has been ruled yet") (checked) | `baseline/handoff/04-verification.md` §4; `proposals/2026-12-20-web-conformance-report.md` |
| X-17 (new) Conformance pictures for every model entry | Not answered: 34 pictures in git cover a few boards; the board exports are not in git | `baseline/record/reference/`; `baseline/.gitignore` |
| X-16 Resin planes as data | Partly: `surfaces.json` `stacking`; no per-record plane field | |
| Q-1 Blending space | Answered: encoded sRGB (B-6, 4 December) (checked) | the B proposal, l.524 |
| Q-2, Q-3 Specular | Moot for the baseline tier: it draws no specular | `02-mechanisms.md`; `materials.md` |
| Q-4 R-37 on a true-scene renderer | Not answered; the premise changed with the five overlays | |
| Q-5 Compositor blur | Partly: the register can record a technique (`degraded`), unruled | `platforms/*.json` |
| Q-6 `ambientPolicy` | CONTRACT §8 governs: ambient motion is withdrawn | CONTRACT §7, §8 |
| Q-7 Television focus images | Not answered | |
| Q-8 Device classes per entry | Partly: availability per system in the model; no device forms | `pkg/tokens/components/` |
| Q-9 Native materials for every library | Answered: yes (B-9) (checked) | the B proposal, l.527 |

## 5. Core's own record of this library (read once)

`libraries/rust/PARITY.md` is as rewritten on 2 December. It still says
"planned", points at `surface-recipes.json`, owes the contract rows for six of
eight systems, and says nothing of the model, the registers, the overlays or the
timing rules. `libraries.json` records the library as `in-development`;
`parity.json` has it `not-started` for all 284.
