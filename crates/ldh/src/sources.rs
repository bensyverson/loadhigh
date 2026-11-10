//! Reading the sources a PATH means: the one place `ldh` reads source files
//! (a host crate; 07 ▸ Portability keeps the core crates free of I/O). Which
//! files a PATH means, and what each is named, is `ldh-check`'s policy
//! ([`ldh_check::source_files`]); this module only lists folders, follows
//! links and reads files for it.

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
        return Ok(vec![read(path, name)?]);
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ldh-sources-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(dir: &Path, rel: &str, text: &[u8]) {
        let path = dir.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn s(p: &Path) -> String {
        p.to_string_lossy().into_owned()
    }

    #[test]
    fn a_file_is_itself_and_a_directory_its_files_named_from_the_path() {
        let dir = scratch("names");
        write(&dir, "game/main.ldh", b"var a: u8 = 1\n");
        write(&dir, "game/src/b.ldh", b"");
        write(&dir, "game/.ldh/x.ldh", b"");
        let file = s(&dir.join("game/main.ldh"));
        let sources = load(&file).unwrap();
        assert_eq!(sources[0].name, file);
        assert_eq!(sources[0].text, "var a: u8 = 1\n");
        let game = s(&dir.join("game"));
        let names: Vec<String> = load(&game).unwrap().into_iter().map(|f| f.name).collect();
        assert_eq!(
            names,
            [format!("{game}/main.ldh"), format!("{game}/src/b.ldh")]
        );
    }

    #[test]
    fn missing_not_ldh_not_utf8_and_empty_are_errors() {
        let dir = scratch("errors");
        write(&dir, "notes.txt", b"");
        write(&dir, "bad.ldh", &[0xff, 0xfe]);
        let missing = s(&dir.join("nosuch"));
        assert_eq!(
            load(&missing),
            Err(LoadError::Missing {
                path: missing.clone()
            })
        );
        let notes = s(&dir.join("notes.txt"));
        assert_eq!(
            load(&notes),
            Err(LoadError::NotLdh {
                path: notes.clone()
            })
        );
        let bad = s(&dir.join("bad.ldh"));
        assert_eq!(load(&bad), Err(LoadError::NotUtf8 { path: bad.clone() }));
        let empty = scratch("empty");
        write(&empty, "notes.txt", b"");
        assert_eq!(
            load(&s(&empty)),
            Err(LoadError::List(ListError::NoSources { dir: s(&empty) }))
        );
    }
}
