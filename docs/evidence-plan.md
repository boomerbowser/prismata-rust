# Evidence plan

Plan entry S-11. Defines every gate of design 09 §6: its command, its pass
condition, the tier it runs at (`development-plan.md` §12), and how it proves
which build it tested. **Floors and accounts ruled by Meridian on 2 December
2026** (S11-1 to S11-5, `requirements.md`).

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
| `verify-focus` | No ring after a pointer or touch press; a ring after keyboard, remote and programmatic focus | E2 | Commit |
| `verify-keyboard`, `verify-touch`, `verify-remote` | Every component fully operable by that input alone, by script | E2, E3 | Pull request |
| `verify-theme` | Each axis changes what it should and nothing else, per scope | E2 | Commit |
| `verify-materials` | Every surface draws its recipe's layers and all four fallbacks through the Prismata path on every backend in reach; each reviewed native mapping passes design 02 §11.3's automatic checks | E2, E4 | Pull request |
| `verify-appearance` | Captures match the approved baseline within the reviewed tolerance | E4; E5 from beta bundles | Nightly; per beta |
| `verify-a11y` | Tree snapshots match; visible labels equal accessible names; every gesture has an action | E2; E3 and E4 through each system's inspector | Pull request |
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

## 4. The covering set for captures

The full product of the axes (six palettes, two modes, two densities, full and
reduced effects, two directions, three forms, three fidelity tiers, four motion
tiers, five atmosphere styles) runs as golden images on the software renderer
(E2). On devices (E4, E5) each component is captured in a **pairwise covering
set**, so that every pair of axis values appears in at least one capture, plus
the default configuration of every palette in both modes. `cargo xtask
covering-set` generates it deterministically from the axes, so a tester's
checklist and the nightly run capture the same configurations.

## 5. The walk-through record

One file per component, system and screen reader, at
`evidence/<version>/walkthroughs/<system>/<reader>/<entry>.md`:

| Field | Content |
|---|---|
| Header | Entry, form, system and version, device, screen reader and version, tier (E3, E4 or E5), tester, date, build stamp |
| Steps | The script of design 08 §3 for that entry: each step, what was heard or shown, and pass or fail |
| Findings | Each failure, with its `open-issues.md` id |

## 6. The beta report bundle

Exported from the catalogue application's device panel (`development-plan.md`
§12.4), a single zip:

- `device.json`: system and version, model, GPU adapter, scale factor, the
  resolved fidelity and motion tiers and `MaterialSource` per material;
- `build.json`: the build stamp;
- `captures/`: the slice checklist's captures, named by covering-set row;
- `frames.csv`: frame times for the checklist's motion scenes;
- `walkthroughs/`: records in §5's format;
- `notes.md`: the tester's notes.

The application sends nothing. The tester attaches the bundle to an issue.

## 7. Still open

- **The numeric tolerance of `verify-appearance`** comes from S-04's captures
  and Meridian's review, as the approved-baseline tolerance does for Prismata
  React.
- **The Apple membership and the Windows certificate (S11-4)** are ruled
  needs. A person with Meridian's accounts sets them up. Until then,
  E5 on Apple systems and signed Windows builds wait, and development does
  not.
