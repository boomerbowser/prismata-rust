# S-05 · The content renderer

**Entry:** `handoff-entries.md` S-05. **Run:** 3 December 2026. On an Apple
M2 Pro (Metal, integrated graphics), macOS 27.2, with Rust 1.100.1. In a
Debian trixie container on the same Mac (arm64, Mesa 25.0.7: lavapipe for
Vulkan, llvmpipe for OpenGL and OpenGL ES 3.0). In GitHub Actions (x86_64:
lavapipe and llvmpipe on Ubuntu, WARP on Windows). **Core read:** Manrope from
`@prismata/core` 3.2.1, read only.

**Spike code** (a throwaway, standalone workspace): [`spikes/S-05/` at commit `0cbdcd5`](https://github.com/boomerbowser/prismata-rust/tree/0cbdcd5/spikes/S-05/).
**Progress and rulings:** [`LEDGER.md`](LEDGER.md).

Labels are used as the design uses them:
- **stated**: shown here by a run whose command is given;
- **reported**: read from a source, not run;
- **unknown**: still open, with the spike or entry that closes it.

## Verdict

These are the five criteria of design 02 §4.1 for each candidate. All are the
published releases of 3 December 2026, shaped by Parley 0.14.0, so only
rasterisation differs.

| Criterion | `vello` 0.12.0 (compute) | `vello_gpu` 0.4.0 | `vello_cpu` 0.4.0 (software path) | `skia-safe` 0.158.0 (raster) |
|---|---|---|---|---|
| 1. Every backend, including OpenGL ES 3 television class | **Fails.** It needs compute shaders: on a real OpenGL ES 3.0 context it refuses to start. It also crashes (segmentation fault) on WARP in every task (**stated**) | **Runs** on Metal, Vulkan (lavapipe), desktop OpenGL and **OpenGL ES 3.0** (llvmpipe) on arm64 and x86_64, and on WARP (**stated**). WARP is very slow (§2.1) | Runs anywhere Rust does; needs no GPU (**stated**) | Fails to build for tvOS: there is no prebuilt binary and the source build needs `ninja` (**stated**). Its GPU backends would need `unsafe` wgpu interop, so it was measured raster only |
| 2. Glyphs at five scales in three scripts, under the ledger's rule | **Fails (a) and (b)**, passes (c) and (d): no blur, no thinning (**stated**) | Same as `vello_cpu`, to two decimals, on every backend (**stated**) | **Fails (a) and (b)**, passes (c) and (d). Against a reference flattened at 0.25 px it passes all four (**stated**); the cause is in §3 | **Fails (a), (b) and (c)** with default text settings: 11–23% less ink. With text contrast 0 and gamma 1 it passes (c) and still fails (a) and (b) (**stated**) |
| 3. Frame time, reference scene, 1920×1200 | M2: 3.49 ms median (**stated**) | M2: 5.06 ms; WARP: 2,345 ms (**stated**) | M2: 6.37 ms, including upload (**stated**) | M2: 9.51 ms, including upload (**stated**) |
| | Pixel 6 Pro: does not run (**stated**) | Pixel 6 Pro: 14.5 ms, OpenGL ES (**stated**) | Pixel 6 Pro: 13.3 ms before upload, 26.1 ms with it (**stated**) | Pixel 6 Pro: not run |
| 4. Size added to a stripped release build (macOS) | +2.06 MB over wgpu (**stated**) | +1.85 MB over wgpu (**stated**) | +1.27 MB, no wgpu (**stated**) | +1.68 MB raster only, no wgpu (**stated**) |
| | | | **The pair:** +2.29 MB over wgpu (**stated**) | |
| 5. Licence; published release has what is needed | Apache-2.0 OR MIT; yes (**stated**) | Apache-2.0 OR MIT. Yes for this scene. Mask layers and pixmap images are `unimplemented!`, and the flattening tolerance cannot be set (**reported**, from source) | Apache-2.0 OR MIT. Yes; the tolerance cannot be set (**reported**) | MIT, with Skia under BSD-3-Clause; no tvOS binary (**stated**) |

**The choice.** Q-S05-1 was ruled on 3 December 2026 (option 3, §9), so the
choice stands for criterion 2, and the Pixel's runs confirm it (§10).
The choice is `vello_gpu` for the GPU path
and `vello_cpu` for the software path (02 §9), behind one `ContentRasterizer`
adapter:
- They share `vello_common` and the same drawing API. In the spike, one macro
  generates both adapters.
- Their glyphs and paths agree on every backend measured. Images differ in one
  case (§7).
- `vello` is out: the television class has no compute shaders.
- Skia is out on two grounds that do not depend on text:
  - it has no tvOS build;
  - it cannot render into a wgpu texture without `unsafe`.

**Done-when, against the entry.** The entry is done when "one candidate, or
one per target, meets all five criteria on every backend in the matrix, with
the numbers recorded". The Pixel 6 Pro was run on 24 and 25 December 2026 (§10),
which was the last of it. It is **met with one condition**: on that phone's Vulkan
driver the published `vello_gpu` crashes, so it runs there through OpenGL ES.

The glyph half was settled before. Under the rule as the ledger wrote it, no candidate
passes (a) and (b); Meridian ruled on 3 December 2026 that (c) and (d) meet
criterion 2 for the Vello family, with (a) and (b) a known deviation (Q-S05-1,
§9).

## 1. Method

**Scene.** `s05-scene` builds `prismata-scene` nodes (F-05) and walks them
through a `Canvas` trait that each candidate's adapter implements. A group
opens a layer only when it has a clip or an opacity below 1.

The reference scene (`reference_scene`) contains:
- a sidebar in all three scripts;
- 40 cards in a clipped group, scrolled by a fractional 37.5 px;
- linear gradients and icon paths;
- images with both linear and nearest filtering;
- a toast group at 0.9 opacity.

It is built at 1.5× (1920×1200). Body text has weight 400 and titles 650.

**Fonts.** Manrope is core's variable woff2 (weight 200–800), decompressed. Its
default instance is ExtraLight, so every candidate receives the instance's
normalised coordinates. Noto Sans Arabic and Noto Sans CJK come from Debian
trixie's `fonts-noto-core` 20201225-2 and `fonts-noto-cjk` 1:20240730. Their
SHA-256 hashes:

| File | SHA-256 |
|---|---|
| Manrope (decompressed) | `dc6c885f…` |
| Noto Sans Arabic | `504d7407…` |
| Noto Sans CJK | `b76b0433…` |

`target/s05/fonts/versions.txt` has the full hashes. No system font is used, so
the Mac, the container and CI all draw the same outlines.

**Glyph sheets.** For each script and each scale (100, 125, 150, 175 and 200%):
- black text on white, at 12 and 16 px;
- each line drawn twice, the second copy ⅓ px to the right;
- the baseline rounded to a whole pixel, while x keeps its subpixel position.

**Reference rasteriser.** It takes skrifa's unhinted outlines at the same
coordinates and measures exact-area coverage with 16×16 point samples per
pixel (non-zero winding). Curves are flattened at 0.01 px. Glyphs are composited
one by one, source-over in encoded sRGB, the space ADR 004 blends in.

**Rule.** The ledger fixed the rule on 3 December, before any output was looked
at. Over the pixels that either image inks:
- (a) the mean absolute difference is at most 6 levels of 255;
- (b) at most 2% of those pixels differ by more than 32 levels;
- (c) total ink is within 0.92–1.08 of the reference's;
- (d) partly covered pixels number at most 1.15 times the reference's.

**Commands.** All commands run from `spikes/S-05` unless the line says
otherwise:

```sh
cargo build --release -p s05-run
B=target/release/s05-run
$B smoke|blend|calibrate|glyphs|frame  vello|gpu|cpu|cpu-mt|skia  metal|vulkan|gl|warp|none

# Skia with neutral text settings
S05_SKIA_TEXT=neutral $B glyphs skia none ../../target/s05/skia-neutral

# Reference flattened at 0.25 px
S05_REF_TOL=0.25 $B glyphs cpu none ../../target/s05/tol

# Largest differences between two images, and how many pixels differ
$B worst a.png b.png

# E1: cargo check on the 11 targets
./targets.sh

# Licences, bans and sources (cargo-deny reads deny.toml from the workspace)
cp ../../deny.toml . && cargo deny check licenses bans sources; rm deny.toml

# From the repository root: the Linux container
docker run --rm -v "$PWD:/work" -v s05-cargo:/cargo -w /work \
  debian:trixie-slim sh spikes/S-05/container/run.sh

# From the repository root, afterwards: OpenGL ES 3.0
docker run --rm -v "$PWD:/work" -w /work \
  debian:trixie-slim sh spikes/S-05/container/nocompute.sh
```

CI ran the same tasks on x86_64 until the spike closed; its workflow is in the
history before 25 December 2026.

## 2. Backends (criterion 1)

The backend label is the adapter string that each run printed.

| Host | Backend (adapter) | `vello` | `vello_gpu` | `vello_cpu` | Skia |
|---|---|---|---|---|---|
| M2 Pro | Metal (Apple M2 Pro) | runs | runs | runs, uploads to Metal | runs (raster), uploads to Metal |
| Container, arm64 | Vulkan (lavapipe, "llvmpipe … Mesa 25.0.7") | runs | runs | runs | runs |
| Container, arm64 | OpenGL ("4.5 (Core Profile) Mesa 25.0.7") | runs | runs | n/a | n/a |
| Container, arm64 | **OpenGL ES ("OpenGL ES 3.0 Mesa 25.0.7")** | **fails: "no compute shaders on this adapter"** | **runs** | n/a | n/a |
| CI, x86_64 | lavapipe, llvmpipe, ES 3.0 | see §2.1 | | | |
| CI, Windows x86_64 | WARP | see §2.1 | | | |

Target checks (`targets.sh`, `cargo check` on the 11 targets of the commit
workflow, run on the Mac):
- `vello`, `vello_gpu`, `vello_cpu` and the pair probe pass on all 11;
- Skia fails on `aarch64-apple-tvos` and `aarch64-apple-tvos-sim`. No prebuilt
  binary exists, and `skia-bindings`' source build stops on a missing `ninja`.
  Whether it builds for tvOS once `ninja` is installed is **unknown**. Building
  Skia from source on every tvOS build would add a native toolchain step.

**The OpenGL ES 3.0 run, and a first run that did not count.** The first
container run set `MESA_GLES_VERSION_OVERRIDE=3.0` and ran on **desktop OpenGL
4.5, with compute shaders**. The cause is in wgpu-hal 30
(`gles/egl.rs`): whenever EGL offers desktop OpenGL, wgpu opens a desktop
OpenGL 3.3 core context first, and a GLES override has nothing to act on.
Those rows were discarded. They are not in any table here.

Setting `MESA_GL_VERSION_OVERRIDE=3.0` too makes the 3.3 core request fail,
so wgpu falls back to OpenGL ES. Mesa then caps that at 3.0, and the adapter
reports "OpenGL ES 3.0". wgpu reports compute shaders only for ES 3.1,
GL 4.3 or `GL_ARB_compute_shader` (`gles/adapter.rs`), so the adapter
correctly has none. `container/nocompute.sh` is the run that counts.

On OpenGL ES 3.0, `vello_gpu` drew the whole smoke scene: clip layers, the
0.9-opacity group, gradients, paths, text, and images bound as wgpu textures.
Compared with Metal (`s05-run worst`), every pixel agrees within 2 levels
except inside the nearest-filtered test image. There, 657 pixels differ by
more than 8 levels, because the backends pick different sample phases. The
lavapipe image gives exactly the same counts. The runner also turns any wgpu
validation error into a FAILED row (**stated**).

This is llvmpipe with its version capped at ES 3.0, not television hardware.
The context and the shader dialect are ES 3.0. llvmpipe's other limits and
extensions are its own, and driver bugs on real television GPUs remain
**unknown** until a device runs it. The Pixel's ES run is in §10; the
television class goes to beta testers.

### 2.1 x86_64 (CI)

The runs are from CI run 47135681394 on commit `fccb8d2`, workflow `Spike S-05`.

**Ubuntu runner, Mesa 26.2.4, LLVM 22.1.2 (stated).**

| Backend (adapter) | `vello` | `vello_gpu` | `vello_cpu` | Skia |
|---|---|---|---|---|
| Vulkan ("llvmpipe … Mesa 26.2.4", i.e. lavapipe) | runs | runs | runs | runs |
| OpenGL ("4.6 (Core Profile) Mesa 26.2.4") | runs | runs | n/a | n/a |
| **OpenGL ES ("OpenGL ES 3.0 Mesa 26.2.4")** | **fails: "no compute shaders on this adapter"** | **runs** | n/a | n/a |

The glyph rows for every candidate on every backend here are the same as the
arm64 container's, to two decimals. The other results also match:
- calibration and blend are identical;
- `vello_gpu`'s rows on OpenGL ES 3.0 equal its Metal rows.

So the results do not depend on CPU architecture or Mesa version (25.0.7 and
26.2.4).

Frame time on the runner, 1920×1200, median (p90) in milliseconds:

| Candidate | lavapipe | llvmpipe GL 4.6 | llvmpipe ES 3.0 | CPU |
|---|---|---|---|---|
| `vello` | 33.96 (35.34) | 29.95 (32.05) | fails | — |
| `vello_gpu` | 29.00 (29.71) | 24.76 (25.74) | 25.17 (26.59) | — |
| `vello_cpu` | — | — | — | 5.18 (6.63) |
| `vello_cpu`, 3 threads | — | — | — | 4.18 (4.28) |
| Skia raster | — | — | — | 10.29 (10.92) |

The CPU rows have no upload, because there is no GPU to upload to. On a
4-core runner, `vello_cpu` alone is five times faster than any renderer driving
a software GPU. That is the case for 02 §9's software path: on a machine with
no usable GPU, the software path is `vello_cpu` writing pixels directly, not a
GPU renderer on an emulated GPU.

**Windows runner, WARP ("Microsoft Basic Render Driver", 10.0.26100) (stated).**
- **`vello` crashes.** It ends with a segmentation fault in every task, before
  writing a row. The library is safe Rust, so the fault is in native code:
  WARP, or the D3D12 shader compiler. This was not investigated, since
  `vello` is already out.
- **`vello_gpu` runs.** Its glyphs, calibration and blend equal its Metal
  rows. In the smoke scene only the nearest-filtered image differs from Metal,
  by up to 35 levels. But a frame takes **2,345 ms median** (p90 2,417), with
  2,339 ms of that rendering. llvmpipe on a similar runner takes 25 ms. The
  cause was not investigated.
- **CPU paths on the same runner:**

| Candidate | Median (p90) |
|---|---|
| `vello_cpu` | 10.88 ms (11.19) |
| `vello_cpu`, 3 threads | 14.78 ms (15.21) |
| Skia raster | 20.97 ms (22.47) |

So on Windows without a usable GPU (WARP: virtual machines, remote desktop,
broken drivers), the content must take the software path. That is F-06's rule
to write, and S-01's to check on real Windows hardware.

**Skia on Windows draws text differently again.** In CJK, ink is 0.93–0.96 and
partly covered pixels are 0.79–0.88 of the reference's: fewer soft pixels,
unlike on macOS and Linux. This was not investigated.

## 3. Glyphs (criterion 2)

Each cell gives the range over the five scales, then which of the rule's tests
(a), (b), (c) and (d) pass.

| Candidate, backend | Script | Mean diff (levels) | Worst far % | Ink | Worst soft | a b c d |
|---|---|---|---|---|---|---|
| `vello`, Metal | Latin | 8.44–10.55 | 8.2 | 0.988–1.000 | 1.023 | ✗ ✗ ✓ ✓ |
| | Arabic | 6.77–7.76 | 4.2 | 0.988–0.990 | 1.009 | ✗ ✗ ✓ ✓ |
| | CJK | 7.73–9.41 | 6.2 | 0.994–0.998 | 1.029 | ✗ ✗ ✓ ✓ |
| `vello_gpu`, and `vello_cpu` | Latin | 8.32–10.45 | 8.0 | 0.988–0.999 | 1.023 | ✗ ✗ ✓ ✓ |
| | Arabic | 6.53–7.61 | 4.0 | 0.987–0.989 | 1.023 | ✗ ✗ ✓ ✓ |
| | CJK | 7.41–8.75 | 4.7 | 0.997–1.000 | 1.028 | ✗ ✗ ✓ ✓ |
| Skia, default text | Latin | 21.07–31.71 | 41.6 | 0.796–0.879 | 1.026 | ✗ ✗ ✗ ✓ |
| | Arabic | 20.67–27.18 | 38.8 | 0.784–0.882 | 1.004 | ✗ ✗ ✗ ✓ |
| | CJK | 20.98–28.19 | 44.3 | 0.771–0.875 | 1.015 | ✗ ✗ ✗ ✓ |
| Skia, contrast 0, gamma 1 | Latin | 10.60–21.05 | 19.0 | 0.985–1.017 | 1.026 | ✗ ✗ ✓ ✓ |
| | Arabic | 9.32–10.72 | 5.3 | 0.987–0.990 | 1.003 | ✗ ✗ ✓ ✓ |
| | CJK | 7.53–9.21 | 3.9 | 0.998–1.000 | 1.015 | ✗ ✗ ✓ ✓ |
| `vello_cpu` vs a reference flattened at 0.25 px | Latin | 2.19–3.26 | 1.5 | 1.001–1.012 | 1.024 | ✓ ✓ ✓ ✓ |
| | Arabic | 1.09–1.45 | 0.3 | 0.999–1.000 | 1.026 | ✓ ✓ ✓ ✓ |
| | CJK | 2.16–2.94 | 0.4 | 0.999–1.001 | 1.028 | ✓ ✓ ✓ ✓ |

**`vello_gpu` agrees with itself everywhere.** Its rows on the following
backends are the same as `vello_cpu`'s, to two decimals:
- Metal;
- lavapipe;
- llvmpipe on OpenGL 4.5;
- llvmpipe on OpenGL ES 3.0.

On Metal, its Latin and CJK sheets are byte-identical to `vello_cpu`'s, and
Arabic differs by at most 1 level. `vello` agrees with itself across Metal,
lavapipe and llvmpipe to within 0.32 levels (**stated**).

**No blur and no thinning in the Vello family; the difference is geometric.**
Tests (c) and (d) pass everywhere: ink is within 1.3% of the reference, and
partly covered pixels within 3%. What fails is where the edges fall:
- The calibration sheet, plain rectangles and discs at fractional positions,
  agrees closely: `vello_gpu`/`vello_cpu` mean 2.95, Skia 1.71, `vello` 4.70.
- Glyphs are almost entirely curves, so they show the difference.

`vello_common` flattens curves at a fixed tolerance of 0.25 px. The constant
`TOL` is private, and `vello`'s GPU path uses 0.25 too (**reported**, from
source). The reference flattens at 0.01 px. Measured against a reference
flattened at 0.25 px:
- `vello_cpu` passes all four tests in all three scripts at all five scales;
- calibration falls from a mean of 2.95 to 0.21 (**stated**).

