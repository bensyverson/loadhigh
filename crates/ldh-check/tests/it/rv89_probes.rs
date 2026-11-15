//! Review rv89's probes of 71b66752 (the walk's typing deleted; the
//! resolver quiets a second declaration's body; the walk's codes become
//! elaborator_only). Each is red on the reviewed tree.

use ldh_diag::Diagnostic;

fn parse(name: &str, src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check(name, src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    parse
}

fn diags(src: &str) -> Vec<Diagnostic> {
    ldh_check::check(&[parse("t.ldh", src)]).diagnostics
}

/// Each diagnostic as `CODE text-it-spans | remedy`.
fn shown(src: &str, ds: &[Diagnostic]) -> Vec<String> {
    ds.iter()
        .map(|d| {
            format!(
                "{} {} | {}",
                d.code.name(),
                &src[d.primary.start..d.primary.end],
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

fn codes(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect()
}

const SHADOWING_SCENE: &str = "scene S {\n  let a: u8 = 1\n  if a > 0 {\n    let a: u8 = 2\n    y = a\n  }\n  loop { yield }\n}\n";

/// `start S` is an item named S, so a `scene S` after it reads as a
/// second declaration (core_lang/resolve/mod.rs ▸ resolve_at's
/// `declared`) and its body's resolver reports are truncated: the
/// scene's D-SHADOWS-LOCAL goes and the program is accepted. The parent
/// commit refused it. Accepted-wrong.
#[test]
fn rv89_a_scene_after_its_start_line_keeps_its_resolver_reports() {
    let src = format!("var y: u8 = 0\nstart S\n{SHADOWING_SCENE}");
    assert!(
        codes(&src).contains(&"D-SHADOWS-LOCAL".to_owned()),
        "{:#?}",
        diags(&src)
    );
}

/// The same across files: `start Title` in a file read before the scene's.
#[test]
fn rv89_a_scene_in_a_later_file_than_its_start_line_keeps_its_resolver_reports() {
    let scene = SHADOWING_SCENE.replace("scene S", "scene Title");
    let files = [
        parse("a_main.ldh", "var y: u8 = 0\nstart Title\n"),
        parse("title.ldh", &scene),
    ];
    let ds = ldh_check::check(&files).diagnostics;
    assert!(
        ds.iter().any(|d| d.code.name() == "D-SHADOWS-LOCAL"),
        "{ds:#?}"
    );
}

/// And an undeclared name there is D-CHECKER-GAP, not D-UNKNOWN-NAME.
#[test]
fn rv89_an_unknown_name_in_a_scene_after_its_start_line_is_unknown_name() {
    let src = "start S\nscene S {\n  nope = 1\n  loop { yield }\n}\n";
    assert_eq!(codes(src), ["D-UNKNOWN-NAME"], "{:#?}", diags(src));
}

/// A spawn of an undeclared kind is that name's one error: its tuple and
/// `.member` arguments have no parameter to type them, which is the same
/// fault (one fault, one error), yet each is now D-ANNOTATION-NEEDED,
/// with a remedy (`let p: v2 = (8, true)`) and a fix that do not apply.
/// The parent commit gave only the D-UNKNOWN-NAME.
#[test]
fn rv89_a_spawn_of_an_undeclared_kind_is_its_names_one_error() {
    for body in [
        "  spawn Nope(pos: (8, 8))\n",
        "  spawn Nope(pos: (8, true))\n",
        "  spawn Nope(dir: .up)\n",
    ] {
        let src = format!("proc p() {{\n{body}}}\n");
        assert_eq!(codes(&src), ["D-UNKNOWN-NAME"], "{body}{:#?}", diags(&src));
    }
}

/// `none` passed to an undeclared callee, or to a task called without
/// `await`, is no fault of its own either (call_args.rs ▸ loose_arg skips
/// a `.member`, a tuple and a list, not `none`).
#[test]
fn rv89_none_passed_where_no_parameter_types_it_is_no_second_error() {
    let src = "proc p() {\n  nope(none)\n}\n";
    assert_eq!(codes(src), ["D-UNKNOWN-NAME"], "{:#?}", diags(src));
}

/// A top-level `let` that reads `rand` is D-LET-NOT-CONSTANT; the
/// D-ANNOTATION-NEEDED beside it, remedy `let r: u8 = rand(0, 1)`, which
/// is still no constant, is the same fault seen again.
#[test]
fn rv89_a_top_level_let_of_rand_is_one_error() {
    let src = "let r = rand(0, 1)\n";
    assert_eq!(codes(src), ["D-LET-NOT-CONSTANT"], "{:#?}", diags(src));
}

/// `rand` in a template hole is D-PROC-IN-EXPRESSION, and template.rs ▸
/// hole_value types it quietly, which drops its arguments' own faults
/// too: the parent commit gave both below beside that error.
#[test]
fn rv89_a_rand_in_a_hole_keeps_its_arguments_faults() {
    let src = "var y: u8 = 0\nscene S {\n  await say \"{rand(0, true)}\"\n  await say \"{rand(y, -1)}\"\n  loop { yield }\n}\nstart S\n";
    let cs = codes(src);
    assert!(
        cs.contains(&"D-TYPE-MISMATCH".to_owned()) && cs.contains(&"D-LITERAL-RANGE".to_owned()),
        "{:#?}",
        diags(src)
    );
}

const B: &str = "actor B 8x8 {\n  m: B? = none\n  hp: u8 = 0\n  at: v2 = (0, 0)\n  loop { yield }\n}\nvar b: B? = none\n";

/// `b?.m.hp = 1` writes through `b?.m`, a `B?`, mid-chain: the walk's
/// remedy chained it (`chain it: b?.m?.hp`), as a read's still does; the
/// write now gets the field remedy, "bind it to a local first, since
/// anything may write a field between statements".
#[test]
fn rv89_a_chain_write_through_an_optional_link_is_told_to_chain_it() {
    for (body, remedy) in [
        ("  b?.m.hp = 1\n", "chain it: b?.m?.hp"),
        ("  b?.m.at.x += 1\n", "chain it: b?.m?.at"),
    ] {
        let src = format!("{B}proc f() {{\n{body}}}\n");
        let ds = diags(&src);
        assert_eq!(
            shown(&src, &ds),
            [format!("D-OPTIONAL-UNCHECKED b?.m | {remedy}")],
            "{body}"
        );
    }
}

/// D-UNKNOWN-NAME points at the name it names; at an optional chain's
/// write it now spans the subscripted base (`bs[0]`), where a plain
/// write's spans `bs`.
#[test]
fn rv89_an_unknown_name_at_a_chain_write_spans_the_name() {
    let src = "proc p() {\n  bs[0]?.hp = 1\n}\n";
    let ds = diags(src);
    assert_eq!(
        shown(src, &ds),
        ["D-UNKNOWN-NAME bs | declare it, or fix the spelling"]
    );
}
