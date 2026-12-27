//! The release of core that the library follows.
//!
//! Everything of core's comes from its own crate, `prismata-core`, which cargo pins, but
//! for the icons. Those are in the npm package of the same release, and a test reads them.
//! The root manifest pins that package's integrity (`[workspace.metadata.prismata.core]`);
//! `fetch` downloads the tarball, refuses it unless its SHA-512 matches, and unpacks it
//! under `target/core/<version>/`.

use sha2::{Digest, Sha512};
use std::path::PathBuf;
use std::process::Command;

/// The pinned release.
pub(crate) struct Pin {
    pub(crate) version: String,
    pub(crate) integrity: String,
}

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

/// Reads the pin from the root manifest.
pub(crate) fn pin() -> crate::Result<Pin> {
    Ok(Pin {
        version: member("core", "version")?,
        integrity: member("core", "integrity")?,
    })
}

/// The crate, the package, the baseline and the application that `tools/bundled.sh`
/// builds are of one release.
fn same_release(pin: &Pin) -> crate::Result<()> {
    let wanted = format!("prismata-core = \"={}\"", pin.version);
    for path in ["Cargo.toml", "tools/bundled/Cargo.toml"] {
        let text = std::fs::read_to_string(crate::root().join(path));
        let text = text.map_err(|e| format!("{path}: {e}"))?;
        if !text.lines().any(|line| line.trim() == wanted) {
            return Err(format!("{path} does not have `{wanted}`"));
        }
    }
    let tag = member("baseline", "tag")?;
    if tag != format!("v{}", pin.version) {
        return Err(format!("the baseline is {tag}, and core {}", pin.version));
    }
    Ok(())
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

/// Standard base64, as npm writes integrity hashes.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let symbol = |index: u32| {
        char::from(
            ALPHABET
                .get(usize::try_from(index & 63).unwrap_or(0))
                .copied()
                .unwrap_or(b'='),
        )
    };
    let mut out = String::with_capacity(bytes.len().div_ceil(3).saturating_mul(4));
    for chunk in bytes.chunks(3) {
        let b = [
            chunk.first().copied().unwrap_or(0),
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(symbol(n >> 18));
        out.push(symbol(n >> 12));
        out.push(if chunk.len() > 1 { symbol(n >> 6) } else { '=' });
        out.push(if chunk.len() > 2 { symbol(n) } else { '=' });
    }
    out
}

/// The unpacked package directory for the pin, fetched and verified if needed.
pub(crate) fn fetch() -> crate::Result<PathBuf> {
    let pin = pin()?;
    same_release(&pin)?;
    let dir = crate::root().join("target").join("core").join(&pin.version);
    let package = dir.join("package");
    let marker = dir.join("integrity");
    if std::fs::read_to_string(&marker).is_ok_and(|m| m == pin.integrity)
        && package.join("package.json").is_file()
    {
        return Ok(package);
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let tarball = dir.join("package.tgz");
    let url = format!(
        "https://registry.npmjs.org/@prismata/core/-/core-{}.tgz",
        pin.version
    );
    download(&url, &tarball)?;
    let bytes = std::fs::read(&tarball).map_err(|e| format!("{}: {e}", tarball.display()))?;
    let actual = format!("sha512-{}", base64(&Sha512::digest(&bytes)));
    if actual != pin.integrity {
        return Err(format!(
            "{url}: integrity {actual} does not match the pinned {}",
            pin.integrity
        ));
    }
    if package.exists() {
        std::fs::remove_dir_all(&package).map_err(|e| format!("{}: {e}", package.display()))?;
    }
    let status = Command::new("tar")
        .arg("-xzf")
        .arg(&tarball)
        .arg("-C")
        .arg(&dir)
        .status()
        .map_err(|e| format!("tar: {e}"))?;
    if !status.success() {
        return Err(format!("could not unpack {}", tarball.display()));
    }
    std::fs::write(&marker, &pin.integrity).map_err(|e| e.to_string())?;
    println!("fetched @prismata/core {} ({})", pin.version, pin.integrity);
    Ok(package)
}

#[cfg(test)]
mod tests {
    use super::base64;

    #[test]
    fn base64_matches_the_standard_vectors() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }
}
