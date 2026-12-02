//! The pinned `@prismata/core` release (plan entry F-02).
//!
//! `prismata-core` is generated from core's *published* npm package, never
//! from a checkout beside the repository, so CI and every developer generate
//! from the same bytes. The root manifest pins the version and the package's
//! npm integrity (`[workspace.metadata.prismata.core]`); `fetch` downloads the
//! tarball, refuses it unless its SHA-512 matches, and unpacks it under
//! `target/core/<version>/`.

use sha2::{Digest, Sha512};
use std::path::PathBuf;
use std::process::Command;

/// The pinned release.
pub(crate) struct Pin {
    pub(crate) version: String,
    pub(crate) integrity: String,
}

/// Reads the pin from the root manifest.
pub(crate) fn pin() -> crate::Result<Pin> {
    let manifest = std::fs::read_to_string(crate::root().join("Cargo.toml"))
        .map_err(|e| format!("Cargo.toml: {e}"))?;
    let mut inside = false;
    let (mut version, mut integrity) = (None, None);
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            inside = line == "[workspace.metadata.prismata.core]";
            continue;
        }
        if inside && let Some((key, value)) = line.split_once('=') {
            let value = value.trim().trim_matches('"').to_owned();
            match key.trim() {
                "version" => version = Some(value),
                "integrity" => integrity = Some(value),
                _ => {}
            }
        }
    }
    Ok(Pin {
        version: version.ok_or("Cargo.toml: [workspace.metadata.prismata.core] has no version")?,
        integrity: integrity
            .ok_or("Cargo.toml: [workspace.metadata.prismata.core] has no integrity")?,
    })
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
    let status = Command::new("curl")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--output",
        ])
        .arg(&tarball)
        .arg(&url)
        .status()
        .map_err(|e| format!("curl: {e}"))?;
    if !status.success() {
        return Err(format!("could not download {url}"));
    }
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
