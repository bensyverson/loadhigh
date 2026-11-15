//! The Eighty-eighth round's rules over names and values (leaf `DJT2NR`): a
//! protocol's field named like a built-in (question 521), a table cell's
//! template (522), a top-level initializer naming a scene's field (523),
//! and two arrays compared element by element (547).

use super::rv101_probes::{HEAD, all, diags_files, scene};

// ---- 521: a protocol's field named like a built-in -------------------------

#[test]
fn a_protocol_field_named_like_an_owners_built_in_is_refused() {
    for (field, col) in [("ticks", 3), ("pos", 3), ("line", 3)] {
        let src = format!("protocol P {{\n  {field}: u8\n}}\n");
        assert_eq!(
            all(&src),
            [format!(
                "t.ldh:2:{col} D-SHADOWS-BUILTIN: field {field} shadows the built-in {field}"
            )],
            "{field}"
        );
    }
}

/// A record's field is reached through a dot and stays clean (question
/// 271 (a)), and so does a protocol's of any other name.
#[test]
fn a_record_field_or_another_protocol_field_stays_clean() {
    let src = "record R { ticks: u8 }\nprotocol P {\n  hp: u8\n}\n";
    assert_eq!(all(src), Vec::<String>::new());
}

/// The kind that conforms through the field is that fault seen again.
#[test]
fn a_kind_conforming_through_such_a_field_is_not_reported_again() {
    let src = "protocol Timed {\n  ticks: u16\n}\nactor Clock: Timed 8x8 {\n  ticks: u16 = 0\n  pos: v2 = (0, 0)\n}\n";
    let got = all(src);
    assert_eq!(got.len(), 2, "{got:#?}");
    assert!(
        got[0].starts_with("t.ldh:2:3 D-SHADOWS-BUILTIN"),
        "{got:#?}"
    );
    // A field the protocol does not require is the kind's own fault.
    assert!(
        got[1].starts_with("t.ldh:6:3 D-SHADOWS-BUILTIN"),
        "{got:#?}"
    );
}

// ---- 522: a table cell's template ------------------------------------------

const LINES: &str = "var atk: u8 = 3\nvar said: text = \"\"\nrecord Line { t: text, n: u8 = 0 }\n";

fn table(cell: &str) -> String {
    format!(
        "{LINES}table lines: Line (t, n) {{\n  A: {cell} 1\n}}\nscene S {{\n  said = lines.A.t\n  wait 1\n}}\nstart S\n"
    )
}

#[test]
fn a_cell_holes_name_is_resolved() {
    let got = all(&table("\"{nosuch}\""));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("t.ldh:5:8 D-UNKNOWN-NAME: nosuch is not declared"),
        "{got:#?}"
    );
}

#[test]
fn a_cell_hole_with_no_address_is_refused_as_a_stored_templates() {
    let src = table("\"HIT {atk + 1}\"");
    assert_eq!(
        all(&src),
        [
            "t.ldh:5:12 D-TEMPLATE-HOLE-NOT-ADDRESSABLE: template stored in column t of lines has hole {atk + 1}, which has no address"
        ]
    );
}

#[test]
fn a_cell_template_of_names_and_a_plain_cell_are_clean() {
    for cell in ["\"HIT {atk}\"", "\"PLAIN\"", "\"{atk:3}\""] {
        assert_eq!(all(&table(cell)), Vec::<String>::new(), "{cell}");
    }
}

#[test]
fn a_cell_holes_format_is_judged() {
    let got = all(&table("\"{atk:zz}\""));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("D-HOLE-FORMAT"), "{got:#?}");
}

// ---- 523: a top-level initializer naming a scene's field -------------------

const LEVEL: &str = "scene Level {\n  won: bool = false\n  wait 1\n}\nstart Level\n";

#[test]
fn a_var_initializer_naming_a_scene_field_is_refused() {
    let src = format!("{LEVEL}var g: bool = Level.won\n");
    assert_eq!(
        all(&src),
        [
            "t.ldh:6:15 D-SCENE-NOT-CURRENT: the initializer of var g names Level.won, which exists only while Level is current"
        ]
    );
    let d = diags_files(&[("t.ldh", &src)]);
    assert_eq!(
        d[0].remedy.as_deref(),
        Some(
            &*ldh_diag::Code::SceneNotCurrent
                .remedy_template()
                .replace("{owner}", "Level")
        )
    );
}