So the gap is the flattening tolerance. It is not antialiasing, gamma or
hinting. At 12 px a 0.25 px chord error is visible in a zoomed crop.
Whether it is visible at 1× was the judgement Q-S05-1 put to Meridian; the
ruling (§9) accepts it as a known deviation.

**Skia's lighter text is a setting, not a defect.** With default surface
properties, Skia's dark-on-light text carries 11–23% less ink than the
reference. This happens both on macOS (Core Text) and in the container
(FreeType); the reference flattened at 0.25 px changes nothing. With
`SurfaceProps` text contrast 0 and gamma 1 (`S05_SKIA_TEXT=neutral`):
- ink is 0.985–1.017;
- CJK comes close to Vello's numbers;
- Latin at 100–125% still differs (a mean of 21, 19% far) (**stated**).

The rest of Skia's difference was not investigated, because Skia is out on
other grounds.

**Figures.** At 6× zoom, each figure shows the reference, then `vello_cpu`
(the same as `vello_gpu`), then Skia with neutral text settings:

- Latin at 125%: ![Latin at 125%, 6×](figures/S-05-latin-125.png)
- Arabic at 125%: ![Arabic at 125%, 6×](figures/S-05-arabic-125.png)
- CJK at 100%: ![CJK at 100%, 6×](figures/S-05-cjk-100.png)

