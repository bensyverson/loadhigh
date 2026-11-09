//! Which files a PATH means, read: the one place `ldh` reads source files
//! (a host crate; 07 ▸ Portability keeps the core crates free of I/O).
//!
//! A PATH is a game directory or one `.ldh` file (07 ▸ Verbs). A directory
//! means every `.ldh` file under it, in every folder but hidden ones (a name
//! starting with `.`, such as `.ldh/` or `.gbcli/`), sorted by path, each
//! named relative to the directory with `/` separators, as diagnostics name
//! files (ldh-diag ▸ Span). A file is named as the user typed it.

use std::fs;
use std::path::Path;

use ldh_help::ExitCode;

/// One source file: its name in diagnostics, and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub name: String,
    pub text: String,
}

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
    NoSources {
        dir: String,
    },
    Unreadable {
        path: String,
        why: String,
    },
    NotUtf8 {
        path: String,
    },
}

const EXTENSION: &str = "ldh";

/// The sources `path` means.
pub fn load(path: &str) -> Result<Vec<Source>, LoadError> {
    let at = Path::new(path);
    let meta = fs::metadata(at).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => LoadError::Missing { path: path.into() },
        _ => unreadable(path, &e),
    })?;
    if meta.is_file() {
        if at.extension().is_none_or(|x| x != EXTENSION) {
            return Err(LoadError::NotLdh { path: path.into() });
        }
        return Ok(vec![read(at, path.to_owned(), path)?]);
    }
    let mut names = Vec::new();
    walk(at, "", path, &mut names)?;
    if names.is_empty() {
        return Err(LoadError::NoSources { dir: path.into() });
    }
    names.sort();
    names
        .into_iter()
        .map(|name| {
            let shown = format!("{}/{name}", path.trim_end_matches('/'));
            read(&at.join(&name), name, &shown)
        })
        .collect()
}

