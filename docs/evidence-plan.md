# Evidence plan

Plan entry S-11. Defines every gate of design 09 §6: its command, its pass
condition, the tier it runs at (`development-plan.md` §12), and how it proves
which build it tested. **Floors and accounts ruled by Meridian on 2 December
2026** (S11-1 to S11-5, `requirements.md`).

**Re-based on core 4.0.0 (21 December 2026, plan entry U-7).** The appearance
standard is the Sketch baseline in core's repository (R-58): its 34
conformance pictures, and its board exports for what no picture covers.

## 1. The systems, their floors and their tiers

| System | Floor | Strongest tier in hand | Beta (E5) |
|---|---|---|---|
| Windows | Windows 10 22H2 and Windows 11, x64 and Arm64 (S11-1) | E2: GitHub-hosted Windows runners; Direct3D 12 through WARP | Testers' machines, unsigned zip |
| Linux | glibc 2.34; Wayland with `xdg-shell` or X11; Vulkan 1.1 or OpenGL ES 3.0, else software (S11-2) | E2: Linux runners and local containers; Vulkan through lavapipe, OpenGL ES through llvmpipe | Testers' machines, tarball and AppImage |
| macOS | macOS 14 (PD-2) | E4: this Mac (Apple M2 Pro, Metal) | Notarised build |
| iOS, iPadOS | 17 (PD-2) | E3: Xcode simulators | TestFlight |
| tvOS | tvOS 17 (S11-3) | E3: Xcode simulator | TestFlight |
| Android phone | API 26 (PD-2) | E4: Pixel 6 Pro | Signed APK |
| Android tablet, foldable, TV | API 26 (PD-2) | E3: emulator images | Signed APK |

## 2. Every gate

Each gate is `cargo xtask <gate>`, exits non-zero on failure, and writes a
stamp (§3). "Pipeline" is `development-plan.md` §6's.

| Gate | Pass condition | Tier | Pipeline |
|---|---|---|---|
| `lint-tokens` | No colour, length, duration, frequency or level literal outside generated code and files marked as ported constants; every allowance printed with its reason (S-06) | E1 | Commit |
| `lint-panics` | Clippy with design 09 §2's lints as errors, on every crate and supported feature set; every `allow` has a `reason` | E1 | Commit |
| `verify-generated` | Regenerating from the pinned core release changes no byte (S-06) | E1 | Commit |
| `verify-conformance` | Every vector agrees under S-06 §3's rule: exact for strings and rounded outputs, 2 ulp for raw numbers, 1e-12 of travel for spring displacement | E2 | Commit |
| `verify-supply` | `cargo deny`: licences in the allow list, no advisory, sources crates.io only (Q-3, Q-5) | E1 | Commit |
| `verify-semver` | `cargo semver-checks` against the last published version | E1 | Pull request |
| `verify-catalogue` | Every `build` row of `applicability.md` has a catalogue screen for each form offered | E2 | Commit |
| `verify-targets` | Every target meets the minimum size at 100% to 200% scale and the largest text size, measured in the running catalogue | E2, E3, E4 | Pull request |
| `verify-behaviour` | Springs match core; volume conserved; states change in the input's frame under every motion tier (S-07) | E2 | Commit |
| `verify-idle` | No input and no pending work: zero frames drawn in ten seconds, on every host in hand | E2 to E4 | Nightly |
| `verify-focus` | No ring after a pointer or touch press; none when the program moves the focus after one; a ring after keyboard and remote | E2 | Commit |
| `verify-keyboard`, `verify-touch`, `verify-remote` | Every component fully operable by that input alone, by script | E2, E3 | Pull request |
| `verify-theme` | Each axis changes what it should and nothing else, per scope | E2 | Commit |
| `verify-materials` | Every surface draws its recipe's layers and all four fallbacks through the Prismata path on every backend in reach; each reviewed native mapping passes design 02 §11.3's automatic checks | E2, E4 | Pull request |
| `verify-timing` | Every recipe meets T-1 to T-5 as core publishes them, and a planted violation of each is found | E2 | Commit |
| `verify-appearance` | The baseline's pictures match core's hashes; each scene rendered matches its picture within the native tolerances (§4); every planted fault is found | E2 for the pictures and the comparison; E4 for appearance; E5 from beta bundles | Commit; nightly on this Mac; per beta |
| `verify-a11y` | Tree snapshots match; what is written on a thing is in its name; every gesture has an action; each planted fault is found | E2; E3 and E4 through each system's inspector | Pull request |
| `verify-faults` | The fault-injection suite ends with a responsive tree and no panic | E2 | Pull request |
| `verify-feedback` | Silence when gated; cues in the state change's frame; loudness within target | E2, E4 | Pull request |
| `verify-bundled` | A release application built from the packaged crates for every target, launched where a host or simulator exists | E1 for every target; E2 to E4 to launch | Release |

## 3. How a gate proves what it tested (R-12)

