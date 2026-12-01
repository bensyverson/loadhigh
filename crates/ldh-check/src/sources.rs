//! A game's sources: which files a PATH means, decided over a folder
//! listing the host supplies ([`source_files`]). A web editor or an LSP
//! gives the same answer as `ldh check` by supplying its own [`Listing`];
//! the host's only part is reading folders and files. Checking the files is
//! [`crate::check_sources`].
//!
//! A directory PATH means every `.ldh` file under it (the extension read
//! with case), in every folder but hidden ones (a name starting with `.`,
//! such as `.ldh/` or `.gbcli/`), following folder links: a link back into a
//! folder it is inside, or to a folder already walked, is an error rather
//! than a loop or a file read twice. Files are sorted by their path under
//! the PATH, and each is named from where the PATH was given, the PATH
//! joined to the file's path with `/`, so every name opens from the working
//! directory and a file has one name whether it was reached through its
//! directory or given itself (rulings ▸ Twenty-eighth round 2 and 3).
//! `ldh check` on a file also reads the visible `.ldh` files directly beside
//! it through [`source_siblings`], without walking asset or other subfolders.

/// The extension of a LoadHigh source file.
pub const SOURCE_EXTENSION: &str = "ldh";

/// Whether a file of this name is a source: `NAME.ldh`, the case as written.
pub fn is_source_name(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(stem, ext)| !stem.is_empty() && ext == SOURCE_EXTENSION)
}

/// The name a file PATH gets in diagnostics and revs: as typed, without a
/// leading `./`, so the file and directory forms agree.
pub fn file_name(path: &str) -> String {
    let mut rest = path;
    while let Some(after) = rest.strip_prefix("./") {
        rest = after.trim_start_matches('/');
    }
    rest.to_owned()
}

/// The name of the file at `rel` (relative, `/`-separated) under the
/// directory PATH `root`.
pub fn name_under(root: &str, rel: &str) -> String {
    let root = file_name(root);
    let trimmed = root.trim_end_matches('/');
    if root.starts_with('/') && trimmed.is_empty() {
        format!("/{rel}")
    } else if trimmed.is_empty() || trimmed == "." {
        rel.to_owned()
    } else {
        format!("{trimmed}/{rel}")
    }
}

/// What identifies a folder however it is reached (the host's canonical
/// path, say), so a link back to one is seen.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DirId(pub String);

/// One entry of a folder, with links already followed by the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub kind: EntryKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryKind {
    /// A file, or anything that is not a folder: only its name is read.
    File,
    Dir(DirId),
}

/// The folders of a game, as the host can read them.
pub trait Listing {
    type Error;
    /// The entries of the folder named `dir` (as [`source_files`] names it:
    /// from the working directory), in any order.
    fn list(&mut self, dir: &str) -> Result<Vec<Entry>, Self::Error>;
}

/// Why a directory PATH gave no file list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListError<E> {
    /// No `.ldh` file anywhere under the directory.
    NoSources { dir: String },
    /// The host could not list the folder `dir`.
    Unlistable { dir: String, error: E },
    /// The folder link `link` leads to `target`, a folder that holds it or
    /// one already walked.
    LinkLoop { link: String, target: String },
}

/// The source files under the directory PATH `root` (whose identity is
/// `root_id`), named and sorted as the module comment says.
pub fn source_files<L: Listing>(
    root: &str,
    root_id: DirId,
    listing: &mut L,
) -> Result<Vec<String>, ListError<L::Error>> {
    let mut walk = Walk {
        root,
        listing,
        seen: vec![(root_id, file_name(root))],
        files: Vec::new(),
    };
    walk.dir(root, "")?;
    if walk.files.is_empty() {
        return Err(ListError::NoSources {
            dir: file_name(root),
        });
    }
    walk.files.sort();
    Ok(walk.files.iter().map(|rel| name_under(root, rel)).collect())
}

