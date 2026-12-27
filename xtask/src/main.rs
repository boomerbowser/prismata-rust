//! Prismata Rust's gates (design 09 §6; `docs/evidence-plan.md`).
//!
//! ```text
//! cargo xtask lint-tokens [path...]   no design value typed into library source
//! cargo xtask lint-panics             Clippy with design 09 §2's lints as errors
//! cargo xtask verify-supply           cargo-deny: licences, advisories, sources
//! cargo xtask verify-gates            the gates fail on planted defects (F-01)
//! cargo xtask generate                regenerate prismata-core from the pinned core (F-02)
//! cargo xtask verify-generated        regenerating changes nothing; one change in core changes one line
//! cargo xtask verify-conformance      the ports agree with core's own vectors (F-03)
//! cargo xtask verify-focus            no ring after a press, a ring after keys (F-09)
//! cargo xtask verify-keyboard         a screen can be worked with a keyboard alone
//! cargo xtask verify-touch            … with a finger alone
//! cargo xtask verify-remote           … with a television's remote alone
//! cargo xtask verify-a11y             everything on a screen is told to who does not see it (F-11)
//! cargo xtask ci                      the commit pipeline, in order
//! ```
//!
//! Every gate writes `target/evidence/<gate>.json` (evidence plan §3), so a
//! result always names the commit, tree state, lock file and toolchain it ran
//! against.

mod appearance;
mod core;
mod font;
mod lint_tokens;
mod stamp;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

type Result<T> = std::result::Result<T, String>;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((gate, rest)) = args.split_first() else {
        eprintln!(
            "usage: cargo xtask <lint-tokens|lint-panics|verify-supply|verify-gates|generate|verify-generated|verify-conformance|verify-focus|verify-keyboard|verify-touch|verify-remote|verify-a11y|ci>"
        );
        return ExitCode::FAILURE;
    };
    let outcome = match gate.as_str() {
        "lint-tokens" => lint_tokens_gate(rest),
        "lint-panics" => lint_panics(),
        "verify-supply" => verify_supply(),
        "verify-gates" => verify_gates(),
        "generate" => generate(),
        "verify-generated" => verify_generated(),
        "verify-conformance" => verify_conformance(),
        "verify-timing" => verify_timing(),
        "verify-appearance" => appearance::verify(),
        "verify-focus" | "verify-keyboard" | "verify-touch" | "verify-remote" => {
            verify_screen(gate, "operable")
        }
        "verify-a11y" => verify_screen(gate, "access"),
        "ci" => ci(),
        other => Err(format!("unknown gate {other}")),
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("xtask {gate}: {message}");
            ExitCode::FAILURE
        }
    }
}

/// The workspace root: the parent of this crate's manifest directory.
fn root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .map_or(manifest.clone(), Path::to_path_buf)
}

fn cargo() -> Command {
    let mut command = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned()));
    command.current_dir(root());
    command
}

fn run(mut command: Command, what: &str) -> Result<()> {
    let status = command.status().map_err(|e| format!("{what}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{what} failed"))
    }
}

/// The library's source: every crate's `src`, never `xtask`, spikes or placeholders.
fn library_sources() -> Vec<PathBuf> {
    let crates = root().join("crates");
    let mut roots: Vec<PathBuf> = std::fs::read_dir(&crates).map_or_else(
        |_| Vec::new(),
        |entries| {
            entries
                .flatten()
                .map(|e| e.path().join("src"))
                .filter(|p| p.is_dir())
                .collect()
        },
    );
    roots.sort();
    roots
}

fn lint_tokens_gate(paths: &[String]) -> Result<()> {
    let roots: Vec<PathBuf> = if paths.is_empty() {
        library_sources()
    } else {
        paths.iter().map(PathBuf::from).collect()
    };
    let report = lint_tokens::run(&roots);
    report.print();
    let pass = report.findings.is_empty();
    stamp::write(
        "lint-tokens",
        pass,
        "E1",
        &[
            ("files", report.scanned),
            ("exempt", report.exempt.len()),
            ("allowed", report.allowed.len()),
            ("literals", report.findings.len()),
        ],
    )?;
    if pass {
        Ok(())
    } else {
        Err(format!("{} literal(s)", report.findings.len()))
    }
}

