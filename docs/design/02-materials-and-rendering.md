# 02 · Materials and rendering

Requirement 4 asks the library to take full advantage of native capability for
Prismata's materials. This file says what a native GPU can do that a browser
cannot, how the renderer is built to do it, and where the limits are.

The approved baseline in `prismata-preview`
(`website/reference/approved-crystal/`) is the acceptance standard throughout.
"Better optics" never means a different look: it means the same look reached
with fewer approximations, and each one is compared with the baseline on a
device before it ships.

## 1. What native gives that the web withholds

| On the web today | In Prismata Rust | Source of the limit |
|---|---|---|
| A shader cannot sample the page behind it, so refraction is faked as a lighting response | The compositor owns the frame, so a surface samples the real pixels beneath it and refracts them | `shaders/manifest.json`, "compositing" note |
| The `full` edge lens runs in Chromium only; Safari and Firefox keep baseline | The lens is built from `fidelity.full.lens` in WGSL and runs on every GPU the fidelity rules admit | `surface-recipes.json`, `fidelity.full` |
| Each `backdrop-filter` is its own blur; nested ones multiply cost, and a blur inside a blurred overlay samples only the overlay (R-37) | One blurred pyramid per stratum, shared by every surface in it; a surface above Mirage samples the scene Mirage produced | 02 §3 |
| Haze and Stone feather by blurring a pseudo-element | The feather is evaluated analytically from the shape; no blur pass, exact at any scale factor | 02 §4.3 |
| The specular highlight follows the pointer | It follows the pointer on a desktop, the direction of travel on a television, and the device's attitude on a handset, which the manifest names as the reference | `opticalModel.specular` |
| Plastic uses "a preselected product color impression" and cannot see the wallpaper | Plastic may take the wallpaper's influence through the operating system (§7.1) | `materials.md`, "Plastic" |
| The window's active state comes from an explicit switch | It comes from the window (§7.3) | `materials.md`, "Plastic" |
| A surface that is doing nothing still costs a composited layer | A frame at rest is not drawn at all (§8) | CONTRACT §8 |
| 60 Hz assumptions | Springs are evaluated at the display's own rate, up to 120 Hz | 03 §2 |

## 2. The contract, restated for this renderer

From CONTRACT §2, unchanged: the order Plastic → Frost → Resin; visibly
distinct behaviour; contextual colour; optical rims; elevation; feathered Haze
and Stone paint; crisp foregrounds. Text, icons, targets and focus rings are
never blurred. Resin never contains Resin. Every recipe field comes from
`surface-recipes.json`; every token from the generated export.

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
   ▼  one blurred pyramid of stratum 0
stratum 1   Frost panels sample it; then their Haze wells, text, content
   ▼  one blurred pyramid of strata 0–1
stratum 2   Resin controls and docks sample it; then Haze and Stone, labels
   ▼  one blurred pyramid of strata 0–2   (only while a modal is open)
