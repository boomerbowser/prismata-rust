# 07 · Sound and haptics

> **Revised against core 4.0.0 (21 December 2026).** Core 4.0 publishes no
> sound or haptic data. Under R-28 and B-10 they are drawn in the Sketch
> baseline first, as specimen boards that give each cue's parameters, and the
> agent draws them in plan entry U-8 (plan §13.3, ruling 1). Only what 4.0
> made wrong was changed.

Requirement 8: an optional sound library for developers and designers to use if
needed. Haptics are designed with it, because on a device the two are the same
event felt two ways.

Two standing rulings shape this file.

- **Comfort.** "Able-bodied users will be using applications built with
  Prismata … and will find certain visual and/or auditory elements disturbing"
  (17 November 2026). Before a sound is added, ask who needs it and when, and
  gate it on that.
- **Upstream first.** A sound or a haptic is a value. It belongs in core as a
  recipe, for every platform library to play the same way
  (`export-needs.md` X-7, X-8). Since 4.0 "upstream" means into the baseline
  first: each cue and pattern is drawn as a specimen board in U-8, approved by
  Meridian, then carried into the record and core. Nothing in this file is a
  value the library would type in, and no recording exists: the sound set is a
  design to be fitted by ear in spike S-10 and ruled by Meridian.

## 1. Feedback is one event

A state change already plays a motion recipe (03 §8). The recipe's `feedback`
channel names a **cue**, and the cue is rendered by whichever senses are on:

```
state change ──► recipe ──► transform, paint, optical…   (eyes)
                        └──► cue ──► haptic pattern       (hand)
                                 └──► sound               (ear)
```

One source means the three can never disagree or drift apart in time, and that
a keyboard, a remote, a switch and a program all produce the same feedback, for
the reason motion is bound to state.

Feedback is **never the only carrier** of a state. Every cue accompanies a
visible change and a change in the accessibility tree.

## 2. The cue vocabulary

Fifteen cues. A component binds its own; an application may fire one
(`cx.feedback(Cue::Success)`) or silence one (`.feedback(Feedback::None)`).

| Cue | Fired when | Material it speaks for |
|---|---|---|
| `tap` | A control is pressed | Resin |
| `select` | A choice changes: a tab, a row, a segment, a radio | Resin |
| `toggle-on`, `toggle-off` | A switch or checkbox changes | Resin |
| `detent` | A value crosses a step: a slider tick, a sheet detent, a swipe's commit point, a picker row | Stone |
| `limit` | A value or a scroll reaches its end | Stone |
| `present` | A sheet, dialog, menu or drawer arrives | Frost |
| `dismiss` | It leaves | Frost |
| `focus` | Focus moves at room distance | Haze |
| `arrive` | A message, a toast or a list item arrives while the person is looking | Haze |
| `success` | An operation the person started has succeeded | Plastic |
| `attention` | Something needs review | Plastic |
| `danger` | An action was refused, or a destructive one committed | Plastic |
| `lift`, `drop` | A dragged item is picked up and set down | Resin |

Deliberately absent: typing, scrolling, hovering, loading, and anything that
repeats without a person's action.

## 3. Haptics

Haptics are in `prismata-platform`, not in the optional sound crate: they need
no audio stack and are expected on phones.

| System | How a cue is rendered |
|---|---|
| iOS, iPadOS | The system's feedback generators for the common cues (impact, selection, notification), prepared just before use. Core Haptics patterns for cues the generators do not cover, once core publishes them |
| Android | The view's haptic-feedback constants first, because they follow the person's system setting and the device's tuning; composed vibration primitives where the device reports support |
| macOS | The trackpad's feedback performer for `detent`, `limit` and alignment while dragging |
| Windows | Haptic-capable pens and touchpads through the input-haptics interface, where present (**unknown**; S-09) |
| tvOS, Android TV, Linux, other desktops | `Unsupported`: nothing happens |