/// The explicitly named `file` and the visible `.ldh` files directly beside
/// it under `root`, sorted and named as [`source_files`] names them. Unlike
/// a directory check, this does not descend into subfolders. An explicitly
/// named hidden file stays in the list; its hidden siblings do not.
pub fn source_siblings<L: Listing>(
    file: &str,
    root: &str,
    listing: &mut L,
) -> Result<Vec<String>, ListError<L::Error>> {
    let requested = file_name(file);
    let entries = listing.list(root).map_err(|error| ListError::Unlistable {
        dir: file_name(root),
        error,
    })?;
    // `root` holds the named file, so its entry is the one of its last
    // part's name, however the rest of the PATH was spelled.
    let own = requested.rsplit('/').next().unwrap_or(&requested);
    let mut files: Vec<(String, String)> = entries
        .into_iter()
        .filter(|e| e.kind == EntryKind::File && is_source_name(&e.name))
        .filter(|e| e.name != own && !e.name.starts_with('.'))
        .map(|e| {
            let name = name_under(root, &e.name);
            (e.name, name)
        })
        .collect();
    files.push((own.to_owned(), requested.clone()));
    // By name in the folder, so a spelling does not reorder the program.
    files.sort();
    Ok(files.into_iter().map(|(_, name)| name).collect())
}

struct Walk<'a, L> {
    root: &'a str,
    listing: &'a mut L,
    /// Every folder walked or being walked, the root first, with the name
    /// it was reached by: a folder met again is a loop or a second way in.
    seen: Vec<(DirId, String)>,
    /// The files found, by path under the root.
    files: Vec<String>,
}

