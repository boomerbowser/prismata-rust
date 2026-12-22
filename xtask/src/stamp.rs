//! The evidence stamp every gate writes (`docs/evidence-plan.md` §3), so that
//! a result can always be traced to the sources it ran against (R-12).

use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::process::Command;

fn output(program: &str, args: &[&str]) -> Option<String> {
    Command::new(program)
        .args(args)
        .current_dir(crate::root())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_owned())
}

/// The SHA-256 of `bytes`, in lower-case hexadecimal.
pub(crate) fn sha256_of(bytes: &[u8]) -> String {
    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

fn sha256(path: &std::path::Path) -> Option<String> {
    std::fs::read(path).ok().map(|bytes| sha256_of(&bytes))
}

/// Writes `target/evidence/<gate>.json`.
pub(crate) fn write(
    gate: &str,
    pass: bool,
    tier: &str,
    counts: &[(&str, usize)],
) -> crate::Result<()> {
    let root = crate::root();
    let dirty = output("git", &["status", "--porcelain"]).is_none_or(|s| !s.is_empty());
    let host_triple = output("rustc", &["-vV"])
        .and_then(|v| {
            v.lines()
                .find_map(|l| l.strip_prefix("host: ").map(str::to_owned))
        })
        .unwrap_or_default();
    let host = match std::env::var("RUNNER_NAME") {
        Ok(runner) => format!(
            "{runner} ({} {})",
            std::env::consts::OS,
            std::env::consts::ARCH
        ),
        Err(_) => format!(
            "local ({} {})",
            std::env::consts::OS,
            std::env::consts::ARCH
        ),
    };
    let stamp = serde_json::json!({
        "gate": gate,
        "result": if pass { "pass" } else { "fail" },
        "commit": output("git", &["rev-parse", "HEAD"]),
        "dirty": dirty,
        "lockfile": sha256(&root.join("Cargo.lock")),
        "core": crate::core::pin().ok().map(|p| format!("{} ({})", p.version, p.integrity)),
        "toolchain": output("rustc", &["-V"]),
        "target": host_triple,
        "tier": tier,
        "host": host,
        "artefacts": {},
        "counts": counts.iter().map(|(k, v)| ((*k).to_owned(), serde_json::json!(v))).collect::<serde_json::Map<_, _>>(),
    });
    let dir = root.join("target").join("evidence");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let text = serde_json::to_string_pretty(&stamp).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(format!("{gate}.json")), text + "\n").map_err(|e| e.to_string())
}