Rules:

- **The system's own pattern is preferred** to a custom one. It is what the
  device's maker tuned and what the person has felt in every other
  application.
- **The system's setting is obeyed.** If touch feedback is off, there is none.
- **Default: on, following the system**, on phones and tablets. This is the
  one feedback sense that defaults on, because its absence is what would be
  unusual there.
- **Never for decoration.** No haptic accompanies an animation for its own
  sake; only the cues of §2.
- **Rate.** A dragged slider ticks no more often than core's proposed minimum
  spacing allows (X-8), and never while the finger is still.

## 4. Sound

### 4.1 Off unless asked for

| Layer | Default | Who changes it |
|---|---|---|
| The crate | Not compiled in. `prismata-sound` is behind the feature `sound` | The developer |
| The product | `Sound::Off` | The developer or designer, per theme scope |
| The person | The product should offer its own switch, and the library provides the setting row for `settings-block` | The person |
| The system | Always obeyed: the silent switch, do-not-disturb, the system's interface-sounds setting where one exists, and the output volume | The person |

All four must agree before a sound plays. With the feature off, the library
contains no audio code and opens no audio device.

### 4.2 The character

> **Rewritten 22 December 2026** on Meridian's ruling: "Entirely redo the
> sounds to imitate the real sounds emitted by our materials in real life"
> (`requirements.md`, U8-4). The first set's voices, five-note scale and notes
> are withdrawn.

**A cue is a real piece of the material being touched.** Nothing is a note.

| Material | The piece | What is heard | Used by |
|---|---|---|---|
| Resin | A cast resin tile, and a smaller chip | A dense, dry clack | `tap`, `select`, `toggle-*`, `lift`, `drop` |
| Stone | A pebble against a pebble or a slab | A hard, high click with a short clink | `detent`, `limit` |
| Frost | A glass pane under rime, brushed by a palm | Rime crackling, the pane faint beneath | `present`, `dismiss` |
| Haze | Mist moving past | Air with no edge to it | `focus`, `arrive` |
| Plastic | A moulded shell, its lid, a full box | A snap, a knock, a dull thud | `success`, `attention`, `danger` |

The overlays have no voice. A modal's arrival is Frost's `present`, and an
overlay that made its own sound would be the kind of emphasis the comfort
ruling warns against.

Five rules hold the set together:

1. **The physics decides the pitch.** A struck piece rings in the modes its
   size, stiffness and density give it, and dies as fast as its material
   swallows vibration. That loss is what the ear knows a material by.
2. **The action carries the meaning.** On is a piece seating, off is one
   letting go. Success is a lid closing, and danger is a thud on something
   that does not open. Meaning is still carried by the words on screen
   (CONTRACT §4); the sound only reinforces.
3. **Status is never alarming.** `danger` is not a buzzer, and it is not
   louder than `success`.
4. **Short.** No interaction cue is longer than core's state duration token.
   Status cues may run to the spatial duration token.
5. **Quiet.** Every cue meets one loudness target well beneath speech and
   media, and a peak ceiling, because a real click packs its energy into a few
   milliseconds. The library lowers its own cues further while media is
   playing. It never lowers the media. The sounds do not change with the
   palette.

### 4.3 Sound recipes

A cue is data, in the shape motion recipes have. This design asks core to own
`sound-recipes.json` (X-7):

| Field | Meaning |
|---|---|
| `materials` | Stiffness, density, Poisson's ratio and loss factor of each material |
| `pieces` | A material, its size across and thick, how firmly it is held, and how much of the touch itself is heard |
| `id`, `voice` | The cue, and the material it speaks for |
| `events` | What happens and when: a strike (piece, strength, length of contact), rime breaking, or air moving |
| `ms` | Its length, within a duration token |
| `level` | A reference to a loudness token; the peak ceiling is one value for all |
| `haptic` | The haptic pattern the same cue maps to, per platform |
| `reduced` | What plays under the product's quiet setting: usually nothing |

