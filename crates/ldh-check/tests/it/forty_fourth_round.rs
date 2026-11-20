//! Rulings ▸ Forty-fourth round (leaf `Jo0dxB`): a top-level name declared
//! twice, `TileProps`, `center`'s and `settile`'s signatures, the button
//! sets alone, and the declared-and-imported fix.

use ldh_diag::Diagnostic;

fn checked_files(files: &[(&str, &str)]) -> Vec<Diagnostic> {
    let parses: Vec<_> = files
        .iter()
        .map(|(name, src)| {
            let p = ldh_syntax::check(name, src);
            assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
            p
        })
        .collect();
    ldh_check::check(&parses).diagnostics
}

fn checked(src: &str) -> Vec<Diagnostic> {
    checked_files(&[("t.ldh", src)])
}

fn show(ds: &[Diagnostic]) -> Vec<String> {
    ds.iter()
        .map(|d| format!("{}: {} :{}", d.code.name(), d.message, d.primary.line))
        .collect()
}

/// Each diagnostic as `CODE: message :line`.
fn all(src: &str) -> Vec<String> {
    show(&checked(src))
}

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

// ---- 1. a top-level name declared twice (question 170) ------------------------

#[test]
fn two_procs_of_one_name_are_named_twice_at_the_later() {
    let ds = checked("proc step() {\n}\nproc step() {\n}\n");
    assert_eq!(
        show(&ds),
        vec![
            "D-MEMBER-TWICE: step is named twice in the program; it is declared at :1, and again here :3"
        ]
    );
    assert_eq!(ds[0].remedy.as_deref(), Some("delete one, or rename it"));
    assert!(ds[0].fixes.is_empty());
}

#[test]
fn each_pair_of_declarations_is_named_twice() {
    for (a, b) in [
        ("proc step() {\n}", "var step: u8 = 0"),
        ("record R { x: u8 }", "record R { y: u8 }"),
        ("sfx boom", "var boom: u8 = 0"),
        ("tiles ts (a, b)", "var ts: u8 = 0"),
        ("enum E { a, b }", "union E { A, B }"),
        ("let K: u8 = 1", "fn K() -> u8 {\n  return 1\n}"),
    ] {
        let src = format!("{a}\n{b}\n");
        let got = all(&src);
        assert_eq!(got.len(), 1, "{src}\n{got:#?}");
        assert!(
            got[0].starts_with("D-MEMBER-TWICE: ")
                && got[0].contains("is named twice in the program"),
            "{src}\n{got:#?}"
        );
    }
}

#[test]
fn a_name_declared_in_two_files_is_named_twice_in_the_second() {
    let ds = checked_files(&[
        ("a.ldh", "var step: u8 = 0\n"),
        ("b.ldh", "proc step() {\n}\n"),
    ]);
    assert_eq!(ds.len(), 1, "{:#?}", show(&ds));
    assert_eq!(&*ds[0].primary.file, "b.ldh");
    assert_eq!(
        ds[0].message,
        "step is named twice in the program; it is declared at a.ldh:1, and again here"
    );
}

/// The bare name means the first declaration, whichever kind comes first:
/// a use typed by the second would be a second error.
#[test]
fn the_bare_name_means_the_first_declaration() {
    let first_var = "var step: u8 = 0\nproc step() {\n}\nproc p() {\n  step = 3\n}\n";
    assert_eq!(all(first_var).len(), 1, "{:#?}", all(first_var));
    let first_proc = "proc step() {\n}\nvar step: u8 = 0\nproc p() {\n  step()\n}\n";
    assert_eq!(all(first_proc).len(), 1, "{:#?}", all(first_proc));
    let records = "record R { x: u8 }\nrecord R { y: u8 }\nproc p() {\n  let r = R(x: 1)\n}\n";
    assert_eq!(all(records).len(), 1, "{:#?}", all(records));
}

#[test]
fn a_declaration_named_like_a_modules_reach_is_named_twice() {
    let got = all("use std.platformer\nproc platformer() {\n}\n");
    assert_eq!(
        got,
        vec![
            "D-MEMBER-TWICE: platformer is named twice in the program; use std.platformer brings it in at :1, and it is declared here :2"
        ]
    );
    let got = all("var platformer: u8 = 0\nuse std.platformer\n");
    assert_eq!(
        got,
        vec![
            "D-MEMBER-TWICE: platformer is named twice in the program; it is declared at :1, and use std.platformer brings it in here :2"
        ]
    );
}

/// One module used from two files, or twice, is one name.
#[test]
fn one_module_used_twice_is_not_named_twice() {
    let ds = checked_files(&[
        ("a.ldh", "use std.platformer\n"),
        ("b.ldh", "use std.platformer\nuse std.platformer\n"),
    ]);
    assert_eq!(show(&ds), Vec::<String>::new());
}

/// A program's own `Choice` shadows the menu's built-in (question 174 and
/// Ben's addition of 2026-11-11), and `Choice` stays the built-in.
#[test]
fn a_programs_choice_shadows_the_built_in() {
    let ds = checked(
        "union Choice { Yes, No }\ntask t() {\n  let c = await menu [\"A\"]\n  if c is .Back { return }\n}\n",
    );
    assert_eq!(
        show(&ds),
        vec!["D-SHADOWS-BUILTIN: union Choice shadows the built-in Choice :1"]
    );
    assert_eq!(
        ds[0].remedy.as_deref(),
        Some("this hides the built-in Choice; give it its own name")
    );
    assert!(ds[0].fixes.is_empty());
}

