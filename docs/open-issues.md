> **Superseded on 2 December 2026.** Meridian's brief of that date widened this
> library from a Windows and Linux desktop library on one toolkit to a hosted
> library for phones, tablets, desktops and televisions. This file is kept as
> the record of the earlier plan. Q-1 (the toolkit) is overtaken by decision D-2; Q-2 to Q-5 still stand. N-1 and N-2 are answered by the hosted design.
> What changed, item by item, is in [`docs/design/00-overview.md`](../docs/design/00-overview.md) §2.

# Open issues: Prismata for Rust

The questions this plan cannot answer, and, once the design phase runs, what it
finds. The programme-wide decisions are in
`../archive/prismata-sister-libraries/README.md` §7. The guide's own open decisions
(`libraries/rust/PARITY.md`, "Open decisions" 1 to 5) are not repeated here.
Entries below refer to them by number.

## Questions for Meridian

### Q-1 · The toolkit (the guide's decision 1)

H-02 answers it with evidence. If no candidate meets all four needs, Meridian
chooses between three options: accept the best candidate with its gaps
recorded, contribute the missing piece to that toolkit upstream, or defer the
library.

### Q-2 · Name and crate (PD-8, the guide's decision 2)

**Closed 29 November 2026.** The user ruled Prismata for Rust, which is the name
React's Platforms page already uses, with the crate `prismata`. It was unclaimed
on crates.io that day. Nothing has been reserved; the team claims it when it
creates the repository, and if it has been taken by then, the name comes back
to the user. Core records the ruling in the guide on `main` at `b0e0896`
(core PR #10).

### Q-3 · Slint's licence

**Closed 29 November 2026.** Slint is offered under GPL-3.0, under a
royalty-free licence with conditions, or under a commercial licence. The user
ruled it out of H-02: the first two would pass their terms to every application
built on Prismata for Rust, and the third is paid. If Slint's licensing changes,
it can come back as a new question.

### Q-4 · Where the Rust plan lives

**Closed 29 November 2026.** The guide was rebased onto 3.1.0 and merged as core
PR #9 (`d35b7ea`), and this folder points at `main`. Its registry entry reaches
published consumers, including the preview site's Platforms page, with the next
core release.

### Q-5 · May the library depend on a fork?

**Closed 29 November 2026.** The user ruled no, unless the change is on its way
upstream. The library depends on published toolkit releases. A fork is allowed
only while its change is a pull request the toolkit's maintainers are
reviewing, and the library returns to the release once it lands. Core records
the ruling under the guide's open decision 1 on `main` at `0daaf9e` (core
PR #12).

The question came from the H-02 paper pass: AccessKit is in System76's fork of
iced (by reports) and on GPUI's unreleased `main`, and in-window blur is in
several GPUI forks. Under the ruling, none of those is a dependency as it
stands. iced and GPUI stay held, and get test screens only if egui and Masonry
both fail. A fork's change that is under upstream review can be used while the
review runs.

## Found by the design phase

Entries are numbered from N-1, and H-00 to H-06 add to them.

### N-1 · No candidate documents reading what is behind a widget (H-02 paper pass)

None of the four toolkits documents a way for a widget to read what has
already been drawn beneath it. The library blurs in its own wgpu pass (§2.2),
so each test screen checks whether the toolkit's paint can be split or hooked
at a material surface. The system's window backdrop and compositor blur stay ruled out. If no
hook exists, the library adds one to the toolkit's renderer or contributes it
upstream. This is Q-1's "contribute the missing piece" branch.
H-00 measures the cost. Source: `spikes/H-02-toolkit.md`.

### N-2 · egui has no bidirectional algorithm yet (H-02 paper pass)

egui 0.37 shapes Arabic but does not reorder mixed-direction rows. The fix,
egui PR #8818, has been in review since 14 November 2026. If egui is chosen,
reviewing or finishing that PR is part of the work, not a fork. Source:
`spikes/H-02-toolkit.md`.

### N-3 · `accesskit_macos` names the heading role wrongly (S-01)

`accesskit_macos` 0.27.3 reports `Heading` where macOS expects `AXHeading`
(`src/node.rs`, line 125), so VoiceOver may not offer headings to move between. The
fix is one word. It goes upstream only on Meridian's word; until it is released,
F-11's gate on macOS lists the role as a known difference.

### N-4 · A tap that starts work within one frame (from Prismata SwiftUI)

There, a press, a release and the start of loading in the same frame skipped the
button's growth. F-08 tests it: states reached within one frame still play
the change from what was last drawn.

### N-5 · winit has no scenes on iOS (S-02)

iOS 27 stops an application built with its kit that has no scene, and neither winit
0.30.13 nor 0.31.0-beta.5 has one. The library does not use winit on iOS, so nothing
waits on it. Reporting it upstream needs Meridian's word.

### N-6 · `accesskit_android` gives no headings and no list positions (S-02)

`accesskit_android` 0.10.0 never calls `setHeading` or sets collection information.
TalkBack cannot move between headings, and does not say "1 of 3". The library's view
adds both to each node (F-11). A contribution upstream needs Meridian's word.

### N-7 · Debug names crash the Android TV image's Vulkan driver (S-03)

In a debug build wgpu names its objects, and the driver in Google's Android 16
television image (`vulkan.ranchu`) crashes on the call. F-06 asks for no names unless
the application does. It is an emulator's driver; whether any device has the fault is
unknown.

### N-8 · Loading from a texture passed to a function crashes a Mali driver (S-05)

The Pixel 6 Pro's Vulkan driver (Mali-G78, v1.r54p2) crashes while it builds a pipeline
whose shader calls `textureLoad` on a texture that came in as an argument. `vello_gpu` 0.4.0
does this. Through OpenGL ES the same shaders work, so F-06 uses OpenGL ES on Mali. Reporting
it to `vello`, wgpu or Arm needs Meridian's word.
