# Prismata for Rust: the brief, as given

## The brief (2026-11-28)

> Please start planning Prismata's sister libraries, creating folders (alongside
> prismata-react and prismata-design-system, NOT inside of them) handoff entries
> for our team to create UI component libraries comparable to or greater than
> Prismata React

> Bear in mind that the necessary exports from Prismata to it's sister libraries
> might be unknown until the libraries themselves are designed and ready to start
> being made

## Clarifications

**Rust joins the programme (2026-11-29).** Core's maintainer session pointed out
that the library registry and React's documentation Platforms page also plan a
Rust library for Windows and Linux. Asked whether it belonged in the
sister-library programme, so that the plans don't diverge, the user answered:
"Yes, a fourth library". It is built on core's `libraries/rust/PARITY.md`, which is attributed to
Meridian Digital and was merged as core PR #9 (`d35b7ea`).

## Carried over from Prismata React's brief, to confirm

Meridian's 18 September 2026 brief for Prismata React
(`web/docs/requirements.md`), translated to this platform. Each line
is **proposed** until Meridian confirms it:

| React's requirement | Proposed for Rust |
|---|---|
| React Aria as the unstyled primitive | A Rust UI toolkit with a real accessibility tree on both desktops, chosen in H-02. Prismata supplies the surface, and the toolkit supplies behaviour and accessibility |
| Parity with PrimeReact, Mantine, MUI and MUI X, Ant Design, including add-ons | The same catalogue: 284 entries, 2 of them ruled not applicable everywhere and 282 to triage in H-01. The guide expects desktop entries to weigh more here |
| Prismata's animations at every appropriate step | The damped oscillator integrated from core's `stiffness`, `damping` and `mass`, as the web does |
| Theme provider, theme object, colour scheme and typography context, hooks | A theme scope in the toolkit's idiom, with the same axes and the 3.1 additions |
| 100% functional and correct TypeScript | Stable Rust: `#![forbid(unsafe_code)]` outside one audited module that renders, `clippy` pedantic clean, documented public items |
| Next.js, TanStack Start, React Router, Gatsby, Redwood | Translated: applications built on the chosen toolkit, on Windows 10 and 11, and on GNOME and KDE Plasma under Wayland and X11 |
| Vitest, Jest, Storybook, LLMs | `cargo test`, a catalogue application, `llms.txt` and the component manifest |
| SCSS and PostCSS, not CSS-in-JS | Not applicable; values come from a generated Rust export (H-03) |
| Forms: state, validation, submission, mutations | The same four, with `async` submission |
| Named Prismata React, `@prismata/react` | Prismata for Rust, crate `prismata` (PD-8, ruled 29 November 2026) |
| Separate repositories, `@prismata` namespace, no paid licences | Its own repository; every crate MIT, Apache-2.0 or similar, with no paid or royalty-conditioned licence. Slint is out for this reason (ruled 29 November 2026) |
| A documentation site | As PD-5: a catalogue application, rustdoc on docs.rs, and guides under Platforms on Prismata React's documentation site |

## Rulings (2026-11-29)

Ruled by the user on 29 November 2026, each as recommended:

- **PD-8.** The name is Prismata for Rust and the crate `prismata`. Nothing is
  reserved on crates.io; the team claims the name when it creates the
  repository. *(The name was changed to Prismata Rust by ruling D-4 of
  2 December 2026, below. The crate name `prismata` stands.)*
- **Slint.** Left out of H-02. Under GPL-3.0 or Slint's royalty-free licence,
  that licence's terms would pass to every application built on Prismata for
  Rust, and the other option is a paid licence. H-02 scores the four other
  candidates.

- **H-02 shortlist.** egui and Masonry get the first test screens. iced and GPUI
  are held unless both fail. This approves the order of the work, not a toolkit
  (Q-1 stays open).

- **Forks (Q-5).** The library depends on published toolkit releases. A fork is
  allowed only while its change is a pull request the toolkit's maintainers are
  reviewing, and the library returns to the release once it lands.

The programme decisions PD-5 to PD-7 (`../archive/prismata-sister-libraries/README.md`
§7) apply here as written. The toolkit itself is still open (Q-1).

---

## The brief of 2 December 2026

Given by Meridian Digital, verbatim. It supersedes the scope above where the two
differ; what it supersedes, item by item, is in
[`design/00-overview.md`](design/00-overview.md) §2.

