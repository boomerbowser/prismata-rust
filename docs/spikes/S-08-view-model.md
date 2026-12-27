# S-08 · The view model

**Entry:** `handoff-entries.md` S-08. **Run:** 22 December 2026, on an Apple M2 Pro
with Rust 1.100.1. The Mac was shared and busy, so build times are the least
processor time of five rounds (four for depth), and never the clock.
**Spike code** (throwaway, and no part of it a design):
[`spikes/S-08/` at commit `0cbdcd5`](https://github.com/boomerbowser/prismata-rust/tree/0cbdcd5/spikes/S-08/).

## Verdict

Closures over the application's state stay the base, with messages and signals as
layers over them. Every component returns a type-erased view. Two things in the
trait change: its methods are handed the state, and it names no element type.

**Done-when, against the entry.** All three styles have the three measurements, and
the trait's final shape is in design 01 §5: met.

## 1. What was measured

One retained tree, and views in three styles over it. The screen is written by a
script from core's component model at 5.4.0: each component is a function, with its
parts nested as the model nests them. Closures were also run without erasure.

## 2. Building a screen

206 views in 13 components, then 810 in 62. Processor seconds; an empty screen costs
0.21 in debug and 2.59 in release.

| Style | Debug, clean (206 / 810) | Debug, one component changed | Release, clean | Release size, KB |
|---|---|---|---|---|
| Closures, erased | 0.55 / 1.25 | 0.52 / 1.10 | 4.9 / 10.4 | 506 / 903 |
| Messages, erased | 0.56 / 1.12 | 0.46 / 1.05 | 4.7 / 9.3 | 506 / 887 |
| Signals, erased | 0.59 / 1.38 | 0.54 / 1.21 | 4.4 / 9.3 | 489 / 821 |
| Closures, not erased | 0.55 / 1.13 | 0.47 / 0.95 | 5.2 / 11.1 | 472 / 786 |

The styles are close enough that build time does not choose between them. On a screen this
wide and shallow, erasure saves no time and adds about a tenth to the size.

## 3. Why components are erased

Depth decides it. Here each component holds a title, a button and the next component.

| Components deep | Release, erased | Release, not erased | Debug, erased | Debug, not erased |
|---|---|---|---|---|
| 12 | 3.6 | 4.2 | 0.41 | 0.36 |
| 24 | 4.3 | 6.7 | 0.48 | 0.47 |
| 48 | 4.6 | 11.9 | 0.67 | 0.77 |
| 96 | 6.4 | **does not compile** | 0.98 | **does not compile** |

Without erasure the whole screen is one type. At 96 deep the compiler stops at its
depth limit ("queries overflow the depth limit"), and prints the nested type as the
explanation. An application would meet that far from the change that caused it.

## 4. One changed row in 10,000

A row has a title, a supporting line and a button. The button changes its own row.
Exactly one element of the tree changed in every case.

| How the list is written | Microseconds | Allocations |
|---|---|---|
| Every row described again, not erased | 657 | 30,005 |
| Every row described again, erased | 859 | 40,005 |
| The same, with messages | 847 | 40,005 |
| Rows whose version is unchanged are skipped | 54 | 12 |
| **The list asks for the 30 rows in view** | **3.0** | 128 |
| The application describes 30 rows, closures | 2.8 | 125 |
| The same, with messages | 2.8 | 125 |
| Signals, every row built once | 0.08 | 3 |

Design 05 already makes every list describe only what is in view, and with that a
change costs 3 microseconds of an 8,333-microsecond frame at 120 Hz. The style does not
matter to it. Signals are faster still, and are for values that change every frame.

## 5. What changes in the design

1. **`build` and `rebuild` are handed the state.** A list learns which rows are in view
   after it is described, so it calls for them later. A view may not borrow the state,
   and the design's `List::new(&state.messages, |m| …)` therefore could only describe
   every row. It is now `List::new(state.messages.len(), |s, i| …)`.
2. **`rebuild` returns the element.** An erased view may become another type. Then its
   element is replaced, and the parent has to learn of it.
3. **`type Element` goes.** The tree is not generic, so nothing read it.
4. **The reason for erasure** is that deep screens compile. The time it saves in
   release builds comes second, and there is none to save in a wide screen.

## 6. What this does not show

The views here have no layout, paint, motion or accessibility, so the times are the
view model's alone. Components with many options will take longer to build. The build
figures were taken before change 1, which adds a reference to two methods.
