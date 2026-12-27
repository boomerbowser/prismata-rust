# S-06 · Tokens, generation and the ports

**Entry:** `handoff-entries.md` S-06. **Run:** 2 December 2026, on an Apple M2
Pro, macOS 27.2, Rust 1.100.1 (stable) and 1.98.1 (proposed MSRV), Node
24.22.2 (V8 13.6.233.17). **Core read:** `@prismata/core` 3.2.1,
`prismata-design-system` at `8f8dfe1`, read only.

**Spike code** (throwaway, standalone workspace): [`spikes/S-06/` at commit `0cbdcd5`](https://github.com/boomerbowser/prismata-rust/tree/0cbdcd5/spikes/S-06/).
Progress and rulings: [`LEDGER.md`](LEDGER.md).

Labels as the design uses them: **stated** = shown here by a run whose
command is given; **reported** = read from a source, not run; **unknown** =
still open, with the spike or entry that closes it.

## Verdict

| Question | Answer | Label |
|---|---|---|
| Do core's values reach Rust generated and typed? | Yes. All 434 DTCG tokens and every value of the flat file are typed (`Color`, `ColorA`, `Length`, `Ms`, `CubicBezier`, `Range`, `f64`, `bool`, `&str`); aliases are paths to the aliased constant; nothing was skipped | **stated** |
| Do the ports match core's JavaScript? | 610 of 610 hostile cases across nine functions agree. With the platform's maths they agree bit for bit; with the `libm` crate (which a `no_std` core needs) 606 agree bit for bit and 4 raw contrast ratios are 1–2 ulp apart | **stated** |
| Can "matches exactly" be promised? | Not for raw transcendental results. No Rust backend matches V8 everywhere, and V8's `pow` behaves like this Mac's own `pow`, so core's JavaScript is probably not bit-portable either (§3). It can be promised for every quantised output (hex colours, two-place ratios, resolved strings), and was met for all of them | agreement **stated**; "V8 uses the platform's `pow`" **inferred**; other platforms **unknown** |
| Does the literal lint fail on a planted literal? | Yes: a float, a hex string, a colour-shaped integer and a unit string are each reported, exit 1 | **stated** |
| MSRV | 1.98 (stable minus two). Builds and passes on 1.98.1 here. **Not in CI**: no repository exists (M-0) | **stated** locally; CI **not done** |
| What does a palette change rebuild? | One value line per generated data file, plus the provenance banner. Incremental rebuild 0.19 s (debug), 0.70 s (release) | **stated** |
| `no_std` | `prismata-core`'s shape builds for `thumbv7em-none-eabihf` with `alloc` only | **stated** |

**Done-when, against the entry.** "All fifty comparisons agree for each
port": met (50 to 80 cases per port, under the comparison rule in §3). "The
lint fails on a planted literal": met. "The MSRV builds in CI": built and
tested locally on 1.98.1; the CI half waits on M-0's repository. S-06 is
therefore **complete on this machine, with one item open (CI)**.

## 1. Generation

`s06-codegen` reads `core/tokens/prismata.tokens.json` (DTCG) and
`core/tokens/prismata.json` (the flat file `prismata.js` resolves from), and
writes three files: `tokens.rs`, `flat.rs` and `mod.rs`. Each carries a banner
with core's version and commit, and `mod.rs` exports both as constants. The
generator refuses what it does not understand rather than guessing: an unknown
`$type`, a value in an unexpected form, an alias to a missing or differently
typed token, two keys that become one Rust name. Its output goes through
`rustfmt`, so `cargo fmt` over the workspace cannot make `--check` fail.

| What core publishes | What the generator emits | Note |
|---|---|---|
| `color` `#rrggbb` | `Color::rgb(r, g, b)` | |
| `dimension` `40px`, `1.5em` | `Length::Px(40.0)`, `Length::Em(1.5)` | |
| `dimension` `"0"` (`typography.scale.body.tracking`, `caption.tracking`) | `Length::Unitless(0.0)` | **Finding:** a dimension with no unit; the other trackings are `em`. X-1 should give it one |
| `number` | `f64` | **Finding:** `125` (a saturation percentage), `0.2` (an opacity) and `1.0625` (a ratio) share one type. X-1 should say which is which |
| `number` with `$extensions.digital.meridian.prismata.minimum/maximum` | `f64` plus `NAME_RANGE: Range` | The preference ranges come from here, not from `preferences.js` |
| `duration` `120ms` | `Ms(120.0)` | Kept as a float so scaled durations use `prismata.js`'s arithmetic |
| `cubicBezier` `"cubic-bezier(…)"` | `CubicBezier([…])` | **Finding:** DTCG's `cubicBezier` value is an array; core writes a CSS string. X-1 |
| alias `{a.b.c}` | the path `crate::generated::tokens::a::b::C` | The relationship survives, so a change to the target moves every alias |
| the flat file's palettes | `PALETTES: &[Palette]`, one typed `Roles` struct per mode | Harbor's dark mode alone carries `contentOwnSurface`; the generator types it `Option<Color>` |
| `chartGrid` `"rgba(23, 17, 48, 0.12)"` | `ColorA` | The only role that is not opaque hex |

**What is missing from the JSON**, and so cannot be generated:

- **The choice sets.** `mode ∈ {light, dark, system}`, `density`, `font` and
  the five atmosphere styles exist only in `preferences.js` (`CHOICES`,
  `ATMOSPHERE_STYLES`) and inline in `prismata.js`. The spike types them as
  enums by hand. X-1 should publish them.
- **215 numbers** that `prismata.js` and `palette.js` compute with (shadow
  tints and coefficients, focus feathers, atmosphere strengths, the palette
  generator's lightness targets and chroma caps, the OKLab matrices). The
  spike carries them in two files marked `// lint-tokens: ported-constants`,
  each cited by line. Counted by running the lint with the markers removed.
  X-2 should publish the design values among them as data.
- **One value stated twice.** `preferences.js` `DURATION_CEILING = 5000` and
  `prismata.json` `motion.maxDuration = 5000`. The port reads the second.

## 2. The ports

Ported, each from its source and in its source's operand order (floating-point
addition is not associative): `normalisePreferences` and `resolveDuration`
(`preferences.js`); `normalize` and the computed part of `resolve()`
(`prismata.js`: the five elevation-scaled shadows, thirteen `rgba`
composites, the rim, and eight scaled durations); `generatePalette`, `checkPalette`, `actionRoles`
and `contrast` (`palette.js`); `resolveIndicator`, `resolveFieldState` and
`rangeProgress` (`state.js`).

```
cargo test -p s06-core                                            # libm (no_std)
cargo test -p s06-core --no-default-features --features std-math  # platform maths
```

| Function | Cases | `libm` | Platform maths |
|---|---|---|---|
| `preferences.normalisePreferences` | 80 | 80 bit for bit | 80 |
| `prismata.normalize` | 80 | 80 | 80 |
| `preferences.resolveDuration` | 80 | 80 | 80 |
| `prismata.resolve`, computed subset | 80 | 80 | 80 |
| `palette.contrast` | 60 | 56, plus 4 within 2 ulp | 60 |
| `palette.generatePalette` (incl. 6 throws) | 60 | 60 | 60 |
| `state.resolveIndicator` | 60 | 60 | 60 |
| `state.resolveFieldState` | 50 | 50 | 50 |
| `state.rangeProgress` | 60 | 60 | 60 |

The inputs are hostile by design: `NaN`, `±Infinity`, `-0`, `null`,
`undefined`, strings (`" 12 "`, `"0x10"`, `"1e2"`, `""`), arrays, objects,
range boundaries and one step past them, `Number.MAX_VALUE`, prototype names
(`"constructor"`, `"__proto__"`) as palette keys, malformed palette objects,
invalid hex seeds and `NaN` tints.

### What reproducing core exactly required

Each of these is a place where the obvious Rust differs from JavaScript. All
are in `s06-core/src/js.rs`:

- **`Math.round`** rounds halves towards +∞ and keeps `-0`; `f64::round`
  rounds halves away from zero.
- **`Math.max` / `Math.min`** return NaN if either argument is NaN, and order
  `+0` over `-0`; `f64::max` returns the other argument.
- **`toFixed`** breaks an exact tie upward (`0.0625.toFixed(3)` is `"0.063"`);
  Rust's `{:.3}` breaks it to even (`"0.062"`). The port reads the exact
  decimal expansion instead.
- **`Number → string`** in shadows and durations (`19.200000000000003px`): the
  shortest round-trip digits, as Rust's `{:e}` gives, laid out by ECMA-262's
  rules.
- **`Number(x)` coercion** of strings, `null` (0), booleans and arrays.
- **Sorting with a NaN comparator** keeps the written order, which the
  contrast sort depends on.
- **`no_std` has no `floor`, `trunc`, `cbrt`, `pow`…** on `f64`; all go
  through one `math` module.

### Behaviour of core's that the vectors pinned, and that core should decide on

These are not port bugs: the port reproduces each one. Each is pinned by
named vector cases (file and case index), which a reviewer can open.

1. **Two normalisers, two coercions.** `preferences.js` runs `Number()` over a
   ranged value, so `"40"` is 40, `[5]` is 5 and `null` is 0, which then
   clamps to the minimum (`preferences.normalise` cases 3, 4, 7, 8, 10 and 11).
   `prismata.js` accepts only a finite number. So, reading the two sources,
   the same stored preferences resolve differently depending on which entry
   point a library uses.
2. **`{ current: 0 }` and `{ current: "" }` mark a control current.**
   `resolveIndicator` treats anything but `undefined`, `null`, `false` and
   `"false"` as current (`state.resolveIndicator` cases 14, 15, 33 and 36).
3. **`isPaletteEntry` is shallow.** An object whose modes carry only
   `primary` and `surface` passes it, and `resolve()` then throws a
   `TypeError` reading `slice` of `undefined` (`resolver.composites` cases
   17, 26 and 61).
4. **Under `normalisePreferences` with no `palettes` table, any string is a
   palette**, including `"__proto__"` and `"constructor"`
   (`preferences.normalise` cases 11 and 69).
5. **A `NaN` tint does not fail `generatePalette`.** `clamp01(NaN)` is NaN, and
   the gamut search then falls back to chroma 0, giving grey grounds
   (`palette.generatePalette` cases 31 and 47).
6. **Authored colours are mixed case.** The palette roles in `prismata.json`
   are 196 upper-case and 176 lower-case hex values, and `resolve()` passes
   some through as written. A typed `Color` loses the case. The ported subset
   passes through only `surface`, which is lower-case in all twelve mode
   tables, so the vectors agree. F-03 must keep the authored text for
   pass-through keys, or compare colours without regard to case (X-1).

**Not covered by any vector:** `generatePalette`'s `RangeError` (a palette that
fails a floor) and its message format. No case reached it, and neither did
20,000 further random seeds, companions, glows and tints, which is consistent
with the generator passing its floors by construction. Core would have to
supply a vector that forces it (X-2).

