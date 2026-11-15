//! Review rv89's fixes beyond its probes (rv89_probes.rs): the edges of
//! each rule the probes pin.

use ldh_diag::Diagnostic;

fn diags(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    ldh_check::check(&[parse]).diagnostics
}

fn codes(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect()
}

/// F1: a declaration named like a `use`'s reach is D-MEMBER-TWICE, and its
/// body is read against no other declaration, so its own faults stand.
#[test]
fn a_proc_named_like_a_uses_reach_keeps_its_bodys_reports() {
    let src = "use std.platformer\nproc platformer() {\n  nope = 1\n}\n";
    assert_eq!(
        codes(src),
        ["D-MEMBER-TWICE", "D-UNKNOWN-NAME"],
        "{:#?}",
        diags(src)
    );
}

/// F1: a scene declared twice is still one error, D-MEMBER-TWICE, with its
/// second body quiet, whatever `start` line sits between.
#[test]
fn a_scene_declared_twice_around_its_start_line_is_one_error() {
    let src = "scene S {\n  loop { yield }\n}\nstart S\nscene S {\n  hp: u8 = 0\n  nope = 1\n  loop { yield }\n}\n";
    assert_eq!(codes(src), ["D-MEMBER-TWICE"], "{:#?}", diags(src));
}

const B: &str =
    "actor B 8x8 {\n  m: B? = none\n  hp: u8 = 0\n  loop { yield }\n}\nvar b: B? = none\n";

/// F2: what no parameter types is no second error beside its callee's.
#[test]
fn values_no_parameter_types_are_no_second_error() {
    for (body, want) in [
        ("  t(none)\n", &["D-TASK-WITHOUT-AWAIT"][..]),
        // A `rand` there is a proc call in an expression too.
        (
            "  nope(rand(0, 1))\n",
            &["D-UNKNOWN-NAME", "D-PROC-IN-EXPRESSION"][..],
        ),
        (
            "  spawn Nope(n: rand(0, 1))\n",
            &["D-UNKNOWN-NAME", "D-PROC-IN-EXPRESSION"][..],
        ),
        ("  spawn Nope(m: none)\n", &["D-UNKNOWN-NAME"][..]),
    ] {
        let src = format!("{B}task t(c: B?) {{\n  yield\n}}\nproc p() {{\n{body}}}\n");
        assert_eq!(codes(&src), want, "{body}{:#?}", diags(&src));
    }
}

/// F2: a bound's own fault stands beside the callee's error.
#[test]
fn a_rand_bounds_own_fault_stands_where_no_parameter_types_it() {
    let src = "proc p() {\n  nope(rand(0, true))\n}\n";
    assert_eq!(
        codes(src),
        ["D-UNKNOWN-NAME", "D-PROC-IN-EXPRESSION", "D-TYPE-MISMATCH"],
        "{:#?}",
        diags(src)
    );
}

/// F2: a top-level `let` reading `rand` anywhere is D-LET-NOT-CONSTANT
/// alone, but for its bounds' own faults.
#[test]
fn a_top_level_let_reading_rand_is_let_not_constant_alone() {
    assert_eq!(codes("let r = rand(0, 1) + 1\n"), ["D-LET-NOT-CONSTANT"]);
    let src = "let r = rand(0, true)\n";
    assert_eq!(
        codes(src),
        ["D-LET-NOT-CONSTANT", "D-TYPE-MISMATCH"],
        "{:#?}",
        diags(src)
    );
}

/// F2: what nothing types with no other fault beside it is still
/// D-ANNOTATION-NEEDED.
#[test]
fn a_comprehension_no_place_types_still_needs_its_annotation() {
    // The template is stored in A, and an array rule's element is no place
    // (rulings ▸ Forty-eighth round 5, question 221), a fault of its own
    // beside the annotation: this was D-ANNOTATION-NEEDED alone.
    assert_eq!(
        codes("let A = \"{[for i in 0..2: i][0]:2}\"\n"),
        ["D-TEMPLATE-HOLE-NOT-ADDRESSABLE", "D-ANNOTATION-NEEDED"]
    );
}

/// F4: a chain write's unchecked link is worded as the read's.
#[test]
fn a_chain_writes_unchecked_link_is_worded_as_the_reads() {
    let at = |body: &str| {
        let src = format!("{B}var y: u8 = 0\nproc f() {{\n{body}}}\n");
        let ds = diags(&src);
        assert_eq!(ds.len(), 1, "{body}{ds:#?}");
        (ds[0].message.clone(), ds[0].remedy.clone())
    };
    assert_eq!(at("  b?.m.hp = 1\n"), at("  y = b?.m.hp ?? 0\n"));
}

/// F5: a compound chain write's unknown base is named at the name.
#[test]
fn an_unknown_name_at_a_compound_chain_write_spans_the_name() {
    let src = "proc p() {\n  bs[0]?.hp += 1\n}\n";
    let ds = diags(src);
    assert_eq!(ds.len(), 1, "{ds:#?}");
    assert_eq!(&src[ds[0].primary.start..ds[0].primary.end], "bs");
}
