//! Prismata Rust's gates (design 09 §6; `docs/evidence-plan.md`).
//!
//! ```text
//! cargo xtask lint-tokens [path...]   no design value typed into library source
//! cargo xtask lint-panics             Clippy with design 09 §2's lints as errors
//! cargo xtask verify-supply           cargo-deny: licences, advisories, sources
//! cargo xtask verify-gates            the gates fail on planted defects (F-01)
//! cargo xtask verify-behaviour        springs match core, volume is conserved, state is immediate
//! cargo xtask verify-timing           every recipe meets T-1 to T-5 (U-5)
//! cargo xtask verify-theme            each axis changes what it should and nothing else, per scope
//! cargo xtask verify-idle             zero frames drawn in ten seconds at rest, on every host
//! cargo xtask verify-floors           no text, icon or indicator crosses a spacing floor
//! cargo xtask verify-materials        every material's recipe and fallbacks, and native mappings
//! cargo xtask verify-faults           the fault-injection suite ends with a responsive tree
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
mod lint_tokens;
mod stamp;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

type Result<T> = std::result::Result<T, String>;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((gate, rest)) = args.split_first() else {
        eprintln!(
            "usage: cargo xtask <lint-tokens|lint-panics|verify-supply|verify-gates|verify-behaviour|verify-timing|verify-theme|verify-idle|verify-floors|verify-materials|verify-faults|verify-appearance|verify-focus|verify-keyboard|verify-touch|verify-remote|verify-a11y|ci>"
        );
        return ExitCode::FAILURE;
    };
    let outcome = match gate.as_str() {
        "lint-tokens" => lint_tokens_gate(rest),
        "lint-panics" => lint_panics(),
        "verify-supply" => verify_supply(),
        "verify-gates" => verify_gates(),
        "verify-behaviour" => verify_one(
            "verify-behaviour",
            "prismata-motion",
            "behaviour",
            "springs match core, volume is conserved, and state is immediate in every tier",
        ),
        "verify-timing" => verify_timing(),
        "verify-theme" => verify_one(
            "verify-theme",
            "prismata-ui",
            "theme",
            "each axis changes what it should and nothing else, per scope",
        ),
        "verify-idle" => verify_idle(),
        "verify-floors" => verify_one(
            "verify-floors",
            "prismata-ui",
            "layout",
            "no text, icon or indicator crosses a floor, at every scale factor and text size",
        ),
        "verify-materials" => verify_one(
            "verify-materials",
            "prismata-render",
            "materials",
            "every material draws its recipe's layers and all four fallbacks, and each reviewed native mapping passes",
        ),
        "verify-faults" => verify_one(
            "verify-faults",
            "prismata-testkit",
            "faults",
            "the fault-injection suite ends with a responsive tree and no panic",
        ),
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

/// The library's source: every crate's `src`, never `xtask` or placeholders.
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

/// One named test in `tests` of `package`, which must have run and passed.
fn run_exact(gate: &str, package: &str, tests: &str) -> Result<()> {
    let mut test = cargo();
    test.args([
        "test",
        "--locked",
        "--package",
        package,
        "--test",
        tests,
        "--",
        "--exact",
    ]);
    test.arg(gate.replace('-', "_"));
    // A test of another name would run nothing, and that is no pass.
    let ran = test
        .output()
        .map_err(|e| format!("{gate} ({package} {tests}): {e}"))?;
    let said = String::from_utf8_lossy(&ran.stdout);
    if ran.status.success() && said.contains("1 passed") {
        Ok(())
    } else {
        let why = String::from_utf8_lossy(&ran.stderr);
        Err(format!("{gate} ({package} {tests}) failed:\n{said}\n{why}"))
    }
}

/// Runs one gate's exact test, stamps it and says what passed.
fn verify_one(gate: &str, package: &str, tests: &str, message: &str) -> Result<()> {
    let outcome = run_exact(gate, package, tests);
    stamp::write(gate, outcome.is_ok(), "E2", &[])?;
    if outcome.is_ok() {
        println!("{gate}: {message}");
    }
    outcome
}

/// One input alone works the test component, in each form and on each class of
/// device; and what is planted for the check is found (F-09).
fn verify_screen(gate: &str, tests: &str) -> Result<()> {
    verify_one(
        gate,
        "prismata-ui",
        tests,
        "the test component passes, and what is planted for it is found",
    )
}

/// No input and no pending work: zero frames drawn in ten seconds, on every
/// host in hand: the element tree, the simulated host and a window's pane.
fn verify_idle() -> Result<()> {
    let hosts = [
        ("prismata-ui", "idle"),
        ("prismata-testkit", "host"),
        ("prismata-shell", "pane"),
    ];
    let mut outcome = Ok(());
    for (package, tests) in hosts {
        if let Err(failure) = run_exact("verify-idle", package, tests) {
            outcome = Err(failure);
            break;
        }
    }
    stamp::write(
        "verify-idle",
        outcome.is_ok(),
        "E2",
        &[("hosts", hosts.len())],
    )?;
    if outcome.is_ok() {
        println!(
            "verify-idle: zero frames are drawn in ten seconds at rest, on every host in hand"
        );
    }
    outcome
}

/// The commit pipeline, in the order a reader expects: formatting, the panic
/// lints, the tests, the literal lint, and the check that the gates bite.
fn ci() -> Result<()> {
    let mut fmt = cargo();
    fmt.args(["fmt", "--all", "--check"]);
    run(fmt, "cargo fmt --check")?;
    lint_panics()?;
    let mut test = cargo();
    test.args(["test", "--workspace", "--locked"]);
    run(test, "cargo test")?;
    verify_one(
        "verify-behaviour",
        "prismata-motion",
        "behaviour",
        "springs match core, volume is conserved, and state is immediate in every tier",
    )?;
    verify_timing()?;
    verify_one(
        "verify-theme",
        "prismata-ui",
        "theme",
        "each axis changes what it should and nothing else, per scope",
    )?;
    verify_idle()?;
    verify_one(
        "verify-floors",
        "prismata-ui",
        "layout",
        "no text, icon or indicator crosses a floor, at every scale factor and text size",
    )?;
    verify_one(
        "verify-materials",
        "prismata-render",
        "materials",
        "every material draws its recipe's layers and all four fallbacks, and each reviewed native mapping passes",
    )?;
    verify_one(
        "verify-faults",
        "prismata-testkit",
        "faults",
        "the fault-injection suite ends with a responsive tree and no panic",
    )?;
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