## 3. The comparison rule, and the maths finding

The design says a port that disagrees with a vector fails the build, and ADR
005 says the springs match `spring.js` exactly. To know what "exactly" can mean,
the spike compared seven maths functions bit for bit against V8, 400 inputs
each, in the ranges the ports use:

```
cargo run -p s06-core --example math_bits
cargo run -p s06-core --example math_bits --no-default-features --features std-math
```

| Function | `libm` crate: differ / 400 (max ulp) | Platform `libm` (macOS): differ / 400 (max ulp) |
|---|---|---|
| `cbrt` | 38 (1) | 49 (1) |
| `pow(x, 2.4)` | 35 (1) | **0** |
| `pow(x, 1/2.4)` | 42 (1) | **0** |
| `pow(x, 3)` | 40 (1) | **0** |
| `exp` | **0** | 38 (1) |
| `sin` | 9 (1) | 27 (1) |
| `cos` | 9 (1) | 15 (1) |
| `atan2` | 1 (1) | 70 (1) |
| `hypot` | 143 (2) | 149 (2) |

Read with care:

- **V8's `pow` agreed with macOS's on 1,200 of 1,200 inputs.** By itself that
  fits two explanations: V8 calls the platform's `pow`, or both are correctly
  rounded (which would be portable). Checked against 80-digit decimal
  arithmetic, V8's `pow` is correctly rounded in 1,198 of 1,200 cases. In the
  other two, which are near-halfway cases 0.502 ulp from the exact value, V8
  and macOS return the **same** incorrectly rounded bits. That strongly
  suggests one implementation, so core's own JavaScript would produce
  different bits on Windows or Linux. This is **inferred**, not stated. Reading
  V8's source, or generating the vectors on another platform, would settle it.