fn lint_panics() -> Result<()> {
    let mut command = cargo();
    command.args(["clippy", "--workspace", "--all-targets", "--locked"]);
    let outcome = run(command, "cargo clippy");
    stamp::write("lint-panics", outcome.is_ok(), "E1", &[])?;
    outcome
}

fn verify_supply() -> Result<()> {
    let mut command = cargo();
    command.args(["deny", "--locked", "check"]);
    let outcome = run(
        command,
        "cargo deny check (install it with `cargo install --locked cargo-deny`)",
    );
    stamp::write("verify-supply", outcome.is_ok(), "E1", &[])?;
    outcome
}

/// Plan entry F-01's done-when: a crate under the workspace's own lints fails
/// for an `unwrap`, a literal colour and an undocumented public item, and the
/// same crate with them removed passes.
fn verify_gates() -> Result<()> {
    let dir = root().join("target").join("xtask").join("planted");
    let lints = workspace_lints()?;
    let planted = "//! Planted defects for `cargo xtask verify-gates`.\n#![no_std]\n\npub fn undocumented() -> u8 {\n    1\n}\n\n/// Unwraps.\n#[must_use]\npub fn unwraps(value: Option<u8>) -> u8 {\n    value.unwrap()\n}\n\n/// A colour typed in.\npub const COLOUR: &str = \"#7338EF\";\n";
    let clean = "//! The planted crate with its defects removed.\n#![no_std]\n\n/// Documented.\n#[must_use]\npub fn documented(value: Option<u8>) -> u8 {\n    value.unwrap_or_default()\n}\n";

    let mut problems = Vec::new();
    for (case, source, expect_fail) in [("planted", planted, true), ("clean", clean, false)] {
        let case_dir = dir.join(case);
        write_crate(&case_dir, &lints, source)?;
        let codes = clippy_codes(&case_dir)?;
        let literals = lint_tokens::run(&[case_dir.join("src")]).findings;
        if expect_fail {
            for wanted in ["clippy::unwrap_used", "missing_docs"] {
                if !codes.iter().any(|c| c == wanted) {
                    problems.push(format!("the planted crate passed `{wanted}`"));
                }
            }
            if !literals.iter().any(|l| l.contains("#7338EF")) {
                problems.push("the planted colour passed lint-tokens".to_owned());
            }
        } else {
            if !codes.is_empty() {
                problems.push(format!(
                    "the clean crate failed Clippy: {}",
                    codes.join(", ")
                ));
            }
            if !literals.is_empty() {
                problems.push(format!(
                    "the clean crate failed lint-tokens: {}",
                    literals.join("; ")
                ));
            }
        }
    }
    let pass = problems.is_empty();
    if pass {
        println!(
            "verify-gates: the planted crate fails for an unwrap, an undocumented item and a literal colour; the clean crate passes"
        );
    }
    stamp::write("verify-gates", pass, "E1", &[("problems", problems.len())])?;
    if pass {
        Ok(())
    } else {
        Err(problems.join("; "))
    }
}

/// The `[workspace.lints.*]` tables of the root manifest, as written.
fn workspace_lints() -> Result<String> {
    let manifest = std::fs::read_to_string(root().join("Cargo.toml"))
        .map_err(|e| format!("Cargo.toml: {e}"))?;
    let mut out = String::new();
    let mut inside = false;
    for line in manifest.lines() {
        if line.starts_with('[') {
            inside = line.starts_with("[workspace.lints");
        }
        if inside {
            out.push_str(line);
            out.push('\n');
        }
    }
    if out.is_empty() {
        Err("Cargo.toml has no [workspace.lints] tables".to_owned())
    } else {
        Ok(out)
    }
}

