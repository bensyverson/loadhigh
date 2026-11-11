//! The neighbors of review rv19's probes that the probes do not cover: the
//! sounds of an `sfx` line (09 ▸ Assets), the fixes of names declared and
//! imported, and a kind declared twice.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

/// Each diagnostic as `CODE: message :line`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{}: {} :{}", d.code.name(), d.message, d.primary.line))
        .collect()
}

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

// ---- sfx and song (09 ▸ Assets) -------------------------------------------------

#[test]
fn a_misspelled_sound_is_never_offered_from() {
    assert_eq!(
        all("sfx blip from \"a.sfx\"\nactor Hero 8x8 {\n  every frame {\n    play fro\n  }\n}\n"),
        vec!["D-UNKNOWN-NAME: fro is not declared :4"]
    );
}

#[test]
fn a_sound_named_after_a_from_line_is_declared_once() {
    assert_eq!(
        all("sfx blip from \"a.sfx\"\nsfx blip from \"b.sfx\"\n"),
        vec![
            "D-MEMBER-TWICE: blip is named twice in the program; it is declared at :1, and again here :2"
        ]
    );
}

/// A deliberate pin: `song` declares one name, and `from` is none.
#[test]
fn music_from_names_no_song() {
    assert_eq!(
        all(
            "song tune from \"a.uge\"\nactor Hero 8x8 {\n  every frame {\n    music from\n  }\n}\n"
        ),
        vec!["D-UNKNOWN-NAME: from is not declared :4"]
    );
}

// ---- a declaration refused as a second of its name (03 ▸ Scopes and names) ------

#[test]
fn a_scene_declared_twice_is_refused_once() {
    assert_eq!(
        all(
            "scene S {\n  a: u8 = 0\n  yield\n}\nscene S {\n  b: bool = false\n  b = true\n  yield\n}\n"
        ),
        vec![
            "D-MEMBER-TWICE: S is named twice in the program; it is declared at :1, and again here :5"
        ]
    );
}

#[test]
fn a_fn_declared_twice_is_refused_once() {
    assert_eq!(
        all("fn f() -> u8 {\n  return 1\n}\nfn f() -> bool {\n  return true\n}\n"),
        vec![
            "D-MEMBER-TWICE: f is named twice in the program; it is declared at :1, and again here :4"
        ]
    );
}

#[test]
fn an_actor_declared_again_in_another_file_is_refused_once() {
    let parse = |name, src| ldh_syntax::check(name, src);
    let files = [
        parse("a.ldh", "actor A 8x8 {\n  hp: u8 = 1\n  yield\n}\n"),
        parse(
            "b.ldh",
            "actor A 8x8 {\n  mp: u8 = 1\n  mp = 2\n  yield\n}\n",
        ),
    ];
    let got: Vec<String> = ldh_check::check(&files)
        .diagnostics
        .iter()
        .map(|d| format!("{}: {} :{}", d.code.name(), d.message, d.primary.line))
        .collect();
    assert_eq!(
        got,
        vec![
            "D-MEMBER-TWICE: A is named twice in the program; it is declared at a.ldh:1, and again here :1"
        ]
    );
}

// ---- names both declared and imported (08 ▸ D-MEMBER-TWICE) ---------------------

/// Applies the edits of `ds` to `src` (one file), as forty_fourth_round.rs's
/// helper does.
fn apply<'d>(src: &str, ds: impl IntoIterator<Item = &'d Diagnostic>) -> String {
    let mut edits: Vec<_> = ds
        .into_iter()
        .flat_map(|d| d.fixes.iter())
        .map(|e| (e.span.start, e.span.end, e.replacement.clone()))
        .collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    let mut out = src.to_owned();
    for (s, e, r) in edits {
        out.replace_range(s..e, &r);
    }
    out
}

const USE: &str = "use std.platformer { step, control, accelerate }";

/// The declarations of `names`, each a proc of no parameters.
fn procs(names: &[&str]) -> String {
    names
        .iter()
        .map(|n| format!("proc {n}() {{\n}}\n"))
        .collect()
}

#[test]
fn every_fix_of_a_use_with_several_declared_names_applies_together() {
    for (declared, fixed) in [
        (
            &["step", "accelerate"][..],
            "use std.platformer { control }",
        ),
        (
            &["control", "accelerate"][..],
            "use std.platformer { step }",
        ),
        (
            &["step", "control"][..],
            "use std.platformer { accelerate }",
        ),
        (&["step", "control", "accelerate"][..], "use std.platformer"),
    ] {
        let decls = procs(declared);
        for src in [format!("{USE}\n{decls}"), format!("{decls}{USE}\n")] {
            let ds = checked(&src);
            assert_eq!(ds.len(), declared.len(), "{src}\n{ds:#?}");
            let out = apply(&src, &ds);
            assert!(out.contains(&format!("{fixed}\n")), "{out}");
            clean(&out);
        }
    }
}

/// A deliberate pin (green before the fix): each diagnostic's fix applied
/// alone still leaves a program that parses.
#[test]
fn each_fix_of_a_use_with_several_declared_names_applies_alone() {
    let src = format!("{USE}\n{}", procs(&["step", "control", "accelerate"]));
    let ds = checked(&src);
    assert_eq!(ds.len(), 3, "{ds:#?}");
    for d in &ds {
        let out = apply(&src, [d]);
        let p = ldh_syntax::check("t.ldh", &out);
        assert!(p.errors().is_empty(), "{out}\n{:?}", p.errors());
    }
}