A struck piece is a free plate. Its modes are
`m · h · sqrt(E / (ρ(1 − ν²))) / (2π · sqrt(12) · L²)`, and each fades by
`π · f · η` plus its support. The constants are typical handbook values. The
fitted numbers are core's, after S-10's listening sessions on real phone
speakers, laptop speakers, television speakers and headphones, reviewed by
Meridian the way the visual baseline was.

### 4.4 Why synthesised

A cue is rendered from its recipe into a short buffer when the engine starts.
Recordings were weighed and set aside (ADR 010):

| | Synthesised from recipes | Recorded samples |
|---|---|---|
| Size | A few kilobytes of code and data | Megabytes, per sample rate |
| Licence | None to clear | Each recording's |
| Portability | Any platform library renders the same recipe | Each library ships the same files |
| Tuning | A designer edits a number and hears it | A re-recording |
| Risk | The voices must be judged by ear to be good enough | Known quality |

If S-10's review finds a synthesised voice wanting, that voice becomes a
recorded sample core ships, and the recipe points at it. The engine supports
both from the start.

### 4.5 Per device class

The profile is data, beside the motion profiles (X-5).

| Class | Sound default when the product turns sound on | Note |
|---|---|---|
| Phone, tablet | Status cues and `present` only. Interaction cues stay silent, because the hand already has the haptic | A product may widen it |
| Desktop | Status cues only | Offices |
| Television | `focus`, `select` and status cues | Navigation sounds are the convention at room distance, and there is no haptic. Where the system plays its own focus sound, the library's is not added to it |

## 5. The engine

- **Output** through the platform's audio session, in the role meant for
  interface sounds, so the system's rules apply by themselves: an ambient,
  mixable session on Apple systems (it obeys the silent switch and does not
  interrupt music); the sonification usage on Android; the event role on
  Linux; the default render endpoint on Windows.
- **Lazy.** No stream is opened until the first cue plays. The stream is
  closed after a period of silence and when the application leaves the
  foreground.
- **The audio thread** mixes pre-rendered buffers. It takes no lock, allocates
  nothing and calls nothing that can block. Cues reach it through a bounded
  lock-free queue; if the queue is full the cue is dropped, never queued late.
- **Polyphony** is capped. A new cue of the same kind replaces the old one with
  a short cross-fade, so a fast run of ticks does not pile up.
- **Latency** is measured per device in S-10. A cue that would land later than
  the motion it accompanies is not played.
- **Failure is silence.** No device, a device removed mid-stream, or a refused
  session returns `Unsupported` once and the engine stays quiet. It never
  panics and never blocks the UI thread.

## 6. The API

```rust
// A product that wants sound says so, per scope.
let theme = Theme::default().feedback(
    Feedback::new().haptics(Haptics::System).sound(Sound::Profile(DeviceClass::current())),
);

// Components fire their own cues. An application can add or remove one.
Button::primary("Send").feedback(Cue::Arrive);
Slider::new(value).feedback(Feedback::None);
cx.feedback(Cue::Success);

// The sound crate also stands alone, for a tier-3 host.
let engine = prismata_sound::Engine::open(prismata_sound::Output::system()?)?;
engine.play(Cue::Tap);
```

## 7. How it is checked

- With the feature off, the binary links no audio library (a symbol check).
- With sound on and the system silenced, the output buffer is all zeros.
- No cue's rendered buffer exceeds the loudness target or its duration token.
- One tap on each piece keeps the order of the real materials: stone is
  brighter than resin and resin than plastic; glass rings longest.
- The audio callback is run under a checker that fails on allocation or
  locking.
- Each cue fires in the same frame as its state change, for pointer, touch,
  keyboard, remote and programmatic changes alike.
- A listening record per device class, signed off as the screen-reader
  walk-throughs are (09 §7).