- **V8's `exp` matched the `libm` crate on 400 of 400 inputs**, and not the
  platform's. V8's `cbrt` (362 of 400 correctly rounded), `sin`, `cos`,
  `atan2` and `hypot` match neither backend fully.
- **`hypot` differs from both** by up to 2 ulp, consistent with V8 computing it
  its own way.
- **No quantised output moved.** Across 60 generated palettes (thousands of
  OKLCH conversions and tone searches) not one hex colour and not one two-place
  ratio differed on either backend. A 1-ulp difference can still cross a
  rounding boundary on some input that was not tried; the vectors make that
  visible if it happens.

**The rule this spike used, proposed for `verify-conformance`:**

- Strings, booleans, structure, thrown error classes and core's own error
  messages: **exact**. The engine's wording for a property read on
  `undefined` compares by class only.
- Numbers: bit for bit, except that two finite numbers within **2 ulp** pass
  and are **counted and reported** as within tolerance.
- Spring displacement also passes within 1e-12 of the travel, because
  `spring.js` cancels near 1 and is ill-conditioned near ζ = 1. See
  [`S-07-motion.md`](S-07-motion.md) §2.

ADR 005's "matches `spring.js` exactly" should read "within 2 ulp of
`spring.js`, or 1e-12 of the travel, and exactly wherever the result is
rounded". S-07 tested the springs under this rule.

