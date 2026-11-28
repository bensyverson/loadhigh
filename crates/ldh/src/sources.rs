//! Reading the sources a PATH means: the one place `ldh` reads source files
//! (a host crate; 07 ▸ Portability keeps the core crates free of I/O). Which
//! files a PATH means, and what each is named, is `ldh-check`'s policy
//! ([`ldh_check::source_files`] and [`ldh_check::source_siblings`]); this
//! module only lists folders, follows links and reads files for it.

use std::fs;
use std::path::Path;

use ldh_check::{DirId, Entry, EntryKind, ListError, Listing, SourceFile};

/// Why a PATH gave no sources.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    Missing {
        path: String,
    },
    /// A file that is not a `.ldh` file: the invocation is wrong (exit 2).
    NotLdh {
        path: String,
    },
    Unreadable {
        path: String,
        why: String,
    },
    NotUtf8 {
        path: String,
    },
    /// The directory's file list could not be made.
    List(ListError<String>),
}

/// The sources `path` means, named as `ldh-check` names them.
pub fn load(path: &str) -> Result<Vec<SourceFile>, LoadError> {
    load_inner(path, false)
}

/// The sources `ldh check` reads. A file is checked as its folder's
/// program, since its sibling `.ldh` files declare names in the same game.
pub fn load_with_siblings(path: &str) -> Result<Vec<SourceFile>, LoadError> {
    load_inner(path, true)
}

fn load_inner(path: &str, siblings: bool) -> Result<Vec<SourceFile>, LoadError> {
    let meta = fs::metadata(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => LoadError::Missing { path: path.into() },
        _ => unreadable(path, &e),
    })?;
    if !meta.is_dir() {
        let name = ldh_check::file_name(path);
        let file = Path::new(path).file_name().and_then(|n| n.to_str());
        if !file.is_some_and(ldh_check::is_source_name) {
            return Err(LoadError::NotLdh { path: name });
        }
        if siblings {
            let parent = Path::new(path)
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
                .to_string_lossy()
                .into_owned();
            let names =
                ldh_check::source_siblings(path, &parent, &mut Folders).map_err(LoadError::List)?;
            return names
                .into_iter()
                .map(|name| read(&name, name.clone()))
                .collect();
        }
        return Ok(vec![read(path, name)?]);
    }
    load_directory(path)
}

fn load_directory(path: &str) -> Result<Vec<SourceFile>, LoadError> {
    let root = dir_id(path).map_err(|e| unreadable(path, &e))?;
    let names = ldh_check::source_files(path, root, &mut Folders).map_err(LoadError::List)?;
    names
        .into_iter()
        .map(|name| read(&name, name.clone()))
        .collect()
}

/// The file system, listed for `ldh-check`'s policy: a link is followed, so
/// it lists as what it leads to; a link that leads nowhere lists as a file,
/// so a dangling `.ldh` link fails to read under its own name.
struct Folders;

impl Listing for Folders {
    type Error = String;

    fn list(&mut self, dir: &str) -> Result<Vec<Entry>, String> {
        let mut out = Vec::new();
        for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            let kind = match fs::metadata(&path) {
                Ok(m) if m.is_dir() => {
                    EntryKind::Dir(dir_id(&path.to_string_lossy()).map_err(|e| e.to_string())?)
                }
                _ => EntryKind::File,
            };
            out.push(Entry {
                name: entry.file_name().to_string_lossy().into_owned(),
                kind,
            });
        }
        Ok(out)
    }
}

/// A folder's identity however it is reached: its canonical path.
fn dir_id(path: &str) -> std::io::Result<DirId> {
    let canonical = fs::canonicalize(path)?;
    Ok(DirId(canonical.to_string_lossy().into_owned()))
}

/// Reads the file at `path` as the source `name`.
fn read(path: &str, name: String) -> Result<SourceFile, LoadError> {
    let bytes = fs::read(path).map_err(|e| unreadable(&name, &e))?;
    let text = String::from_utf8(bytes).map_err(|_| LoadError::NotUtf8 { path: name.clone() })?;
    Ok(SourceFile { name, text })
}

fn unreadable(path: &str, e: &std::io::Error) -> LoadError {
    LoadError::Unreadable {
        path: ldh_check::file_name(path),
        why: e.to_string(),
    }
}
