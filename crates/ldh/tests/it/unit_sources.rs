use ldh::sources::*;
use ldh_check::ListError;
use std::fs;
use std::path::Path;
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