impl<L: Listing> Walk<'_, L> {
    /// Walks the folder named `dir`, whose path under the root is `prefix`.
    fn dir(&mut self, dir: &str, prefix: &str) -> Result<(), ListError<L::Error>> {
        let entries = self
            .listing
            .list(dir)
            .map_err(|error| ListError::Unlistable {
                dir: file_name(dir),
                error,
            })?;
        for entry in entries {
            if entry.name.starts_with('.') {
                continue;
            }
            let rel = format!("{prefix}{}", entry.name);
            match entry.kind {
                EntryKind::File if is_source_name(&entry.name) => self.files.push(rel),
                EntryKind::File => {}
                EntryKind::Dir(id) => {
                    let name = name_under(self.root, &rel);
                    if let Some((_, target)) = self.seen.iter().find(|(seen, _)| *seen == id) {
                        return Err(ListError::LinkLoop {
                            link: name,
                            target: target.clone(),
                        });
                    }
                    self.seen.push((id, name.clone()));
                    self.dir(&name, &format!("{rel}/"))?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// A tree in memory: folder name to entries, as a host would list it.
    struct Tree(BTreeMap<String, Vec<Entry>>);

    impl Listing for Tree {
        type Error = String;
        fn list(&mut self, dir: &str) -> Result<Vec<Entry>, String> {
            self.0
                .get(dir)
                .cloned()
                .ok_or_else(|| format!("cannot list {dir}"))
        }
    }

    fn file(name: &str) -> Entry {
        Entry {
            name: name.into(),
            kind: EntryKind::File,
        }
    }

    fn dir(name: &str, id: &str) -> Entry {
        Entry {
            name: name.into(),
            kind: EntryKind::Dir(DirId(id.into())),
        }
    }

    fn tree(folders: &[(&str, Vec<Entry>)]) -> Tree {
        Tree(
            folders
                .iter()
                .map(|(n, e)| ((*n).to_owned(), e.clone()))
                .collect(),
        )
    }

    fn id(s: &str) -> DirId {
        DirId(s.into())
    }

    #[test]
    fn a_directory_is_every_ldh_file_but_hidden_ones_sorted_and_named_from_the_path() {
        let mut t = tree(&[
            (
                "game",
                vec![
                    dir("src", "/g/src"),
                    file("main.ldh"),
                    file("notes.md"),
                    dir(".ldh", "/g/.ldh"),
                    file("Upper.LDH"),
                ],
            ),
            (
                "game/src",
                vec![file("z.ldh"), file("a.ldh"), file(".hidden.ldh")],
            ),
        ]);
        assert_eq!(
            source_files("game", id("/g"), &mut t),
            Ok(vec![
                "game/main.ldh".to_owned(),
                "game/src/a.ldh".into(),
                "game/src/z.ldh".into()
            ])
        );
    }

    #[test]
    fn a_file_and_its_visible_ldh_siblings_do_not_reach_subfolders() {
        let mut t = tree(&[(
            "game/src",
            vec![
                file("b.ldh"),
                file(".other.ldh"),
                file("a.ldh"),
                file(".hidden.ldh"),
                file("Upper.LDH"),
                dir("nested", "/g/src/nested"),
            ],
        )]);
        assert_eq!(
            source_siblings("game/src/a.ldh", "game/src", &mut t),
            Ok(vec!["game/src/a.ldh".into(), "game/src/b.ldh".into()])
        );
        assert_eq!(
            source_siblings("game/src/.hidden.ldh", "game/src", &mut t),
            Ok(vec![
                "game/src/.hidden.ldh".into(),
                "game/src/a.ldh".into(),
                "game/src/b.ldh".into()
            ])
        );
    }

    #[test]
    fn a_file_is_read_once_however_the_path_to_it_is_spelled() {
        let mut t = tree(&[(
            "game",
            vec![file("b.ldh"), file("a.ldh"), file(".hidden.ldh")],
        )]);
        for spelled in ["game//a.ldh", "game/./a.ldh", "game///a.ldh"] {
            assert_eq!(
                source_siblings(spelled, "game", &mut t),
                Ok(vec![spelled.to_owned(), "game/b.ldh".into()]),
                "{spelled}"
            );
        }
        // The files keep their order, whichever of them was spelled out.
        assert_eq!(
            source_siblings("game//b.ldh", "game", &mut t),
            Ok(vec!["game/a.ldh".into(), "game//b.ldh".into()])
        );
        assert_eq!(
            source_siblings("game//.hidden.ldh", "game", &mut t),
            Ok(vec![
                "game//.hidden.ldh".into(),
                "game/a.ldh".into(),
                "game/b.ldh".into()
            ])
        );
    }

    #[test]
    fn the_working_directory_names_files_bare_and_a_trailing_slash_is_dropped() {
        let mut t = tree(&[(".", vec![file("g.ldh")]), ("./", vec![file("g.ldh")])]);
        assert_eq!(
            source_files(".", id("/w"), &mut t),
            Ok(vec!["g.ldh".into()])
        );
        let mut t = tree(&[("game/", vec![file("g.ldh")])]);
        assert_eq!(
            source_files("game/", id("/g"), &mut t),
            Ok(vec!["game/g.ldh".into()])
        );
    }

    #[test]
    fn a_file_path_drops_a_leading_dot_slash_so_both_forms_agree() {
        assert_eq!(file_name("./game/src/a.ldh"), "game/src/a.ldh");
        assert_eq!(
            file_name("game/src/a.ldh"),
            name_under("./game", "src/a.ldh")
        );
        assert_eq!(file_name("/abs/a.ldh"), "/abs/a.ldh");
        assert_eq!(name_under("/", "a.ldh"), "/a.ldh");
    }

    #[test]
    fn only_name_dot_ldh_is_a_source() {
        assert!(is_source_name("a.ldh"));
        assert!(!is_source_name("a.LDH"));
        assert!(!is_source_name(".ldh"));
        assert!(!is_source_name("ldh"));
        assert!(!is_source_name("a.ldh.txt"));
    }

    #[test]
    fn an_unlistable_subfolder_is_named_and_no_sources_is_an_error() {
        let mut t = tree(&[("game", vec![dir("sub", "/g/sub")])]);
        assert_eq!(
            source_files("game", id("/g"), &mut t),
            Err(ListError::Unlistable {
                dir: "game/sub".into(),
                error: "cannot list game/sub".into()
            })
        );
        let mut t = tree(&[("game", vec![file("notes.txt")])]);
        assert_eq!(
            source_files("game", id("/g"), &mut t),
            Err(ListError::NoSources { dir: "game".into() })
        );
    }

    #[test]
    fn a_folder_link_is_followed_and_a_loop_or_a_second_way_in_is_an_error() {
        let mut t = tree(&[
            ("game", vec![dir("src", "/real")]),
            ("game/src", vec![file("a.ldh")]),
        ]);
        assert_eq!(
            source_files("game", id("/g"), &mut t),
            Ok(vec!["game/src/a.ldh".into()])
        );
        let mut t = tree(&[
            ("game", vec![dir("src", "/g/src")]),
            ("game/src", vec![file("a.ldh"), dir("up", "/g")]),
        ]);
        assert_eq!(
            source_files("game", id("/g"), &mut t),
            Err(ListError::LinkLoop {
                link: "game/src/up".into(),
                target: "game".into()
            })
        );
        let mut t = tree(&[
            ("game", vec![dir("a", "/x"), dir("b", "/x")]),
            ("game/a", vec![file("a.ldh")]),
        ]);
        assert_eq!(
            source_files("game", id("/g"), &mut t),
            Err(ListError::LinkLoop {
                link: "game/b".into(),
                target: "game/a".into()
            })
        );
    }
}
