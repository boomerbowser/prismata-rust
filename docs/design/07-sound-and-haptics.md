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

Sixteen cues. A component binds its own; an application may fire one
(`cx.feedback(Cue::Success)`) or silence one (`.feedback(Feedback::None)`).

| Cue | Fired when | Material it speaks for |
|---|---|---|
| `tap`, `release` | A control is pressed, and the finger comes up. Two cues, each at its own moment | Resin |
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
| `danger` | An action was refused | Plastic |
| `lift`, `drop` | A dragged item is picked up and set down | Resin |

Deliberately absent: typing, scrolling, hovering, loading, and anything that
repeats without a person's action.

## 3. Haptics

Haptics are in `prismata-platform`, not in the optional sound crate: they need
no audio stack and are expected on phones.

| Device | How a cue is rendered |
|---|---|
| iPhone | Core Haptics plays core's pattern; a feedback generator only where core names one |
| iPad with Pencil Pro or a haptic trackpad | The generators at a point, and the canvas generator (iPadOS 17.5) |
| Mac trackpad | The feedback performer's three patterns. Where core names two, the second comes at the strongest tap of core's own pattern after its first beat, because core gives no time between them |
| Android | Core's pattern as a vibration envelope where the phone supports one (API 36), else as a waveform with strengths or composed primitives, always as touch feedback so the person's setting rules it; the view's constant where the motor has no strengths |
| Windows 11 | The input haptics manager's named waveforms, on a pen, touchpad or mouse. The `windows` crate (0.101) does not have the manager yet; a pen's own controller is there, with six of core's ten names |
| Game controllers on any system, television included | Two motors: low for weight, high for crispness |
| Linux touchpads | Only where the desktop passes them through (kernel 6.18 and later) |
| Anything else | `Unsupported`: nothing happens |

Core publishes a pattern for each cue and each device's answer to it
(`haptics.json`, U8-10). Ten cues play by default; the rest are there to turn
on.

Rules:

- **Core's pattern is preferred** wherever strength can be set (U8-12). One
  system name often serves several moments, so they come to feel the same.
  The system's named pattern plays where strength cannot be set.
- **The system's setting is obeyed.** If touch feedback is off, there is none.
- **Default: on, following the system**, on phones and tablets. This is the
  one feedback sense that defaults on, because its absence is what would be
  unusual there.
- **One event.** A cue's sound, haptic and animation start together, and its
  contact lands when the animation arrives. Core gives the moment (`lands`, and
  `arrivals` for each recipe); the motion engine passes the arrival of the
  spring it is really running, a retargeted one included. With reduced motion
  nothing waits.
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

> **Rewritten 22 December 2026** on two rulings (`requirements.md`, U8-4 and
> U8-5). The sounds imitate the materials' real ones, are soft, and tell the
> person what they just did "as if it was an action they were performing in
> real life". The third set is approved (U8-6).

**A cue is a small performance.** It is built the way film Foley is: in passes
(the hand, the travel, the contact, the settling), on props chosen for their
attack, weight, texture and decay. The ear identifies an action far more
surely than a material (Lemaitre and Heller, 2012), so the action leads and
the material colours it.

| Material | Props | What the person did |
|---|---|---|
| Resin | A cast key, bedded on felt | `tap`: pressed it and it gave. `release`: it came back up. `select`: slid a piece into place. `toggle-on`: pushed it across and it caught. `toggle-off`: the catch let go. `lift`: peeled it off the table. `drop`: set it down |
| Stone | A smooth dial with worn notches | `detent`: turned it over one notch. `limit`: leaned on its stop |
| Frost | A rimed pane on soft runners | `present`: drew a panel up and it came to rest. `dismiss`: pushed it away |
| Haze | A sleeve, a page | `focus`: their hand passed on. `arrive`: someone laid a page down beside them |
| Plastic | A box, its lid, a drawer | `success`: closed a well-made box. `attention`: someone knocked gently. `danger`: pulled a drawer and it was locked |

The overlays have no voice. A modal's arrival is Frost's `present`, and an
overlay that made its own sound would be the kind of emphasis the comfort
ruling warns against.

Seven rules hold the set together:

1. **Order carries the meaning.** On ends on its catch and off begins with one
   letting go. An arrival comes to rest and a departure does not. The contact
   that says what happened stands above the travel before it.
2. **The sound happens when the hand does.** A press and its release play at
   pointer down and pointer up, with silence while it is held.
3. **A drag sounds while it moves.** One soft slide follows the finger's speed
   in loudness and brightness and stops when the finger stops. This is the one
   continuous sound, and a person is always making it.
4. **Soft.** Every cue takes at least 2ms to swell, keeps under 6% of its
   energy above 4 kHz, and meets one loudness target and one peak ceiling well
   beneath speech and media. `focus` and `arrive` are quieter still. The
   library lowers its own cues further while media is playing. It never lowers
   the media.
5. **Never the same twice.** Each play varies a little in timing, pitch and
   strength, because identical repeats are what gives a machine away.
6. **Short.** A cue under a finger is no longer than core's state duration
   token. Arrivals, departures and outcomes may last 450ms.
7. **Status is never alarming.** `danger` is not a buzzer, and it is not
   louder than `success`. Meaning is still carried by the words on screen
   (CONTRACT §4). The sounds do not change with the palette.

### 4.3 Sound recipes

A cue is data, in the shape motion recipes have. This design asks core to own
`sound-recipes.json` (X-7):

| Field | Meaning |
|---|---|
| `materials` | Stiffness, density, Poisson's ratio and loss factor of each material |
| `props` | A material, its size across and thick, and how firmly felt or a hand holds it |
| `id`, `voice` | The cue, and the material it speaks for |
| `events` | The passes and when each starts: a strike (prop, strength, length of contact), a slide (its speed over time), rime crushed under a palm, or a surface peeling |
| `held` | The sounds a moving finger makes (a slider or a swiped row, a carried item, a sheet): their level, and their tone when slow and when fast |
| `travel` | How far the travel noise is turned down (0.75, ruled), the cues it applies to, and where it does not |
| `ms` | Its length |
| `level` | A reference to a loudness token; the peak ceiling is one value for all |
| `haptic` | The haptic pattern the same cue maps to, per platform |
| `reduced` | What plays under the product's quiet setting: usually nothing |

A struck prop is a free plate. Its modes are
`m · h · sqrt(E / (ρ(1 − ν²))) / (2π · sqrt(12) · L²)`, and each fades by
`π · f · η` plus its support. A long contact, such as skin or felt, leaves the
high modes asleep, which is most of what makes a sound soft. The fitted numbers
are core's, after S-10's listening sessions on real phone speakers, laptop
speakers, television speakers and headphones, reviewed by Meridian the way the
visual baseline was.

### 4.3.1 The gentle library, and the volumes

> **Added 22 December 2026** on U8-9. The data is core's (`sounds.json`).

`gentle` has the same sixteen cues for anyone `main` sets on edge. Misophonia
is a reaction to particular, patterned, mostly people-made sounds whatever
their loudness (Swedo and others, 2022), so a quieter `main` would not serve.
The gentle cues are smooth tones only: no strike, slide or crush, nothing in
under 25ms, nothing a listener could name. `release` and `detent` are silent, a
repeated cue fades by 4 dB and rests after five, and a moving finger makes no
sound. It makes no medical claim. A person's choice of library overrides the
product's.

Every volume runs from 0 to 1.5 and they multiply: `overall`, `voices`,
`elements` (contact, weight, travel, texture, tone), `held` and `cues`. No cue
passes one and a half times its library's peak. The element volumes need the
renderer, so `prismata-sound` ports it and is checked against core's
recordings; it renders at 48 kHz and lets the device resample.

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
- Every cue meets §4.2's softness limits, and its loudness over time has the
  shape of its action: on peaks at its catch, off at its unlatching, an
  arrival ends on its cushion, a refusal stops short.
- A cue that would land more than 50ms after its input is not played.
- The audio callback is run under a checker that fails on allocation or
  locking.
- Each cue fires in the same frame as its state change, for pointer, touch,
  keyboard, remote and programmatic changes alike.
- A listening record per device class, signed off as the screen-reader
  walk-throughs are (09 §7).