At 1×, which is the size Q-S05-1 asked about, each figure shows the reference
on the left and `vello_cpu` on the right. View them at 100% on a 1× display;
a browser's own scaling resamples them:

- Latin at 125%: ![Latin at 125%, 1×](figures/S-05-latin-125-1x.png)
- Arabic at 125%: ![Arabic at 125%, 1×](figures/S-05-arabic-125-1x.png)
- CJK at 100%: ![CJK at 100%, 1×](figures/S-05-cjk-100-1x.png)

## 4. Frame time (criterion 3)

The reference scene at 1920×1200, 1.5×. One cold frame, then 10 warm-up frames,
then the median and p90 of 60 frames. "Encode" is CPU work on the scene;
"render" ends when the GPU finishes; "upload" copies a CPU raster into a wgpu
texture.

| Host, backend | Candidate | Cold | Encode | Render | Upload | **Median** | p90 |
|---|---|---|---|---|---|---|---|
| M2 Pro, Metal | `vello` | 30.6 | 0.09 | 3.39 | — | **3.49** | 4.89 |
| | `vello_gpu` | 26.1 | 3.21 | 1.86 | — | **5.06** | 5.37 |
| | `vello_cpu`, 1 thread | 15.3 | 3.10 | 1.43 | 1.86 | **6.37** | 6.53 |
| | `vello_cpu`, 8 threads | 14.6 | 4.21 | 0.60 | 1.84 | **6.65** | 7.00 |
| | Skia raster | 30.3 | — | 7.57 | 2.04 | **9.51** | 10.23 |
| Container, lavapipe | `vello` | 102.1 | 0.09 | 34.79 | — | **34.89** | 37.02 |
| | `vello_gpu` | 125.0 | 3.43 | 31.81 | — | **35.22** | 39.95 |
| Container, llvmpipe GL 4.5 | `vello` | 143.2 | 0.09 | 39.24 | — | **39.32** | 42.24 |
| | `vello_gpu` | 247.3 | 3.30 | 29.38 | — | **32.71** | 39.58 |
| Container, llvmpipe ES 3.0 | `vello_gpu` | 448.6 | 3.25 | 27.51 | — | **30.79** | 31.96 |

