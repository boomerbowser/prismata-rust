# 02 · Materials and rendering

> **Revised against core 4.0.0 (21 December 2026).** The standard is the
> Sketch baseline (R-58); materials are drawn to the record's values, with the
> five overlays, glass brightness and the measured bend (B-4); blending is
> encoded sRGB (B-6); the register of each system records a native technique
> (B-9). Only what 4.0 made wrong was changed.
>
> **Corrected by S-04 the same day:** each pane blurs its own pixels (§3), an
> inner layer's sigma is half its blur (§4.3), and `lite` is not the main
> saving (§8). Evidence: [`../spikes/S-04-materials.md`](../spikes/S-04-materials.md).

Requirement 4 asks the library to take full advantage of native capability for
Prismata's materials. This file says what a native GPU can do that a browser
cannot, how the renderer is built to do it, and where the limits are.

The Sketch baseline in core's `baseline/` and its record are the acceptance
standard throughout (R-58). "Better optics" never means a different look: it
means the same look reached with fewer approximations, and each one is compared
with the baseline's pictures before it ships (09 §5). The one sanctioned difference is a **native flair**: Meridian ruled
on 2 December 2026 that a platform's own materials are used to enhance
Prismata's, within the limit of §11, and that Prismata's own rendering of every
material stays available on every device.

## 1. What native gives that the web withholds

| On the web today | In Prismata Rust | Source of the limit |
|---|---|---|
| A shader cannot sample the page behind it, so refraction is faked as a lighting response | The compositor owns the frame, so a surface samples the real pixels beneath it and refracts them | `shaders/manifest.json`, "compositing" note |
| Resin and Frost bend what is behind them only in Chromium, through an SVG displacement filter; Safari and Firefox keep blur and colour | The bend is built from `fidelity.baseline.bend` in the compositor and runs on every GPU the fidelity rules admit, on every tier but `lite` | `surface-recipes.json`, `fidelity.baseline`; handoff `02-mechanisms.md` §1 |
| Each `backdrop-filter` is its own blur; nested ones multiply cost, and a blur inside a blurred overlay samples only the overlay (R-37) | Each pane blurs a reduced copy of its own pixels once, and panes that do not touch blur in one go; a surface above an overlay samples the scene the overlay produced | 02 §3 |
| Haze and Stone feather by blurring a pseudo-element | The feather is evaluated analytically from the shape; no blur pass, exact at any scale factor | 02 §4.3 |
| On the `full` tier the specular highlight follows the pointer; the baseline draws none (B-4) | On `full`, it follows the pointer on a desktop, the direction of travel on a television, and the device's attitude on a handset, which the manifest names as the reference | `opticalModel.specular`; `fidelity.full` |
| Plastic uses "a preselected product color impression" and cannot see the wallpaper | Plastic may take the wallpaper's influence through the operating system (§7.1) | `materials.md`, "Plastic" |
| The window's active state comes from an explicit switch | It comes from the window (§7.3) | `materials.md`, "Plastic" |
| A surface that is doing nothing still costs a composited layer | A frame at rest is not drawn at all (§8) | CONTRACT §8 |
| 60 Hz assumptions | Springs are evaluated at the display's own rate, up to 120 Hz | 03 §2 |

## 2. The contract, restated for this renderer

From CONTRACT §2, unchanged: the order Plastic → Frost → Resin; visibly
distinct behaviour; contextual colour; optical rims; elevation; feathered Haze
and Stone paint; crisp foregrounds. Text, icons, targets and focus rings are
never blurred. Resin never contains Resin. Haze and Stone never sit on Plastic,
and on Frost only inside a frame: Resin if the element is interactive, Frost if
it is static (`surfaces.json` `stacking`). Every value comes from the record's
tokens, generated. `surface-recipes.json` is the web's register entry, read
through the adapter (B-13) for each surface's structure, never for a value.

All four fallbacks are honoured, selected in this order:

1. `forcedColors`, when the platform reports a contrast theme (04 §4.1);
2. `opaque`, when the product's `effects` setting says so;
3. `reducedTransparency`, when the platform reports it;
4. `noBackdropFilter`, when the renderer runs without backdrop sampling (the
   software path, an unreadable island edge, or a GPU the fidelity rules
   exclude).

The `variants.atmosphere` and `variants.fidelity` branches apply over the base
recipe as the contract describes. Accessibility settings resolve every tier to
baseline.

## 3. The frame graph: strata

