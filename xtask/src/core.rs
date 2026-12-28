//! The release of core that the library follows. Everything of core's comes from its own
//! crate, `prismata-core`, which cargo pins.

use std::path::PathBuf;
use std::process::Command;

/// The members of `[workspace.metadata.prismata.<table>]` in the root
/// manifest, unquoted.
pub(crate) fn metadata(table: &str) -> crate::Result<Vec<(String, String)>> {
    let manifest = std::fs::read_to_string(crate::root().join("Cargo.toml"))
        .map_err(|e| format!("Cargo.toml: {e}"))?;
    let header = format!("[workspace.metadata.prismata.{table}]");
    Ok(manifest
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != header)
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| {
            (
                key.trim().to_owned(),
                value.trim().trim_matches('"').to_owned(),
            )
        })
        .collect())
}

/// The member `key` of a metadata table.
pub(crate) fn member(table: &str, key: &str) -> crate::Result<String> {
    metadata(table)?
        .into_iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v)
        .ok_or_else(|| format!("Cargo.toml: [workspace.metadata.prismata.{table}] has no {key}"))
}

/// The version of `prismata-core` that the manifest at `path` pins.
fn pinned(path: &str) -> crate::Result<String> {
    let text = std::fs::read_to_string(crate::root().join(path));
    let text = text.map_err(|e| format!("{path}: {e}"))?;
    let after = |line: &str| {
        let version = line.trim().strip_prefix("prismata-core = \"=")?;
        Some(version.strip_suffix('"')?.to_owned())
    };
    let version = text.lines().find_map(after);
    version.ok_or_else(|| format!("{path} pins no prismata-core"))
}

/// The pinned release. The baseline and the application that `tools/bundled.sh` builds
/// have to be of the same one.
pub(crate) fn release() -> crate::Result<String> {
    let version = pinned("Cargo.toml")?;
    let bundled = pinned("tools/bundled/Cargo.toml")?;
    if bundled != version {
        return Err(format!(
            "tools/bundled has core {bundled}, and not {version}"
        ));
    }
    let tag = member("baseline", "tag")?;
    if tag != format!("v{version}") {
        return Err(format!("the baseline is {tag}, and core {version}"));
    }
    Ok(version)
}

/// The folder of `prismata-core`, as cargo has it.
pub(crate) fn krate() -> crate::Result<PathBuf> {
    let mut cargo = crate::cargo();
    cargo.args(["metadata", "--format-version", "1", "--locked"]);
    let said = cargo.output().map_err(|e| format!("cargo metadata: {e}"))?;
    let all: serde_json::Value =
        serde_json::from_slice(&said.stdout).map_err(|e| format!("cargo metadata: {e}"))?;
    let packages = all.get("packages").and_then(serde_json::Value::as_array);
    let core = packages.into_iter().flatten().find(|package| {
        package.get("name").and_then(serde_json::Value::as_str) == Some("prismata-core")
    });
    let manifest = core.and_then(|package| package.get("manifest_path")?.as_str());
    let manifest = PathBuf::from(manifest.ok_or("cargo knows no prismata-core")?);
    let folder = manifest.parent().ok_or("prismata-core is in no folder")?;
    Ok(folder.to_path_buf())
}

/// Downloads `url` to `to`.
pub(crate) fn download(url: &str, to: &std::path::Path) -> crate::Result<()> {
    let status = Command::new("curl")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--retry",
            // The waits double from a second, so this rides out about a minute.
            "6",
            "--output",
        ])
        .arg(to)
        .arg(url)
        .status()
        .map_err(|e| format!("curl: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("could not download {url}"))
    }
}