All times are in milliseconds.

The container rows are software GPUs running on the CPU. They rank the
candidates under emulation and say nothing about a real GPU.

**What this shows (stated).**
- On the M2 Pro's integrated graphics, every candidate is well inside a
  60 Hz interval. A weaker x86 integrated GPU was not measured (**unknown**,
  S-01).
- `vello` is fastest on the GPU, because its encode is almost free.
- `vello_gpu` and `vello_cpu` spend about 3.2 ms encoding on the CPU: building
  sparse strips is CPU work. Their GPU or raster work is small.
- Multithreading `vello_cpu` moves work out of rendering into encoding. On this
  scene it is no faster.

**What it does not show.** It does not show the phone, which §10 does.
- The sparse renderers' cost is CPU encoding, and a phone's CPU is several
  times slower than the M2's, so the M2 ranking may not transfer.
- The budget is S-04's, on the Pixel 6 Pro at `baseline`.

**Cold start (stated).**
- On first use, `vello` compiles its compute pipelines. On the Mac that took
  1381 ms the first time ever (seen once; the row was not kept) and about
  40 ms with the driver's cache. On llvmpipe it took 3.3 s.
- `vello_gpu`'s first frame on llvmpipe took 0.53–0.75 s.

## 5. Binary size (criterion 4)

