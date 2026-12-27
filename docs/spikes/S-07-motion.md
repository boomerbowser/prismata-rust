# S-07 · The motion engine

**Entry:** `handoff-entries.md` S-07. **Run:** 2 December 2026, on an Apple M2
Pro (integrated GPU, Metal), macOS 27.2, Rust 1.100.1 and 1.98.1, Node 24.22.2.
**Core read:** `@prismata/core` 3.2.1 at `8f8dfe1`, read only.

**Spike code** (throwaway): [`spikes/S-07/` at commit `0cbdcd5`](https://github.com/boomerbowser/prismata-rust/tree/0cbdcd5/spikes/S-07/). It
reuses S-06's JavaScript-semantics and maths modules, its vector format and
its comparison rule ([`S-06-generation.md`](S-06-generation.md) §3, §7).
Progress and rulings: [`LEDGER.md`](LEDGER.md).

## Verdict

| Question | Answer | Label |
|---|---|---|
| Does the closed-form engine match `spring.js`? | The port of `spring.js` agrees with all 117 vector cases (57 recipes × 41 sampled times, plus 60 hostile springs), on both maths backends. Settle times, overshoot flags and platform parameters are exact; displacements agree within 2 ulp, or within 1e-12 of the travel where `spring.js` is ill-conditioned (§2) | **stated** |
| Does the engine's own solution draw the same curve? | Yes. From any position and velocity, released from rest it matches `sampleSpring` to 6e-14 on every recipe | **stated** |
| Does retargeting leave a seam? | No. Interrupted at ten points of every one of the 57 springs, position and velocity carry over exactly. The check that can fail: retargeting to the target a motion already has, from three start velocities, leaves its future within 4.4e-15 of the untouched curve. That covers the 57 springs plus an exactly critical pair and a strongly over-damped spring, so every regime of the engine runs. Velocity matches the numerical derivative of position to 1e-8. Planted bugs (a retarget that drops velocity, a sign error in the critical branch) fail these tests | **stated** |
| A finger's release (`drawer-in`, three speeds) | The spring starts from the finger's position and velocity, bit for bit. Overshoot 0.38%, 0.40% and 1.26% of travel; at rest in 963, 937 and 834 ms | **stated** |
| Reduced motion keeps the state change | Yes. Under `still`, the value is at its target in the frame of the change, with no frame requested; a released drag goes to its target at once | **stated** |
| What the tiers cost (design 03 §4.1 budgets) | On this Mac the engine's own share is 9–22 µs a frame for 50 surfaces: well under 1% of a 120 Hz frame at every tier, so springs will not set the budgets; paint and the GPU will. **The budgets themselves need the device matrix** | engine cost **stated**; budgets **unknown** (devices) |
| `resin-caustics` in WGSL, rest frame with and without it | On Metal: 0 of 81,920 pixels differ at rest; mid-motion the port paints 964 pixels along the rim. **Direct3D 12 and Vulkan not run** (no Windows or Linux machine) | Metal **stated**; D3D12 and Vulkan **unknown** |
| Plan Review-focus 5: suspended mid-motion, resumed minutes later | Every motion is at its target, at rest, with no frame requested | **stated** |

**Done-when, against the entry.** "Samples match `spring.js` at every sampled
time": met, under the rule of §2. "Retargeting shows no jump in position or
velocity": met, plotted in [`figures/S-07-retarget.svg`](figures/S-07-retarget.svg).
"Each device class has a budget": **not met**, because it needs phones,
televisions and the other desktops. S-07 is therefore **complete on this
machine except the budgets and the Direct3D 12 and Vulkan runs**.

## 1. The port of `spring.js`

`s07-motion/src/spring.rs` ports `normaliseSpring`, `dampingRatio`,
`sampleSpring`, `settleTime`, `overshoots`, `peakOvershoot` and `toPlatform` in
`spring.js`'s operand order. That includes the exact `zeta === 1` test that
selects the critically damped solution.

```
cd spikes/S-07
node vectors/gen-spring-vectors.mjs
cargo test                                               # libm (no_std)
cargo test --no-default-features --features std-math     # platform maths
```

| Vectors | Cases | `libm` | Platform maths |
|---|---|---|---|
| `spring.recipes` | 57 | all agree: 8 numbers within 2 ulp, 3 within 1e-12 of travel | all agree: 33 within 2 ulp, 22 within 1e-12 |
| `spring.hostile` | 60 | all agree: 2 within 2 ulp | all agree: 9 within 2 ulp |

`libm` is the closer of the two backends for springs, the reverse of S-06's
palettes: its `exp` matched V8 on 400 of 400 inputs, the platform's on 362.
Neither backend matches V8 everywhere.

**Core's own data checked along the way.** All 57 springs settle within 15%
of their authored duration (the rule in `validate-motion.cjs`), and each
recipe's authored `platform` block equals what `toPlatform` derives.

## 2. Findings about core's springs

1. **No recipe takes `spring.js`'s critical branch.** `spring.js` keeps a
   separate solution for ζ = 1 exactly, "the case a designer is most likely to
   pick". The two recipes that mean it, `selection-travel` (its record says it
   never overshoots) and `mark-in`, have ζ = 1.000000072 and 1.000000138. They
   take the over-damped branch, which divides by `b − a ≈ −2ω√(ζ²−1)`, about
   −7.6e-4·ω here. A 1-ulp difference in `exp` is magnified about a
   thousand-fold: the largest sample difference was 1.7e-13 of the travel. It
   is invisible on screen, but it means **core's own vectors carry noise in
   their last four digits for these recipes**. **For core (X-2 or X-4):** fit
   these recipes so ζ is exactly 1, or let `spring.js` treat |ζ − 1| < 1e-6
   as critical. The second changes core's output and is core's call.