> Hello! You are an independent desktop software designer and developer,
> contracted by Meridian Digital to help us work on an extension of our in-house
> design system titled Prismata. We would like you to design and plan the
> development of Prismata’s Sister library Prismata Rust. We have a few
> requirements and ideas for this library:
>
> 1. Prismata Rust should be as framework-agnostic as possible, so that apps
>    built with it can target whatever platform developers may need.
> 2. Prismata Rust should have a comparable amount of components to Prismata
>    React.
> 3. Prismata Rust should be designed with native device integration in-mind,
>    and components should not simply be a copy of existing web components.
> 4. Prismata Rust should take full advantage of the capabilities of native
>    applications when implementing Prismata’s materials and design aesthetic.
> 5. Prismata Rust should have a redesigned and overhauled animation library,
>    organized into tiers so that different device types (i.e. mobile, desktop,
>    tablet, tv) can balance aesthetics with performance (and also so that
>    developers and designers can tailor experiences per-platform.
> 6. Prismata Rust should have a core crate for the same reasons Prismata React
>    has a core package (@prismata/core)
> 7. When designing blocks and screens for Prismata Rust, heavily consider
>    layouts and formats that are unfamiliar to the web but deeply familiar to
>    device users.
> 8. Prismata Rust should have an optional sound library for developers and
>    designers to utilize if needed.
> 9. Prismata Rust needs to be robust and fully-functional, so that developers
>    can use it without worrying about app-breaking bugs coming from this crate.
> 10. Prismata Rust should leverage native device APIs wherever possible.
>
> Please familiarize yourself with Rust, Prismata, and Prismata React, then
> begin designing Prismata Rust. Research whatever you need to in order to
> accomplish this task. Use all relevant skills at your disposal to accomplish
> this task. Create a comprehensive design proposal with every single detail of
> Prismata Rust designed as if it were ready to ship tomorrow, and then create a
> robust and thoroughly comprehensive development plan that includes every
> single detail necessary for our development team to create this library. If
> we have an issue with your work, we will inform you after receiving the design
> proposal.

### How each requirement is answered

| # | Requirement | Design file |
|---|---|---|
| 1 | Framework-agnostic | `design/00-overview.md` §3–§4, `01-architecture.md` |
| 2 | A comparable number of components | `design/05-components.md`, `disposition.md` |
| 3 | Native device integration; not copies of web components | `design/05-components.md` §1–§2, `04-platform-integration.md` |
| 4 | Native capability for the materials | `design/02-materials-and-rendering.md` |
| 5 | A redesigned animation library in tiers | `design/03-motion.md` |
| 6 | A core crate | `design/01-architecture.md` §2.1 |
| 7 | Device formats for blocks and screens | `design/06-screens-and-blocks.md` |
| 8 | An optional sound library | `design/07-sound-and-haptics.md` |
| 9 | Robust | `design/09-robustness-and-quality.md` |
| 10 | Native device APIs | `design/04-platform-integration.md` §4 |

### Rulings on this brief

**Ruled on 2 December 2026.** The eleven decisions of
`design/00-overview.md` §6 were presented to Meridian in the working session,
each with its recommendation and what happens if it is declined. Meridian's
reply, in full:

> Confirm all

Each decision is therefore ruled **as recommended**. What was put, and so what
was confirmed:

| # | Decision | Ruled, 2 December 2026 |
|---|---|---|
| D-1 | Platform scope and the overlap with the other libraries | All eight systems: Windows, Linux, macOS, iOS, iPadOS, tvOS, Android and Android TV. The overlap with Prismata SwiftUI, Compose and React Native is accepted |
| D-2 | A hosted library that owns its components | Yes. The library owns components, layout, paint and the accessibility tree, and wraps maintained crates for everything below them. No toolkit is chosen |
| D-3 | System backdrops | Three bounded uses: wallpaper influence under Plastic, the compositor's blur for a surface that leaves the window, and window activation. Each is compared with the approved baseline before it ships |
| D-4 | The name | Prismata Rust. The crate is `prismata`, with a `prismata-*` family beneath it |
| D-5 | The licence | `MIT OR Apache-2.0` |
| D-6 | Native catalogue entries and blocks | The 30 native components and 16 native blocks are accepted for core's catalogue, for every platform library to weigh |
| D-7 | Motion tiers and new recipes | The four tiers and the 11 new recipes are accepted for core's motion data |
| D-8 | Sound and haptic recipes | Accepted as core data |
| D-9 | The television focus treatment | The contract's focus ring plus a lift of the focused item, within the existing travel limits |
| D-10 | The device matrix for evidence | The matrix of `design/09-robustness-and-quality.md` §7, as proposed |
| D-11 | Who owns the library | One foundation squad first, then three squads working component slices in parallel |

**What this ruling replaces.** D-1 replaces the Windows and Linux scope and the
platform split of PD-1 to PD-4 as they applied to Rust. D-2 replaces Q-1's "one
toolkit" and closes H-02 as a choice; its findings remain evidence. D-3
replaces "never Mica, Acrylic or compositor blur" for those three uses only.
D-4 replaces the name in PD-8.

**What this ruling does not cover.** It rules on the eleven items as they were
presented, and nothing else:

- **Core has published nothing yet.** D-6, D-7 and D-8 accept the proposals.
  The entries, recipes, tiers, sounds and haptic patterns still reach the
  library only when core publishes them (`export-needs.md` X-3 to X-8, through
  plan entry P-1), and no value is typed into the library meanwhile.
- **D-10** approves the device matrix. The minimum system versions for Windows,
  Linux and tvOS, which plan entry S-11 proposes, are not yet ruled.
- **D-11** confirms the shape of the team. The headcount, sizing and timeline in
  `development-plan.md` §3 and §4 were not put for ruling and remain the plan's
  estimate.
- **The device forms** of the 284 existing entries and the six "not applicable"
  proposals are ruled in plan entry S-12.
- **The questions for core**, Q-1 to Q-8 in `export-needs.md`, stay open. D-3
  answers Q-5 in principle and D-9 settles the treatment Q-7 asks about; whether
  each needs its own approved baseline image is still a question.
- **The names are not reserved.** Nothing is claimed on crates.io and no
  repository exists. Reserving them is an action for a person with Meridian's
  account (plan entry M-0).

## Go-ahead to begin the plan (2 December 2026)

Given by Meridian Digital in the working session, verbatim:

> Hello, you are a software developer working for Meridian Digital, with the
> goal of helping us extend and improve our in-house design system titled
> Prismata. We had an independent team design and create a development plan
> for Prismata's Rust component library, titled Prismata Rust. Please
> familiarize yourself with Prismata, this parent folder, Rust, the design and
> development plans inside the Prismata Rust folder (prismata-rust), and all
> other requirements of this project, then use any and all skills at your
> disposal to begin working through the design and development plans.

**This session's reading.** The plan's spike phase (S) begins. Spike code
lives in `spikes/<entry>/`, outside any future workspace, and is thrown away as
the plan requires. Findings go to `docs/spikes/`. The go-ahead does not cover
what plan entry M-0 reserves for a person with Meridian's account: no
repository is created on GitHub and no crate name is claimed on crates.io.
Core and Prismata React are still not edited from here. The development plan
itself is left as written (the user's instruction of 2 December 2026); each
entry's progress is recorded in its spike file and in a status line in
`handoff-entries.md`.

## Development without test devices (2 December 2026)

Given by Meridian Digital in the working session, verbatim and in full:

> Walk us through creating the GitHub repository and reserving crate names on
> crates.io, we don't have the listed hosts for testing so you will have to
> develop for them without having testing devices on-hand (adjust your
> requirements to allow this with the caveat that beta testers of release
> binaries targeted for platforms we don't have test-ready hosts for will serve
> as testers and development should not wait for them), elaborate on S-10, and
> present the S-11 and S-12 decisions here for us to rule on.

And, sent during the same turn:

> Side note, we have created an empty prismata-rust repo on GitHub

### What it rules

| Item | Ruled, 2 December 2026 |
|---|---|
| Test hosts | Meridian does not have the hosts of the device matrix. The library is developed for every system without devices in hand |
| Who tests those systems | Beta testers of **release binaries**, for each platform with no test-ready host |
| Whether work waits for them | **No.** "Development should not wait for them." Beta testing runs alongside development and its findings come back as defects |
| The requirements | To be adjusted to allow this. The adjustment is [`development-plan.md`](development-plan.md) §12 ("Evidence without devices"), applied to every entry, milestone, gate and design section that required a device |
| The repository | Meridian created `boomerbowser/prismata-rust` on GitHub, empty and public (read with `gh` on 2 December 2026: created 17:13 UTC, no commits, no licence) |

**What this ruling replaces.**

- The plan's global constraint "Evidence from release builds, on devices. A
  simulator shows layout; only a device shows a renderer."
- D-10's use of the device matrix as the condition every entry, milestone and
  slice waits on. The matrix stays as the **target** set beta testers cover;
  it no longer gates development.
- The user's earlier instruction to leave the development plan as it is, for
  the parts this ruling asks to be adjusted, and only those.

**What this ruling does not cover.**

- Who the beta testers are, how many, and on which devices. Meridian supplies
  them.
- The developer accounts and signing that distributing release binaries needs
  (Apple's TestFlight and notarisation, an Android channel, Windows signing).
  Put to Meridian as decision S11-4.
- The floors of S-11 and the applicability rows of S-12. Presented in the same
  turn, still to be ruled.
- Whether 1.0 may ship with a system whose only evidence is beta testing. 1.0
  stays Meridian's call (M7).
- Creating or changing anything on GitHub or crates.io. The walkthrough
  describes the steps; a person with Meridian's accounts takes them, or tells
  this session to take the GitHub ones.

### M-0 progress (2 December 2026)

Given by Meridian Digital in the working session, verbatim:

> No need for the walkthrough, we have created the GitHub repo and run cargo
> login with our API token

**Reading.** The repository exists and a crates.io token is stored on this
machine by `cargo login`. That makes the first push and the placeholder crates
possible from this session. Both are public and the second cannot be undone
after 72 hours, so this session prepares them locally (`reserve/`, dry runs,
a local first commit) and pushes or publishes only on Meridian's explicit word.
`docs/m0-walkthrough.md` stays as the record of the steps.

## Native materials (2 December 2026)

Given by Meridian Digital in the working session, verbatim and in full, in
reply to the question "Shall I push the repository to
`boomerbowser/prismata-rust` and then publish the 24 placeholder crates with
your stored token?":

> Yes, but a note about S-6: A platform's native materials are to be used to
> enhance the look of Prismata with a native flair. If at any point in time a
> native material falls too far outside of the scope of Prismata's material
> specifications, either find a way to adjust that material's rendering or
> replace it with the corresponding Prismata material. To that end, Prismata
> Rust should be able to render it's materials on native devices, whether its
> as a fallback or the intention.

### What it rules

| Item | Ruled, 2 December 2026 |
|---|---|
| M-0 | "Yes": push this folder to `boomerbowser/prismata-rust`, then publish the 24 placeholder crates of `reserve/` with the token Meridian stored |
| S-6 (design 00 §2) | **Changed.** A platform's native materials (Liquid Glass, Fluent's Mica and Acrylic, macOS visual-effect materials, a Wayland compositor's blur) are used to give Prismata's materials a native flair |
| The limit | A native material that falls too far outside Prismata's material specification (CONTRACT §2 and the surface's recipe) has its rendering adjusted until it fits, or is replaced by the corresponding Prismata material |
| The guarantee | Prismata Rust renders every one of its materials itself on every native device, as the fallback or as the chosen path |

**What this ruling replaces.**

- S-6's reading "Liquid Glass, Material You surfaces and Fluent materials are
  never substituted for a Prismata material", for Prismata Rust.
- D-3's limit of system facilities to three bounded uses. The three uses stay;
  native materials may now also render a Prismata surface (design 02 §11).
- For Prismata Rust only, programme rule 3's "substituting one is a
  departure" (`../archive/prismata-sister-libraries/README.md`): Meridian has approved
  the departure, within the limit above.

**What this ruling does not cover.**

- How far is "too far". This design proposes the measure (design 02 §11.3):
  core's existing floors decide automatically, and each native mapping passes
  a designer's capture review per system and per major version of the system.
  A numeric tolerance per quality would be a value, so it is asked of core
  (`export-needs.md` X-15) and none is typed in meanwhile.
- The other sister libraries (SwiftUI, Compose, React Native), whose plans
  still carry programme rule 3 as written (`export-needs.md` Q-9).
- Core's files. CONTRACT §2 already allows native optics ("a native renderer
  is not obliged to reach the same result the same way"), so nothing in core
  contradicts the ruling.
- The S-11 and S-12 decisions, still open.

## S-11 and S-12 rulings (2 December 2026)

The decisions S11-1 to S11-5 and S12-1 to S12-4 were presented in the working
session, each with its recommendation and its fallback
(`s11-s12-decisions.md`). Meridian's reply, verbatim and in full:

> We accept your recommendations for the S-11 and S-12 rulings, please set up
> branch rules for the main branch of prismata-rust, and then continue through
> implementing Prismata Rust

### Rulings on these decisions

| # | Ruled, 2 December 2026, as recommended |
|---|---|
| S11-1 | Windows floor: Windows 10 22H2 and Windows 11, x64 and Arm64 |
| S11-2 | Linux floor: glibc 2.34 or later; a Wayland compositor with `xdg-shell`, or X11; a Vulkan 1.1 or OpenGL ES 3.0 driver, else the software path |
| S11-3 | tvOS floor: tvOS 17 |
| S11-4 | Beta accounts: an Apple Developer Program membership (TestFlight, notarisation); signed APKs for Android without a Play account; unsigned Windows and Linux beta builds, with a Windows code-signing certificate before 1.0 |
| S11-5 | A system reaches 1.0 only with a beta report from one current and one older device and no open blocker from either; otherwise it ships labelled preview |
| S12-1 | `no-ssr`, `ssr-provider`, `global-styles` and `router-provider` are not applicable (with `terminal` and `border-beam`, already so in core) |
| S12-2 | `anchor`, `nav-link`, `portal`, `visually-hidden`, `skip-link`, `click-away` and `animate-on-scroll` are re-expressed; `native-select` is delegated |
| S12-3 | The 45 television forms and one compact form marked "not offered" are not offered |
| S12-4 | Every other form cell of the 270 built entries stands as written in `disposition.md` |

**What this ruling replaces.** Nothing earlier: these decisions were open.

**What this ruling does not cover.**

- Who holds the Apple membership and the Windows certificate, and when. The
  ruling accepts the need. A person with Meridian's accounts sets them up.
- Whether core's catalogue should carry device classes per entry (Q-8). S-12
  rules this library's forms only.
- The branch rules and the start of implementation, which are instructions
  rather than rulings on a decision: carried out as `development-plan.md`
  §8 describes, and recorded in `handoff-entries.md` (M-0, F-00, F-01).

## Working while CI is down (2 December 2026)

Given by Meridian Digital in the working session, verbatim:

> Move forward while CI is down, unfortunately we can't rely on GitHub's
> tooling at the moment.

**Reading.** GitHub reported a major outage of Actions from 16:26 UTC on
2 December 2026, so no CI run could start. Until it recovers, a pull request is
merged on the **local equivalent of every CI job**: `cargo xtask ci` (format,
`lint-panics`, `verify-generated`, tests, `lint-tokens`, `verify-gates`),
`cargo xtask verify-supply`, the tests on 1.98, and a check of every system's
target. Its body lists those runs and their evidence stamps. Windows and Linux
runners have no local equivalent, so their first CI run, when GitHub recovers,
runs on `main`, and anything it finds is fixed in a pull request of its own.

## Q-S05-1 ruling (3 December 2026)

Q-S05-1 was put in the working session on 3 December 2026, with the S-05
finding (`docs/spikes/S-05-content-renderer.md` §9): its three options, the
recommendation (option 3) and its reasons, and the question "Do you accept
option 3 for Q-S05-1, and may I open an issue with the Vello maintainers asking
for that setting?" Meridian's reply, verbatim and in full:

> Accept option 3

### Rulings on this decision

| # | Ruled, 3 December 2026, as recommended |
|---|---|
| Q-S05-1 | **Option 3.** (1) The published release is accepted: for the Vello family, glyph tests (c) and (d) of the ledger's rule (ink within 0.92–1.08 of the reference; partly covered pixels at most 1.15 times) meet criterion 2 of design 02 §4.1. Tests (a) and (b) are recorded as a **known deviation**, caused by `vello_common`'s fixed 0.25 px flattening tolerance. The ledger's rule stays as written. (2) Alongside, a setting for the flattening tolerance is pursued upstream, so Prismata can tighten it for small text and re-measure |

**What this ruling replaces.** Nothing earlier: the question was open.

**What this ruling does not cover.**

- The rest of S-05's done-when: the Pixel's Vulkan and OpenGL ES runs (E4) and
  the low-end phone's frame time (S-04). S-05 stays open on those, under the
  device ruling of 2 December 2026.
- The text of anything posted upstream. Before this session could ask, an issue
  for this setting was already open: linebender/vello#2036 (opened
  29 October 2026 by another user; a maintainer agreed to a `RenderSettings`
  parameter on 3 November; no pull request yet, read 3 December 2026). Adding
  to it is a different act from opening an issue, so the drafted comment
  (`docs/upstream/vello-2036-comment.md`) is posted only on Meridian's word.
- A fork of `vello_common`. Q-5 allows one only while a change is under
  upstream review, and none is asked for here.
- Tightening the tolerance in Prismata: that waits on a published release that
  carries the setting, and is then a re-measure under S-05's rule.

## Revising the plan for core 4.0 (21 December 2026)

Core 4.0.0 was released on 20 December 2026 and is `latest` on npm. This
library's design, disposition and plan read core 3.2.1 (`8f8dfe1`). Meridian's
instruction, verbatim and in full:

> Remake the Rust library's implementation plan(s) to support Core 4.0, we will have a separate agent work through the plan(s)

### What it rules

- The development plan (`docs/development-plan.md`) and its entries
  (`docs/handoff-entries.md`) are remade against core 4.0. The plan of
  2 December 2026 is superseded, not deleted.
- The remade plan is written to be worked by a separate agent.

### What it does not cover

- Every earlier ruling recorded above still stands: the brief and rulings of
  2 December, the device ruling, native materials, S-11 and S-12, Q-S05-1, and
  the unposted vello#2036 comment (Meridian: "Not now").
- The design files are not rewritten by this instruction. Where 4.0 makes a
  design section out of date, the remade plan carries an entry that revises it
  against 4.0 before anything is built on it.
- Who starts the entries, and when, follows Meridian's word: "we will have a
  separate agent work through the plan(s)". The session that remade the plan
  started none.

### Rulings on this brief (21 December 2026)

The four questions of the plan's §13.3 were put in the hand-over of PR #19,
each with its recommendation and its fallback. Meridian's reply, verbatim and
in full:

> Merge it, and 1: The agent designs and draws them as part of the realignment step, or has the core session draw them. 2: Recommended. 3: Propose native values first as operating systems have desktop environments and other useful features like native GPU integration & tooling that make reproducing Prismata's baseline easier than it was to do on web. 4: the agent is expected to complete this task themselves.

| # | Question put | Ruled |
|---|---|---|
| 1 | Who draws the additions for native systems, television, sound and haptics (X-3 to X-8, Q-7) in the baseline, and when? Recommended: Meridian's design team, after M4 | Declined as put. The agent working this plan designs and draws them as part of the realignment step, or has the core session draw them. The plan reads "the realignment step" as the U phase and adds U-8 for it |
| 2 | Who proposes the six registers' role mappings and techniques? Recommended: P-3, from S-01, S-02, S-09 and S-14 evidence, as one pull request to core for Meridian to rule | Recommendation confirmed |
| 3 | Which tolerance native conformance uses until one is ruled (B-7). Recommended: the web's P-51 A as provisional numbers | Declined as put. Native values are proposed first, because the operating systems' desktop environments, native GPU integration and tooling make the baseline easier to reproduce than on the web. The web's tolerances are not used as a stand-in |
| 4 | Sizing and headcount. Recommended: size by entries, rule on people when a team joins | The agent is expected to complete the plan itself |

**What these rulings replace:** the 2 December team plan's assumption that
people work the slices (D-11's squad shape stands only for a team that may
join later), and the B-7 default that the first platform to reach conformance
(the web) proposes the numbers every library uses, for this library's native
systems only.

**What these rulings do not cover:**

- Approval of the drawings. Under R-28 and Sketch-first, U-8's boards are
  approved by Meridian before the record, core or this library builds on them,
  and the documents are committed only at a build Meridian approves.
- The mappings themselves. P-3's pull request is still opened on Meridian's
  yes and its mappings stay `proposed` in core until Meridian rules them.
- The native tolerance values. U-7 proposes them; Meridian rules them.
- Whether the agent may use subagents or other threads. The ruling says the
  agent completes the work; it does not say how.
- Any other library. These rulings are for Prismata Rust.

## Rulings on the implementation agent's questions (21 December 2026)

Three questions were still open when the implementation agent started. They
were put to Meridian in the working session as one multiple-choice batch. The
answers, verbatim:

> 1 · Helpers: "A: One at a time (Recommended)"
>
> 2 · The select's 'short plain list': "A: Draw it in U-8 (Recommended)"
>
> 3 · macOS CI runner: "No CI runner"

| # | Question put | Ruled |
|---|---|---|
| I-1 | May the agent use sister sessions or subagents? The 21 December ruling did not say | At most one sister session at a time, on files apart from the agent's own (U-8's drawings may go to core's session). The agent reviews and merges its pull requests |
| I-2 | How is the `select`'s "short plain list" threshold set? S-12 ruled the form cells as written and never set a number, and the baseline draws no native picker | U-8 draws the native select form with its threshold, and Meridian rules on it with those boards. Until then `select` always uses Prismata's own sheet or menu; `native-select` stays the system picker |
| I-3 | What does a pull request do when GitHub assigns no macOS runner? | Put as "re-run once, then merge on local gates" (recommended) or "wait for a hosted run". Answered in Meridian's own words: "No CI runner". Read by the agent as: a pull request does not wait for, or re-run, a hosted macOS runner; the macOS gates run on this Mac and are listed in the pull request. Whether to remove the hosted macOS job from the workflow was not asked, and is not done |

**What these rulings do not cover:** the design of U-8's native select form,
which Meridian rules on with the boards; any Linux or Windows runner.

**I-3, followed up (21 December 2026).** The `main` ruleset requires every
check, so a pull request whose hosted macOS job is still queued cannot merge.
Meridian was asked: "May I merge such PRs with GitHub's administrator override
(gh pr merge --admin)?" Answer, verbatim:

> Yes, admin merge (Recommended)

Ruled: when only the hosted macOS job is unfinished and the same gates passed
on this Mac, the agent merges with `--admin` and lists the local runs in the
pull request. Nothing else is bypassed: a failing Linux, Windows, MSRV, target
or supply job still blocks.
## Naming outside platform materials (21 December 2026)

Meridian ruled that Prismata never names Microsoft Mica, Microsoft Acrylic or
Apple Liquid Glass as inspiration, in docs, token data or code names
(Continuity c52z8; core pull request boomerbowser/prismata#70). Two sessions
relayed it here. This library's design and spike S-14 also name the systems'
own material APIs as native rendering paths, so one question was put to
Meridian: "May Prismata Rust name an operating system's API where the library
calls it?" Answer, verbatim:

> API name only (Recommended)

| # | Ruled |
|---|---|
| N-1 | An operating system's material API may be named only as the API's name in code and in S-14's evidence, never to describe Prismata's materials. Prose says "the system's window backdrop" |

**Carried into:** the hand-written docs in U-2. Generated code, the vectors and
the ports keep core's names until a core release carries #70's renames
(`frostBlur`, `frostSaturation`, `plasticInactive`, the removed `--pr-acrylic-*`
and `--pr-mica-inactive`). They then move with the follow-core update.

## Testing on this Mac until 1.0 (21 December 2026)

Given by Meridian in the working session, verbatim:

> We wont have many development devices to run tests and checks on, so work with this Mac for now and we'll spin up virtual environments for you to test with at a much later date after Prismata Rust 1.0 has been released. In the meantime, we will use beta testers post-release of the first alpha

### What it rules

| # | Ruled |
|---|---|
| T-1 | Until Prismata Rust 1.0, device testing and checks run on this Mac. That includes the iOS, iPadOS and tvOS simulators and the Android emulator, which run on it |
| T-2 | Virtual environments for testing are set up by Meridian after 1.0, not before |
| T-3 | Beta testers start after the first alpha is released (`0.1.0-alpha`, milestone M3), not with each slice before it |

**Reading.** "Work with this Mac" is read as the device tier (E4 in plan
§12). GitHub's hosted runners (E2) are CI, not test devices, and keep running.

**Two follow-up questions, the same day.** Asked whether the Pixel 6 Pro of
plan §12 stays in hand, Meridian answered "Yes, Pixel stays": Android device
checks run on it, beside this Mac. Asked whether the hosted macOS job should
stop blocking merges, since the admin override cannot pass a ruleset with no
bypass list, Meridian answered "You drop it from required (Recommended)": Meridian
removes `Gates (macos-latest)` from the `main` ruleset's required checks on
GitHub. The job still runs when a runner is free, and the agent merges on this
Mac's gates. This supersedes the `--admin` route of I-3's follow-up, which the
ruleset does not allow.

**What it replaces:** plan §12's assumption of a beta build at the end of
every slice before M3, and any plan to set up virtual machines before 1.0.

## Native tolerances and GStreamer (21 December 2026)

Put in the working session as two multiple-choice questions, each with a
recommendation. The agent had missed the second in its first batch; it was
marked open in `dependencies.md` and F-00's Status. Answers, verbatim:

> Native tolerances: "A: Use now, rule at M2 (Recommended)"
>
> GStreamer: "A: Keep Q-3 as it is (Recommended)"

| # | Ruled |
|---|---|
| N-2 | `verify-appearance` uses the proposed native tolerances, marked `proposed`: values exact; depth within 1.0 L* in light and 1.5 in dark; glass and overlays within 0.5 of 255 levels. The agent brings measured numbers and side-by-sides at M2 (first light), and Meridian rules the values then |
| N-3 | No GStreamer in Prismata's crates: Q-3 stands, without an exception for a copy installed on the system. On Linux, media components take a player the application supplies; other systems use their own engine |

**Carried into:** `conformance/native-tolerances.json` and `evidence-plan.md`
(U-7); `dependencies.md`, F-00's Status, and design 01 and 04's media rows.

## U-8's boards, first ruling (22 December 2026)

The native, television, motion, sound and haptic boards were put to Meridian
as one batch of four question cards. Answers, verbatim:

> Native entries, blocks and motion: "Approve as drawn (Recommended)"
>
> When select opens the system's own picker: "Up to 7 plain options (Recommended)"
>
> Television: "Approve as drawn (Recommended)"
>
> Sound and haptics: "Entirely redo the sounds to imitate the real sounds emitted by our materials in real life"

| # | Ruled |
|---|---|
| U8-1 | The 29 native entries, 16 blocks and 11 recipes go into the baseline as drawn |
| U8-2 | `select` opens the system's picker for up to 7 plain options, Prismata's sheet or menu for 8 to 12 or for anything richer, and a full-height list with a search past 12. This settles I-2 |
| U8-3 | Room distance is one factor of two on a 1080-line television. Focus is the ring, a rise of 8 (4 in a panel, none in a bar) and the hover swell, with no enlargement. This settles Q-7 |
| U8-4 | The first sound set is withdrawn. Each cue is redone as the real sound of its material |

**What these rulings do not cover:** the second sound set, which Meridian has
yet to hear; the haptic patterns, which shared the fourth question and were
not mentioned; and opening the pull request to core.

**On the second sound set, the same day.** Meridian, verbatim:

> Your proposed sounds have the right idea, but need to be softer and MUST communicate in an auditory manner the intent of any given action to the user as if it was an action they were performing in real life (research Foley Sounds in movies to get a better understanding of how one sound can trick the brain into hearing another, and how sound can trick the brain into perceiving an experience)

| # | Ruled |
|---|---|
| U8-5 | The sounds keep U8-4's direction, are softer, and each says what the person did as a real action would. The third set follows Foley's method and waits to be heard |

**On the third sound set and the motion, the same day.** Meridian, verbatim:

> Make the wind-like sounds for dragging and transition states about 25% quieter without affecting any of the other sounds (exclude the "Pick it up and put it down" and "A sheet" examples from this entirely) and then it's perfect.
>
> Side note, we fully approve of your proposed animations, so you can consider the entire Motion section ruled and approved

| # | Ruled |
|---|---|
| U8-6 | The third sound set is approved with one change, made: the travel noise in `select`, `toggle-on`, `toggle-off`, `detent`, `limit`, `focus`, `arrive`, `success` and `danger`, and under a slider or a swiped row, is at 75% of its level. Every contact, `lift`, `drop`, `present`, `dismiss`, and what a carried item or a sheet sounds like are unchanged |
| U8-7 | The 11 motion recipes are approved, having been seen moving |

**Still not ruled:** the haptic patterns, and the board of motion tiers and
device profiles (X-5), which no question named.

**On haptics, devices, core and the sound libraries, the same day.** Meridian, verbatim:

> Haptics: "Haptics for all the platforms that support them, comprehensively drawn"
>
> Motion by device: "Approve as drawn (Recommended)"
>
> A pull request to core with the approved additions: "Yes, open it (Recommended)"
>
> The proposed sound library is perfect, make it's overall volume and the volume of all of it's elements configurable, make a second sound library of much softer, gentler sounds that are quieter and more pleasant to the ear for people with misophonia or people who are uneased by the realism of our main sound library, then and only then you can consider the sound requirements to be complete. Also make sure all platforms have optional access to Prismata's sound libraries

| # | Ruled |
|---|---|
| U8-8 | The motion tiers and device profiles are approved (X-5) |
| U8-9 | The main sound library is approved. Sound is complete only with every volume configurable, a second gentle library, and optional access on every platform |
| U8-10 | Haptics are drawn for every platform that supports them |

**Where these stand:** all three are built in
[core's pull request 95](https://github.com/boomerbowser/prismata/pull/95). Until core
releases them, this library builds nothing on them.

**On the gentle library, picking up, and haptics, the same day.** Meridian, verbatim:

> For drag-and-drop on the Main sound library, we would prefer the "picking up" sound to sound less like the releasing of suction and more like the lifting of an object (try to be easy with the wind-like sounds though). Gentle library is approved, make a preview page for haptics and then once approved, merge #95

> The haptics need more range, depth and variety to them, try to apply the same philosophy to haptics that you applied to the main sound library, but make the haptics much more pronounced and distinct where they need to be, and also much more gentle (yet also distinct) where they need to be.

> We love this version of the haptics, please refine them some more so they feel fully integrated with the sounds and animations (same thing goes if the sounds and animations need any refinements to feel integrated, theres an agent working on core that you can message) and then they're approved

| # | Ruled |
|---|---|
| U8-11 | The gentle library is approved. Picking up sounds like lifting an object, with little travel noise |
| U8-12 | Haptics have the main sound library's range and method, and are approved once they land with the sound and the animation. They do: a contact waits for its animation to arrive (core's `lands` and `arrivals`) |

U-8 is ruled whole.

## Neumorphism and growing components (22 December 2026)

Meridian, on the preview page for touch, sound and motion, verbatim:

> The animations in this example seem to have lost almost the entirety of their neumorphic effects, which are drawn in the baseline and should not be disturbed. If anything, they should be enhanced, refined, iterated and improved on. Please review Prismata Rust and alert your sister sessions that are working on Prismata’s core and other component libraries to do the same so that this does not happen again. Prismata’s adherence to the adoption of neumorphism is an extremely important tenant that distinguishes prismorphism as more than simply a way of blending glassmorphism with Material Design principles. The neumorphic effects in Prismata are what make the materials feel alive (aside from the material effects themselves and how they influence Prismata’s sounds, haptics, and motion), and most importantly what makes Prismata feel responsive to the user. It is also our chosen elevation style, is essential to readability, etc etc.

> The loading and success buttons (as well as elements and components like it that need to be resized to fit elements and sub-elements that aren’t always visibly present within the element and/or component) are supposed to grow and shrink to accommodate their appearing and disappearing sub-elements. This is drawn in the baseline, should be included in core, and appears to be missing entirely from the component library. We are deeply, deeply concerned. Please remedy this immediately (contact your sister sessions with this top-priority task), make sure something like it doesn’t happen again, and ensure that every effect like this is drawn in the baseline and included in core, so that there isn’t another downstream disaster like this again.

| # | Ruled |
|---|---|
| N-3 | Every animation keeps the neumorphic edge moving with the material |
| N-4 | A component grows and shrinks with the sub-elements that come and go in it; every such effect is drawn in the baseline and carried by core |
| N-5 | Every change flows baseline first, then core as needed, then the library as needed |
| N-6 | The baseline and core are deliberated by Meridian with the Core & Baseline agent only. This library builds what core has released to it, and reports needs and defects |
| N-7 | Neumorphism stays balanced with the glass, as the baseline draws it, and nothing regresses without Meridian's explicit approval |

On N-5, the same day, verbatim:

> These are great, but nowhere near as smooth and refined as they used to be. Ensure that these changes are coming first from the baseline, then from core as needed, and then in your specific component library as needed. That is the flow all changes in Prismata should follow at all times, ensure it is enshrined as such so that no agent can make this mistake again.

**The review of this library.** The motion engine carries the bend, depth and tint, equal to core's
frame for frame, and the loading recipes' own clocks. No component exists yet, so none has lost
either effect. The design was silent on both: design 05 described loading as an indicator with no word
on the room it needs. Design 03, 05 and 09 now state both rules, two gates are added, and a test pins
the recipes whose edge core leaves still.

On N-6 and N-7, the same day, verbatim:

> this proposed new Switch design is hideous (too much neumorphism, not balanced with glassmorphism and limited Material Design principles like the rest of the baseline)

> Prismata should never regress unless we (Meridian) explicitly approve it.

> You shouldnt even have material to present us with in this preview page until its been drawn in the baseline, accepted into core by us after deliberation with the Core & Baseline agent (not you, you are the Rust agent), and then made available to you through core.

## The registers, and television (23 December 2026)

P-3 was put to Meridian as one batch of three question cards, from
`register-proposal.md`. Answers, verbatim:

> Screen-reader roles for Windows, Linux, Android and television: "Rule them as proposed (Recommended)"
>
> System blur for Frost and Resin over content an application cannot read: "Yes, the same as SwiftUI (Recommended)"
>
> Television entries, where Prismata Rust and Prismata SwiftUI both leave out 29 and differ on 26: "They should both include the 29 entries, as they wouldn't be present in any component libraries otherwise. If this is about the earlier accessibility ruling, we figured you'd either write their extended functionality by-hand or list them as exceptions to our accessibility rules"

| # | Ruled |
|---|---|
| P3-1 | The roles for Windows, Linux, Android and television are ruled as proposed: what a component reports, whatever draws it |
| P3-2 | Frost and Resin are Prismata's own over what the library draws, and `native-adjusted` over content an application cannot read, on macOS, iOS and tvOS |
| P3-3 | The 29 entries that both libraries left out of television are included in both. What a remote cannot do in the usual way is written by hand, or listed as an exception to the accessibility rules |

**What this ruling replaces.** S12-3, for those 29 of its 45 television forms.

**What this ruling does not cover.** The 26 entries that only one of the two libraries
leaves out. The answer's reason, that an entry would be in no library otherwise, does not
apply to them, so each library keeps its own ruling.

**Carried into:** `tools/disposition.txt` (29 forms and their exceptions),
`register-proposal.md`, and design 08 §2.

## Pointer states, kerning and the knob (28 December 2026)

Asked by the Core & Baseline agent and recorded in core's `baseline/REVIEW.md`, where each
question is given in full. The answers that bind this library, verbatim:

> Hover on 52 components: "Approve all seven families (Recommended)"
>
> A pressed navigation link, rail entry and dock destination: "Approve as drawn (Recommended)"
>
> The rail's entry: "No raised pill (Recommended)"
>
> Hovered primary and secondary buttons in light mode: "4% darker (Recommended)"
>
> Kerning: "Kerning on, as platforms draw (Recommended)"
>
> The knob's pointer: "It points at the value (Recommended)"

The first four are in core 5.25.0. Until the knob is drawn again its board still shows the
pointer upright, and this library follows the ruling.