## 4. `lint-tokens`

`s06-codegen/src/lint.rs`, built on `syn`, so comments don't count and
literals inside macro calls do. It reports:

- a colour, length, duration, frequency or level written in a string;
- a float other than 0, 0.5, 1 and 2;
- a six- or eight-digit hexadecimal integer.

It exempts `generated/` and files marked `// lint-tokens: ported-constants`,
and names every exemption. A single literal may carry `// lint-tokens:
allow(<reason>)` on its line; each one is printed and counted, as design 09 §2
counts allowances.

| Run | Result |
|---|---|
| Spike source | 0 literals; 5 files exempt by name; 4 allowances: ECMA-262's `1e21`, radix 16, two CSS `rgba(` serialisations |
| Planted `0.62`, `"#7338EF"`, `0x7338EF`, `"{}px 120ms"` | All four reported, exit 1 |
| The two ported files with their markers removed | 215 literals: the measure of what X-2 should move into data |

## 5. MSRV and toolchain

- **Edition 2024.** Let-chains, which the spike uses, need Rust 1.88 or
  later.
- **MSRV 1.98.** Stable is 1.100.1, so stable minus two is 1.98. Both spike
  workspaces build on 1.98.1 with every crate and target
  (`cargo +1.98 build --workspace --all-targets`), and the core's tests pass
  there. CI cannot run it until the repository exists.
