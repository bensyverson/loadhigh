//! A `Dir` in arithmetic is a unit `v2` (03 ▸ Enums; rulings ▸ Fifty-third
//! round 1 and 5, questions 402 and 407 (a); review rv36 F4): `pos + d`
//! moves `pos` one pixel the way `d` points, screen `y` growing down (04 ▸
//! Byte angles), `d * 16` sixteen, and `+%`, `-%`, `+|` and `-|` take it by
//! their plain operators' vector rows (04 Revision 88).
//!
//! ldh-interp holds a `Dir` as its `u8` tag (eval.rs ▸ enum_member), so it
//! reads the checker's type of each operand (dir_vec.rs) to tell a tag from
//! a `u8`: a value-only guess in arith.rs (leaf `iTNfN0`'s first try) read
//! `Dir.down * 2`, a tag 2, as `left`.

use crate::support::{input, run};

const DECLS: &str = "var pos: v2 = (10, 20)\nvar ok: bool = false\n\
var facing: Dir = .left\nvar ds: Dir[2]\n\
fn way(d: Dir) -> Dir {\n  return d\n}\n";

fn ok_after(stmts: &str) -> i64 {
    let src = format!(
        "game T {{ target: dmg, edition: 1 }}\n{DECLS}\
         scene S {{\n{stmts}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = vec![parse];
    let r = run(&files, &input(1, &[])).unwrap_or_else(|e| panic!("{stmts}: {e:?}"));
    r.last().expect("a record").vars["ok"]
}

fn each_moves(cases: &[(&str, &str)]) {
    for (stmts, want) in cases {
        let s = format!("{stmts}\n  ok = pos == {want}");
        assert_eq!(ok_after(&s), 1, "{s}");
    }
}

#[test]
fn a_vector_plus_or_minus_a_dir_moves_one_pixel_its_way() {
    each_moves(&[
        ("  pos = pos + Dir.right", "(11, 20)"),
        ("  pos = pos + Dir.left", "(9, 20)"),
        ("  pos = pos + Dir.up", "(10, 19)"),
        ("  pos = pos - Dir.down", "(10, 19)"),
        ("  let d: Dir = .down\n  pos = d + pos", "(10, 21)"),
        ("  pos = pos + Dir.right * 16", "(26, 20)"),
        ("  pos = pos + Dir.down * 2", "(10, 22)"),
    ]);
}

/// `d * s`, `s * d` and `d / s` scale a unit `v2` (04 §6; question 402):
/// an integer scalar is cast to `px` first, an `fx` makes a `px` row.
#[test]
fn a_dir_scaled_by_a_number_is_a_scaled_unit_vector() {
    each_moves(&[
        ("  pos = pos + 16 * Dir.right", "(26, 20)"),
        ("  pos = pos + Dir.left / 2", "(9.5, 20)"),
        (
            "  let n: u8 = 3\n  pos = pos + Dir.up * (n as px)",
            "(10, 17)",
        ),
        (
            "  let f: fx = 1.5\n  pos = pos + Dir.right * f",
            "(11.5, 20)",
        ),
        ("  pos = Dir.down * 4", "(0, 4)"),
    ]);
}

/// `d + d` and `d - d` are `v2`s (question 407 (a)).
#[test]
fn two_dirs_sum_to_a_vector() {
    each_moves(&[
        ("  pos = pos + (Dir.right + Dir.down)", "(11, 21)"),
        ("  pos = Dir.left - Dir.up + pos", "(9, 21)"),
        ("  pos = Dir.up + Dir.up", "(0, -2)"),
    ]);
}

/// A `Dir` read from a global, an array element or a call is a unit `v2`
/// just the same: the checker's type of the operand decides, whatever
/// expression it is.
#[test]
fn a_dir_from_any_place_is_a_unit_vector() {
    each_moves(&[
        ("  pos = pos + facing * 4", "(6, 20)"),
        ("  ds[1] = .right\n  pos = pos + ds[1] * 2", "(12, 20)"),
        ("  pos = pos + ds[0]", "(10, 19)"),
        ("  pos = pos + way(.down)", "(10, 21)"),
    ]);
}

/// A test against `none` narrows nothing (rulings ▸ Seventy-sixth round
/// 1), so `o` is still a `Dir?` in the sum, which the elaborator refuses
/// and the interpreter never runs. This asserted the sum ran as a unit
/// vector's, ignored; today's checker still accepts it, a gap it has
/// until the cut-over (leaf hNndjM's survey lists it).
#[test]
fn a_tested_optional_dir_is_still_optional() {
    let src = format!(
        "game T {{ target: dmg, edition: 1 }}\n{DECLS}scene S {{\n  let o: Dir? = .up\n  if o != none {{\n    pos = pos - o\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let errors = crate::support::no_typed_ast(&[ldh_syntax::check("t.ldh", &src)]);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].starts_with("D-TYPE-MISMATCH [pos] expected a number in operand of -"),
        "{errors:?}"
    );
}

/// The same through `if let`, which binds the `Dir` a `some` made (leaf
/// YiU7Z2 runs `if let` from the typed AST).
#[test]
fn an_optional_dir_bound_by_if_let_is_a_unit_vector() {
    each_moves(&[(
        "  let o: Dir? = .up\n  if let d = o {\n    pos = pos + d\n  }",
        "(10, 19)",
    )]);
}

/// `+|` and `-|` follow `+`'s and `-`'s vector row with a `Dir` too
/// (rulings ▸ Fifty-third round 5; 04 Revision 88).
#[test]
fn a_saturating_sum_with_a_dir_is_componentwise() {
    each_moves(&[
        ("  pos = pos +| Dir.up", "(10, 19)"),
        ("  pos = pos -| Dir.right", "(9, 20)"),
        ("  pos +|= Dir.down", "(10, 21)"),
    ]);
}

/// `pos += d` is `pos = pos + d` (04 ▸ 6, compound assignment).
#[test]
fn a_compound_step_by_a_dir_moves_its_way() {
    each_moves(&[
        ("  pos += Dir.right", "(11, 20)"),
        ("  pos -= Dir.up * 3", "(10, 23)"),
        ("  pos += facing", "(9, 20)"),
        ("  pos +%= Dir.down", "(10, 21)"),
        ("  pos -%= Dir.left", "(11, 20)"),
    ]);
}

/// `+%` and `-%` follow `+`'s and `-`'s vector row with a `Dir` (rulings ▸
/// Fifty-third round 5; 04 Revision 88).
#[test]
fn a_wrapping_sum_with_a_dir_is_componentwise() {
    each_moves(&[
        ("  pos = pos +% Dir.up", "(10, 19)"),
        ("  pos = pos -% Dir.left", "(11, 20)"),
        ("  pos = Dir.right +% pos", "(11, 20)"),
    ]);
}

/// `*%` follows `*`'s vector row, as ldh-check types it: `d *% 16` is a
/// `v2` (04 Revision 88), not the tag times 16.
#[test]
fn a_wrapping_product_of_a_dir_scales_its_unit_vector() {
    each_moves(&[
        ("  pos = Dir.right *% 16", "(16, 0)"),
        ("  pos = pos + Dir.down *% 2", "(10, 22)"),
    ]);
}

/// `-d` is the unit `v2` negated (04 §6, Revision 116; the integrator's
/// call on review rv58 F7), as ldh-check types it.
#[test]
fn a_negated_dir_is_the_opposite_unit_vector() {
    each_moves(&[
        ("  pos = -Dir.right", "(-1, 0)"),
        ("  pos = pos + -facing", "(11, 20)"),
        ("  pos += -Dir.up * 2", "(10, 22)"),
    ]);
}

/// A `Dir` compared or stored stays a `Dir`: only arithmetic makes it a
/// vector, so `Dir.down * 2` is not the tag 2 (`left`) and `d == .down`
/// compares tags.
#[test]
fn a_dir_compared_is_still_a_dir() {
    let s = "  let d: Dir = .down\n  ok = d == Dir.down && d != .left && facing == .left";
    assert_eq!(ok_after(s), 1, "{s}");
}
