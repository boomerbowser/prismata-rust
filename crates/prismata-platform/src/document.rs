//! A file or a folder that the person chose, or that the application shares.

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

/// Where a [`Document`] is.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum At {
    Path(PathBuf),
    /// Android's `content://` address: another application holds it, and it
    /// has no path.
    Address(String),
}

/// A file or a folder, wherever the system keeps it.
///
/// Most systems name one by its path. Android gives an address in its place.
/// So it is read, written and listed through
/// [`Platform::open_file`](crate::Platform::open_file) and
/// [`Platform::list`](crate::Platform::list), which work for both.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Document {
    name: String,
    at: At,
}

impl Document {
    /// One that Android names by an address.
    #[must_use]
    pub fn at_address(name: String, address: String) -> Self {
        Self {
            name,
            at: At::Address(address),
        }
    }

    /// Its name, to show.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its path, where it has one.
    #[must_use]
    pub fn path(&self) -> Option<&Path> {
        match &self.at {
            At::Path(path) => Some(path),
            At::Address(_) => None,
        }
    }

    /// Its address, where it has one in place of a path.
    #[must_use]
    pub fn address(&self) -> Option<&str> {
        match &self.at {
            At::Path(_) => None,
            At::Address(address) => Some(address),
        }
    }
}

impl From<PathBuf> for Document {
    fn from(path: PathBuf) -> Self {
        let name = path.file_name().unwrap_or(path.as_os_str());
        Self {
            name: name.to_string_lossy().into_owned(),
            at: At::Path(path),
        }
    }
}

/// What a file is opened for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Access {
    /// To be read.
    Read,
    /// To be written from the start, with nothing left of what was there.
    Write,
}

fn no_path() -> io::Error {
    io::Error::new(
        io::ErrorKind::Unsupported,
        "this system has no documents without a path",
    )
}

/// Opens a file that has a path.
pub(crate) fn open_file(document: &Document, access: Access) -> io::Result<File> {
    let path = document.path().ok_or_else(no_path)?;
    match access {
        Access::Read => File::open(path),
        Access::Write => File::create(path),
    }
}

/// What is in a folder that has a path, in the order of its names.
pub(crate) fn list(folder: &Document) -> io::Result<Vec<Document>> {
    let path = folder.path().ok_or_else(no_path)?;
    let mut found = std::fs::read_dir(path)?
        .map(|entry| entry.map(|e| Document::from(e.path())))
        .collect::<io::Result<Vec<_>>>()?;
    found.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(found)
}
