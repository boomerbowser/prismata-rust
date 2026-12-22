> **Superseded on 2 December 2026.** Meridian's brief of that date widened this
> library from a Windows and Linux desktop library on one toolkit to a hosted
> library for phones, tablets, desktops and televisions. This file is kept as
> the record of the earlier plan. The current entries are in [`docs/handoff-entries.md`](docs/handoff-entries.md).
> What changed, item by item, is in [`docs/design/00-overview.md`](docs/design/00-overview.md) §2.

# Prismata for Rust: handoff entries

Each entry is one unit of work, with a goal, its inputs, what it produces, a
checkable done-when, what it waits on, and what not to do. H-00 to H-06 are the
**design phase**: no component is written. H-10 onwards is the **build**. Paths
starting with `core/` or `libraries/` are in `core/`.
"The guide" is `libraries/rust/PARITY.md` in core, on `main` since `d35b7ea`.

Before any entry, read `libraries/CONTRACT.md` and the guide in full, and look
at the Sketch baseline in core's repository, which is the acceptance standard
(R-58): the ten documents in `baseline/Prismata Baseline/`, and the conformance
pictures exported from them in `baseline/record/reference/`, hashed in
`baseline/record/reference-hashes.json`. The September screenshots this file
once named show Prismata 3 and are not a reference.

**The order differs from the other three libraries.** H-02, the toolkit, comes
first in practice, because H-00's material spike has to be drawn in some
renderer. Run H-02's first pass, the four needs scored on paper and in a
one-screen spike per candidate, before H-00. Finish H-02 after it.

---

## Design phase

### H-02 · The toolkit (first pass first)

- **Goal:** choose the toolkit by the guide's four needs (implementation plan
  §2.1).
- **Does:** one small screen for each of the four candidates (Slint is ruled out, Q-3), run on Windows 11, and on GNOME and
  KDE under Wayland. Each screen has a text field with IME composition (Japanese
  and Arabic), a list, a button and a dialog. For each candidate it records:
  - what Narrator, NVDA and Orca announce for each control, with role, name,
    state and relations, read through Accessibility Insights and Accerciser;
  - whether a widget can draw a blurred copy of what is behind it, in a wgpu
    pass;
  - whether a custom wgpu shader can run in the widget tree;
  - the licence, read from crates.io on the day.
- **Then, after H-00:** it checks every catalogue capability on the H-01 build
  list against the chosen toolkit, and checks every catalogue role against what
  the screen readers report (R-22).
- **Status:** the paper first pass is done (29 November 2026). The user
  approved egui and Masonry for the first test screens the same day; iced and
  GPUI are held unless both fail. Forks are ruled out unless their change is
  under upstream review (Q-5). The machine runs are still to do.
- **Produces:** `docs/spikes/H-02-toolkit.md`, and §2.1 rewritten as a decision
  with its reasons.
- **Done when:** one candidate meets all four needs with evidence, or the
  shortfall is put to Meridian with that evidence (Q-1).
- **Do not:** choose on popularity or on a demo. Choose on the screen readers'
  output.

### H-00 · The materials on real machines

- **Goal:** prove the library's own renderer can draw the six materials and four
  fallbacks.
- **Reads:** `surface-recipes.json`, CONTRACT §2, `core/docs/materials.md`, and
  the guide's materials and fallback rows.
- **Does:** in the chosen candidate, it draws the baseline's stack:
  - Plastic, Frost, Resin, Haze, Stone and Mirage under a dialog;
  - the R-37 case;
  - Resin's Haze content fill;
  - a Frost panel over a scrolling list;
  - every fallback, from the desktop's own settings (Transparency effects and
    contrast themes on Windows; the portal's settings on Linux);
  - the lite measurements;
  - the keyboard focus ring;
  - 100%, 150% and 200% scaling.
- **Produces:** `docs/spikes/H-00-materials.md`, with captures from Windows 10,
  Windows 11, GNOME on Wayland and X11, and KDE Plasma on Wayland. Each capture
  sits beside the approved baseline, with the frame time on integrated graphics
  and on a low-end machine.
- **Done when:** every recipe field is drawn, or is an export need, or is a
  recorded compromise awaiting Meridian.
- **Do not:** use the system's window backdrop or compositor blur as a material.

### H-01 · The applicability pass

Each of the 282 entries is marked `build`, or proposed `not-applicable` with a
reason, starting from the guide's lists. It is done when Meridian has ruled. The
rulings are kept in `docs/applicability.md` until P-2 creates
`libraries/status/rust.json`. The desktop-only entries the guide lists (window
chrome, a tray icon, file and print dialogs, notifications) are proposed
upstream through H-06, never decided here.

