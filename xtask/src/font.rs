//! Manrope, as `prismata-text` bundles it.
//!
//! Core publishes the typeface as WOFF2, which is made for the web. What an
//! application loads is the TrueType file inside, so `cargo xtask write-font`
//! takes it out once and it is committed. `verify-font` takes it out
//! again and compares: nobody edits the file, and a new core release that
//! changes the typeface is seen.
//!
//! Core's description of Frost's grain is bundled too, by `prismata-render`, and is
//! compared in the same way.

use std::path::{Path, PathBuf};

/// The files: core's name for each, and the name here.
const LICENCE: &str = "Manrope-LICENSE.txt";
const FACE: &str = "Manrope.ttf";

fn fonts_dir() -> PathBuf {
    crate::root()
        .join("crates")
        .join("prismata-text")
        .join("fonts")
}

/// What core publishes, as it is bundled: each file's name and its bytes.
fn published(package: &Path) -> crate::Result<[(&'static str, Vec<u8>); 2]> {
    let fonts = package.join("assets").join("fonts");
    let read = |name: &str| {
        let path = fonts.join(name);
        std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
    };
    let face = wuff::decompress_woff2(&read("manrope.woff2")?)
        .map_err(|e| format!("core's manrope.woff2: {e:?}"))?;
    Ok([(FACE, face), (LICENCE, read(LICENCE)?)])
}

/// Frost's grain, as core describes it, and where it is bundled.
fn grain(package: &Path) -> crate::Result<(PathBuf, Vec<u8>)> {
    let from = package.join("assets").join("grain.svg");
    let bytes = std::fs::read(&from).map_err(|e| format!("{}: {e}", from.display()))?;
    let crates = crate::root().join("crates");
    let to = crates.join("prismata-render").join("assets");
    Ok((to.join("grain.svg"), bytes))
}

/// Writes the bundled files.
pub(crate) fn write(package: &Path) -> crate::Result<()> {
    let (to, bytes) = grain(package)?;
    std::fs::write(&to, bytes).map_err(|e| format!("{}: {e}", to.display()))?;
    let dir = fonts_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for (name, bytes) in published(package)? {
        let path = dir.join(name);
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

/// Compares the committed files with what core publishes.
pub(crate) fn check(package: &Path) -> crate::Result<()> {
    let (to, bytes) = grain(package)?;
    if std::fs::read(&to).ok().as_deref() != Some(bytes.as_slice()) {
        return Err(format!(
            "{} is not what core publishes; run `cargo xtask write-font`",
            to.display()
        ));
    }
    for (name, bytes) in published(package)? {
        let path = fonts_dir().join(name);
        if std::fs::read(&path).ok().as_deref() != Some(bytes.as_slice()) {
            return Err(format!(
                "{} is not what core publishes; run `cargo xtask write-font`",
                path.display()
            ));
        }
    }
    Ok(())
}
