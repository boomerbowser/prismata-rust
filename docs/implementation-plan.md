> **Superseded on 2 December 2026.** Meridian's brief of that date widened this
> library from a Windows and Linux desktop library on one toolkit to a hosted
> library for phones, tablets, desktops and televisions. This file is kept as
> the record of the earlier plan. The current plan is [`development-plan.md`](development-plan.md).
> What changed, item by item, is in [`docs/design/00-overview.md`](../docs/design/00-overview.md) §2.

# Prismata for Rust implementation plan

The working plan for the `rust` platform, in the shape of
`web/docs/implementation-plan.md`. The rules every sister library keeps
are in `../archive/prismata-sister-libraries/README.md` §3. How each contract lands on
Windows and Linux is in core's `libraries/rust/PARITY.md`. Neither is repeated
here.

**Every choice in §2 is a candidate.** Crate versions and licences were read from
crates.io on 29 November 2026. That shows a crate exists. It does not show that
the crate fits. Each choice is settled by the entry named beside it, with a spike
on real machines.

---

## 1. Requirements, and where each is answered

| Requirement | Answered by | Status |
|---|---|---|
| The full catalogue at React's level, with desktop entries weighted | §4, H-01, slices D to P | planned |
| A toolkit with an accessibility tree on both desktops | §2.1, H-02 | the first decision |
| Six materials and four fallbacks, drawn by the library's own renderer | §3.1, H-00 | spike first |
| Theme scope, typography, colour scheme | §3.2, H-03, H-10 | waits on P-1 for the token export and resolver |
| Motion: the oscillator, integrated | §3.3, H-04 | planned |
| Optical layer in WGSL on wgpu, during motion only | §3.3, H-04 | planned |
| Forms | §3.5, slice H | planned |
| Rust, safe by default | §3.6 | planned |
| Tests, catalogue application, LLM manifest | §3.8, H-05 | planned |
| Documentation | Q, PD-5 | as ruled for the other three |
| Evidence on Windows 10 and 11, GNOME and KDE on Wayland and X11 | §5, H-05, R | planned |

---

## 2. Candidate decisions

### 2.1 The toolkit, chosen by the guide's four needs

These are the guide's needs, not popularity:
- an accessibility tree that Narrator, NVDA and Orca read;
- IME and bidirectional text;
- a GPU pipeline that can blur what is behind a surface;
- a way to run wgpu shaders.

H-02 scores the four remaining candidates against all four needs, with a spike for each.

**The paper first pass ran on 29 November 2026** (`spikes/H-02-toolkit.md`). No
candidate meets all four needs as shipped. The user approved egui and Masonry
for the first test screens on 29 November 2026, and iced and GPUI are held. The
library depends on published releases; a fork is allowed only while its change
is under upstream review (Q-5). None documents a way for a widget to read what
is already drawn beneath it, which the material blur needs (N-1). This is still
a candidate list, not a decision.

| Candidate | Version | Licence | What H-02 has to establish |
|---|---|---|---|
| Xilem and Masonry (Linebender) | 0.4.0 | Apache-2.0 | Whether its accessibility tree, through AccessKit, covers the catalogue's roles; maturity |
| iced | 0.14.0 | MIT | Its accessibility support on both desktops; whether a widget can sample what is behind it |
| egui | 0.37.0 | MIT or Apache-2.0 | Whether an immediate-mode toolkit can hold Prismata's state-bound motion and materials |
| GPUI | 0.2.2 | Apache-2.0 | Linux and Windows support beyond its first application; its accessibility support |
| Slint | 1.19.1 | GPL-3.0, or Slint's royalty-free or commercial licence | **Not a candidate** (Q-3, ruled 29 November 2026). The GPL and royalty-free options would pass their terms to every consumer, and the third is paid |

Supporting crates, whichever toolkit is chosen:
- AccessKit 0.25.2 (MIT or Apache-2.0), the accessibility tree for UI Automation
  and AT-SPI;
- wgpu 30.0.2 (MIT or Apache-2.0);
- for shaping and bidirectional text, cosmic-text 0.19.0 or Parley 0.13.0 (both
  MIT or Apache-2.0).

A webview shell (Tauri, for example) runs Prismata React in a browser engine,
and the guide is right that it is a different decision. It is not a candidate
here.

If no candidate meets all four needs, the finding goes to Meridian with the
evidence, rather than starting a toolkit from scratch quietly. Writing a toolkit
is a different programme.

### 2.2 Materials: the library's own renderer

The guide settles the principle:
- The system's backdrops belong to a window, not to a surface inside it.
- Compositor blur is not portable.
- So the library blurs in its own wgpu pass.

H-00 measures it while a list scrolls under a Frost panel, on integrated
graphics and on a low-end machine. It also measures it at 100%, 150% and 200%
scaling.

### 2.3 Motion

There is no platform spring API on either desktop. The library integrates the
oscillator from each recipe's `spring.stiffness`, `damping` and `mass`, and is
checked against `core/assets/core/spring.js` by sampling both at the same times.
Settling time has to match `tools/validate-motion.cjs` within 15%. A
`platform.rust` block is added to the recipes only if a toolkit brings its own
spring.

### 2.4 Shaders: WGSL on wgpu

wgpu reaches Direct3D 12 on Windows and Vulkan on Linux. Uniforms go in one
uniform buffer, in the manifest's declared order. That order includes
`u_radius`, which every shader reads and the manifest declares since 3.1.0.