### H-03 · Theme, tokens and the resolver

- **Goal:** prove that core's values reach Rust generated and typed, and decide
  how the resolver and the state machine reach Rust.
- **Does:**
  - generates typed Rust from core's JSON in a build script. Core has no
    `prismata-tokens.rs`; that is the guide's open decision 3 and the
    programme's O-2;
  - ports `preferences` normalisation, the elevation-scaled shadow and
    `state.js`'s transitions, and compares them with core's output for 50
    inputs;
  - sets the MSRV;
  - writes the literal lint;
  - measures what a palette change re-renders.
- **Produces:** `docs/spikes/H-03-theme.md`, and the shape of the conformance
  vectors.

### H-04 · Motion and WGSL

- **Goal:** prove the integrated oscillator matches core's, and that a WGSL
  shader paints during a motion and never at rest.
- **Does:**
  - integrates an `inertia` recipe, a `feather` recipe and a critically damped
    one;
  - samples them against `spring.js` at the same times, within 15%;
  - checks the volume invariant;
  - ports `resin-caustics.frag` to WGSL in the manifest's declared uniform order,
    `u_radius` included (declared since 3.1.0);
  - compares the rest frame with a frame drawn with no shader, on Direct3D 12
    and Vulkan;
  - confirms that reduced motion keeps the state change.
- **Produces:** `docs/spikes/H-04-motion.md`.

### H-05 · The evidence plan

It defines every gate in implementation plan §5:
- each gate's command and pass condition;
- the machine matrix, per the guide's evidence section and PD-6;
- how the CONTRACT §5 matrix is sampled;
- how a gate proves it built the current sources, not a stale `target/` (R-12);
- the Narrator, NVDA and Orca walkthrough record.

It produces `docs/evidence-plan.md`.

### H-06 · Export needs

Fill `../archive/prismata-sister-libraries/EXPORT-NEEDS-TEMPLATE.md` as
`docs/export-needs.md`. Confirm or drop O-1 to O-6, and include the guide's open
decision 3, the Rust token export. Hand it to P-1.

---

## Build phase

### What every build entry owes

The same five things as Prismata React's §5:
1. the material and motion modules;
2. a catalogue screen, plus one per state reachable only by operating a control;
3. tests, a target case and accessibility-tree assertions;
4. captures compared with the approved baseline;
5. the status record set to `implemented` only when 1 to 4 pass.

### H-10 · Slice C: foundation

The theme scope, the generated tokens, the resolver and state ports as P-1
decides, the material module, motion and WGSL, the scroll container (CONTRACT
§9), the keyboard focus ring, the lint, the catalogue application and CI on
Windows and Linux runners.

**Waits on:** H-00 to H-05, and P-1, including the Rust token export.

### H-11 to H-23 · Slices D to P

| Entry | Slice | Notes for this platform |
|---|---|---|
| H-11 | D: utility and layout (39) | `resizable`, `drag-handle` and `toolbar` weigh more on the desktop; `portal` is the toolkit's overlay layer |
| H-12 | E: typography and actions (26) | Shaping and bidirectional text through the toolkit's text stack; crisp at every scale |
| H-13 | F: inputs, part one (26) | IME composition in every text input; `native-select` as the platform drop-down |
| H-14 | G: inputs, part two (26) | Date and time logic from a maintained crate, checked against `@internationalized/date`'s behaviour |
| H-15 | H: forms | §3.5 |
| H-16 | I: navigation and overlays (28) | `menubar`, `context-menu` and `floating-window` are first-class here; the R-37 case in every overlay |
| H-17 | J: data display (36) | `tree-view` and `data-table` with full keyboard models |
| H-18 | K: charts (24) | Drawn with the library's own renderer from core's chart tokens; `mark-in` entry (R-21) |
| H-19 | L: feedback (15) | Announcements through the accessibility tree, never chatty |
| H-20 | M: media (5) | The playback engine is an H-02 decision |
| H-21 | N: commerce (24) | `payment-method` styles a field and never collects card data itself |
| H-22 | O: screens (15) | Push and pop mirrored in right-to-left |
| H-23 | P: blocks (20) | Compositions of built entries only |

### H-24 · Slice Q: documentation

As PD-5: rustdoc on docs.rs, the catalogue application, and guides under
Platforms on Prismata React's documentation site.

### H-25 · Slice R: release evidence

The guide's full evidence list on release builds, the screen-reader
walkthroughs and the complete status record. The first prerelease is
Meridian's call.