- **Crates**, read with `cargo info` on 2 December 2026: `libm` 0.2.16 (MIT),
  `serde_json` 1.0.154, `syn` 3.0.10, `proc-macro2` 1.0.107 and `heck` 0.5.0
  (each `MIT OR Apache-2.0`). F-00 re-reads all of them on its own day.

## 6. What a palette change rebuilds

Prism's dark `primary` was changed by one bit (`#c8b1f9` to `#c8b1fa`) in a
copy of core's two JSON files, and the generator was rerun:

| File | Lines changed |
|---|---|
| `flat.rs` | 1 value line, plus the banner |
| `tokens.rs` | 1 value line, plus the banner |
| `mod.rs` | the banner and `CORE_COMMIT` |

With the changed files dropped in, rebuilding the crate took **0.19 s in
debug and 0.70 s in release**, and a clean build of the crate 0.38 s
(dependencies cached). This meets F-02's done-when shape: a change in core's
JSON changes the generated Rust and nothing else. The banner changes with
every core commit by design.

## 7. The proposed vector format (X-2)

One file per function, written by core's own code: `tokens/conformance/<module>.<function>.json`.

```json
{
  "function": "palette.generatePalette",
  "core": { "package": "@prismata/core", "version": "3.2.1", "commit": "8f8dfe1" },
  "generator": "…",
  "seed": "0x5eed0006",
  "encoding": "…",
  "cases": [ { "input": …, "output": … } ]
}
```

- Plain JSON. Every number is written by `JSON.stringify`, the shortest
  decimal that round-trips, so a reader that parses correctly recovers the
  bits (`serde_json`'s `float_roundtrip` does).
- Four tagged values JSON cannot carry: `{"$undefined": true}`, and
  `{"$f64": "NaN" | "Infinity" | "-Infinity" | "-0"}`.
- A throw is `{"$throws": "<ErrorClass>", "message": "…"}`.
- **Proposed additions for core's version:**
  - a `tolerance` field per file (`{"ulp": 2}` for raw transcendental results,
    `0` otherwise);
  - the platform and engine version that produced it;
  - one generation run per platform in core's CI, so that a platform
    difference in V8 shows up as a difference between core's own files and is
    never blamed on a port.

The spike's generator is [`spikes/S-06/vectors/gen-vectors.mjs` at commit `0cbdcd5`](https://github.com/boomerbowser/prismata-rust/tree/0cbdcd5/spikes/S-06/vectors/gen-vectors.mjs).
It writes 1.2 MB for 610 cases plus 3,600 maths cases.

## 8. What this spike did not do

- **CI.** The MSRV build, the gates and the freshness check run only on this
  Mac until M-0's repository exists.
- **The rest of `resolve()`.** Its other ~190 keys mostly copy tokens through,
  but `--pr-content-own-fill`, `--pr-scrollbar-*`, the type scale's density
  leading and the `color-mix()` sheen are computed. F-03 ports them all; the
  vectors' `resolver.composites` file is the template.
- **`fidelity.js`, `modality.js`, `presets.js`.** X-2 names them; F-03 ports
  them.
- **The springs.** `spring.js` is S-07's, under this spike's rule and format.
- **Windows and Linux.** Whether V8 there produces the same vectors is
  **unknown**, and is the first thing core's CI should answer (§7).
- **Core was not edited.** Every finding above that asks core for something is
  for S-13 to carry into `export-needs.md` and P-1.

## 9. For the export needs (S-13)

| Row | What this spike adds |
|---|---|
| X-1 | Typed numbers (percentage, opacity and ratio are distinct); a unit for `tracking: "0"`; DTCG `cubicBezier` as an array; the choice sets for mode, density, font and atmosphere style; one case convention for authored hex |
| X-2 | Confirmed, with the format of §7, a tolerance field, and per-platform generation. Add the 215 values of §1 as data. Also ask core to rule on the five behaviours of §2 |
| O-3 | Confirmed: a port held to vectors works. Every port here agreed on all 610 cases |