fn write_crate(dir: &Path, lints: &str, source: &str) -> Result<()> {
    let src = dir.join("src");
    std::fs::create_dir_all(&src).map_err(|e| format!("{}: {e}", src.display()))?;
    let manifest = format!(
        "[workspace]\n\n[package]\nname = \"planted\"\nversion = \"0.0.0\"\nedition = \"2024\"\npublish = false\n\n[lints]\nworkspace = true\n\n{lints}"
    );
    std::fs::write(dir.join("Cargo.toml"), manifest).map_err(|e| e.to_string())?;
    std::fs::write(src.join("lib.rs"), source).map_err(|e| e.to_string())?;
    Ok(())
}

/// The lint codes Clippy reports for the crate at `dir`.
fn clippy_codes(dir: &Path) -> Result<Vec<String>> {
    let output = cargo()
        .current_dir(dir)
        .args(["clippy", "--quiet", "--message-format=json", "--target-dir"])
        .arg(dir.join("target"))
        .output()
        .map_err(|e| format!("cargo clippy: {e}"))?;
    let mut codes: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter_map(|v| {
            v.pointer("/message/code/code")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        })
        .collect();
    codes.sort();
    codes.dedup();
    Ok(codes)
}

fn generated_dir() -> PathBuf {
    root()
        .join("crates")
        .join("prismata-core")
        .join("src")
        .join("generated")
}

/// Runs `prismata-codegen` on an unpacked package, writing to `out` or, with
/// `check`, comparing with it.
fn codegen(package: &Path, integrity: &str, out: &Path, check: bool) -> Result<()> {
    let mut command = cargo();
    command.args([
        "run",
        "--quiet",
        "--locked",
        "--package",
        "prismata-codegen",
        "--",
        "--core",
    ]);
    command
        .arg(package)
        .arg("--integrity")
        .arg(integrity)
        .arg("--out")
        .arg(out);
    if check {
        command.arg("--check");
    }
    run(command, "prismata-codegen")
}

fn generate() -> Result<()> {
    let pin = core::pin()?;
    let package = core::fetch()?;
    codegen(&package, &pin.integrity, &generated_dir(), false)?;
    font::write(&package)?;
    write_vectors(&package, &pin.integrity, &vectors_dir())
}

fn vectors_dir() -> PathBuf {
    root()
        .join("crates")
        .join("prismata-core")
        .join("tests")
        .join("vectors")
}

/// Runs core's own JavaScript, from the pinned package, through the vector
/// generators of `crates/prismata-core/vectors/` (from spikes S-06 and S-07).
fn write_vectors(package: &Path, integrity: &str, out: &Path) -> Result<()> {
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let scripts = root().join("crates").join("prismata-core").join("vectors");
    for script in ["gen-core-vectors.mjs", "gen-spring-vectors.mjs"] {
        let mut command = Command::new("node");
        command
            .arg(scripts.join(script))
            .arg(package)
            .arg(out)
            .arg(integrity)
            .stdout(std::process::Stdio::null());
        run(command, &format!("node {script}"))?;
    }
    Ok(())
}