A `Scene` is not a flat list. It is a stack of **strata**, and a material that
diffuses is the boundary between two of them. Strata follow the z-order of the
diffusing surfaces actually on screen, whatever their material. The usual
stack is the one below.

```
stratum 0   Plastic ground and everything painted directly on it
   ▼  each Frost pane blurs its own part of stratum 0
stratum 1   Frost panels sample it; then their Haze wells, text, content
   ▼  each Resin pane blurs its own part of strata 0–1
stratum 2   Resin controls and docks sample it; then Haze and Stone, labels
   ▼  the overlay blurs strata 0–2   (only while a modal is open)
stratum 3   the overlay samples it; then the dialog and its content
```

**The blur is the pane's own.** The baseline's glass reads only the pixels
beneath its pane and repeats the pane's edge outward. When a stratum is
complete, each pane of the next one takes its own part of the picture, reduced
until its blur token is 6 to 12 pixels wide, and blurs that across and down.
One blurred picture shared by a stratum, which this section first proposed, is
up to 8 levels of 255 off beside a pane's edge (S-04 §3). The cost grows with the
panes' area, and the reduction keeps it small: 0.8 to 2.4 ms a frame on an
M2 Pro.

**Then, per surface**, in one fragment pass over the surface's rounded shape:

1. sample the pane's blurred picture, bent at the rim by the measured field (§6), with rim
   dispersion on the `full` tier;
2. apply `saturation`, and for Resin and Frost the glass brightness
   (`--pr-glass-brightness`, per mode);
3. composite `fill` over it;
4. add Frost's grain from a fixed blue-noise tile anchored to the surface, at
   the recipe's grain opacity, so it does not shimmer when the surface moves;
5. draw each entry of `layers` (the Resin sheen, the chromatic paint under
   Haze);
6. draw the `rim` and the inset highlights of the surface's shadow token.

Content of the next stratum is then rasterised on top, crisp.

**The rule becomes structure.** A Resin surface opens stratum 2. A Resin
control placed inside it does not open another stratum: the tree gives it the
nested recipe, with no backdrop sample, exactly as the stylesheet drops the
inner `backdrop-filter`. "Resin never contains Resin" cannot be violated by a
component, because there is no API that opens a stratum inside the same one.

**Floating surfaces are Frost above Resin.** Core's catalogue puts menus,
popovers, toasts and tooltips on Frost, and 4.0's motion recipes agree (the
correction of handoff `05-sequence.md` §3, item 7). They open over Resin
controls: a menu over a toolbar, a toast over the dock. Such a surface opens the next stratum above
whatever it covers and samples all of it, the Resin included. The order
Plastic → Frost → Resin describes the resting scene, not a limit on what may
sit above what.

**Strata are bounded** at three diffusing levels. What a further one (a popover
above a dialog above a panel) samples is F-06's to settle: with no shared picture
to reuse, it blurs its own part like any other pane. S-04 did not draw that case.