2. **Cancellation at small t.** `1 − envelope·(…)` loses relative precision
   while the result is small, so a 1-ulp difference in `cos` shows as up to
   16 ulp of a sample near 0.06, which is 1 ulp of the travel. Hence the
   comparison is on the travel's scale (1e-12) as well as in ulp.
3. **Three recipes have no spring.** `activity-turn`, `activity-travel` and
   `skeleton-sweep` loop on an easing curve. That is right for a continuous
   indicator, but `springPolicy` says "Every recipe carries a spring", so the
   policy text and the data disagree.
4. **Values only in `spring.js`.** `REST_DISPLACEMENT`, `REST_VELOCITY`, the
   defaults (180, 22, 1), the 1 ms settle step and the four-place rounding
   are exported from the JavaScript module but are in no JSON.
   `MAX_SETTLE_MS = 5000` repeats `motion.maxDuration`. The spike carries them
   in a file marked for the lint, as S-06 did. These go to X-2.

## 3. The engine's own solution

`spring.js` solves one problem: release from rest at displacement 1. The
engine needs any start position and any start velocity, so that it can
retarget in flight and take over from a finger. `s07-motion/src/motion.rs`
solves the same oscillator for an initial displacement y₀ and velocity v₀, in
each of the three regimes, and computes velocity analytically, not by
differencing. A `Motion` is a value. It holds no clock and no timer, and
answers `position(t)`, `velocity(t)`, `at_rest(t)` and `needs_frame(t)` for a
time the caller supplies, which is design 03 §10's `Player` for tier-3 hosts.

| Check | Result |
|---|---|
| Released from rest at 0 towards 1, against `sampleSpring` at 41 times, 57 springs | Worst difference 6.0e-14 |
| Retargeted at ten points of every recipe (targets 0.3, 1.2, −0.1, …) | Position and velocity carried over exactly; the largest acceleration change 1,974 /s² (physical: the force follows the new target). This assertion alone is weak, because at the retarget instant a motion answers with its stored start, so the next row is the real test |
| Retargeted to its own target at 37% of travel, from start velocities 0, 3 and −2, on the 57 springs plus exactly critical (100/20/1, 64/32/4) and over-damped (180/200/1) springs | The future stays within 4.4e-15 (position) of the untouched motion. Fails if a retarget drops velocity or a branch's formula is wrong (both planted and caught) |
| Velocity against the central difference of position, from a moving start, every regime | Worst relative error 1.0e-8 |
| 60, 90 and 120 Hz at the instants they share | Identical bits |
| Reduced motion (`still`) | At the target at once, at rest, `needs_frame` false |
| Retargeted mid-motion, then read 300 s later (suspend and resume) | Exactly at the target, at rest, `needs_frame` false |
| `drawer-in` dragged to 40% and released at 0.5, 2 and 6 travel/s | Position and velocity at release are exactly the finger's; overshoot 0.38%, 0.40% and 1.26%; at rest in 963, 937 and 834 ms. Under `still` the release goes to the target at once |

![Position and velocity through ten retargets](figures/S-07-retarget.svg)

**Design decisions this confirms or corrects:**

- **ADR 005 holds, worded more carefully.** Closed form gives frame-rate
  independence exactly (identical bits at shared instants). "Matches
  `spring.js` exactly" should read "within 2 ulp, or 1e-12 of the travel,
  and exactly for every rounded output".
- **Exact continuity at a retarget needs one rule:** at τ = 0 a motion
  answers with its stored start position and velocity. Recomputing them
  from the solution leaves a last-bit difference in the over-damped regime
  (c₁ + (y₀ − c₁) need not equal y₀ in floating point).