---

## 3. Architecture

### 3.1 Materials

There is one material module, and every component wears it (R-28). It reads
`surface-recipes.json` and applies the base recipe, then the atmosphere and
fidelity variants, then the fallback the desktop's settings select. Those
settings are the guide's "How each contract lands" table:
- Windows: Transparency effects, Animation effects and contrast themes;
- Linux: the portal's `color-scheme` and high-contrast settings, GNOME's
  `enable-animations`, and KDE's animation speed.

Haze and Stone draw their layer separately behind crisp text. A Resin surface
draws its Haze content fill (R-15).

### 3.2 Theme

A theme scope with the axes `@prismata/react` has on `main`, plus 3.1's
`atmosphereStyle`, `fidelity` and generated palette. Scopes nest. The resolver
is the same decision as SwiftUI's and Compose's (O-3): a Rust port checked
against core's conformance vectors is the recommendation. Embedding a
JavaScript engine is the alternative. The guide also names
`core/assets/core/state.js` as a port, checked with shared test vectors.

### 3.3 Motion and the optical layer

Motion is bound to state, so keyboard and screen-reader users get what a pointer
user gets. The optical layer exists only while a person-started motion runs.
Reduced motion keeps the state change and drops the movement.

### 3.4 Layout, focus, input and direction

The rules:
- Core's breakpoints apply to the window and to a component's own width.
- Targets are 44px minimum, at every scale factor.
- The focus ring is the library's own 2px core at 3px offset in the halo. It is
  never the system's dotted rectangle, and it appears for keyboard focus only.
- Right-to-left and bidirectional shaping are tested like the web's.

Input covers mouse, keyboard, touch and pen. IME composition goes through Text
Services on Windows and IBus or Fcitx on Linux.

### 3.5 Forms

`PrismataForm` keeps React's shape:
- validation through a trait any validator implements;
- submission state as idle, submitting, succeeded or failed;
- an `async` mutation;
- server errors mapped onto the same field state as client errors.

### 3.6 Rust

Stable Rust, with an MSRV set in H-03. `#![forbid(unsafe_code)]` everywhere
except one rendering module whose `unsafe` is reviewed. Clippy runs at pedantic
with warnings as errors. Every public item is documented, and public APIs are
checked for semver breaks (`cargo-semver-checks`).

### 3.7 Platforms and packaging

Published to crates.io as the crate `prismata` (PD-8). The targets are Windows 10 and
11, and GNOME and KDE Plasma on Wayland and X11. macOS builds are open
decision 5 in the guide; parity there is judged against Prismata SwiftUI.
Manrope and the icons are bundled from core's assets, under their licences.

### 3.8 Testing, the catalogue application, machine readability

- **Logic:** `cargo test`.
- **The catalogue application:** a screen for every component, with every
  axis exposed. Every gate reaches components through it (R-18).
- **Captures:** on real Windows and Linux machines, as the guide's evidence
  section lists.
- **Accessibility:** the tree is read through UI Automation and AT-SPI and
  asserted, plus Narrator, NVDA and Orca walkthroughs.
- **LLMs:** `llms.txt` and a generated `component-manifest.json` in React's
  shape.

---

## 4. Scope

There are 284 entries: 282 `not-started` in core's `parity.json`, and `terminal`
and `border-beam` not applicable everywhere. H-01 triages the 282, starting
from the guide's lists:
- probably `not-applicable`: `no-ssr`, `ssr-provider`, `router-provider` and
  `global-styles`;
- re-expressed: `skip-link`, `visually-hidden`, `portal`, `native-select`,
  `anchor` and `nav-link`;
- weighted more on the desktop: `menubar`, `context-menu`, `floating-window`,
  `toolbar`, `resizable`, `drag-handle` and `tree-view`.

Desktop things outside today's catalogue, such as window chrome, a tray icon,
native file and print dialogs, and notifications, are proposed upstream, as the
guide says. They are never added here alone.

---

## 5. Gates

| React | Here |
|---|---|
| `lint:tokens` | A lint, Clippy or a custom check, failing on a colour, length or duration literal |
| `verify:stories` | Every `build` entry has a catalogue screen |
| `verify:targets` | 44px minimum, measured in the running application at 100%, 150% and 200% |
| `verify:behaviour` | The integrated spring matches `spring.js`; state changes survive reduced motion |
| `verify:keyboard:device` | Keyboard-only use of every component, on Windows and on Linux |
| `verify:theme` | Every axis changes what it should and nothing else, per scope |
| `verify:materials` | Every surface draws its layers and fallbacks, on each GPU backend |
| `verify:appearance` | Captures across the matrix, compared with the approved baseline |
| `verify:bundled` | A consumer application built from the published crate, in release mode, renders a themed screen |

The "greater than" gates from the programme handoff (§2) are added as these
four:
- Narrator, NVDA and Orca walkthrough records per component;
- the full-tier lens on every machine that passes its fidelity rules;
- 200% scaling with crisp text;
- release builds only.

---

## 6. Standing constraints

The programme handoff §3, the guide in full, plus:

- **No system backdrop in Prismata's place.** The system's window backdrop and compositor
  blur are never a material.
- **Generated Rust is never edited.** Tokens and recipes reach Rust through
  core's generated export once P-1 provides it, or a build script that reads
  core's files. A hand edit is a defect.