/// Pushes the `.ldh` files under `dir` onto `out`, as paths relative to the
/// top directory with `prefix` before them. Symbolic links to folders are
/// not followed, so a link cycle cannot loop.
fn walk(dir: &Path, prefix: &str, shown: &str, out: &mut Vec<String>) -> Result<(), LoadError> {
    let entries = fs::read_dir(dir).map_err(|e| unreadable(shown, &e))?;
    for entry in entries {
        let entry = entry.map_err(|e| unreadable(shown, &e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let rel = format!("{prefix}{name}");
        let kind = entry.file_type().map_err(|e| unreadable(&rel, &e))?;
        if kind.is_dir() {
            walk(&entry.path(), &format!("{rel}/"), shown, out)?;
        } else if Path::new(&name).extension().is_some_and(|x| x == EXTENSION) {
            out.push(rel);
        }
    }
    Ok(())
}

/// Reads the file at `at` as the source `name`; `shown` names it in errors.
fn read(at: &Path, name: String, shown: &str) -> Result<Source, LoadError> {
    let bytes = fs::read(at).map_err(|e| unreadable(shown, &e))?;
    let text = String::from_utf8(bytes).map_err(|_| LoadError::NotUtf8 {
        path: shown.to_owned(),
    })?;
    Ok(Source { name, text })
}

fn unreadable(path: &str, e: &std::io::Error) -> LoadError {
    LoadError::Unreadable {
        path: path.to_owned(),
        why: e.to_string(),
    }
}

impl LoadError {
    pub const fn exit_code(&self) -> ExitCode {
        match self {
            LoadError::NotLdh { .. } => ExitCode::Usage,
            _ => ExitCode::Unreadable,
        }
    }

    /// The error as `verb` prints it on stderr, with a remedy.
    pub fn text(&self, verb: &str) -> String {
        let (what, remedy) = match self {
            LoadError::Missing { path } => (
                format!("no file or directory `{path}`"),
                "give a game directory or a .ldh file; with no PATH, ldh uses .",
            ),
            LoadError::NotLdh { path } => (
                format!("`{path}` is not a .ldh file"),
                "give a game directory or a .ldh file",
            ),
            LoadError::NoSources { dir } => (
                format!("no .ldh file under `{dir}`"),
                "give the game's directory, or a .ldh file (hidden folders are skipped)",
            ),
            LoadError::Unreadable { path, why } => (
                format!("cannot read `{path}`: {why}"),
                "check the path's permissions",
            ),
            LoadError::NotUtf8 { path } => (
                format!("`{path}` is not UTF-8 text"),
                "save the file as UTF-8",
            ),
        };
        format!("ldh {verb}: {what}\nremedy: {remedy}\n")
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

    fn write(dir: &Path, rel: &str, text: &str) {
        let path = dir.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn names(sources: &[Source]) -> Vec<&str> {
        sources.iter().map(|s| s.name.as_str()).collect()
    }

    #[test]
    fn a_file_is_itself_named_as_typed() {
        let dir = scratch("file");
        write(&dir, "a.ldh", "var a: u8 = 1\n");
        let path = dir.join("a.ldh").to_string_lossy().into_owned();
        let sources = load(&path).unwrap();
        assert_eq!(names(&sources), [path.as_str()]);
        assert_eq!(sources[0].text, "var a: u8 = 1\n");
    }

    #[test]
    fn a_directory_is_every_ldh_file_under_it_but_hidden_ones_sorted() {
        let dir = scratch("dir");
        write(&dir, "game.ldh", "");
        write(&dir, "src/z.ldh", "");
        write(&dir, "src/a.ldh", "");
        write(&dir, "src/notes.md", "");
        write(&dir, ".ldh/x.ldh", "");
        write(&dir, "src/.hidden.ldh", "");
        let sources = load(&dir.to_string_lossy()).unwrap();
        assert_eq!(names(&sources), ["game.ldh", "src/a.ldh", "src/z.ldh"]);
    }

    #[test]
    fn a_missing_path_or_an_empty_directory_is_unreadable() {
        let dir = scratch("errors");
        write(&dir, "notes.txt", "");
        let missing = dir.join("nosuch").to_string_lossy().into_owned();
        assert_eq!(
            load(&missing),
            Err(LoadError::Missing {
                path: missing.clone()
            })
        );
        let d = dir.to_string_lossy().into_owned();
        assert_eq!(load(&d), Err(LoadError::NoSources { dir: d.clone() }));
        assert_eq!(load(&d).unwrap_err().exit_code(), ExitCode::Unreadable);
    }

    #[test]
    fn a_file_that_is_not_ldh_is_a_usage_error() {
        let dir = scratch("notldh");
        write(&dir, "notes.txt", "");
        let path = dir.join("notes.txt").to_string_lossy().into_owned();
        let e = load(&path).unwrap_err();
        assert_eq!(e, LoadError::NotLdh { path });
        assert_eq!(e.exit_code(), ExitCode::Usage);
    }

    #[test]
    fn a_file_that_is_not_utf8_is_unreadable() {
        let dir = scratch("utf8");
        fs::write(dir.join("bad.ldh"), [0xff, 0xfe]).unwrap();
        let path = dir.join("bad.ldh").to_string_lossy().into_owned();
        assert_eq!(load(&path), Err(LoadError::NotUtf8 { path }));
    }

    #[test]
    fn every_load_error_names_the_path_and_a_remedy() {
        for e in [
            LoadError::Missing { path: "p".into() },
            LoadError::NotLdh { path: "p".into() },
            LoadError::NoSources { dir: "p".into() },
            LoadError::Unreadable {
                path: "p".into(),
                why: "denied".into(),
            },
            LoadError::NotUtf8 { path: "p".into() },
        ] {
            let text = e.text("check");
            assert!(text.starts_with("ldh check: "), "{text}");
            assert!(text.contains("`p`"), "{text}");
            assert!(text.contains("\nremedy: "), "{text}");
        }
    }
}