// ---- the declared-and-imported fix (Ben, 2026-11-11) --------------------------

/// Applies every fix of `ds` to `src` (one file).
fn apply(src: &str, ds: &[Diagnostic]) -> String {
    let mut edits: Vec<_> = ds
        .iter()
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

#[test]
fn declared_and_imported_is_fixed_by_leaving_the_name_out_of_the_braces() {
    let decl = "proc step(x: u8) {\n}\nproc p() {\n  step(1)\n}\n";
    for (use_line, fixed) in [
        ("use std.platformer { step }", "use std.platformer"),
        (
            "use std.platformer { step, control, accelerate }",
            "use std.platformer { control, accelerate }",
        ),
        (
            "use std.platformer { control, step, accelerate }",
            "use std.platformer { control, accelerate }",
        ),
        (
            "use std.platformer { control, accelerate, step }",
            "use std.platformer { control, accelerate }",
        ),
    ] {
        for src in [format!("{use_line}\n{decl}"), format!("{decl}{use_line}\n")] {
            let ds = checked(&src);
            assert_eq!(ds.len(), 1, "{src}\n{:#?}", show(&ds));
            assert_eq!(ds[0].fixes.len(), 1, "{src}\n{:#?}", ds[0]);
            let out = apply(&src, &ds);
            assert!(out.contains(&format!("{fixed}\n")), "{out}");
            clean(&out);
        }
    }
}

// ---- 2. TileProps (question 160) --------------------------------------------------

const LEVEL: &str = "tiles ts (empty, spike)\ntileprops ts { hazard: [spike], deadly: [spike] }\nmap level cell 8 tiles ts legend { '.': empty } \"\"\"\n.\n\"\"\"\nvar g: bool = false\n";

#[test]
fn props_at_is_tileprops_of_bool_fields() {
    clean(&format!(
        "{LEVEL}proc p() {{\n  let t = props_at(level, 0, 0)\n  g = t.solid || t.oneway || t.hazard || t.pickup || t.exit\n  g = props_at(level, 1, 1).deadly\n  let k: TileProps = t\n  if t.solid {{ g = true }}\n}}\n"
    ));
}

#[test]
fn an_unknown_property_is_unknown_name_with_the_nearest() {
    let got = all(&format!(
        "{LEVEL}proc p() {{\n  g = props_at(level, 0, 0).sold\n}}\n"
    ));
    assert_eq!(
        got,
        vec!["D-UNKNOWN-NAME: TileProps.sold is not declared; nearest: TileProps.solid :8"]
    );
}

#[test]
fn a_property_is_a_bool() {
    let got = all(&format!(
        "{LEVEL}var n: u8 = 0\nproc p() {{\n  n = props_at(level, 0, 0).deadly\n}}\n"
    ));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-TYPE-MISMATCH: expected u8"),
        "{got:#?}"
    );
}

// ---- 3. center and settile (question 161) -------------------------------------------

#[test]
fn centers_row_is_a_u8() {
    let got = all("proc p() {\n  center(\"hi\", 3)\n  center(\"hi\", true)\n}\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-TYPE-MISMATCH: expected u8 in argument row of center"),
        "{got:#?}"
    );
}

/// No result: each call is typed as a proc's missing result is, `()`.
/// Refusing such a call as a value is not built for a proc either
/// (question 180).
#[test]
fn center_and_settile_have_no_result() {
    let src = format!(
        "{LEVEL}proc p() {{\n  let a = center(\"hi\", 3)\n  let b = settile(level, 0, 0, ts.spike)\n}}\n"
    );
    let parses = [ldh_syntax::check("t.ldh", &src)];
    let c = ldh_check::check(&parses);
    let at = |needle: &str| {
        let off = src.find(needle).unwrap();
        c.program
            .expr_types
            .iter()
            .filter(|(k, _)| k.start == off && k.kind == ldh_syntax::NodeKind::CallExpr)
            .map(|(_, t)| t.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(at("center(\"hi\", 3)"), vec!["()"]);
    assert_eq!(at("settile(level"), vec!["()"]);
}

// ---- 4. held, pressed and released alone (question 162) -------------------------------

#[test]
fn a_button_set_alone_is_no_value() {
    for set in ["held", "pressed", "released"] {
        let src = format!("proc q(x: bool) {{\n}}\nproc p() {{\n  let h = {set}\n  q({set})\n}}\n");
        let ds = checked(&src);
        assert_eq!(
            show(&ds),
            vec![
                format!("D-TYPE-AS-VALUE: {set} is a set of buttons, not a value :4"),
                format!("D-TYPE-AS-VALUE: {set} is a set of buttons, not a value :5"),
            ],
            "{src}"
        );
        assert_eq!(
            ds[0].remedy.as_deref(),
            Some(format!("read one button of it, {set}.left").as_str())
        );
    }
}

#[test]
fn one_button_stays_a_bool() {
    clean(
        "var g: bool = false\nactor Hero 8x8 {\n  g = held.left && !pressed.a || released.start\n  wait until pressed.b\n  yield\n}\n",
    );
}

// ---- 5. a tileset has no members but its kinds (question 163) -------------------

/// Already so before the ruling (a pin, green when written).
#[test]
fn a_tileset_has_no_len() {
    let got = all("tiles ts (empty, wall)\nvar n: u8 = 0\nproc p() {\n  n = ts.len\n}\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-UNKNOWN-NAME: ts.len is not declared"),
        "{got:#?}"
    );
}
