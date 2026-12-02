> **Superseded on 2 December 2026.** Meridian's brief of that date widened this
> library from a Windows and Linux desktop library on one toolkit to a hosted
> library for phones, tablets, desktops and televisions. This paper pass is kept as
> the record of the earlier plan. Its findings are reused as evidence by spikes S-01 to S-03 in [`../handoff-entries.md`](../handoff-entries.md).
> What changed, item by item, is in [`docs/design/00-overview.md`](../../docs/design/00-overview.md) §2.

# H-02 · The toolkit: paper first pass

**This is not the decision.** H-02 decides on what Narrator, NVDA and Orca
report on real Windows and Linux machines (HANDOFF, H-02). This first pass
scores the four candidates on paper, from their own documentation, changelogs
and trackers, read on 29 November 2026. It says which candidates are worth
machine time, and what each test screen has to prove. Slint is not a candidate
(open issues, Q-3).

Each finding has a confidence:
- **stated**: the toolkit's own docs, changelog or merged code say so;
- **reported**: issues, pull requests or downstream projects say so, and the
  toolkit's docs don't;
- **unknown**: nothing found; the test screen has to answer it.

---

## The result

**No candidate meets all four needs on paper.** Two come close enough to be
worth test screens. Two fail a need upstream today.

| Need (implementation plan §2.1) | egui 0.37 | Xilem / Masonry 0.4 | iced 0.14 | GPUI 0.2 |
|---|---|---|---|---|
| 1. An accessibility tree that Narrator, NVDA and Orca read | **Likely.** AccessKit, on by default in eframe. Docs name Windows; Linux works by reports | **Likely.** AccessKit built in. Platforms not stated in the README | **No, upstream.** No accessibility tree; the tracking issue is still open | **Immature.** AccessKit merged on `main` 27 May 2026, with open bugs; not in any crates.io release |
| 2. IME and bidirectional text | **Half.** IME on desktop not documented. No bidi algorithm; the fix is in review | **Likely.** IME through `ui-events`; Parley text. Bidi in Masonry's editor not stated | **Half.** IME since 0.14. Right-to-left "not fully handled yet" | **Unknown** for bidi. IME, as Zed is an editor |
| 3. A GPU pipeline that can blur what is behind a surface | **Not documented.** No way to read what is already drawn | **Not documented.** Vello filters, blur included, are early work | **Not documented** | **Not documented upstream.** Only the window blur, which is the compositor's; forks add in-window blur |
| 4. A way to run wgpu shaders | **Yes.** `egui_wgpu::Callback`; wgpu is eframe's default renderer | **Not documented** at widget level | **Yes.** The `shader` widget (feature `wgpu`) and `shader::Pipeline` | **Not documented.** wgpu on Linux only; DirectX on Windows, by reports |
| Maturity | 0.37.0 released 15 October 2026; frequent releases | Calls itself "experimental"; 0.4.0 released 29 October 2025, the latest on docs.rs | 0.14.0 released 7 December 2025 | Pre-1.0, "often breaking changes"; 0.2.2 released 22 October 2025, developed inside Zed |

**Next step, approved by the user on 29 November 2026:** build the H-02 test
screens for **egui** and **Masonry** first. Hold iced and GPUI unless both fail.
A fork is not a dependency unless its change is under upstream review (Q-5,
ruled the same day).

**What this means for the decision:** for need 3, none of the four documents a way
for a widget to read what has already been drawn beneath it. The library already
plans to blur in its own wgpu pass (implementation plan §2.2), so the real
question for each test screen is whether the toolkit's paint can be split or
hooked at a material surface. If it can't, the library adds that hook to the
toolkit's renderer or contributes it upstream. That is the "contribute the missing piece" branch of Q-1, and Meridian
should expect to rule on it.

---

## Each candidate

### egui 0.37

- **Accessibility, likely.** The crate docs say AccessKit "currently implements
  the native accessibility APIs on Windows and macOS", and eframe turns it on by
  default (stated). Linux is not in that sentence. But `accesskit_winit` pulls
  in the AT-SPI adapter by default (stated, AccessKit), and downstream projects
  report egui 0.37 trees in AT-SPI on Wayland. They also report that Orca itself
  was not tested end to end (reported). 0.37 added AccessKit `SetValue` and
  `ReplaceSelectedText` in `TextEdit`, and AccessKit on panel resize handles
  (stated, changelog).
- **IME not documented on desktop, bidi no.** egui has IME events and has
  improved IME handling since 0.35 (stated, changelog). The one platform-named
  entry, in 0.36, covers iOS and Android. Composition on Windows and Linux is
  not documented (unknown). There is no Unicode bidirectional algorithm. Arabic
  shapes and joins, but mixed-direction rows are not reordered (reported). The
  fix, PR #8818 "shape right-to-left text in bidi runs and place rows in visual
  order", was opened on 1 November 2026, marked ready for review on 14
  November, and has no review yet (stated). The Parley rewrite, PR #5784, is
  a draft from March 2025 (stated).
