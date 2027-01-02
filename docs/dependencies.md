# Dependencies

Plan entry F-00. **Read from crates.io on 2 December 2026**, crate by crate,
through its API (`max_stable_version`, the release's licence and declared
minimum Rust version, the release date). Nothing here is taken from the design
documents or from memory. A version is added to `Cargo.toml` only when an entry
first uses it, at the version below or the one current on that day; the lock file
pins it and `verify-supply` (`deny.toml`) checks every licence, advisory and source
on every commit.

| Crate | Version | Licence | Min. Rust | Released | Downloads (90 days) | For | Note |
|---|---|---|---|---|---|---|---|
| [`winit`](https://github.com/rust-windowing/winit) | 0.31.0-beta.5 | Apache-2.0 | 1.88 | 2026-12-08 | 24,740,469 | `prismata-shell` on the desktop: windows, event loop, Linux's input methods and clipboard | Added 27 December 2026 (F-12). A beta, and so pinned to exactly this one: 0.30 passes no surrounding text on Linux, and a word that is typed is then not corrected (S-01). Apache-2.0 only, not dual: permitted (Q-3). Not used on phones (S-02) |
| [`raw-window-handle`](https://github.com/rust-windowing/raw-window-handle) | 0.6.2 | MIT OR Apache-2.0 OR Zlib | 1.64 | 2024-05-17 | 67,570,244 | `prismata-shell`: what a window is drawn on, for any graphics library | Added 27 December 2026 (F-12) |
| [`dispatch2`](https://github.com/madsmtm/objc2) | 0.3.1 | Zlib OR Apache-2.0 OR MIT | 1.71 | 2026-02-26 | 69,778,652 | `prismata-shell` on iPhone, iPad and Apple TV: work that comes home to the main thread | Added 27 December 2026 (F-12). It was in the tree already |
| [`objc2-quartz-core`](https://github.com/madsmtm/objc2) | 0.3.2 | Zlib OR Apache-2.0 OR MIT | 1.71 | 2025-10-04 | 56,515,950 | `prismata-shell` on iPhone, iPad and Apple TV: the display's clock | Added 27 December 2026 (F-12). It was in the tree already |
| [`pollster`](https://github.com/zesterer/pollster) | 1.0.3 | MIT OR Apache-2.0 | 1.69 | 2026-11-18 | 36,167,391 | `prismata-render`, its tests only: waits for a device | Added 27 December 2026 (F-06) |
| [`softbuffer`](https://github.com/rust-windowing/softbuffer) | 0.4.8 | MIT OR Apache-2.0 | 1.71 | 2025-12-13 | 20,280,689 | `prismata-shell` on a desktop: hands the system the pixels of a window that is drawn without a graphics processor | Added 27 December 2026 for the probe (F-12), and used by the library since 28 December (F-06) |
| [`wgpu`](https://github.com/gfx-rs/wgpu) | 30.0.2 | MIT OR Apache-2.0 | 1.87.0 | 2026-11-12 | 23,495,390 | `prismata-render`: GPU | In use since 27 December 2026 (F-06). wgpu 31 is out, and `vello_gpu` is on 30 |
| [`vello`](https://github.com/linebender/vello) | 0.12.0 | Apache-2.0 OR MIT | 1.89 | 2026-11-11 | 537,586 | `prismata-render::content` candidate (S-05) |  |
| [`vello_hybrid`](https://github.com/linebender/vello) | 0.2.0 | Apache-2.0 OR MIT | 1.88 | 2026-08-07 | 49,516 | `prismata-render::content` candidate (S-05) | Superseded: renamed `vello_gpu` (below). This release is still on wgpu 29 (S-05, 3 December) |
| [`vello_gpu`](https://github.com/linebender/vello) | 0.5.0 | Apache-2.0 OR MIT | 1.89 | 2026-12-07 | 148,475 | `prismata-render::content`: words and icons | In use since 27 December 2026 (F-06). S-05 chose it at 0.4.0, on wgpu 30. It panics on a letter that is a picture, so `vello_cpu` draws those. Its shaders are put together while it builds, by `wesl`: about 50 packages that no application holds |
| [`vello_cpu`](https://github.com/linebender/vello) | 0.5.0 | Apache-2.0 OR MIT | 1.89 | 2026-12-07 | 18,602,961 | `prismata-render::content` with the feature `software`; `prismata-text`, tests only: draws the golden pictures | In use since 27 December 2026 (F-06). Shares `vello_common` 0.5 and its drawing API with `vello_gpu` |
| [`glifo`](https://github.com/linebender/vello) | 0.6.0 | Apache-2.0 OR MIT | 1.89 | 2026-12-07 | 17,427,585 | `prismata-render::content`: letters that are PNGs, and made weights | Added 27 December 2026 (F-06). Vello brings it already |
| [`skrifa`](https://github.com/googlefonts/fontations) | 0.50.0 | MIT OR Apache-2.0 | 1.85 | 2026-11-10 | 58,752,569 | `prismata-text`: how far a font's letters reach, and whether they are pictures | Added 27 December 2026 (F-06). Parley and Vello bring it already |
| [`skia-safe`](https://github.com/rust-skia/rust-skia) | 0.158.0 | MIT | 1.87 | 2026-11-25 | 2,140,615 | `prismata-render::content` candidate (S-05) | Builds or downloads Skia (BSD-3-Clause) binaries: a native build dependency on every target |
| [`taffy`](https://github.com/DioxusLabs/taffy) | 0.16.1 | MIT | 1.85 | 2026-11-30 | 10,868,768 | `prismata-ui::layout` |  |
| [`parley`](https://github.com/linebender/parley) | 0.14.0 | Apache-2.0 OR MIT | 1.96 | 2026-12-02 | 6,735,515 | `prismata-text`: shaping, bidirectional layout and line breaking | Added 26 December 2026 (F-10). Its letters and lines are used. Its caret, its arrow keys and its editor are not: they lose a line that is read from the right and is followed by another |
| [`fontique`](https://github.com/linebender/parley) | 0.14.0 | Apache-2.0 OR MIT | 1.96 | 2026-12-02 | 8,426,755 | `prismata-text`: font enumeration and fallback | With `fontconfig-dlopen`, so that a Linux build needs no fontconfig and a machine without it still has Manrope |
| [`icu_segmenter`](https://github.com/unicode-org/icu4x) | 2.4.0 | Unicode-3.0 | 1.88 | 2026-10-22 | 32,999,778 | `prismata-text`: letters as a person counts them | Parley brings it already |
| [`accesskit`](https://github.com/AccessKit/accesskit) | 0.25.2 | MIT OR Apache-2.0 | 1.87 | 2026-10-25 | 15,478,217 | `prismata-a11y` | Added 26 December 2026 (F-11) |
| [`accesskit_consumer`](https://github.com/AccessKit/accesskit) | 0.39.3 | MIT OR Apache-2.0 | 1.87 | 2026-12-06 | 21,505,863 | `prismata-ui` and `prismata-a11y`, tests only: reads the tree as every adapter does | Added 26 December 2026 (F-11) |
| [`accesskit_android`](https://github.com/AccessKit/accesskit) | 0.10.0 | MIT OR Apache-2.0 | 1.87 | 2026-12-06 | 225,765 | `prismata-platform::android` | Used through its lower layer, `Adapter`, so the view can add headings and list positions (S-02). Added 27 December 2026 (F-11) |
| [`accesskit_windows`](https://github.com/AccessKit/accesskit) | 0.35.3 | MIT OR Apache-2.0 | 1.87 | 2026-12-06 | 10,988,087 | `prismata-platform::windows` | Added 27 December 2026 (F-11). Built on `windows` 0.62, so two versions of it are compiled until the adapter moves |
| [`accesskit_unix`](https://github.com/AccessKit/accesskit) | 0.24.2 | MIT OR Apache-2.0 | 1.87 | 2026-12-06 | 12,646,720 | `prismata-platform::linux` | Added 27 December 2026 (F-11). Built on `zbus` 5, so two versions of it are compiled until the adapter moves; `zbus` 5.19.3 has RUSTSEC-2026-0724 and RUSTSEC-2026-0740 mended |
| [`accesskit_macos`](https://github.com/AccessKit/accesskit) | 0.27.3 | MIT OR Apache-2.0 | 1.87 | 2026-12-06 | 9,966,037 | `prismata-platform::apple` (AppKit) | Added 26 December 2026 (F-11). Built on `objc2` 0.5, as the next one is |
| [`accesskit_ios`](https://github.com/AccessKit/accesskit) | 0.3.0 | MIT OR Apache-2.0 | 1.87 | 2026-12-06 | 2,611,134 | `prismata-platform::apple` (UIKit) | Added 27 December 2026 (F-11). Built on `objc2` 0.5, so two versions of it are compiled until the adapter moves (S-02); `objc2` 0.5.2 and `objc2-foundation` 0.2.2 are named for that alone |
| [`icu`](https://github.com/unicode-org/icu4x) | 2.4.0 | Unicode-3.0 | 1.88 | 2026-10-22 | 1,148,463 | `prismata-ui::intl` | `Unicode-3.0`: permissive, added to the allow list explicitly |
| [`objc2`](https://github.com/madsmtm/objc2) | 0.6.5 | MIT | 1.71 | 2026-10-05 | 75,755,307 | `prismata-platform::apple` |  |
| [`objc2-ui-kit`](https://github.com/madsmtm/objc2) | 0.3.2 | Zlib OR Apache-2.0 OR MIT | 1.71 | 2025-10-04 | 34,860,376 | `prismata-platform::apple` (UIKit) | The framework crates last released October 2025 while `objc2` itself released October 2026; S-09 checks the API coverage needed (the system's glass material, 04 §4.8) |
| [`objc2-app-kit`](https://github.com/madsmtm/objc2) | 0.3.2 | Zlib OR Apache-2.0 OR MIT | 1.71 | 2025-10-04 | 48,464,362 | `prismata-platform::apple` (AppKit) | As `objc2-ui-kit` |
| [`block2`](https://github.com/madsmtm/objc2) | 0.6.2 | MIT | 1.71 | 2025-10-04 | 81,726,942 | `prismata-platform::apple`: the blocks a notice calls | Added 24 December 2026 (F-07) |
| [`objc2-foundation`](https://github.com/madsmtm/objc2) | 0.3.2 | MIT | 1.71 | 2025-10-04 | 79,392,251 | `prismata-platform::apple` (Foundation) | Added 24 December 2026 (F-07) |
| [`jni`](https://github.com/jni-rs/jni-rs) | 0.22.5 | MIT OR Apache-2.0 | 1.85.0 | 2026-12-15 | 114,071,608 | `prismata-platform::android` |  |
| [`ndk`](https://github.com/rust-mobile/ndk) | 0.9.0 | MIT OR Apache-2.0 | 1.66 | 2024-04-26 | 26,979,956 | `prismata-platform::android` | **No release since 26 April 2024.** **Not needed** (S-02): the two calls it was for are declared directly |
| [`windows`](https://github.com/microsoft/windows-rs) | 0.101.0 | MIT OR Apache-2.0 | 1.85 | 2026-11-30 | 125,869,220 | `prismata-platform::windows` |  |
| [`wayland-client`](https://github.com/smithay/wayland-rs) | 0.31.15 | MIT | 1.71 | 2026-07-22 | 36,091,500 | `prismata-platform::linux` |  |
| [`zbus`](https://github.com/z-galaxy/zbus/) | 6.12.0 | MIT | 1.89 | 2026-12-31 | 155,190,718 | `prismata-platform::linux`: the portals, called directly | From 6.12.0 on 1 January 2027: RUSTSEC-2026-0724 and RUSTSEC-2026-0740, one message with a field that is not known cuts a program off from the bus, and one message can use up memory |
| [`objc2-core-haptics`](https://github.com/madsmtm/objc2) | 0.3.2 | Zlib OR Apache-2.0 OR MIT | 1.71 | 2025-10-04 | 63,783 | `prismata-platform::apple`: core's patterns on an iPhone | Added 26 December 2026 (F-07) |
| [`objc2-local-authentication`](https://github.com/madsmtm/objc2) | 0.3.2 | Zlib OR Apache-2.0 OR MIT | 1.71 | 2025-10-04 | 2,059,846 | `prismata-platform::apple`: confirming the person | Added 26 December 2026 (F-07) |
| [`objc2-pdf-kit`](https://github.com/madsmtm/objc2) | 0.3.2 | Zlib OR Apache-2.0 OR MIT | 1.71 | 2025-10-04 | 168,750 | `prismata-platform::apple`: printing a PDF on a Mac | Added 26 December 2026 (F-07) |
| [`objc2-photos-ui`](https://github.com/madsmtm/objc2) | 0.3.2 | Zlib OR Apache-2.0 OR MIT | 1.71 | 2025-10-04 | 59,818 | `prismata-platform::apple`: the iPhone's photo picker | Added 26 December 2026 (F-07) |
| [`objc2-uniform-type-identifiers`](https://github.com/madsmtm/objc2) | 0.3.2 | Zlib OR Apache-2.0 OR MIT | 1.71 | 2025-10-04 | 29,063,129 | `prismata-platform::apple`: kinds of file | Added 26 December 2026 (F-07) |
| [`objc2-user-notifications`](https://github.com/madsmtm/objc2) | 0.3.2 | Zlib OR Apache-2.0 OR MIT | 1.71 | 2025-10-04 | 73,127,275 | `prismata-platform::apple`: leave to notify | Added 26 December 2026 (F-07) |
| [`windows-collections`](https://github.com/microsoft/windows-rs) | 0.101.0 | MIT OR Apache-2.0 | 1.85 | 2026-11-30 | 189,471,049 | `prismata-platform::windows`: lists handed to Windows | Added 26 December 2026 (F-07) |
| [`windows-core`](https://github.com/microsoft/windows-rs) | 0.101.0 | MIT OR Apache-2.0 | 1.85 | 2026-11-30 | 219,122,156 | `prismata-platform::windows`: what the macro for a text store writes names it | Added 27 December 2026 (F-11) |
| [`windows-future`](https://github.com/microsoft/windows-rs) | 0.101.0 | MIT OR Apache-2.0 | 1.85 | 2026-11-30 | 190,463,511 | `prismata-platform::windows`: answers that come later | Added 26 December 2026 (F-07) |
| [`futures-core`](https://github.com/rust-lang/futures-rs) | 0.3.34 | MIT OR Apache-2.0 | 1.36 | 2026-08-11 | 1,373,086,414 | `prismata-platform::linux`: waiting for a signal | Added 26 December 2026 (F-07) |
| [`cpal`](https://github.com/RustAudio/cpal) | 0.18.2 | Apache-2.0 | 1.85 | 2026-08-16 | 12,471,317 | `prismata-sound` |  |
| [`kurbo`](https://github.com/linebender/kurbo) | 0.13.1 | Apache-2.0 OR MIT | 1.85 | 2026-05-13 | 36,758,309 | `prismata-charts`, `prismata-scene` geometry |  |
| [`qrcode`](https://github.com/kennytm/qrcode-rust) | 0.15.0 | MIT OR Apache-2.0 | 1.85.0 | 2026-11-19 | 9,697,428 | `qr-code` component |  |
| [`syntect`](https://github.com/trishume/syntect) | 5.3.0 | MIT | - | 2025-09-27 | 20,287,335 | `code-block` highlighting candidate | No release since September 2025; `tree-sitter` is the active alternative |
| [`tree-sitter`](https://github.com/tree-sitter/tree-sitter) | 0.27.2 | MIT | 1.90 | 2026-11-07 | 26,276,111 | `code-block` highlighting candidate |  |
| [`pulldown-cmark`](https://github.com/raphlinus/pulldown-cmark) | 0.13.6 | MIT | 1.71.1 | 2026-10-30 | 81,858,642 | Markdown in `prismata-editor` |  |
| [`gstreamer`](https://gitlab.freedesktop.org/gstreamer/gstreamer-rs) | 0.25.4 | MIT OR Apache-2.0 | 1.92 | 2026-09-21 | 3,945,495 | **Not used** | The bindings are MIT or Apache-2.0, but GStreamer itself is LGPL-2.1, linked dynamically from the system. **Ruled out, 21 December 2026 (N-3): Q-3 stands. On Linux the application supplies the player** |
| [`prismata-core`](https://github.com/boomerbowser/prismata) | 5.25.0 | (MIT OR Apache-2.0) AND OFL-1.1 AND ISC | 1.98 | 2026-12-28 | new | Every crate: core's own values, model and resolver, Manrope (`font`), Frost's grain (`grain`) and the icons (`icons`) | Pinned exactly. Published by core's CI. It brings `libm` and `regex-automata` |
| [`serde`](https://github.com/serde-rs/serde) | 1.0.229 | MIT OR Apache-2.0 | 1.56 | 2026-07-18 | 478,614,374 | `prismata-core`, optional feature |  |
| [`serde_json`](https://github.com/serde-rs/json) | 1.0.154 | MIT OR Apache-2.0 | 1.71 | 2026-10-11 | 482,277,523 | `xtask`; tests |  |
| [`syn`](https://github.com/dtolnay/syn) | 3.0.10 | MIT OR Apache-2.0 | 1.71 | 2026-11-09 | 1,005,956,766 | `xtask` (`lint-tokens`) |  |
| [`proc-macro2`](https://github.com/dtolnay/proc-macro2) | 1.0.107 | MIT OR Apache-2.0 | 1.71 | 2026-07-19 | 531,408,501 | `xtask` (`lint-tokens`) |  |
| [`sha2`](https://github.com/RustCrypto/hashes) | 0.11.3 | MIT OR Apache-2.0 | 1.88 | 2026-11-30 | 440,012,084 | `xtask` (evidence stamps) |  |
| [`png`](https://github.com/image-rs/image-png) | 0.18.1 | MIT OR Apache-2.0 | 1.73 | 2026-02-14 | 390,480,945 | `xtask` (`verify-appearance`); `prismata-testkit` golden pictures | Added 21 December 2026 (U-7); used by the testkit since 1 January 2027 (F-13) |
| [`cargo-deny`](https://github.com/EmbarkStudios/cargo-deny) | 0.22.2 | MIT OR Apache-2.0 | 1.95.0 | 2026-11-27 | 2,809,643 | `verify-supply` (tool) | Tool, not a dependency; MSRV 1.95 is the tool's own |
| [`cargo-semver-checks`](https://github.com/obi1kenobi/cargo-semver-checks) | 0.52.0 | Apache-2.0 OR MIT | 1.93 | 2026-12-02 | 182,954 | `verify-semver` (tool) | Tool, released the day of this audit |

## Findings

- **Every candidate in use is permissive** (MIT, Apache-2.0, Zlib or
  Unicode-3.0). GStreamer's own library is LGPL-2.1, and Meridian ruled it out
  on 21 December 2026 (N-3).
- **No library's minimum Rust version exceeds 1.92**, so the MSRV of 1.98
  (S-06) holds for all of them.
- **Two are slow-moving**: `ndk` (no release since April 2024) and `syntect`
  (September 2025). Each has a named alternative and a spike that weighs it.
- **`winit` and `cpal` are Apache-2.0 only.** That is permitted; the workspace
  itself stays `MIT OR Apache-2.0` (D-5).

## Re-reading

F-00 is repeated before each minor release: the same API query, a new dated
table, and a pull request for any version, licence or maintenance change.
