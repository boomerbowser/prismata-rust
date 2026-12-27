# S-14 · Native materials

**Entry:** `handoff-entries.md` S-14. **Run:** 23 December 2026. **Core read:** 5.8.0.
**Spike code** (throwaway): [`spikes/S-14/` at commit `0cbdcd5`](https://github.com/boomerbowser/prismata-rust/tree/0cbdcd5/spikes/S-14/). Its scene and
Prismata's paint are Prismata SwiftUI's glass spike, read from that repository at `f0bdb79`.

Vendors' names are used here because this is the evidence (ruling N-1). They describe
nothing of Prismata's.

## Verdict

**Over what the library draws, no system material fits, and no adjustment brings one
inside.** Frost and Resin stay Prismata's own on every system tested. **Over content the
application cannot read** (a web page, a map, video, another toolkit's view), the system's
thin blur under Prismata's whole paint is the nearest there is, and it keeps text on
Frost readable. That is what Meridian ruled for Prismata SwiftUI on 21 December (its D-4).

| Material | iOS, iPadOS, tvOS 27 and macOS 27 | Proposed technique for P-3 |
|---|---|---|
| Frost | Prismata's own over the library's drawing. Over content it cannot read, the thin material, then all of Prismata's paint | `prismata`, with `native-adjusted` over such content |
| Resin | The same | The same. In dark, words on it there need a Haze or a label fill under them (§4) |
| Plastic | Prismata's own. It is opaque in the baseline, and a window backdrop shows the desktop through it, so what it looks like is the wallpaper's choice | `prismata` |
| Haze, Stone, the overlays | No system has a counterpart | `prismata` |

Windows waits for a tester's pictures. Android and Linux offer nothing to test inside a window.

## 1. How it was compared

The baseline's Combinations board, exported at 4x from the committed document and
averaged down, against the same scene drawn on each system with one pane replaced. The
measure is S-04's: the mean over 4pt cells of the difference in the worst channel, in
levels of 255, more than 10pt inside the pane.

To show that the rig itself is sound, Prismata's own path ran on each screen too. It is
0.6 to 1.8 away in light and 1.0 to 2.5 in dark.

| System | Where |
|---|---|
| iPadOS 27.2 | iPad Pro 13-inch simulator |
| tvOS 27.2 | Apple TV 4K simulator at 1080p |
| macOS 27.3 | This Mac, in a window behind every other one and never active. The system may draw its glass more plainly there |

## 2. The differences

Each number is the whole pane's inside: light, then dark.

| iPadOS | Frost on Plastic | Resin on Plastic | Resin on Frost | Frost on Resin |
|---|---|---|---|---|
| **Prismata's own** | 0.6, 1.0 | 1.1, 1.3 | 1.7, 2.4 | 1.2, 1.8 |
| `UIGlassEffect` regular, alone | 6.5, 45.8 | 15.6, 34.6 | 17.1, 55.3 | 11.4, 69.4 |
| The same, tinted with the recipe's fill, and Prismata's edge | 5.5, 20.2 | 16.1, 33.8 | 16.9, 37.2 | 8.6, 25.2 |
| The same, under all of Prismata's paint | 5.0, 22.8 | 18.2, 34.0 | 21.7, 38.2 | 12.7, 27.8 |
| `UIGlassEffect` clear, under the paint | 16.3, 28.6 | 14.9, 34.2 | 18.0, 44.2 | 21.7, 40.3 |
| Thin blur, under the paint | 4.3, 12.0 | 22.8, 39.6 | 22.9, 40.0 | 10.2, 17.0 |
| Opaque fallback | 14.5, 12.3 | 33.3, 40.9 | 36.1, 49.1 | 23.7, 23.0 |

| macOS | Frost on Plastic | Resin on Plastic | Resin on Frost | Frost on Resin |
|---|---|---|---|---|
| **Prismata's own** | 0.6, 1.0 | 1.2, 1.4 | 1.7, 2.5 | 1.4, 2.0 |
| Glass regular, under the paint | 4.7, 18.4 | 19.2, 28.2 | 18.7, 30.7 | 6.1, 22.6 |
| `NSVisualEffectView` HUD, under the paint | 8.0, 9.2 | 24.0, 33.2 | 23.9, 32.0 | 8.5, 11.8 |
| The same, popover | 11.6, 10.4 | 26.9, 36.1 | 27.4, 35.7 | 12.4, 13.7 |
| The same, menu | 13.9, 11.1 | 30.4, 38.2 | 31.0, 38.9 | 14.9, 15.4 |
| Thin blur, under the paint | 8.0, 9.9 | 25.3, 37.2 | 25.3, 37.0 | 9.4, 14.2 |

- **A television is the nearest for Frost, and still outside:** the thin blur under the paint is
  4.2 and 4.4 on Plastic, but 10.5 and 12.9 on Resin. Resin itself is 20.2 and 31.5.
- **Ember is no nearer than Prism:** 8.0 and 20.8 for the same two rows on Frost, 26.8
  and 31.9 on Resin.
- **Size does not help.** A 380 × 560 sheet, a 240 × 260 menu, and a 44 and a 64pt bar were
  drawn too. Glass under the paint is 6.0 to 27.5 away in light and 21.0 to 30.9 in dark.

![Prismata's own path, the system's glass alone, the glass under Prismata's paint, and the thin blur under it, in light and dark](figures/S-14-native.png)

From left to right in each half: Prismata's own path, the glass alone, the glass under
Prismata's paint, the thin blur under it.

## 3. Why no adjustment reaches it

Resin blurs by 6pt, so a shape behind it stays a shape. Regular glass blurs far more, and
in light keeps a third of the contrast. Clear glass hardly blurs and bends the picture into
itself at the rim. Nothing in the API sets the blur between them.

Frost needs the reverse: almost none of the scene's contrast. Both kinds of glass let 1.3
to 5.8 times too much of it through on Plastic, even under the paint. In dark they also
lighten what lies beneath.

The best that **any** flat colour laid over the glass could do was worked out from the
pictures (`bound.py`):

| Over regular glass | Light | Dark |
|---|---|---|
| Frost on Plastic | 2.2, with 75% covered | 3.1, with 85% covered |
| Frost on Resin | 2.7, with 65% covered | 3.8, with 80% covered |
| Resin on Plastic | 15.6 | 25.5 |
| Resin on Frost | 14.4 | 22.2 |

Frost could come within 4 levels only when most of the glass is painted out, and that
colour would have to be chosen for each scene.

## 4. Text over content the application cannot read

The least contrast of Prismata's text, then of its muted text, anywhere on a pane that lies on plain black
and on plain white. Core asks for 4.5.

| | Frost, light | Frost, dark | Resin, light | Resin, dark |
|---|---|---|---|---|
| Thin blur, under the paint | 9.4, 5.1 | 6.7, 4.5 | 7.0, 3.8 | 3.5, 2.4 |
| Regular glass, under the paint | 9.1, 5.0 | 6.7, 4.5 | 6.3, 3.4 | 2.2, 1.5 |
| Prismata's own | 3.9, 2.1 | 2.6, 1.8 | 1.5, 1.0 | 1.3, 1.0 |

Prismata's own glass is made for Prismata's own grounds, which are never black in light
mode or white in dark. Over content nobody chose, the thin blur is safer.
On Resin, muted text in light and all text in dark still need a fill beneath them.

## 5. Keeping a native pane and the library's drawing together

The library then draws two GPU layers with the system's pane between them. A pane was
slid 500pt and back, with a bar drawn in the upper layer to touch its edge, and the
screen was recorded.

| How the upper layer is presented | Moving frames | Apart by more than 1pt | Worst |
|---|---|---|---|
| On its own | 185 | 39 | 37 pt |
| Inside the pane's transaction (`presentsWithTransaction`) | 270 | **0** | 0 |

So the layer is presented inside the transaction whenever a native pane is on screen, and
only then: it makes the application's thread wait for the frame to be scheduled.

## 6. Not known yet

- **What the second layer costs.** A simulator cannot say. It waits for a phone.
- **Windows.** The in-window translucent material and the window's backdrop are on the
  beta testers' checklist, with these pictures to compare with.
- **An active window on macOS.**
- **Material over a real web page, map or video.** The panes here lay on the board's scene.
