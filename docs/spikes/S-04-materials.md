# S-04 · The materials, against the baseline

**Entry:** `handoff-entries.md` S-04. **Run:** 21 December 2026, on an Apple M2
Pro (Metal), macOS 27.3, Rust 1.100.1, wgpu 30.0.2. **Core read:** `v5.0.1`
through git objects, read only. **Spike code** (throwaway):
[`spikes/S-04/` at commit `0cbdcd5`](https://github.com/boomerbowser/prismata-rust/tree/0cbdcd5/spikes/S-04/).

## Verdict

| Question | Answer | Label |
|---|---|---|
| Does a strata compositor draw the five materials and five overlays to the baseline? | Yes. Of 256 regions compared, 219 are within 1 level of 255, 254 within 1.5, and the worst is 1.66 (§2) | Metal, and software Vulkan, OpenGL and Direct3D 12 (§6), **stated** |
| Can the surfaces of a stratum share one blur, as design 02 §3 had it? | **No.** The baseline's glass blurs only the pixels under its own pane and repeats that pane's edge. A shared blur is up to 8.1 levels off (§3) | **stated** |
| Can a pane's own blur be cheap? | Yes. Reduced first, it stays within 0.27 of a level of the full-size one, in 7.2 ms against 16.9 for the dialog scene | **stated** |
| Can shadows and feathers be drawn without blur passes? | Yes, with one correction for Haze's edge (§4) | **stated** |
| What does a frame cost? | 4.3 to 7.5 ms for three of four full-window scenes at 2x on this Mac, 13 to 13.6 ms for a list of nine Resin cards. Outer shadows are more than half of the list's cost (§5) | this Mac **stated**; a Pixel 6 Pro takes 14 to 102 ms (§8) **stated** |
| Does `lite` rescue a slow device? | Little on this Mac: it saves 0.8 to 2.4 ms, because the blur is the smaller cost. A lot without a GPU: 2.4 to 3.5 times faster (§6). On the Pixel it helps most once outer shadows are cached (§8) | **stated** |

**Done-when, against the entry.** Every material and overlay is drawn, and each
difference is measured: met. "Each device class has a fidelity rule that
holds its frame rate": met for this Mac, which holds `baseline`. The Pixel 6 Pro was run on
25 December 2026 (§8). Its rule is provisional, because the spike keeps nothing from one
frame to the next and F-06 will.

## 1. How it was drawn and compared

`gen.mjs` runs the baseline builder's own page functions with Sketch replaced by
plain objects, and writes each board as a list of shapes. No value or position is
typed. The method is Prismata SwiftUI's (its S-05). Boards drawn:

| Board | Shows |
|---|---|
| Combinations, light and dark | Every material on every other |
| Overlay, five overlays, both modes | Each overlay over the app scene, with a dialog on it |
| Overlay, accessible, five overlays, both modes | The overlays without blur, with the opaque dialog |
| Button, both modes | Six states of five variants |
| Button, all palettes, both modes | Rest, hover, pressed and loading in all eight palettes |

The pictures compared with are core's conformance pictures, and the same boards
exported at 2x from a scratch copy of the committed documents. The 20 overlay
exports are byte for byte core's own.

The measure is `verify-appearance`'s: the mean over 4pt cells of the difference in
the worst channel, in levels of 255. A single pixel is a poor measure, because Sketch
dithers its gradients by up to 2 levels. Words are left out. A region is what lies on
top at a pixel, and what that lies on.

The device was asked for OpenGL ES 3.0's limits, so nothing here needs a storage buffer
or a compute shader.

## 2. The differences

Inside a surface, then in its outer 10pt, at 2x:

| Pairing | Light | Dark |
|---|---|---|
| Frost on Plastic | 0.33, 0.37 | 0.80, 0.96 |
| Resin on Plastic | 0.58, 0.54 | 0.77, 0.58 |
| Resin on Frost | 0.89, 0.77 | 1.66, 1.43 |
| Frost on Resin | 0.71, 0.83 | 0.96, 1.25 |
| Raised Haze on Frost | 0.29, 0.37 | 0.31, 0.41 |
| Haze on Resin | 0.15, 0.28 | 0.41, 0.53 |
| Stone on Resin | 0.61, 0.71 | 0.72, 0.64 |

| Overlay | Over the scene, light | Dark | The dialog on it, light | Dark |
|---|---|---|---|---|
| Glimmer | 0.49 to 0.63 | 0.98 to 1.29 | 0.78, 0.86 | 1.15, 1.46 |
| Reverie | 0.39 to 0.59 | 0.87 to 1.14 | 0.86, 0.73 | 1.29, 1.46 |
| Oasis | 0.78 to 0.93 | 0.43 to 0.59 | 1.02, 0.50 | 0.81, 0.99 |
| Aura | 0.61 to 0.92 | 0.54 to 0.73 | 0.91, 0.75 | 1.14, 1.15 |
| Sky | 0.54 to 0.66 | 0.56 to 0.65 | 0.97, 0.80 | 1.16, 1.09 |

The accessible overlays are within 0.78, and their opaque dialog within 0.27.

| Button state | Light | Dark |
|---|---|---|
| Rest | 0.36, 0.75 | 0.36, 0.74 |
| Hover | 0.94, 1.12 | 1.43, 1.23 |
| Pressed | 0.39, 0.87 | 0.40, 1.00 |
| Focus | 0.29, 1.12 | 0.36, 1.09 |
| Loading | 0.35, 0.78 | 0.37, 0.78 |
| Disabled | 1.23, 0.88 | **4.53**, 1.45 |

What is not explained, or not right:

- **The proposed tolerance for glass is 0.5, and most glass is not inside it.** 93 of the
  256 regions are. Meridian rules the value at M2 (N-2); these are the first numbers for it.
- **Dark glass reads high in blue**, by 0.8 on Plastic and up to 1.6 where one pane lies on
  another. Sixteen-bit targets take up to about 0.2 off. The rest has no cause yet.
- **Disabled in dark is wrong.** The spike multiplies each layer by the button's opacity.
  The baseline fades the finished button as one picture. The renderer must do the same for
  any group with an opacity. The 256 regions leave this state out.
- **The 2pt at a dark Resin rim** differ by up to 2.0 on average for each pixel, where the lit
  line crosses the edge. Other rims are within 1.4.
- **Words run about 0.4% narrower** than Sketch sets them at sizes with no tracking. That
  is for F-10.

At 1, 1.25, 1.5 and 1.75 the results hold. The most any region rises is by 1.2, to 1.5, for
Resin on Resin's outer 10pt in light at 1x. The bend is needed: without it, Frost on Resin's outer 10pt goes from
1.25 to 3.9 in dark.

## 3. Each pane blurs its own pixels

| Frost on Resin, dark | Inside | Outer 10pt |
|---|---|---|
| Its own pixels, full size | 0.93 | 1.14 |
| Its own pixels, reduced until sigma is 6 to 12 pixels | 0.96 | 1.25 |
| One blur of the whole scene | 4.72 | 8.09 |

Resin's blur is narrow (sigma 6), so on Plastic it hardly shows the difference. Frost's
is 40, and always does. Prismata SwiftUI found the same.

A pane therefore costs three small passes of its own. Strata still matter: panes that
do not touch can blur together before one paint pass, and a pane over another needs the
one beneath it finished. What goes is the shared picture.

The reduction widens the result, so the Gaussian after it is narrowed to match: the
box adds 1/12 and the bilinear read 1/6 of a reduced pixel's area to the variance.

## 4. Edges without blur passes

- **A rounded shadow** is integrated in 24 rows near a corner and is a product of two
  error functions elsewhere.
- **Haze's edge.** Haze is blurred together with its shadow, after the shadow has been cut
  out from under it. Multiplying the two coverages left the rim 5 to 7 levels off. The
  right coverage is the chance that one blurred point is in the shadow and outside the
  shape, which is a bivariate normal with correlation `-feather / sqrt(sigma² + feather²)`.
  Five samples of its integral bring the rim to 1.0 or less.
- **An inner layer's sigma is half its blur**, not 0.435 of it. At 0.435 a pressed button's
  outer 10pt is 2.2 off in light; at a half it is 0.9. SwiftUI's S-05 and `states.json`
  agree. An outer layer's sigma stays half its CSS blur, which is what the
  builder's 0.435 converts to.

## 5. Time and memory

Whole frames at 1512 × 982pt, 2x, drawn back to back with nothing kept from the last
one. Median of five runs of 40 frames. The machine's load was 4 to 8.

| Scene | Panes | Baseline tier | `lite` | Baseline, outer shadows left out |
|---|---|---|---|---|
| App at rest | 4 | 4.3 ms | 3.5 ms | 3.0 ms |
| Dialog over Glimmer | 8 | 7.2 ms | 5.1 ms | 5.0 ms |
| Frost menu over a Resin toolbar | 8 | 6.0 ms | 4.6 ms | 3.8 ms |
| Nine Resin cards under a Frost bar | 10 | 13.0 ms | 10.6 ms | 6.0 ms |

Light mode; dark is up to 0.6 ms slower. A 120 Hz frame is 8.3 ms.

The first version took 7.2, 12.0, 10.4 and 23.4 ms. Two changes made the difference, and
neither moves a channel by more than 2 levels: a Gaussian stops being worked out past
3.2 sigma, and a pane's plain middle is drawn by a shader with no edge in it.

The next step is F-06's: an outer shadow does not change while a list scrolls, so it can be
drawn once and stretched like a nine-part picture. The last column is the most that can save.

Memory is 24 MB for the window's picture at 8 bits a channel, and up to 18 MB more for blurs
when one set of textures is reused from pane to pane.

## 6. The other backends

Run on GitHub's runners with no GPU: Mesa's llvmpipe (LLVM 22.1.2) through Vulkan and
OpenGL, and WARP through Direct3D 12. Each drew the 20 overlay boards at 2x and was
compared with the same pictures. The full tables are the workflow's `s04-Linux` and
`s04-Windows` files.

| Backend | Mean of 148 regions | Within 0.5 | Within 1 | Worst |
|---|---|---|---|---|
| Metal, this Mac | 0.67 | 45 | 124 | 1.53 |
| Vulkan and OpenGL, llvmpipe | 0.49 | 75 | 142 | 1.47 |
| Direct3D 12, WARP | 0.49 | 78 | 142 | 1.44 |

No region is more than 0.34 worse than on Metal. The software renderers come closer to
Sketch with the same shader, so part of Metal's difference is how it rounds 8-bit
blending. Sixteen-bit targets on Metal recover some of it, and F-06 should weigh them.

| Dialog scene at 1x | Baseline tier | `lite` |
|---|---|---|
| Vulkan, llvmpipe | 285 ms | 82 ms |
| Direct3D 12, WARP | 2,084 ms | 852 ms |

So the GPU path is unusable without a GPU, on either tier. Such a machine takes the
software path of design 02 §9, as S-05 found for text. The OpenGL `lite` timing ended in a
timeout while waiting for the queue, after the pictures and the first timing were done;
it was not looked into.

## 7. What is not covered

- **Any phone but the Pixel 6 Pro**, and any television. No real GPU driver on Linux or Windows either.
- **Fallbacks for single panes** (`forcedColors`, `opaque`, `reducedTransparency`,
  `noBackdropFilter`). Only the overlays' and the dialog's were drawn, because only they have
  boards. F-06 draws the rest from the scene's own branch.
- **The system's settings** that select a fallback. Reading them is S-09's.
- **`lite`** has no board. It was drawn and looked at: panes keep their order, rims and
  shadows.
- **The `full` tier**, and the case of a popover above a dialog above a panel.
- **The two layouts of a compositor's blur outside the window** (design 02 §7.2).

## 8. The Pixel 6 Pro

Run on 24 and 25 December 2026: Android 17, a Mali-G78 with driver v1.r54p2, through Vulkan
and OpenGL ES 3.2. `spikes/pixel.sh`, in the same commit, holds the runs.

**The pictures are right.** Vulkan and OpenGL ES give the same table as each other, and every
region is within 0.01 of a level of Metal's. Over 172 regions the mean is 0.69, 145 are within
1 level and the worst is 1.52.

**The time is not.** Whole frames at the phone's 1440 × 3120 pixels' worth of area, with
nothing kept from the last one. The first run started cool, at 34.6 °C:

| Scene | Vulkan | OpenGL ES | Vulkan, `lite` | OpenGL ES, `lite` |
|---|---|---|---|---|
| App at rest | 38.7 ms | 16.3 ms | 9.8 ms | 8.0 ms |
| Dialog over Glimmer | 80.8 ms | 33.7 ms | 14.8 ms | 12.0 ms |
| Frost menu over a Resin toolbar | 59.4 ms | 30.7 ms | 13.5 ms | 11.0 ms |
| Nine Resin cards under a Frost bar | 101.7 ms | 43.8 ms | 27.2 ms | 25.5 ms |

The display runs at 120 Hz, which is 8.3 ms a frame, or at 60 Hz, which is 16.7 ms.

The phone sets its own GPU clock, so a time means little without it. The second run read
the clock 20 times a second. The phone was at 39.4 to 40.4 °C and holding its clocks down:

| Scene | Path | All of it | Outer shadows left out |
|---|---|---|---|
| App at rest | Vulkan | 28 ms at 471 MHz | 22.2 ms at 471 MHz |
| | OpenGL ES | 17.6 ms at 572 MHz | 13.3 ms at 572 MHz |
| | OpenGL ES, `lite` | 15.0 ms at 400 MHz | 7.5 ms at 510 MHz |
| Nine Resin cards | Vulkan | 87.3 ms at 471 MHz | 52.8 ms at 471 MHz |
| | OpenGL ES | 57.2 ms at 572 MHz | 34.0 ms at 572 MHz |
| | OpenGL ES, `lite` | 40.6 ms at 471 MHz | 12.8 ms at 510 MHz |

What follows:

1. **OpenGL ES is the faster path on this phone.** It takes a fifth to a quarter fewer GPU
   cycles for the same picture, and the phone also gives it a higher clock.
2. **The shadow cache is needed before anything else.** Outer shadows are 40% of the card
   list at `baseline` and about two thirds of it at `lite`.
3. **No tier holds 120 Hz for a whole new frame of the card list**, and only `lite` with its
   shadows cached holds 60.

**The rule for this class.** Design 02 §8 gives `lite` to a device that misses its interval
at `baseline`, so this phone takes `lite`. That is provisional. `lite` removes the blur,
which people would see, and these frames redraw every pane where F-06 redraws only what
changed. F-06 measures the phone again with its caches, and Meridian sees both tiers on it
before `lite` becomes the rule for phones.

Not measured: a frame shown on the screen through the library's own view, and power.