stratum 3   Mirage samples it; then the dialog's Haze surface and its content
```

**The pyramid.** When a stratum is complete, the renderer downsamples its colour
target into a short mip chain with a dual-filter kernel. A surface samples the
mip level whose footprint matches its blur token, interpolating between two
levels, so Frost (`--pr-frost-blur`), Resin (`--pr-resin-blur`) and Mirage
(`--pr-mirage-blur`) all read the same chain at different depths. The cost is
one chain per stratum per frame that changes, whatever the number of surfaces.
The web pays per element.

**Then, per surface**, in one fragment pass over the surface's rounded shape:

1. sample the pyramid (lensed at the rim on the `full` tier, §6);
2. apply `saturation`, and for Mirage the `brightness` in `extras`;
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

**Overlays are Frost above Resin.** Core's catalogue puts menus, popovers,
toasts and tooltips on Frost, and they open over Resin controls: a menu over a
toolbar, a toast over the dock. Such an overlay opens the next stratum above
whatever it covers and samples all of it, the Resin included. The order
Plastic → Frost → Resin describes the resting scene, not a limit on what may
sit above what.

**Strata are bounded.** The frame budget allows three pyramids. A further
diffusing level (a popover above a dialog above a panel) reuses the pyramid
beneath it. Spike S-04 photographs both cases against the web.

**R-37.** On the web a blur inside a blurred overlay sampled only the overlay.
Here a surface above Mirage samples strata 0–3 as composited, which is what the
optics imply. S-04 compares both readings with the baseline and the React fix
(`MirageWash`), and the one that matches is kept.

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
strata, the pyramids, the surface pass above, shadows, the focus ring, the
scroll edge fade and the optical layer. It is a few WGSL programs and the
orchestration between them, and it is the only place a material is implemented
(R-28).

### 4.3 Shapes without blur passes

Three recipe features are evaluated analytically from a signed distance to the
surface's rounded rectangle, in the surface pass, with no extra render target:

- **The Haze and Stone feather.** Coverage falls off across
  `--pr-haze-feather` or `--pr-stone-feather` from the layer's edge, inset by
  `haze.inset`. Text above is drawn afterwards and is untouched.
- **Shadows.** Each layer of `--pr-shadow-content`, `-panel` and `-float` is
  a rounded-rectangle Gaussian in closed form, with the resolver's elevation
  scaling and companion tint. Alpha is the authored alpha, never more.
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

- **Parity blending is the default.** Browsers composite alpha and run
  `backdrop-filter` in gamma-encoded sRGB. A renderer that blends in linear
  light produces visibly lighter translucent fills, which is not the approved
  baseline. The compositor therefore blends in encoded sRGB by default (ADR
  004). S-04 captures both and Meridian sees the difference before it is
  frozen.
- **Tokens are sRGB.** On a wide-gamut display they are shown as the sRGB
  colours they are, not stretched to the panel's primaries.
- **`u_tint` is linear sRGB**, as the manifest declares.
- **Dark mode and the six palettes** are data. Nothing in the renderer knows a
  palette's name.
- **High dynamic range** is not used. A brighter-than-white specular on an HDR
  panel would be a new appearance; it is listed as a question for core
  (`export-needs.md` Q-3), not built.

## 6. Fidelity tiers

`resolve_fidelity(requested, rules, signals)` is the port of
`resolveFidelity`, with native signals in place of browser ones (O-5): the GPU's
adapter name and type, whether it is a software adapter, memory, cores, the
device class, the platform's power-saving mode and its thermal state. Rules are
core's shape, first match wins.

| Tier | What this renderer does |
|---|---|
| `baseline` | §3 as written |
| `lite` | No pyramids. Frost and free-standing Resin paint a frozen copy of Plastic's atmosphere under their fill, positioned from the four `--pr-lite-*` measurements, which layout supplies when it changes and never per frame. Controls drop their sample. Mirage takes `--pr-mirage-fallback-fill`. Shaders do not run |
| `full` | Baseline, plus the edge lens and the specular highlight on Resin surfaces and controls |

**The lens** is built from `fidelity.full.lens`: within the band (`band.fraction`
of the short side, clamped to `band.min` and `band.max`) the backdrop sample is
displaced along the shape's normal by `displacement` with the stated `falloff`,
the three channels separated by `dispersion`, and the rim brightened by
`rimExponent` and `rimSoftness`. The interior keeps `--pr-resin-blur`. Because
the compositor samples the true backdrop, this is refraction, not an imitation
of it.

**The specular highlight** sits on the rim in light mode and on the reading pad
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
it on, each with a capture review, and none replacing a Prismata material.

### 7.1 Wallpaper influence under Plastic

`materials.md` says Plastic adapts Mica, that the browser cannot reach the
wallpaper, and that "native implementations should use supported OS facilities
for wallpaper influence". `PlasticGround::Contextual` does that:

| System | Facility | Use |
|---|---|---|
| Windows 11 | The system backdrop for a window (Mica) | The window's backing, under Plastic's own atmosphere |
| macOS | A behind-window visual-effect view in a window-background role | The same |
| Android 12 and later | The wallpaper's extracted colours | A tint input to the atmosphere's seed, bounded by the atmosphere range |
| iOS, iPadOS, tvOS, Linux, Windows 10 | None suitable | `PlasticGround::Authored`, the approved atmosphere |

Plastic stays opaque and the wallpaper's shapes never show through, which is the
property `materials.md` insists on. The influence is bounded by the atmosphere
control's range. The default is `Authored`, because the approved baseline shows
the authored atmosphere.

### 7.2 Diffusion for a surface that leaves the window

On a desktop a menu, a tooltip or a popover near the window's edge is expected
to extend beyond it, in its own small window. Prismata cannot read the pixels
of other applications, and must not ("do not sample the desktop, capture other
windows": `materials.md`). For such a surface only:

- the operating system's compositor supplies the **diffusion** behind it, where
  a supported API exists: the system backdrop on Windows 11, a behind-window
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
| Pyramids | At most three per frame, rebuilt only over damaged regions |
| Scrolling under Frost | The pyramid of the stratum that scrolled is rebuilt; strata above it are recomposited, not re-rasterised |
| Memory | Pyramids, the glyph atlas and decoded images are caches with a ceiling, emptied on the platform's memory warning |
| Text entry | No optical effect on a field being typed into |

**Never flat by stealth.** CONTRACT §5 forbids solving a performance problem by
silently substituting flat styling. The order of retreat is fixed: drop the
optical layer, then `full` to `baseline`, then `baseline` to `lite` on
supporting surfaces first, keeping palette, silhouette, contour, readable text
and depth. Each step is a fidelity rule a reviewer can read, and the catalogue
application shows which rule a device matched.

## 9. The software path

`prismata-render` with the feature `software` draws with no GPU: content through
a CPU rasteriser, materials through their `noBackdropFilter` branch, shadows and
feathers by the same closed forms. It is used:

- when no adapter can be created, or the device is lost and cannot be restored
  (09 §3);
- under remote desktop sessions that expose no GPU;
- for golden-image tests, because it is deterministic across machines.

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

On this renderer `resin-refraction` can displace the true backdrop instead of
lighting a computed normal. That would be a different implementation of the
same uniform contract. It is kept behind a flag until S-04 shows it beside the
web's, and the one that matches the approved appearance ships.