- **Rest is `spring.js`'s definition** (within 0.001 of the target, slower
  than 0.001 a second). After rest the closed form keeps approaching the
  target, invisibly. The engine stops asking for frames at rest and does not
  snap the value, so `position` stays the pure curve.
- **The release projection is still open.** Which target a release chooses
  (the nearest detent, commit or cancel) depends on the platform's
  deceleration, which S-09 §6 has since measured. The spike released to a
  fixed target.

## 4. Engine cost

`cargo run --release --example engine_cost`: position, velocity and the rest
test for 50 surfaces, every frame, for 20,000 frames. The channel counts are
design 03 §4's tiers: `essential` adds `transform` and `opacity` to `state`,
`standard` adds `paint` and `layout`, and `expressive` adds `optical`. Each
visual channel is counted as one animated value per surface.

| Tier (channels per surface) | Per frame | Share of a 120 Hz frame |
|---|---|---|
| `essential` (2) | 9.2 µs | 0.11% |
| `standard` (4) | 17.4 µs | 0.21% |
| `expressive` (5) | 21.7 µs | 0.26% |

This is the engine's share alone, on a fast desktop CPU. How much slower a
stick-class television or a low-end phone is has not been measured. The
budgets of design 03 §4.1 count surfaces repainting, subtrees in layout
motion and optical passes. They are set by paint, layout and the GPU, which
S-04 measures on the device matrix, not by spring evaluation.

## 5. `resin-caustics` in WGSL

`s07-wgsl/src/resin-caustics.wgsl` ports `resin-caustics.frag` and the parts
of `_common.glsl` it calls, line for line. The uniform block is the shader
manifest's contract in its declared order, `u_radius` included, padded by
WGSL's alignment rules (time, resolution, radius, progress, pressure,
contact, tint, intensity: 64 bytes).

The port changed three things, all mechanical:

- GLSL's `gl_FragCoord` has its origin at the bottom left and WebGPU's at the
  top left, so `uv` is flipped to mean what the GLSL means.
- The fragment outputs premultiplied colour, so that the manifest's `screen`
  blend can be done in fixed function (`dst + src·(1 − dst)`).
- The target is `Rgba8Unorm`, not an sRGB format, so blending happens in
  encoded sRGB as the web's does (ADR 004).

`cargo run -p s07-wgsl` draws a 512 × 160 pill on a gradient through wgpu
30.0.2 on Metal (adapter: Apple M2 Pro, integrated):

| Frame | Pixels that differ from the surface with no shader |
|---|---|
| Caustics attached, `u_progress` 0 (at rest) | **0 of 81,920** |
| Caustics attached, `u_progress` 0.6 (in motion) | 964, largest channel change 51/255, in arcs along the rim |

![The caustics mid-motion](figures/S-07-caustics-moving.png)

**Findings for F-06:**

- **wgpu panics by default.** A validation error (here, a copy row not
  aligned to 256 bytes) went to wgpu's default uncaptured-error handler,
  which panicked. Design 09 §2 forbids that, so `prismata-render` must
  install its own error handler on every device and treat device errors as
  the recoverable failures design 09 §3 lists.
- **wgpu 30's API differs from older examples**: `InstanceDescriptor` has no
  `Default`, and mapped ranges and layouts became fallible or optional.
  F-00 pins the version and F-06 tracks it.
- **Not done:** Direct3D 12 and Vulkan; the other three shaders; a
  side-by-side with the web's WebGL render at the same uniforms. That last
  one belongs to `verify-appearance`.

## 6. What this spike did not do

- **Budgets per device class.** They need the device matrix (D-10). The tier
  resolver and the budget's degradation (design 03 §4.2) were not built.
- **Tracks and channels.** Core's keyframes are still CSS strings (X-10), so
  the spike drove a normalised progress value, not a recipe's tracks.
- **Volume conservation.** It needs typed tracks (X-10) to check per
  deformation.
- **`motionSpeed` and the ceiling.** S-06 ported `resolveDuration`. Mapping
  a resolved duration onto a spring's time scale is F-04's work.
- **Direct3D 12 and Vulkan**, as above.

## 7. For the export needs (S-13)

| Row | What this spike adds |
|---|---|
| X-2 | Spring vectors in S-06's format (`spring.recipes`, `spring.hostile`), with a displacement tolerance of 1e-12 of travel; the rest thresholds, defaults and settle step as data |
| X-4 / X-5 | Fit critically damped recipes to ζ = 1 exactly (`selection-travel`, `mark-in`), or rule on a tolerance in `spring.js`; reconcile `springPolicy` with the three spring-less continuous indicators |
| X-10 | Confirmed as blocking: without typed tracks an engine can only drive progress |