- **Blur behind, not documented.** egui turns the frame into meshes and paints
  them in one pass. A `Shape::Callback` runs your own code during that paint
  (stated, FAQ). Nothing documents reading what has already been drawn, so a
  backdrop needs the paint split around each material surface, in the library's
  own renderer (inference; the test screen confirms it).
- **wgpu shaders, yes.** `egui_wgpu::Callback` and `CallbackTrait` do "custom
  wgpu rendering in an egui app", and wgpu is eframe 0.37's default renderer
  (stated).
- **Fit.** egui is immediate mode: the interface is rebuilt every frame from
  application state. Motion bound to state still works, because the library
  integrates the spring and asks for repaints only while it runs. Whether
  "nothing moves at rest" holds without idle repaints is a test-screen
  question.

### Xilem and Masonry 0.4

- **Accessibility, likely.** Both READMEs list AccessKit "for plugging into
  accessibility APIs" (stated). Neither names platforms. AccessKit's own
  adapters cover UI Automation on Windows and AT-SPI on Linux (stated,
  AccessKit). Parley has since added "all possible AccessKit text properties"
  (stated, This Month in Linebender 25, April 2026).
- **IME and bidi, likely.** Masonry uses `ui-events`, "including IME" (stated,
  This Month in Linebender 25). Text is Parley and Fontique (stated). Parley
  describes itself as handling bidirectional layout (not re-read in this pass), but nothing found here that confirms bidi
  editing in Masonry's text input (unknown).
- **Blur behind, not documented.** Vello's image filters, blur included, had "promising
  early results" in October 2025 (stated, This Month in Linebender 22). Nothing
  newer says they shipped.
- **wgpu shaders, not documented at widget level.** Masonry "can be used with
  any windowing library which allows the window content to be rendered using
  wgpu" (stated). That is the window, not a widget, and neither the masonry nor
  the masonry_winit docs show a hook for custom wgpu content. A downstream project reports that the stock
  `masonry_winit` runner owns the wgpu surface, so a custom shader would need a
  custom runner (reported).
- **Maturity.** Xilem calls itself "an experimental Rust architecture for
  reactive UI" (stated). 0.4.0 came out on 29 October 2025, and it is still
  the latest version on docs.rs (stated, docs.rs).

### iced 0.14

- **Accessibility, no upstream.** The iced FAQ has no accessibility entry.
  Issue #552, "Implement accessibility support", is open (stated). The last
  maintainer comment, on 20 June 2024, said accessibility was "planned for the
  release after the next one" (stated). 0.14 shipped on 7 December 2025 without it
  (stated, changelog). On `master`, #552 links no pull request. "Accessibility
  support", #3281, was closed unmerged on 14 March 2026, and "draft: Accesskit
  integration", #3111, has been open since 11 November 2025 (stated, the
  tracker). System76's fork of iced, used
  by the COSMIC desktop, carries AccessKit work (reported). Downstream projects
  report that attaching AccessKit to iced 0.14 needs a patch to `iced_winit`
  (reported).
- **IME yes, right-to-left partial.** "Input Method Editors are supported since
  the 0.14 release" (stated, FAQ). On right-to-left: "the edge cases may not be
  fully handled yet… proper support is in the roadmap" (stated, FAQ). Text is
  cosmic-text, which describes itself as handling bidirectional text (not re-read in this pass).
- **Blur behind, not documented.** Nothing documents sampling what is behind a widget.
- **wgpu shaders, yes.** The `shader` widget, with 0.14's `shader::Pipeline`
  trait "for easier wgpu resource management" (stated, changelog).

### GPUI 0.2

