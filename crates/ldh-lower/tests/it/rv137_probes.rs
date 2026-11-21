//! Review rv137's lowering probes of commit 402d263b: question 725 (b)'s
//! map parameters (map_args.rs) and question 710 (a)'s stored references
//! (refs.rs). Each asserts what the lowering must do, so a red probe is a
//! finding.

use ldh_lower::LowerError;

use crate::support::lower_text;

const MAPS: &str = "game P { target: dmg, edition: 1 }
tiles tt (empty, wall)
tileprops tt { solid: [wall] }
map lv cell 8 ram legend { '.': empty, '#': wall } \"\"\"
##
##
\"\"\"
map lw cell 8 ram legend { '.': empty, '#': wall } \"\"\"
..
..
\"\"\"
var seen: bool = false
";

fn refused(text: &str, why: &str) {
    match lower_text("p", text) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(why), "{what}"),
        Err(e) => panic!("not refused by name: {e}"),
        Ok(_) => panic!("lowered, not refused for {why}"),
    }
}

/// Two levels, each passing its own map to `look`, which passes it on
/// to `peek` through a `fn`'s value: `pass` gives back its parameter, so
/// `peek`'s parameter can name either map wherever it runs.
#[test]
fn rv137_a_map_through_a_fn_value_counts_every_shown_map() {
    refused(
        &format!(
            "{MAPS}fn pass(m: map) -> map {{\n  return m\n}}\nproc peek(m: map) {{\n  seen = props_at(m, 0, 0).solid\n}}\nproc look(m: map) {{\n  peek(pass(m))\n}}\nscene Level {{\n  map lv\n  look(lv)\n  wait 3\n  goto Away\n}}\nscene Away {{\n  map lw\n  loop {{\n    look(lw)\n    yield\n  }}\n}}\nstart Level\n"
        ),
        "from code that can run in scene `",
    );
}

/// The same map passed by a third routine called in both scenes with
/// `lv` only from `Level` and `lw` only from `Away`, through a `map`
/// parameter two calls deep: lowers (the safe form of Errata 62).
#[test]
fn rv137_three_levels_of_each_scenes_own_map_lower() {
    let text = format!(
        "{MAPS}proc peek(m: map) {{\n  seen = props_at(m, 0, 0).solid\n}}\nproc mid(m: map) {{\n  peek(m)\n}}\nproc top(m: map) {{\n  mid(m)\n}}\nscene Level {{\n  map lv\n  top(lv)\n  wait 3\n  goto Away\n}}\nscene Away {{\n  map lw\n  loop {{\n    top(map)\n    yield\n  }}\n}}\nstart Level\n"
    );
    if let Err(e) = lower_text("p", &text) {
        panic!("refused: {e}");
    }
}

/// `mid` is called with `lw` from `Away` only, but `top` (called in
/// `Level`) calls `mid` with `lw` too: `peek` can name `lw` in `Level`.
#[test]
fn rv137_a_map_named_two_calls_up_in_another_scene_is_refused() {
    refused(
        &format!(
            "{MAPS}proc peek(m: map) {{\n  seen = props_at(m, 0, 0).solid\n}}\nproc mid(m: map) {{\n  peek(m)\n}}\nproc top() {{\n  mid(lw)\n}}\nscene Level {{\n  map lv\n  top()\n  wait 3\n  goto Away\n}}\nscene Away {{\n  map lw\n  loop {{\n    mid(lw)\n    yield\n  }}\n}}\nstart Level\n"
        ),
        "from code that can run in scene `Level`",
    );
}

/// The corpus (S4's programs and fixtures/programs) refused by none of the
/// refusals 402d263b and b2a1cd98 add or keep: a stored reference across a
/// `goto`, an array of references, `==` of records holding one, and a walk
/// some of the code's scenes hold. Prints each program's outcome.
#[test]
#[ignore = "pre-release: corpus scan, about 1.6 s"]
fn prerelease_rv137_no_corpus_program_meets_the_new_refusals() {
    let repo = crate::support::repo();
    let mut files = Vec::new();
    for dir in ["fixtures/parse/s4", "fixtures/programs"] {
        for e in std::fs::read_dir(repo.join(dir)).expect("the corpus") {
            let path = e.expect("an entry").path();
            if path.extension().is_some_and(|x| x == "ldh") {
                files.push(path);
            }
        }
    }
    files.sort();
    let new = ["Errata 61", "some of the code's scenes hold", "generation"];
    let mut hits = Vec::new();
    for path in files {
        let text = std::fs::read_to_string(&path).expect("a program");
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), &text)];
        let checked = ldh_check::check(&parses);
        if checked.runnable().is_none() {
            eprintln!("{name}: does not check");
            continue;
        }
        match ldh_lower::lower(&checked) {
            Ok(_) => eprintln!("{name}: lowers"),
            Err(e) => {
                let e = e.to_string();
                eprintln!("{name}: {e}");
                if new.iter().any(|n| e.contains(n)) {
                    hits.push(format!("{name}: {e}"));
                }
            }
        }
    }
    assert!(hits.is_empty(), "{hits:#?}");
}