The probes are stripped `size`-profile builds (release, thin LTO). Each one
draws a circle and one glyph run. `base` is wgpu clearing a texture. The GPU
candidates are measured over `base`, and the CPU candidates over an empty
program.

| Probe | macOS arm64 | iOS arm64 | Linux arm64 (container) | Linux x86_64 (CI) | Windows x86_64 (CI) |
|---|---|---|---|---|---|
| empty | 340,288 | 320,608 | 332,608 | 324,336 | 141,824 |
| base (wgpu) | 3,979,296 | 3,931,768 | 4,854,824 | 5,289,192 | 6,491,648 |
| `vello` | 6,039,088 (+2,059,792) | 5,959,088 (+2,027,320) | 7,017,528 (+2,162,704) | 7,605,536 (+2,316,344) | 8,711,168 (+2,219,520) |
| `vello_gpu` | 5,827,664 (+1,848,368) | 5,865,968 (+1,934,200) | 6,886,440 (+2,031,616) | 7,675,008 (+2,385,816) | 8,800,768 (+2,309,120) |
| `vello_cpu` | 1,611,744 (+1,271,456) | 1,582,280 (+1,261,672) | 1,643,344 (+1,310,736) | 2,213,520 (+1,889,184) | 1,916,416 (+1,774,592) |
| **`vello_gpu` + `vello_cpu`** | **6,264,368 (+2,285,072)** | **6,182,752 (+2,250,984)** | **7,214,120 (+2,359,296)** | **8,310,992 (+3,021,800)** | **9,409,024 (+2,917,376)** |
| Skia raster | 2,018,832 (+1,678,544) | 2,019,336 (+1,698,728) | 2,959,792 (+2,627,184) | 2,671,024 (+2,346,688) | 3,260,416 (+3,118,592) |