- **Accessibility, immature.** PR #56065, "gpui: Accesskit support", merged on
  27 May 2026. It "ONLY adds AccessKit support to GPUI" (stated). A follow-up
  added `Application::inaccessible()` to turn the adapters off after nightly
  panics (stated). Open bugs include no window bounds on Linux (#67304), clipped
  elements reported as visible (#66730), and focus reported on the window rather
  than the text field on macOS (#66691) (stated, issue titles). Zed's own
  accessible mode is experimental (reported). The crates.io release, 0.2.2, is dated 22
  October 2025, seven months before the merge, so it has no AccessKit (stated,
  by the dates). Depending on GPUI's accessibility today means depending on Zed's
  git repository.
- **IME and bidi.** IME works, because Zed is an editor (inference). Bidi was
  not checked in this pass (unknown).
- **Blur behind, not documented upstream.** Upstream has
  `WindowBackgroundAppearance::Blurred`: "the contents behind the window are
  blurred" (stated). That is the compositor's, and it is ruled out as a material. Several forks add an in-window
  `paint_backdrop_blur` on Metal, DirectX and wgpu. None of them has run on real
  Linux and Windows GPUs (reported).
- **wgpu shaders, not documented.** Linux has rendered with wgpu since February 2026 (Zed
  PR #46758, "Remove blade, reimplement linux renderer with wgpu"). macOS uses Metal (stated, README). Windows renders with DirectX
  (reported, forks; the README does not name it). No element-level
  shader API is documented (unknown, not a no). The library's WGSL plan (§2.4) would need its own
  wgpu device on Windows.
- **Maturity.** "Still pre-1.0. There will often be breaking changes between
  versions" (stated, README). It is developed inside Zed's repository for Zed.

---

## What the test screens must prove

The H-02 screen is unchanged: a text field with Japanese and Arabic composition,
a list, a button and a dialog, on Windows 11 and on GNOME and KDE under Wayland.
On top of that:

**egui**
1. Orca reads every control by role, name and state on GNOME and KDE (AT-SPI is
   reported, not documented).
2. Arabic mixed with Latin in one row, on 0.37 and on PR #8818's branch. If only
   the branch passes, bidi is something to contribute upstream.
3. A material surface over a scrolling list. Split egui's paint at the surface,
   copy what is behind it, blur it in a wgpu pass, and record the frame time on
   integrated graphics.
4. A WGSL shader runs in an `egui_wgpu::Callback`, and paints only during motion.
5. Idle: no repaints while nothing moves.
6. Japanese and Arabic composition on Windows and Linux, which egui does not document.

**Masonry**
1. Narrator, NVDA and Orca on the four controls: AccessKit is stated, the
   platforms are not.
2. Arabic and Japanese composition in Masonry's text input, including where the
   IME candidate window appears.
3. A custom runner that owns the wgpu surface, draws Vello, then a WGSL pass for
   the material, in one frame. If Vello's blur filter has shipped by then, use
   it.
4. Whether 0.4.0, a year old, is still the line to build on, or `main` is
   what a library would depend on.

**Both screens**, from the guide's evidence section and platform table (added
after core's review, 29 November 2026):
1. Scaling: per-monitor DPI at 100%, 150% and 200% on Windows, and fractional
   scaling on Wayland, with no blurred text. egui draws text from a tessellated
   font atlas and Masonry through Vello and Parley, so the two may differ here.
   The 44px target is measured at each scale.
2. The desktop settings the guide maps: Windows "Animation effects",
   "Transparency effects" and contrast themes; GNOME's `enable-animations`, KDE's
   animation speed, and high contrast through the XDG portal. Record whether the
   toolkit exposes each one or the library has to read it beside the toolkit.
   Under a contrast theme the screen shows system colours, with no shadow and no
   blur.

iced and GPUI get a screen only if both of these fail. Their missing pieces
live in forks and on unreleased branches, which the library may not depend on
unless the change is under upstream review (open issues, Q-5).

---

## Sources

Read on 29 November 2026.

- egui: [crate docs, 0.37](https://docs.rs/crate/egui/latest);
  [egui-wgpu 0.37](https://docs.rs/egui-wgpu/latest/egui_wgpu/);
  [eframe 0.37](https://docs.rs/eframe/latest/eframe/);
  [changelog](https://github.com/emilk/egui/blob/main/CHANGELOG.md);
  [PR #8818, bidi](https://github.com/emilk/egui/pull/8818);
  [PR #5784, Parley](https://github.com/emilk/egui/pull/5784);
  [egui-wgpu](https://github.com/emilk/egui/tree/main/crates/egui-wgpu)
- Xilem and Masonry: [Xilem README](https://github.com/linebender/xilem);
  [Masonry README](https://github.com/linebender/xilem/tree/main/masonry);
  [masonry on docs.rs](https://docs.rs/crate/masonry/latest);
  [masonry_winit](https://docs.rs/masonry_winit/latest/masonry_winit/);
  [This Month in Linebender 22](https://linebender.org/blog/tmil-22/);
  [This Month in Linebender 25](https://linebender.org/blog/tmil-25/)
- iced: [FAQ](https://book.iced.rs/faq.html);
  [changelog](https://github.com/iced-rs/iced/blob/master/CHANGELOG.md);
  [issue #552](https://github.com/iced-rs/iced/issues/552);
  [`shader` widget](https://docs.rs/iced/latest/iced/widget/shader/index.html);
  [pull requests matching AccessKit](https://github.com/iced-rs/iced/pulls?q=accesskit)
- GPUI: [README](https://github.com/zed-industries/zed/tree/main/crates/gpui);
  [PR #56065, AccessKit](https://github.com/zed-industries/zed/pull/56065);
  [gpui 0.2.2 on docs.rs](https://docs.rs/crate/gpui/latest);
  [`WindowBackgroundAppearance`](https://docs.rs/gpui/latest/gpui/enum.WindowBackgroundAppearance.html);
  [discussion #6576](https://github.com/zed-industries/zed/discussions/6576);
  [issue #67304](https://github.com/zed-industries/zed/issues/67304);
  [issue #66730](https://github.com/zed-industries/zed/issues/66730);
  [issue #66691](https://github.com/zed-industries/zed/issues/66691);
  [commit for PR #46758, wgpu on Linux](https://git.secluded.site/zed/commit/af8ea0d6c26192c45f44f473c0d4a7d6f72ed018)
- AccessKit: [repository and adapters](https://github.com/AccessKit/accesskit)
- Reported findings (downstream issues and forks) are marked as such above. They
  point at what to test; none of them decides anything.
