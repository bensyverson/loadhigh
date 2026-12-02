//! Reading an example folder into the in-memory map a browser would hold.

use std::fs;
use std::path::{Path, PathBuf};

use ldh_web::Files;

/// The repo's `examples/<name>` folder.
pub fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

/// Every file under `dir`, keyed by its path under it.
pub fn read_folder(dir: &Path) -> Files {
    let mut files = Files::new();
    walk(dir, dir, &mut files);
    files
}

fn walk(root: &Path, dir: &Path, files: &mut Files) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            walk(root, &path, files);
        } else {
            let rel = path.strip_prefix(root).unwrap().to_str().unwrap();
            files.add(rel, fs::read(&path).unwrap());
        }
    }
}

/// A one-file game.
pub fn single(name: &str, text: &str) -> Files {
    let mut files = Files::new();
    files.add(name, text.as_bytes().to_vec());
    files
}