/// The engine the committed vectors were written by, as they record it.
fn recorded_engine() -> Option<String> {
    let text = std::fs::read_to_string(vectors_dir().join("state.rangeProgress.json")).ok()?;
    let doc: serde_json::Value = serde_json::from_str(&text).ok()?;
    doc.get("engine")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

fn local_engine() -> Option<String> {
    let output = Command::new("node")
        .args([
            "-p",
            "`node ${process.version} ${process.platform}-${process.arch}`",
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    String::from_utf8(output.stdout)
        .ok()
        .map(|s| s.trim().to_owned())
}

/// F-03's done-when: every vector passes. First, the committed vectors are
/// checked to be what core's JavaScript produces today. V8's transcendental
/// results depend on the platform (S-06 §3), so that check is exact and runs
/// only where the engine and platform match the ones that wrote them; anywhere
/// else it says so and the stamp records it. Then the ports are tested.
fn verify_conformance() -> Result<()> {
    let pin = core::pin()?;
    let package = core::fetch()?;
    let recorded = recorded_engine()
        .ok_or("the committed vectors record no engine; run `cargo xtask generate`")?;
    let fresh = match local_engine() {
        Some(local) if local == recorded => {
            let out = root().join("target").join("xtask").join("vectors");
            write_vectors(&package, &pin.integrity, &out)?;
            let mut stale = Vec::new();
            for entry in std::fs::read_dir(vectors_dir())
                .map_err(|e| e.to_string())?
                .flatten()
            {
                let name = entry.file_name();
                let committed = std::fs::read(entry.path()).map_err(|e| e.to_string())?;
                if std::fs::read(out.join(&name)).ok().as_deref() != Some(committed.as_slice()) {
                    stale.push(name.to_string_lossy().into_owned());
                }
            }
            if !stale.is_empty() {
                stamp::write(
                    "verify-conformance",
                    false,
                    "E2",
                    &[("stale_vector_files", stale.len())],
                )?;
                return Err(format!(
                    "stale vectors: {}; run `cargo xtask generate`",
                    stale.join(", ")
                ));
            }
            println!(
                "verify-conformance: the vectors are what @prismata/core {} produces under {recorded}",
                pin.version
            );
            "checked"
        }
        Some(local) => {
            println!(
                "verify-conformance: vectors were written by {recorded}; this host runs {local}, so their freshness is not checked here"
            );
            "skipped: different engine or platform"
        }
        None => {
            println!(
                "verify-conformance: no node on this host, so the vectors' freshness is not checked here"
            );
            "skipped: no node"
        }
    };
    let mut test = cargo();
    test.args([
        "test",
        "--locked",
        "--package",
        "prismata-core",
        "--test",
        "conformance",
    ]);
    let outcome = run(test, "the conformance tests");
    stamp::write(
        "verify-conformance",
        outcome.is_ok(),
        "E2",
        &[("freshness_checked", usize::from(fresh == "checked"))],
    )?;
    outcome
}

/// U-5: every recipe meets the timing rules T-1 to T-5 as core publishes
/// them, and a planted violation of each rule is found.
fn verify_timing() -> Result<()> {
    let mut test = cargo();
    test.args([
        "test",
        "--locked",
        "--package",
        "prismata-motion",
        "--test",
        "timing",
    ]);
    let outcome = run(test, "the timing-rule tests");
    stamp::write("verify-timing", outcome.is_ok(), "E2", &[])?;
    if outcome.is_ok() {
        println!(
            "verify-timing: every recipe meets T-1 to T-5, and a planted violation of each rule is found"
        );
    }
    outcome
}

/// One input alone works the test component, in each form and on each class of
/// device; and what is planted for the check is found (F-09).
fn verify_screen(gate: &str, tests: &str) -> Result<()> {
    let mut test = cargo();
    test.args([
        "test",
        "--locked",
        "--package",
        "prismata-ui",
        "--test",
        tests,
        "--",
        "--exact",
    ]);
    test.arg(gate.replace('-', "_"));
    // A test of another name would run nothing, and that is no pass.
    let ran = test.output().map_err(|e| format!("{gate}: {e}"))?;
    let said = String::from_utf8_lossy(&ran.stdout);
    let outcome = if ran.status.success() && said.contains("1 passed") {
        Ok(())
    } else {
        let why = String::from_utf8_lossy(&ran.stderr);
        Err(format!("{gate} failed:\n{said}\n{why}"))
    };
    stamp::write(gate, outcome.is_ok(), "E2", &[])?;
    if outcome.is_ok() {
        println!("{gate}: the test component passes, and what is planted for it is found");
    }
    outcome
}

/// A copy of what the generator reads of the package: its manifest and tokens.
fn copy_package(package: &Path, to: &Path) -> Result<()> {
    let tokens = to.join("tokens");
    let model = tokens.join("components");
    std::fs::create_dir_all(&model).map_err(|e| format!("{}: {e}", model.display()))?;
    std::fs::copy(package.join("package.json"), to.join("package.json"))
        .map_err(|e| e.to_string())?;
    for (from, into) in [
        (package.join("tokens"), tokens),
        (package.join("tokens").join("components"), model),
    ] {
        for entry in std::fs::read_dir(&from)
            .map_err(|e| format!("{}: {e}", from.display()))?
            .flatten()
        {
            if entry.path().extension().is_some_and(|e| e == "json") {
                std::fs::copy(entry.path(), into.join(entry.file_name()))
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

/// U-6's done-when, every run: changing one entry of the component model in a
/// copy of core changes only that entry's generated lines. Returns the lines
/// that changed outside it, and how many changed inside.
fn one_entry(package: &Path, integrity: &str, dir: &Path) -> Result<(Vec<String>, usize)> {
    const ENTRY: &str = "icon-button";
    let source = dir.join("package");
    copy_package(package, &source)?;
    let file = source
        .join("tokens")
        .join("components")
        .join("actions.json");
    let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    let mut category: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let name = category
        .get_mut("components")
        .and_then(serde_json::Value::as_array_mut)
        .and_then(|list| {
            list.iter_mut()
                .find(|c| c.get("id").and_then(serde_json::Value::as_str) == Some(ENTRY))
        })
        .and_then(|entry| entry.get_mut("name"))
        .ok_or("actions.json has no icon-button with a name")?;
    *name = serde_json::Value::String("Planted name".to_owned());
    std::fs::write(&file, category.to_string()).map_err(|e| e.to_string())?;
    let out = dir.join("generated");
    codegen(&source, integrity, &out, false)?;
    let mut outside = Vec::new();
    let mut inside = 0usize;
    for entry in std::fs::read_dir(generated_dir())
        .map_err(|e| e.to_string())?
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        let committed = std::fs::read_to_string(entry.path()).map_err(|e| e.to_string())?;
        let fresh = std::fs::read_to_string(out.join(&name)).map_err(|e| e.to_string())?;
        if committed.lines().count() != fresh.lines().count() {
            outside.push(format!("{name}: a different number of lines"));
            continue;
        }
        // The entry a line belongs to: the last component id at or above it.
        let mut current = String::new();
        for (a, b) in committed.lines().zip(fresh.lines()) {
            if let Some(id) = a
                .trim()
                .strip_prefix("(\"id\", Json::Text(\"")
                .and_then(|r| r.split('"').next())
            {
                id.clone_into(&mut current);
            }
            if a != b {
                if name == "model.rs" && current == ENTRY {
                    inside = inside.saturating_add(1);
                } else {
                    outside.push(format!("{name}: {}", b.trim()));
                }
            }
        }
    }
    Ok((outside, inside))
}

/// F-02's done-when, every run: regenerating from the pinned release changes
/// nothing, and changing one palette colour in a copy of it changes exactly
/// the two lines that carry that colour and nothing else.
fn verify_generated() -> Result<()> {
    let pin = core::pin()?;
    let package = core::fetch()?;
    let fresh = codegen(&package, &pin.integrity, &generated_dir(), true)
        .and_then(|()| font::check(&package));

    let mutated = root().join("target").join("xtask").join("core-mutated");
    let (changed, expected) = one_change(&package, &pin.integrity, &mutated)?;
    // Every changed line carries the new colour, typed (`0xC8, 0xB1, 0xF0`) or
    // as core wrote it (`#c8b1f0`), and nothing else changed.
    let one_change_ok = !changed.is_empty()
        && changed.iter().all(|line| {
            expected
                .iter()
                .any(|spelling| line.contains(spelling.as_str()))
        });
    if !one_change_ok {
        eprintln!(
            "verify-generated: one changed colour changed these lines:\n{}",
            changed.join("\n")
        );
    }
    let mutated = root().join("target").join("xtask").join("core-entry");
    let (outside, inside) = one_entry(&package, &pin.integrity, &mutated)?;
    let one_entry_ok = outside.is_empty() && inside > 0;
    if !one_entry_ok {
        eprintln!(
            "verify-generated: one changed model entry changed {inside} of its lines, and these outside it:\n{}",
            outside.join("\n")
        );
    }
    let pass = fresh.is_ok() && one_change_ok && one_entry_ok;
    stamp::write(
        "verify-generated",
        pass,
        "E1",
        &[("lines_changed_by_one_colour", changed.len())],
    )?;
    fresh?;
    if !one_entry_ok {
        return Err(
            "one changed model entry changed lines outside it, or none of its own".to_owned(),
        );
    }
    if one_change_ok {
        println!(
            "verify-generated: current with @prismata/core {}; one changed colour changes only the lines that carry it, and one changed model entry only its own",
            pin.version
        );
        Ok(())
    } else {
        Err("a one-colour change in core changed more than that colour's lines".to_owned())
    }
}

/// Copies the package, toggles the last digit of Prism's dark `primary` in
/// both token files, regenerates, and returns the generated lines that differ
/// from the committed ones, with the generator's spelling of the new colour.
fn one_change(package: &Path, integrity: &str, dir: &Path) -> Result<(Vec<String>, Vec<String>)> {
    let source = dir.join("package");
    let tokens = source.join("tokens");
    copy_package(package, &source)?;
    let flat_text = std::fs::read_to_string(package.join("tokens").join("prismata.json"))
        .map_err(|e| e.to_string())?;
    let flat: serde_json::Value = serde_json::from_str(&flat_text).map_err(|e| e.to_string())?;
    let old = flat
        .pointer("/palettes/prism/modes/dark/primary")
        .and_then(serde_json::Value::as_str)
        .ok_or("prismata.json has no palettes.prism.modes.dark.primary")?
        .to_owned();
    let last = old.chars().last().ok_or("empty colour")?;
    let toggled = if last.eq_ignore_ascii_case(&'0') {
        '1'
    } else {
        '0'
    };
    let new = format!(
        "{}{toggled}",
        old.get(..old.len().saturating_sub(1)).unwrap_or_default()
    );
    for file in ["prismata.json", "prismata.tokens.json"] {
        let text = std::fs::read_to_string(package.join("tokens").join(file))
            .map_err(|e| e.to_string())?;
        std::fs::write(tokens.join(file), text.replace(&old, &new)).map_err(|e| e.to_string())?;
    }
    let out = dir.join("generated");
    codegen(&source, integrity, &out, false)?;
    let mut changed = Vec::new();
    for name in ["mod.rs", "tokens.rs", "flat.rs", "data.rs", "states.rs"] {
        let committed =
            std::fs::read_to_string(generated_dir().join(name)).map_err(|e| e.to_string())?;
        let regenerated = std::fs::read_to_string(out.join(name)).map_err(|e| e.to_string())?;
        let (a, b): (Vec<&str>, Vec<&str>) =
            (committed.lines().collect(), regenerated.lines().collect());
        if a.len() != b.len() {
            changed.push(format!("{name}: {} lines became {}", a.len(), b.len()));
            continue;
        }
        changed.extend(
            a.iter()
                .zip(&b)
                .filter(|(x, y)| x != y)
                .map(|(_, y)| format!("{name}: {}", y.trim())),
        );
    }
    // The generator writes colours as `Color::rgb(0xRR, 0xGG, 0xBB)`.
    let hex = new.trim_start_matches('#');
    let byte = |i: usize| {
        hex.get(i..i.saturating_add(2))
            .unwrap_or_default()
            .to_ascii_uppercase()
    };
    Ok((
        changed,
        vec![
            format!("0x{}, 0x{}, 0x{}", byte(0), byte(2), byte(4)),
            new.clone(),
        ],
    ))
}

/// The commit pipeline, in the order a reader expects: formatting, the panic
/// lints, the tests, the literal lint, and the check that the gates bite.
fn ci() -> Result<()> {
    let mut fmt = cargo();
    fmt.args(["fmt", "--all", "--check"]);
    run(fmt, "cargo fmt --check")?;
    lint_panics()?;
    verify_generated()?;
    verify_conformance()?;
    let mut test = cargo();
    test.args(["test", "--workspace", "--locked"]);
    run(test, "cargo test")?;
    verify_timing()?;
    for gate in [
        "verify-focus",
        "verify-keyboard",
        "verify-touch",
        "verify-remote",
    ] {
        verify_screen(gate, "operable")?;
    }
    verify_screen("verify-a11y", "access")?;
    appearance::verify()?;
    lint_tokens_gate(&[])?;
    verify_gates()
}