Every gate writes `target/evidence/<gate>.json`:

```json
{
  "gate": "verify-conformance",
  "result": "pass",
  "commit": "<git rev-parse HEAD>",
  "dirty": false,
  "lockfile": "<sha256 of Cargo.lock>",
  "core": "<@prismata/core version and commit from prismata-core's banner>",
  "toolchain": "<rustc -V>",
  "target": "<target triple>",
  "tier": "E2",
  "host": "<runner or device name, system version, GPU adapter>",
  "artefacts": { "<path>": "<sha256>" },
  "counts": { "cases": 0, "tolerated": 0, "failed": 0 }
}
```

A gate run on a dirty tree records `"dirty": true` and does not count as
evidence. The release pipeline collects every stamp into
`evidence/<version>/` and refuses to publish if a stamp's commit differs from
the tag's.

## 4. Appearance against the baseline

`cargo xtask verify-appearance` reads the conformance pictures from core's
repository at the tag in `[workspace.metadata.prismata.baseline]`. That table
also pins the SHA-256 of `reference-hashes.json`, which holds every picture's
own hash, so a moved tag or a damaged picture fails. Pictures are kept under
`target/baseline/` only. **No baseline picture is committed to this
repository.**

| Quality | How it is compared | Proposed tolerance |
|---|---|---|
| Values | As resolved text, by the conformance vectors | None: exact |
| Depth | How much lighter the top reads than the bottom, in L\*, as `read-depth.mjs` reads it | 1.0 light, 1.5 dark |
| Glass, overlays, fills | Mean difference between the averages of 4pt cells, in the worst channel | 0.5 of 255 |

The tolerances are data, in `conformance/native-tolerances.json`, each with
its basis. They are **proposed**: Meridian ruled on 21 December 2026 that the
gate uses them now and that they are ruled at M2, on measured renders (N-2).
The gate prints their status on every run. They start from the baseline's
own noise floor. The depth values equal the web's (P-51 A) because both come
from the same measured noise; the level value is tighter than any of the
web's. S-04, S-14 and M2 measure real renders and revise them. Text is left
out of a level comparison, because two text renderers place glyph edges
differently; it has its own golden set (F-10), in `crates/prismata-text/tests/golden/`:
three scripts at five scale factors, each kept as the place of every glyph and as a
picture. Only the bundled faces are used. A machine may differ from the kept set by a
fiftieth of a pixel in a place and by 3 levels of 255 in a picture.

The scenes are drawn with F-06. Until then the gate checks the pictures and
its own planted faults on every run, and reports that no scene was compared.

**An entry no conformance picture covers** is reviewed on this Mac against its
board in core's `baseline/exports/v49/`, which is in no release:

1. Render the entry in the board's palette, mode and state, at the board's
   scale.
2. Compare the same qualities, and list each difference with its size (R-60).
3. Write `evidence/<version>/appearance/<entry>.md`: the board's name, the
   build stamp, the differences and their sizes. The board itself is not
   copied.
4. Meridian sees the two side by side before the entry is `implemented`.

## 5. The covering set for captures

The full product of the axes (eight palettes, two modes, two densities, full and
reduced effects, two directions, three forms, three fidelity tiers, four motion
tiers, five atmosphere styles) runs as golden images on the software renderer
(E2). On devices (E4, E5) each component is captured in a **pairwise covering
set**, so that every pair of axis values appears in at least one capture, plus
the default configuration of every palette in both modes. `cargo xtask
covering-set` generates it deterministically from the axes, so a tester's
checklist and the nightly run capture the same configurations.

## 6. The walk-through record

One file per component, system and screen reader, at
`evidence/<version>/walkthroughs/<system>/<reader>/<entry>.md`:

| Field | Content |
|---|---|
| Header | Entry, form, system and version, device, screen reader and version, tier (E3, E4 or E5), tester, date, build stamp |
| Steps | The script of design 08 §3 for that entry: each step, what was heard or shown, and pass or fail |
| Findings | Each failure, with its `open-issues.md` id |

## 7. The beta report bundle

Exported from the catalogue application's device panel (`development-plan.md`
§12.4), a single zip:

- `device.json`: system and version, model, GPU adapter, scale factor, the
  resolved fidelity and motion tiers and `MaterialSource` per material;
- `build.json`: the build stamp;
- `captures/`: the slice checklist's captures, named by covering-set row;
- `frames.csv`: frame times for the checklist's motion scenes;
- `walkthroughs/`: records in §6's format;
- `notes.md`: the tester's notes.

The application sends nothing. The tester attaches the bundle to an issue.

## 8. Still open

- **The native tolerances of `verify-appearance`** (§4) are proposed, and are
  ruled at M2 (N-2).
- **The Apple membership and the Windows certificate (S11-4)** are ruled
  needs. A person with Meridian's accounts sets them up. Until then,
  E5 on Apple systems and signed Windows builds wait, and development does
  not.
