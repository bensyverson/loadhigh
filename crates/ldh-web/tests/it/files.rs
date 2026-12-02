use ldh_check::{DirId, Listing, source_files};
use ldh_web::Files;

#[test]
fn a_path_is_held_without_dot_slash_or_double_slashes() {
    let mut f = Files::new();
    f.add("./a//b.txt", vec![1, 2]);
    assert_eq!(f.get("a/b.txt"), Some(&[1u8, 2][..]));
    assert_eq!(f.get("/a/b.txt"), Some(&[1u8, 2][..]));
    assert_eq!(f.get("a/c.txt"), None);
    assert_eq!(f.len(), 1);
}

#[test]
fn the_check_policy_finds_sources_in_subfolders_and_skips_hidden_ones() {
    let mut f = Files::new();
    f.add("main.ldh", b"x".to_vec());
    f.add("lib/util.ldh", b"x".to_vec());
    f.add("assets/a.png", vec![0]);
    f.add(".hidden/skip.ldh", b"x".to_vec());
    let names = source_files(".", DirId(String::new()), &mut f).unwrap();
    assert_eq!(names, vec!["lib/util.ldh", "main.ldh"]);
}

#[test]
fn listing_a_folder_gives_its_files_and_each_subfolder_once() {
    let mut f = Files::new();
    f.add("a/x.ldh", vec![]);
    f.add("a/y.ldh", vec![]);
    f.add("a/b/z.ldh", vec![]);
    f.add("a/b/w.ldh", vec![]);
    let mut names: Vec<String> = f.list("a").unwrap().into_iter().map(|e| e.name).collect();
    names.sort();
    assert_eq!(names, vec!["b", "x.ldh", "y.ldh"]);
}