Sizes are in bytes.

On Apple and Linux arm64, the pair costs 0.3–0.45 MB more than `vello_gpu`
alone, because `vello_common` is shared. On x86_64 it costs 0.6 MB more. That
is probably `vello_cpu`'s SIMD paths for more than one instruction set, but it
was not examined (**unknown**). wgpu costs more than any renderer, about 3.6 MB on
Apple and 4.5 MB on Linux, but the compositor needs it anyway. Skia's figure
covers its raster backend only. Uploading its output would add wgpu.

## 6. Licences and releases (criterion 5)

- **`vello`, `vello_gpu` and `vello_cpu` 0.12.0 / 0.4.0.** Apache-2.0 OR MIT,
  permitted (Q-3). All three were released on 11 November 2026, on wgpu 30.
  `cargo deny` passed licences, bans and sources (**stated**). The only
  duplicate dependency came through `vello_hybrid` 0.2.0, which is still on
  wgpu 29 and is superseded (`dependencies.md`).
- **`skia-safe` 0.158.0.** MIT; Skia itself is BSD-3-Clause (permitted). It
  downloads a prebuilt binary or builds Skia from source. There is no binary
  for tvOS.
- **What the published `vello_gpu` lacks (reported, from source):**
  - Mask layers and pixmap images are `unimplemented!`. The spike gives images
    as wgpu textures instead. That is the better shape for Prismata anyway: the
    compositor owns textures, including the platform's video textures.
  - The flattening tolerance cannot be set (§3).

  If Meridian wants a tolerance setting, it is a change to `vello_common`
  upstream. Under Q-5, a fork is allowed only while that change is under
  upstream review.