#[test]
fn a_var_initializer_calling_a_fn_that_names_one_is_refused_at_the_call() {
    let src =
        format!("{LEVEL}fn seen() -> bool {{\n  return Level.won\n}}\nvar g: bool = seen()\n");
    let d = diags_files(&[("t.ldh", &src)]);
    assert_eq!(d.len(), 1, "{d:#?}");
    assert_eq!((d[0].primary.line, d[0].primary.col), (9, 15));
    assert_eq!(
        d[0].message,
        "the initializer of var g names Level.won, which exists only while Level is current"
    );
    assert!(
        d[0].secondary
            .iter()
            .any(|l| l.message == "fn seen names Level.won"),
        "{d:#?}"
    );
}

#[test]
fn a_var_initializer_naming_no_scene_field_is_clean() {
    let src = format!("{LEVEL}var g: bool = true\nproc set() {{\n  g = Level.won\n}}\n");
    assert_eq!(all(&src), Vec::<String>::new());
}

// ---- 547: two arrays compared element by element ---------------------------

#[test]
fn two_arrays_of_one_type_compare() {
    for (decls, e) in [
        ("var p: u8[2] = [1, 2]\nvar q: u8[2] = [1, 2]\n", "p == q"),
        ("var p: u8[2]\n", "p != [1, 2]"),
        ("var p: u8[2]\n", "[1, 2] == p"),
        ("var p: u8[2][2]\n", "p == p"),
        ("record C { x: u8 }\nvar p: C[2]\n", "p != p"),
        ("enum E { a, b }\nvar p: E[2]\n", "p == [.a, .b]"),
        (
            "actor K 8x8 {\n  xs: u8[2] = [1, 2]\n  loop { yield }\n}\nvar k: K? = none\n",
            "k?.xs == k?.xs",
        ),
    ] {
        let got = all(&scene(decls, &format!("  b = {e}")));
        assert_eq!(got, Vec::<String>::new(), "{e} over {decls:?}");
    }
}

#[test]
fn arrays_of_two_lengths_are_a_mismatch_at_the_right() {
    let got = all(&scene("var p: u8[2]\nvar q: u8[3]\n", "  b = p == q"));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("t.ldh:5:12 D-TYPE-MISMATCH: expected u8[2]"),
        "{got:#?}"
    );
}

#[test]
fn arrays_holding_a_union_stay_a_union_equality() {
    let decls = format!("{HEAD}var p: R[2]\nvar q: M[2]\n");
    for e in ["p == p", "q != q"] {
        let got = all(&scene(&decls, &format!("  b = {e}")));
        assert_eq!(got.len(), 1, "{e}: {got:#?}");
        assert!(got[0].contains("D-UNION-EQUALITY"), "{e}: {got:#?}");
    }
}

#[test]
fn rings_and_records_holding_one_stay_refused() {
    for (decls, e, want) in [
        (
            "var p: ring<u8, 2>\n",
            "p == p",
            "expected a value, not a ring, in operand of ==, found ring<u8, 2> (p)",
        ),
        (
            "var p: ring<u8, 2>[2]\n",
            "p == p",
            "expected a value, not a ring, in operand of ==, found ring<u8, 2>[2] (p)",
        ),
        (
            "record R { n: u8, q: ring<u8, 2> }\nvar p: R = R(n: 1, q: [])\n",
            "p != p",
            "expected a value with no ring inside, in operand of !=, found R (p)",
        ),
        (
            "record R { n: u8, q: ring<u8, 2> }\nvar p: R[2]\n",
            "p == p",
            "expected a value with no ring inside, in operand of ==, found R[2] (p)",
        ),
    ] {
        let src = scene(decls, &format!("  b = {e}"));
        let got = all(&src);
        assert_eq!(got.len(), 1, "{e} over {decls:?}: {got:#?}");
        assert!(got[0].contains(want), "{e} over {decls:?}: {got:#?}");
    }
}

#[test]
fn a_record_holding_a_ring_has_the_loop_for_a_remedy() {
    let src = scene(
        "record A { q: ring<u8, 2> }\nrecord R { n: u8, a: A }\nvar p: R = R(n: 1, a: A(q: []))\n",
        "  b = p == p",
    );
    let d = diags_files(&[("t.ldh", &src)]);
    assert_eq!(
        d[0].remedy.as_deref(),
        Some(
            "== takes no ring: compare the fields one by one, a.q's elements in a for loop, the others with =="
        )
    );
}

/// A top-level `let`'s initializer too, and the others in one initializer
/// counted once.
#[test]
fn a_let_initializer_and_several_namings_are_one_report_each() {
    let src = format!("{LEVEL}let K: bool = Level.won\nvar g: bool = Level.won || Level.won\n");
    assert_eq!(
        all(&src),
        [
            "t.ldh:6:15 D-SCENE-NOT-CURRENT: the initializer of let K names Level.won, which exists only while Level is current",
            "t.ldh:7:15 D-SCENE-NOT-CURRENT: the initializer of var g names Level.won, which exists only while Level is current; and 1 more place in the initializer of var g"
        ]
    );
}