**The overlays.** A dialog arrives over one of five overlays, Glimmer by
default (R-17 to R-20; Mirage is the family's name, R-61): Glimmer is a Resin
fill over half of the dim, Reverie Frost with its grain, Oasis Haze, Aura
Stone and Sky the Plastic atmosphere. `state::overlay_for` picks it: an
unknown choice is Glimmer, and a Frost panel never sits on Reverie (R-21). A
surface above an overlay samples strata 0–3 as composited. S-04 compared that
with the baseline's overlay boards, and the dialog is within 1.5 levels on all five; `export-needs.md` Q-4 carries what core
has not settled.

## 4. Who draws what

### 4.1 Content: a maintained 2D renderer

Paths, glyphs, images and gradients are delegated to a maintained renderer
behind one trait, `ContentRasterizer`. Spike S-05 chooses between the
candidates of 01 §7 on five measurements, on real devices:

| Criterion | Why it decides |
|---|---|
| Runs on every backend in the device matrix, including OpenGL ES 3 class television hardware | A compute-shader renderer excludes those devices |
| Glyph quality at 100%, 125%, 150%, 175% and 200%, in Latin, Arabic and CJK | The guide's "no blurred text" |
| Frame time for the reference scene on integrated graphics and a low-end phone | The budget of §8 |
| Binary size added to a release build | Phones and televisions |
| Licence, and whether a published release (not a branch) has what is needed | Q-3, Q-5 |

### 4.2 Materials: Prismata's compositor

The compositor is the part of the renderer the library writes. It owns the
strata, the panes' blurs, the surface pass above, shadows, the focus ring, the
scroll edge fade and the optical layer. It is a few WGSL programs and the
orchestration between them, and it is the only place a material is implemented
(R-28).

### 4.3 Shapes without blur passes

Three recipe features are evaluated analytically from a signed distance to the
surface's rounded rectangle, in the surface pass, with no extra render target:

- **The Haze and Stone feather.** Coverage falls off across
  `--pr-haze-feather` or `--pr-stone-feather` from the layer's edge, inset by
  `haze.inset`. Haze is feathered together with its shadow, after the shadow is
  cut out from under it, so the two coverages are taken jointly (S-04 §4). Text
  above is drawn afterwards and is untouched.
- **Shadows.** The elevation levels are data (`elevation` in the token file,
  DTCG type `shadow`): `content`, `panel`, `float`, `raised` and `dipped`,
  each a list of layers per mode. Each layer is a rounded-rectangle Gaussian
  in closed form; the elevation setting scales the outer layers, an inner
  layer is an edge line and stays. A layer's sigma is half its published blur,
  inner and outer alike (S-04 §4; Prismata SwiftUI's S-05). Sketch's 0.435 is the
  builder's own conversion and is not applied here. A control's states
  draw the shadows `stateTokens` resolves from the record's recipes. Alpha is
  the authored alpha, never more.
- **The scroll edge fade.** A mask over `--pr-scroll-fade` on the scrolling
  axis, on the element that scrolls, as CONTRACT §9 requires.

These are exact at any scale factor, which a blurred bitmap is not.

### 4.4 The focus ring

A 2px core at 3px offset inside the four-layer halo, from `--pr-focus-core` and
`--pr-focus-ring`, drawn by the compositor above everything in its stratum. It
appears only when focus arrived by keyboard, remote, switch access or program,
never from a pointer or a touch (04 §3.3). It is never animated, delayed,
clipped by a scroll fade or drawn by the operating system.

## 5. Colour

- **Blending is in encoded sRGB.** Ruled for every platform (B-6, 4 December
  2026; `export-needs.md` Q-1): the baseline is drawn that way, and a
  renderer that blends in linear light produces visibly lighter translucent
  fills.
- **Tokens are sRGB.** On a wide-gamut display they are shown as the sRGB
  colours they are, not stretched to the panel's primaries.
- **`u_tint` is linear sRGB**, as the manifest declares.
- **Dark mode and the eight palettes** are data. Nothing in the renderer knows
  a palette's name. Dark mode is drawn for itself in the baseline, and is
  compared with its own boards, never derived from light.
- **Colour atmosphere** below 100 drains the light and shade roles in OKLab
  (R-52, R-54), as `resolve()` does; the renderer reads the drained values.
- **High dynamic range** is not used. A brighter-than-white specular on an HDR
  panel would be a new appearance. The baseline draws no specular (B-4);
  `export-needs.md` Q-3 keeps the question for the `full` tier.

## 6. Fidelity tiers

`resolve_fidelity(requested, rules, signals)` is the port of
`resolveFidelity`, with native signals in place of browser ones (O-5): the GPU's
adapter name and type, whether it is a software adapter, memory, cores, the
device class, the platform's power-saving mode and its thermal state. Rules are
core's shape, first match wins.

| Tier | What this renderer does |
|---|---|
| `baseline` | §3 as written, the bend included |
| `lite` | No blur and no bend. Frost and free-standing Resin paint a frozen copy of Plastic's atmosphere under their fill, positioned from the four `--pr-lite-*` measurements, which layout supplies when it changes and never per frame. Controls drop their sample. Glimmer and Reverie take their accessible paints (`--pr-overlay-<name>-accessible`). Shaders do not run |
| `full` | Baseline, plus rim dispersion on the bend and the specular highlight on Resin surfaces and controls |

**The bend** is built from `fidelity.baseline.bend`, fitted to the Glass
effect the baseline is drawn with (Resin distortion and depth 0.3, Frost 0.5;
handoff `02-mechanisms.md` §1). The backdrop sample is displaced toward the
shape's centre by `strength * (1 - depth / band)^falloff`, depth read from a
blurred copy of the shape so corners pull more, and zero past the band. Each
material lists its parameters by short side, and a surface interpolates
between the rows around its own. On `full` the three channels are separated
by the record's dispersion scales. The interior keeps the material's blur.
Because the compositor samples the true backdrop, this is refraction, not an
imitation of it.

**The specular highlight**, on the `full` tier only, sits on the rim in light mode and on the reading pad
in dark, as on the web. Its direction comes from the pointer, from the focus
move on a television, or from the device's attitude on a handset (04 §4.3). It
is drawn only while an interaction or a motion is in flight on that surface and
decays with the recipe that started it. A handset lying still shows no moving
light, and a handset tilted while nothing is touched shows none either: that
would be motion at rest (CONTRACT §8). Whether an attitude-tracked highlight
may ever persist is a question for core (`export-needs.md` Q-2).

Automatic downgrades happen at a boundary, never mid-interaction: when the
platform reports power saving or a serious thermal state, the next frame at rest
resolves to `lite`.

## 7. Where the system's own compositor is used

S-5 in the supersession register. Three uses, each off unless the product turns
it on, and each with a capture review. A native material standing in for a
whole Prismata material is the separate case of §11.

### 7.1 Wallpaper influence under Plastic

Core's `materials.md` says the browser cannot reach the wallpaper, and that
"native implementations should use supported OS facilities for wallpaper
influence". `PlasticGround::Contextual` does that:

| System | Facility | Use |
|---|---|---|
| Windows 11 | The system's window backdrop | The window's backing, under Plastic's own atmosphere |
| macOS | A behind-window visual-effect view in a window-background role | The same |
| Android 12 and later | The wallpaper's extracted colours | A tint input to the atmosphere's seed, bounded by the atmosphere range |
| iOS, iPadOS, tvOS, Linux, Windows 10 | None suitable | `PlasticGround::Authored`, the baseline's atmosphere |

Plastic stays opaque and the wallpaper's shapes never show through, which is the
property `materials.md` insists on. The influence is bounded by the atmosphere
control's range. The default is `Authored`, because the baseline draws the
authored atmosphere.

### 7.2 Diffusion for a surface that leaves the window

On a desktop a menu, a tooltip or a popover near the window's edge is expected
to extend beyond it, in its own small window. Prismata cannot read the pixels
of other applications, and must not ("do not sample the desktop, capture other
windows": `materials.md`). For such a surface only:

- the operating system's compositor supplies the **diffusion** behind it, where
  a supported API exists: the system's window backdrop on Windows 11, a behind-window
  effect view on macOS, and the `ext-background-effect-v1` protocol on Wayland
  compositors that implement it (KDE Plasma and GNOME: **reported**, 2 December
  search; S-04 confirms on the matrix);
- the recipe's `fill`, `rim`, `shadow`, grain and content are still Prismata's;
- where the compositor offers nothing, the surface takes `noBackdropFilter`, or
  the product keeps overlays inside the window (`Overlays::InWindow`, the
  default).

This is the one place a compositor's blur stands under a Prismata surface. Its
radius and saturation are the system's, not the recipe's, so it is a recorded
platform compromise in CONTRACT §5's sense, captured on each system and
reviewed.

### 7.3 Window activation

When the window loses activation, Plastic takes `--pr-plastic-inactive` and
drops its contextual gradients, as `.pr-plastic[data-window-active="false"]`
does. The host supplies the state from the window system. On a phone or a
television the window is always active.

## 8. Performance and power

Budgets are measured, not assumed. S-04 sets the numbers on the device matrix;
this is their shape.

| Budget | Rule |
|---|---|
| Frame time | Within the display's interval on the matrix's older device at `baseline`; if it is not, that device's rule is `lite` |
| At rest | Zero frames, zero GPU work, the display link stopped |
| Blurs | One set of textures reused from pane to pane; a pane is blurred again only when what is beneath it changed |
| Shadows | An outer shadow is drawn once and reused while its shape stands, wherever the plate goes: it is more than half the cost of a list of Resin cards (S-04 §5) |
| Scrolling under Frost | Panes above the stratum that scrolled are blurred again; strata above it are recomposited, not re-rasterised |
| Memory | Pyramids, the glyph atlas and decoded images are caches with a ceiling, emptied on the platform's memory warning |
| Text entry | No optical effect on a field being typed into |

**Never flat by stealth.** CONTRACT §5 forbids solving a performance problem by
silently substituting flat styling. The order of retreat is fixed: drop the
optical layer, then `full` to `baseline`, then `baseline` to `lite` on
supporting surfaces first, keeping palette, silhouette, contour, readable text
and depth. `lite` drops the blur, which S-04 found to be the smaller part of a
frame on a real GPU, so the shadow cache comes before any retreat. Each step is a fidelity rule a reviewer can read, and the catalogue
application shows which rule a device matched.

## 9. The software path

`prismata-render` with the feature `software` draws with no GPU: content through
a CPU rasteriser, materials through their `noBackdropFilter` branch, shadows and
feathers by the same closed forms. It is used:

- when no adapter can be created, or the device is lost and cannot be restored
  (09 §3);
- where the adapter is only imitated by the processor, as in a virtual machine or a
  remote desktop session: the library does that work many times sooner.

It is a complete Prismata, in the sense CONTRACT §2 gives the fallbacks:
geometry and hierarchy are kept.

## 10. The optical layer

The four shaders of `shaders/manifest.json` are ported to WGSL, with uniforms in
one buffer in the manifest's declared order, `u_radius` included. Every rule of
CONTRACT §7 holds, and the renderer makes three of them structural:

- **During a motion only.** A shader is attached by the motion engine's
  `optical` channel (03 §3) and detached when the recipe settles. There is no
  call that attaches one to a surface at rest.
- **Never above content.** The optical pass runs inside the surface pass,
  before the next stratum's content is rasterised.
- **Never a new colour.** The only colour input is `u_tint`, filled from the
  resolved palette.

The layer is off under reduced motion, reduced transparency, forced colours,
`lite`, the software path, and motion tiers below `expressive`. The rest frame
with the layer compiled in is compared, pixel for pixel, with one drawn with no
shader, on each backend (old plan, H-04).

Since 4.0 the bend (§6) displaces the true backdrop at rest, so the optical
layer's `resin-refraction` stays what the manifest says: a lighting response
during a motion. It is not a second refraction.

## 11. Native materials (ruled 2 December 2026)

Meridian's ruling, in short (`requirements.md`, "Native materials"): a
platform's own materials are used to give Prismata's a native flair. One that
falls too far outside Prismata's material specification is adjusted until it
fits, or replaced by Prismata's own material. Prismata Rust can render every
material itself on every device, as the fallback or as the intention. Since
4.0 a native technique is recorded in the system's register,
`platforms/<os>.json` (B-9), with its evidence and the system version it was
reviewed for; P-3 proposes Rust's, and an entry marked `proposed` is not
built on as settled.

### 11.1 The two paths

Every material surface has a **source**, resolved per surface when its scope
is created and when a signal changes, like the fidelity tier (§6):

| Source | Diffusion and lighting from | Fill, rim, shadow, grain, Haze and Stone paint, specular, content | Used when |
|---|---|---|---|
| `Prismata` | Prismata's compositor (§3–§4) | Prismata | Always available. The fallback for every case below, and the product's choice wherever it wants the baseline's look exactly |
| `Native` | The platform's material, through the platform backend (04 §4.8) | Prismata, drawn over the native layer, plus whatever adjustment §11.4 applies | The system's register records a ruled technique for this material and major system version (§11.3), and no fallback condition holds |

**What S-14 found (23 December 2026).** Over what the library draws, no system
material fits on iOS, iPadOS, tvOS or macOS, at any adjustment, so none is proposed
there. Over content the application cannot read (a web page, a map, video, another
toolkit's view), the system's thin blur under Prismata's whole paint is proposed for
Frost and Resin. It is what Meridian ruled for Prismata SwiftUI. Windows waits for a
tester.

`MaterialSource::Auto`, the default, takes `Native` where a reviewed mapping
exists and `Prismata` everywhere else. A product may pin either path, per
theme scope or per material. The Prismata path is never compiled out:
`verify-materials` draws every material through it on every system, so the
fallback cannot rot unseen.

### 11.2 The candidate mappings

These were the candidates. The columns for Apple's systems are answered: see
[S-14](../spikes/S-14-native-materials.md). None was assumed to fit. Each was a candidate for spike S-14 to measure
and for Meridian's designers to review. The vendors' API names are given in
S-14's evidence and in code only, never as a description of Prismata's
materials (ruling N-1, 21 December 2026); they are confirmed by S-09 and S-14.

| Prismata material | Apple (iOS, iPadOS, tvOS 26 and later; macOS 26 and later) | macOS before 26 | Windows 11 | Android | Linux |
|---|---|---|---|---|---|
| Plastic | The window's own background material, under Plastic's atmosphere (already §7.1) | A behind-window visual-effect view (§7.1) | The system's window backdrop (§7.1) | Dynamic colour as a tint input (§7.1) | None |
| Frost | The system's glass material, regular variant, tinted towards the recipe's fill | A visual-effect view in a menu or popover role | The system's translucent in-window material | None: Prismata's own (the platform blurs nothing for an app's own views) | A compositor blur behind a surface that leaves the window (§7.2), otherwise none |
| Resin | The system's glass material, interactive, tinted; its own bend at the rim stands in for Resin's | None | None | None | None |
| Haze, Stone | None: feathered paint has no native counterpart | None | None | None | None |
| The overlays | None: an overlay is Prismata's | None | None | None | None |

Where the table says "None", the material is always Prismata's.

### 11.3 What "too far" means

A native mapping is judged against CONTRACT §2's qualities and the surface's
recipe, in two stages.

**Automatic, from values core already publishes.** Each runs in
`verify-materials`, and a mapping that fails one is not used on that system:

- **Foreground clarity:** text in the material clears core's text floor, and
  an outline core's non-text floor, measured over a black and a white backdrop
  (the check `palette.js` already makes for Haze);
- **Order:** Plastic, Frost and Resin stay visibly distinct, each
  distinguishable from the next by the measure the capture review uses;
- **Fallbacks honoured:** under reduced transparency, forced colours and
  `opaque`, the surface shows the recipe's branch, whatever the native
  material would have done.

**A designer's capture review**, for what has no published number yet:
diffusion, colour transmission, perimeter definition, elevation and tint.
Each mapping is captured beside the Prismata path and the baseline's pictures,
in both modes and at least two palettes, and Meridian's designers mark it
**fits**, **fits when adjusted** (naming the adjustment of §11.4), or **too
far**. The record names the system and its major version, and goes into the
system's register through P-3. The tolerances per quality that turn this
review into a gate are proposed first for native systems, from measurement
(U-7; plan §13.3, ruling 3); the web's are not used, and none is typed in
meanwhile.

**Per major version of the system.** A mapping is reviewed for, say, iOS 27.
A newer major version uses the Prismata path until its own review passes, so
a vendor's restyle can never change Prismata's look unannounced.

### 11.4 Adjusting a native material

Before a mapping is replaced, these adjustments are tried, in this order:

1. **The native API's own parameters**: a glass tint and its variant, a
   translucent material's tint colour, tint opacity and luminosity opacity, a
   visual-effect view's material and blending mode. They are set from the recipe's resolved
   tokens, never typed in.
2. **Prismata's layers over the native one**: the recipe's `fill` at its own
   alpha, the rim, the elevation shadow, grain, the Haze content fill and the
   specular, which the Prismata path draws anyway.
3. **Narrowing its use**: a mapping that fits for menus but not for sheets is
   used for menus only.

If none of these brings it inside, the material takes the Prismata path on
that system, and the record says why.

### 11.5 How a native material is composited

A native material is a layer of the platform's own compositor, not a texture
the renderer can draw. A surface on the `Native` path therefore splits the
frame: the strata beneath it go to one GPU layer, the native material sits in
the platform's layer tree above that, and the surface's own content and the
strata above go to a second GPU layer. Each needs:

- the native layer's geometry, corner radius and transform updated in the same
  frame as the GPU layers, through the platform's transaction mechanism, so a
  moving sheet and its glass never separate. On Apple's systems the upper layer is
  presented inside the pane's transaction: 0 of 270 moving frames came apart, against
  39 of 185 without it (S-14 §5);
- a limit on how many native surfaces one window holds. Past it, the newest
  take the Prismata path, as the motion budgets do (03 §4.1);
- Resin never containing Resin, and text, icons, targets and focus rings never
  under a blur, enforced on both paths.

`prismata-embed` hosts (a Prismata view inside a SwiftUI or AppKit
application) reach the same layer tree. Tier 2 islands (a texture inside
another renderer) have no platform layer to add, so they always take the
Prismata path.

### 11.6 What is checked

- Every material on the Prismata path, on every system, at every tier of
  plan §12: the guarantee of the ruling.
- Every reviewed native mapping against the automatic checks of §11.3, on
  each system and major version it is reviewed for.
- A native surface and its content stay aligned through every motion recipe
  that moves a material surface (sheets, drawers, menus, the dock).
- Switching `MaterialSource` at run time changes nothing but the material's
  rendering: no layout, focus or state changes.
