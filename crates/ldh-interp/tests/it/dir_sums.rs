//! A `Dir` in arithmetic is a unit `v2` (03 ▸ Enums; rulings ▸ Fifty-third
//! round 1, question 407 (a); review rv36 F4): `pos + d` moves `pos` one
//! pixel the way `d` points, screen `y` growing down, and `d * 16` sixteen.
//!
//! Red: ldh-interp holds a `Dir` as its `u8` tag (eval.rs ▸ enum_member),
//! so `pos + d` stops with Unsupported and `d * 16` multiplies the tag, a
//! `u8` 48 for `Dir.right`. Telling a tag from a `u8` needs the checker's
//! type at evaluation (eval.rs), not arith.rs: a value-only guess there
//! (leaf `iTNfN0`'s first try) read `Dir.down * 2`, a tag 2, as `left`.

use crate::support::{input, run};

fn ok_after(stmts: &str) -> i64 {
    let src = format!(
        "game T {{ target: dmg, edition: 1 }}\n\
         var pos: v2 = (10, 20)\nvar ok: bool = false\n\
         scene S {{\n{stmts}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = vec![parse];
    let r = run(&files, &input(1, &[])).expect("runs");
    r.last().expect("a record").vars["ok"]
}

#[test]
#[ignore = "rv36 F4: a Dir is its u8 tag in ldh-interp; needs eval.rs"]
fn a_vector_plus_or_minus_a_dir_moves_one_pixel_its_way() {
    for (stmts, want) in [
        ("  pos = pos + Dir.right", "(11, 20)"),
        ("  pos = pos + Dir.left", "(9, 20)"),
        ("  pos = pos + Dir.up", "(10, 19)"),
        ("  pos = pos - Dir.down", "(10, 19)"),
        ("  let d: Dir = .down\n  pos = d + pos", "(10, 21)"),
        ("  pos = pos + Dir.right * 16", "(26, 20)"),
        ("  pos = pos + Dir.down * 2", "(10, 22)"),
    ] {
        let s = format!("{stmts}\n  ok = pos == {want}");
        assert_eq!(ok_after(&s), 1, "{s}");
    }
}
