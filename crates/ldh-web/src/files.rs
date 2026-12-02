//! A game's files held in memory, keyed by relative path: what a browser
//! has after the person picks a folder, and the only "file system" the
//! wasm build sees.

use std::collections::BTreeMap;

use ldh_check::{DirId, Entry, EntryKind, Listing};

/// Path to bytes. Paths are `/`-separated and relative to the game's folder.
#[derive(Clone, Debug, Default)]
pub struct Files {
    map: BTreeMap<String, Vec<u8>>,
}

/// The key a path is held under: no leading `./` or `/`, no empty parts.
fn key(path: &str) -> String {
    path.split('/')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect::<Vec<_>>()
        .join("/")
}

impl Files {
    pub fn new() -> Self {
        Files::default()
    }

    /// Holds `bytes` as the file at `path`, replacing any file there.
    pub fn add(&mut self, path: &str, bytes: Vec<u8>) {
        self.map.insert(key(path), bytes);
    }

    /// The file at `path`.
    pub fn get(&self, path: &str) -> Option<&[u8]> {
        self.map.get(&key(path)).map(Vec::as_slice)
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

/// The folders of the map, listed for `ldh-check`'s source policy, so the
/// browser means the same files by "a game folder" that `ldh check` does.
impl Listing for Files {
    type Error = String;

    /// `dir` is a folder's path, `.` or empty for the root.
    fn list(&mut self, dir: &str) -> Result<Vec<Entry>, String> {
        let dir = key(dir);
        let prefix = if dir.is_empty() {
            String::new()
        } else {
            format!("{dir}/")
        };
        let mut out: Vec<Entry> = Vec::new();
        for path in self.map.keys() {
            let Some(rest) = path.strip_prefix(&prefix) else {
                continue;
            };
            match rest.split_once('/') {
                None => out.push(Entry {
                    name: rest.to_owned(),
                    kind: EntryKind::File,
                }),
                Some((folder, _)) => {
                    if !out.iter().any(|e| e.name == folder) {
                        out.push(Entry {
                            name: folder.to_owned(),
                            kind: EntryKind::Dir(DirId(format!("{prefix}{folder}"))),
                        });
                    }
                }
            }
        }
        Ok(out)
    }
}