## 7. Other findings

1. **All candidates blend in encoded sRGB (stated).** 50% white over black
   gives 128 in every candidate on every backend. The middle of a black-to-white
   gradient gives 128 (`vello`) or 129 (the others). This matches ADR 004, with
   no conversion needed.
2. **Images differ between `vello_gpu` and `vello_cpu` (stated).** In the smoke
   scene, the nearest-filtered image differs by up to 25 levels between the two.
   Their glyphs and paths agree. F-06's snapshot gate should compare images per
   path, not across paths.
3. **What `prismata-scene` (F-05) lacks, found by the adapter (stated):**
   - `TextRun` carries no variation coordinates. The spike made a `FontId` name
     a face *instance* (face plus coordinates). F-06 needs that, or a
     coordinates field, because core's Manrope is variable and defaults to
     ExtraLight.
   - `Scene` has no accessor for its root nodes. The spike kept its own list.
   - `items()` multiplies a group's opacity into each item. That is not a layer:
     overlapping children would show through each other. The spike's `walk`
     opens a real layer instead. F-06 should do the same.
4. **`vello_gpu` samples textures the caller owns (stated).** Images are bound
   at render time as `TextureId → TextureView`. No copy goes into the renderer.
   The compositor (02 §4.2) keeps ownership of its textures, including the
   platform's video textures, and the content renderer only samples them.

## 8. What this spike did not do

- **One real phone, and no television.** The Pixel ran OpenGL ES at 3.2, not forced
  to 3.0. Television hardware goes to beta testers.
- **No GPU backend for Skia.** Its GPU backends need `unsafe` handle interop
  with wgpu, which the library forbids.
- **No fifth candidate measured.** tiny-skia and femtovg were not measured.
  Neither is named by 01 §7.
- **Hinting was not tested.** Every candidate and the reference were unhinted.
  Design 08 says glyphs are "hinted or not as the system does for its own
  text". macOS does not hint; Windows usually does (**reported**). A hinted comparison would need a
  hinted reference, and whether these renderers can follow Windows' hinting is
  **unknown**: closed by F-06 or a follow-up spike.
- **Only the baseline sits on a device pixel.** The sheets round the baseline
  and keep x at subpixel positions, and every renderer was given the same
  positions. Design 08 asks for glyphs "positioned on device pixels". Whether
  that means x as well is a design question for F-06, not a renderer
  difference.

## 9. For Meridian

**Q-S05-1. The glyph rule.** Under the rule the ledger fixed before any output
was looked at, no candidate passes tests (a) and (b). The Vello family passes
(c) and (d), so there is no blur and no thinning. Its error is the fixed
0.25 px flattening tolerance, and against a 0.25 px reference it passes all
four. The options:

1. **Accept the published release.** Rule that tests (c) and (d) meet
   criterion 2 for this choice, with (a) and (b) recorded as a known
   deviation (the 0.25 px tolerance). The ledger's rule stays as written; the
   ruling closes the glyph half of the done-when.
