# S-11 and S-12: the decisions put to Meridian

**Ruled on 2 December 2026: every decision below as recommended**
(`requirements.md`, "S-11 and S-12 rulings").

Presented on 2 December 2026, in the working session. Each row: what stood
before, what is recommended and why, and what follows if it is declined.
Meridian's ruling is recorded in `requirements.md`, verbatim, when it is
given; this file then gains a **Ruling** column.

Facts marked **reported** were read from vendors' documentation and
distributions' release notes, not from a running system, and S-11 confirms
each before it is written into the evidence plan.

## S-11 · The evidence plan

PD-2 already ruled iOS and iPadOS 17, macOS 14 and Android API 26 (design 04
§1). D-10 confirmed the device matrix. The ruling of 2 December 2026 put the
matrix in beta testers' hands (`development-plan.md` §12). What is left:

| # | Decision | Stood before | Recommended | Why | If declined |
|---|---|---|---|---|---|
| S11-1 | The Windows floor | Nothing ruled; the guide named Windows 10 and 11 | **Windows 10 22H2 and Windows 11**, x64 and Arm64 | Rust's Windows targets and wgpu's Direct3D 12 already require Windows 10 (**reported**), so supporting it costs nothing in code. Organisations on paid extended updates still run it. The system backdrop of D-3 is Windows 11 only, and Windows 10 takes the fallback the design already has | Windows 11 only. One less system for beta testers to cover |
| S11-2 | The Linux floor | Nothing ruled; the guide named GNOME and KDE Plasma, Wayland first, X11 supported | **glibc 2.34 or later** (RHEL 9, Ubuntu 22.04, Debian 12, Fedora 35 and later); a Wayland compositor with `xdg-shell`, or an X11 session; a Vulkan 1.1 or OpenGL ES 3.0 driver, else the software path | 2.34 takes in RHEL 9, the oldest enterprise desktop likely among Meridian's clients (**reported**). Fractional scaling is used where the compositor offers it and falls back to whole-number scaling | glibc 2.39 (Ubuntu 24.04 and later): newer libraries, fewer distributions |
| S11-3 | The tvOS floor | Nothing ruled; the design matrix assumed tvOS 17 | **tvOS 17**, matching PD-2's iOS 17 | One Apple floor across Apple systems. **Stated today:** Rust 1.100 ships a prebuilt standard library for `aarch64-apple-tvos` and its simulator, and the spike crates build for both | The current tvOS only: no older Apple TV to consider |
| S11-4 | Accounts for beta binaries (new with the ruling) | Nothing | **An Apple Developer Program membership** (TestFlight for iPhone, iPad and Apple TV; notarisation for macOS). **Signed APKs** for Android without a Play account. **Unsigned** Windows and Linux builds for beta, with a Windows code-signing certificate before 1.0 | Apple has no route to testers' iPhones and Apple TVs without the membership. Android, Windows and Linux can reach testers without paying anything | No Apple betas: iOS, iPadOS and tvOS evidence stops at the simulator (E3) until a membership exists |
| S11-5 | 1.0 and beta evidence (left open by the ruling) | 1.0 is Meridian's call (M7) | **A system reaches 1.0 only with at least one beta report from a current device and one from an older device, and no open blocker from either.** A system without them ships labelled preview | It keeps the brief's requirement 9 (robust) honest on systems nobody here has run | 1.0 may ship any system at E2 or E3, labelled by tier |

The membership in S11-4 is a fee for an account, not a licence on the
library's code, so the "no paid licence" rule (Q-3) is not touched. It is
listed because it is a cost Meridian has not ruled on.

## S-12 · The applicability pass

From `disposition.md` (core 3.2.1, 284 entries): 270 built with device forms,
7 re-expressed, 1 delegated, 6 not applicable.

| # | Decision | Recommended | If declined |
|---|---|---|---|
| S12-1 | **Not applicable**: `no-ssr`, `ssr-provider` (no server render in a native application), `global-styles` (no global stylesheet; the theme scope carries every value), `router-provider` (navigation is the view stack and the `Navigation` model; deep links arrive through it, so there is no URL router). Core's catalogue already marks `terminal` and `border-beam` not applicable on every platform; they are listed for completeness | Accept all four | A declined entry is built as the nearest native equivalent: a route table over `Navigation` for `router-provider`, or a theme-scope wrapper for `global-styles`. Each `ssr` entry would be an empty type that does nothing, which AGENTS.md's rule against stubs argues against |
| S12-2 | **Re-expressed as a platform mechanic**: `anchor` (an in-app destination or the system's URL opener), `nav-link` (a row that pushes, or a destination pill), `portal` (the overlay layer), `visually-hidden` (a tree node with no paint), `skip-link` (a landmark jump; not needed on touch or television), `click-away` (tap or click outside, Escape and Back), `animate-on-scroll` (arrival on first scroll or focus into view). **Delegated**: `native-select` (the system's own picker) | Accept all eight | Each is built as the web component it names, with a web-shaped API on native |
| S12-3 | **Forms not offered.** 45 entries have no television form: `overflow-list`, `nav-rail`, `burger`, `affix`, `bottom-navigation`, `table-of-contents`, `menubar`, `floating-action`, `copy-button`, `speed-dial`, `tags-input`, `file-input`, `dropzone`, `transfer`, `mentions`, `rich-text-surface`, `angle-slider`, `mask-input`, `json-input`, `color-area`, `color-wheel`, `token-field`, `upload`, `upload-zone`, `resizable-table`, `floating-window`, `overlay-arrow`, `code-block`, `abbreviation`, `resizable`, `drop-indicator`, `coupon-input`, `address-form`, `compare-table`, `split-view`, `status-bar`, `workspace`, `focus-mode`, `data-table-block`, `crud-form-block`, `profile-block`, `activity-feed`, `notification-centre`, `cart-drawer`, `editor-block`. One entry has no compact form: `resizable` (panes are fixed or full-screen on a phone) | Accept: on a television these are pointer, keyboard or document tools a remote cannot drive well, and a television application built with Prismata does not offer them | Each declined cell gets a room form designed in slice T; each is about two days (plan §3) |
| S12-4 | **Every other form cell** of the 270 built entries (compact, regular, room) as written in `disposition.md`, including the cells where another entry takes the place (`nav-rail` on a phone, `bottom-navigation` on a desktop, `breadcrumbs` and `menubar` where Back or the system menu replace them) | Confirm as a block; any row Meridian names is reopened alone | The named rows are redesigned and put back to Meridian |

The 46 native entries and blocks (D-6) were ruled on 2 December 2026 and are
not part of S-12.

When S-12 is ruled, `docs/applicability.md` records each row's ruling, as the
entry requires, until P-2 creates core's status record.