2. **Ask upstream for a tolerance setting** in `vello_common`, then re-measure.
   Q-5 allows a fork only while the change is under upstream review.
3. **Both:** go ahead with 1 now and pursue 2 alongside.

My recommendation is **3**:
- The difference is a chord error of at most 0.25 px, with no change in weight
  or sharpness.
- The pair is otherwise the only candidate that meets criteria 1, 4 and 5 on
  every target.
- A setting upstream would let Prismata tighten the tolerance for small text,
  where the error matters most.

**Ruled, 3 December 2026.** Meridian's reply, verbatim: "Accept option 3".
Recorded in [`../requirements.md`](../requirements.md) ("Q-S05-1 ruling").
- **Known deviation.** For `vello_gpu` and `vello_cpu`, glyph tests (a) and (b)
  are not met: the mean difference is 6.5–10.5 levels against the rule's 6, and
  up to 8% of inked pixels differ by more than 32 levels against its 2%. The
  cause is the fixed 0.25 px flattening tolerance. Tests (c) and (d) are met
  and are what criterion 2 is judged on for this choice.
- **Upstream.** An issue asking for this setting was already open:
  [linebender/vello#2036](https://github.com/linebender/vello/issues/2036)
  (29 October 2026, by another user). A maintainer agreed to a `RenderSettings`
  parameter on 3 November; there was no pull request on 3 December. Prismata's
  measurements are drafted as a comment there
  ([`../upstream/vello-2036-comment.md`](../upstream/vello-2036-comment.md)),
  to be posted on Meridian's word. When a release carries the setting, S-05's
  rule is re-run with the tolerance Prismata chooses for text.

## 10. The Pixel 6 Pro

Android 17, a Mali-G78 with driver v1.r54p2.

| Renderer | Vulkan | OpenGL ES 3.2 |
|---|---|---|
| `vello_gpu` 0.4.0 as published | Crashes in the driver | Draws |
| `vello_gpu` with its shaders rewritten | Draws | Draws |
| `vello` | Loses the device | Compiler aborts |

**The crash.** The driver fails while it builds a pipeline, inside
`cmpbep_spirv_get_imagesampler_and_offset_from_image_addr`. Nine small shaders found the
cause. The driver crashes when a function calls `textureLoad` on a texture it was passed as
an argument. Loading from the same texture by its global name works, and so does passing a
texture or a sampler to a function that calls `textureSample`. `spikes/S-05/unargue.py`
rewrites `vello_gpu`'s shaders so that no texture is passed, and all four tests then run.

**The pictures are the same everywhere.** The rewritten renderer's Vulkan output and the
published one's OpenGL ES output are identical, byte for byte. For Latin and CJK they are
also identical to `vello_cpu`'s; for Arabic the scores differ by at most 0.01. The Latin range,
8.32 to 10.45, is the Mac's. The phone's own fonts were used for Arabic (Noto Naskh Arabic,
7.81 to 9.01) and CJK, so those two are compared only with each other. Tests (c) and (d) pass throughout.

**The reference scene**, 1920 × 1200, at 37 to 38 °C with the phone holding its clocks down:

| | Encoding | Drawing | Upload | Total |
|---|---|---|---|---|
| `vello_gpu`, OpenGL ES | 6.8 ms | 7.3 ms | | 14.5 ms |
| `vello_gpu` rewritten, Vulkan | 6.7 ms | 7.2 ms | | 13.8 ms |
| `vello_cpu` | 7.3 ms | 6.0 ms | | 13.3 ms |
| `vello_cpu`, uploaded to OpenGL ES | 7.2 ms | 6.1 ms | 12.9 ms | 26.1 ms |
| `vello_cpu`, seven threads | 6.7 ms | 5.3 ms | | 12.1 ms |

Its two Arabic labels were blank in these timings, for want of a font under the name asked
for. A whole new screen of content fits a 60 Hz frame by itself and not beside the
materials (S-04 §8), so F-06 keeps each stratum's content until it changes.

**What F-06 does with it.**
- On a Mali GPU it asks for OpenGL ES. It is also the faster path for the materials, and no
  dependency has to be patched. The S-02 view has only shown a picture through Vulkan, so
  F-06 proves the OpenGL ES surface first.
- The library's own shaders never call `textureLoad` on a texture passed as an argument, and
  a check says so.
- Which other Mali drivers crash is **unknown**. `open-issues.md` N-8 holds it.
