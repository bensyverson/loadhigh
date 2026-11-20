//! The cut-over's regressions fixed (leaf `nGXwvM`; 83392276, part 12
//! Revision 61): a field chain past the depth limit is not walked to its
//! root at each link (the linearity probe is rv68b_fixes.rs ▸
//! prerelease_timing_a_long_field_chain_is_linear); a protocol's pool
//! parameter's subscript is its protocol made optional; a manifest's
//! `edition` folds an integer operation on constants; and an effectful
//! right side's hidden local is typed as its value would be (review rv70
//! F6, F7 and F3).

use ldh_check::core_lang::debug::{ProgramProbe, elaborated};

use super::rv66b_fixes::both_say;

fn probe(src: &str) -> ProgramProbe {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    elaborated(&[p])
}

/// Today's checker's codes and messages for `src` after rv66b's head
/// (`Ball`, its pool `bs`, `var n: u8`).
fn says(src: &str) -> Vec<String> {
    both_say(src).0
}

// ---- 1: a chain past the depth limit ------------------------------------

/// A chain of `links` `.u` links through `f: U?` unwrapped, ending in
/// `.mate.hp` (`mate` a `U?`).
fn unwrapped_chain(links: usize) -> String {
    let mut s = String::from(
        "actor U 8x8 {\n  hp: u8 = 1\n  u: U\n  mate: U? = none\n}\nproc p(f: U?) {\n  if let f {\n    n = f",
    );
    for _ in 0..links {
        s.push_str(".u");
    }
    s.push_str(".mate.hp\n  }\n}\n");
    s
}

/// A chain past the depth limit is D-NESTING-TOO-DEEP and nothing more:
/// its links over the part not typed are Unknown, poison under that error
/// (part 12 ▸ Unknown is poison), so the flow walk reads no link of it
/// through the unwrapped name, where it walked each link to the root and
/// read every link's type from the declarations.
#[test]
fn a_chain_past_the_depth_limit_through_an_unwrapped_name_is_one_error() {
    let today = says(&unwrapped_chain(300));
    assert!(
        today.len() == 1 && today[0].starts_with("D-NESTING-TOO-DEEP f nests deeper than 256"),
        "{today:#?}"
    );
}

/// A long chain within the limit through an unwrapped name is still read
/// through that name at every link: its last link, a `U?`, is
/// D-OPTIONAL-UNCHECKED.
#[test]
fn a_long_chain_within_the_limit_through_an_unwrapped_name_is_judged() {
    let today = says(&unwrapped_chain(200));
    assert!(
        today.len() == 1 && today[0].starts_with("D-OPTIONAL-UNCHECKED f.u.u."),
        "{today:#?}"
    );
}

// ---- 2: a protocol's pool parameter's subscript ------------------------

const POOLS: &str = "protocol Hurt {\n  hp: u8\n}\nactor Rock: Hurt 8x8 {\n  hp: u8 = 1\n}\npool rocks: Rock[4]\nproc hurt(b: Actor) {\n  n = 1\n}\n";

/// Today's checker's codes and messages for `proc zap(params)` with `body`.
fn zap(params: &str, body: &str) -> Vec<String> {
    says(&format!("{POOLS}proc zap({params}) {{\n{body}\n}}\n"))
}

/// `xs[i]` of a `pool Actor` or a `pool Hurt` parameter may be none, as
/// its `first` may: a `??` after it, a `?.` on it and an unwrap of it are
/// used, where each was D-NEVER-NONE (`xs[i] cannot be none here (its
/// type is Actor)`) before and after the cut-over.
#[test]
fn a_protocol_pool_parameter_subscript_may_be_none() {
    for (params, body) in [
        (
            "xs: pool Actor, a: Actor, i: u8",
            "  let m = xs[i] ?? a\n  kill m",
        ),
        (
            "xs: pool Hurt, a: Hurt, i: u8",
            "  let m = xs[i] ?? a\n  n = m.hp",
        ),
        ("xs: pool Hurt, i: u8", "  n = xs[i]?.hp ?? 0"),
        (
            "xs: pool Actor, i: u8",
            "  if let m = xs[i] {\n    kill m\n  }",
        ),
        (
            "xs: pool Hurt, i: u8",
            "  if let m = xs[i] {\n    n = m.hp\n  }",
        ),
    ] {
        let today = zap(params, body);
        assert!(today.is_empty(), "{params}\n{body}\n{today:#?}");
    }
}

/// A field read or written through such a subscript, a kill of it and
/// passing it where a plain reference is expected are D-OPTIONAL-UNCHECKED,
/// as through a declared pool's: each was accepted. A pool parameter of a
/// kind's subscript, written through, is too (`xs[i].hp = 1` with `xs:
/// pool Ball` was accepted, a read through it refused).
#[test]
fn a_pool_parameter_subscript_must_be_unwrapped() {
    for (params, body, ty) in [
        ("xs: pool Hurt, i: u8", "  n = xs[i].hp", "Hurt?"),
        ("xs: pool Hurt, i: u8", "  xs[i].hp = 1", "Hurt?"),
        ("xs: pool Actor, i: u8", "  kill xs[i]", "Actor?"),
        ("xs: pool Actor, i: u8", "  hurt(xs[i])", "Actor?"),
        ("xs: pool Ball, i: u8", "  xs[i].hp = 1", "Ball?"),
        ("xs: pool Ball, i: u8", "  n = xs[i].hp", "Ball?"),
    ] {
        let today = zap(params, body);
        let want = format!("D-OPTIONAL-UNCHECKED xs[i] may be none here (its type is {ty})");
        assert!(
            today.len() == 1 && today[0].starts_with(&want),
            "{params}\n{body}\n{today:#?}"
        );
    }
}

/// The elaborator types such a subscript, where it was the defect "not yet
/// elaborated: an index of pool Actor", so a program that unwraps one, or
/// reads or writes through it in a chain, has a typed AST.
#[test]
fn a_protocol_pool_parameter_subscript_reaches_the_typed_ast() {
    for (pool, body) in [
        ("Actor", "  if let m = xs[i] {\n    kill m\n  }"),
        ("Hurt", "  if let m = xs[i] {\n    m.hp = 1\n  }"),
        ("Hurt", "  n = xs[i]?.hp ?? 0"),
        ("Hurt", "  xs[i]?.hp = 1"),
        ("Actor", "  let m = xs[i] else { return }\n  kill m"),
    ] {
        let src =
            format!("var n: u8 = 0\n{POOLS}proc zap(xs: pool {pool}, i: u8) {{\n{body}\n}}\n");
        let p = probe(&src);
        assert!(
            p.defects.is_empty() && p.diags.is_empty() && p.program.is_some(),
            "{pool}\n{body}\n{:?}\n{:?}\n{:?}",
            p.diags,
            p.defects,
            p.earlier
        );
    }
}

// ---- 3: a manifest's edition over a typed let --------------------------

/// `edition:` folds an integer operation on constants, a typed top-level
/// `let` among them, as a shift count does (04 §6 ▸ Shifts, Revision 77;
/// part 12 Revision 62): `edition: N - 1` is edition 1. (These folded to 3,
/// 5 and 6 until edition 1 became the only one this ldh builds, rulings ▸
/// Eighty-eighth round 2.)
#[test]
fn an_edition_folds_an_operation_on_a_typed_let() {
    for (edition, want) in [("N - 1", 1), ("N * 2 - 3", 1), ("(N + 2) >> 2", 1)] {
        let src = format!(
            "let N: u8 = 2\ngame G {{ target: dmg, edition: {edition} }}\nscene S {{\n  wait 1\n}}\nstart S\n"
        );
        let p = probe(&src);
        assert!(
            p.defects.is_empty() && p.diags.is_empty(),
            "{edition}\n{:?}\n{:?}",
            p.diags,
            p.defects
        );
        let t = p.program.expect("a typed AST");
        assert!(
            t.contains(&format!("game G {{ target: dmg, edition: {want} }}")),
            "{edition}\n{t}"
        );
    }
}

/// The codes `ldh_check::check` gives `body` in `proc pr(n: u8)` after
/// `let SH: u8 = 3` and `var g8: u8 = 0`.
fn shift_codes(body: &str) -> Vec<String> {
    let src = format!("let SH: u8 = 3\nvar g8: u8 = 0\nproc pr(n: u8) {{\n{body}\n}}\n");
    let p = ldh_syntax::check("t.ldh", &src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    ldh_check::check(&[p])
        .diagnostics
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect()
}

/// A shift on constants is a constant count too (Revision 62): `1 << (SH
/// >> 1)` is exact, where the count was no constant and the literal's
/// shift D-ANNOTATION-NEEDED, and `n << (SH << 2)`, a count of 24, is
/// past a `u8`'s width, where it was accepted.
#[test]
fn a_shift_on_constants_is_a_constant_count() {
    assert_eq!(shift_codes("  g8 = 1 << (SH >> 1)"), Vec::<String>::new());
    assert_eq!(shift_codes("  g8 = n << (SH << 2)"), ["D-LITERAL-RANGE"]);
}

// ---- review rv70 F6, F7, F3: an effectful right side's type -------------

const RANDS: &str = "actor Ball 8x8 {\n  w: u16 = 0\n  vx: i8 = 0\n  mate: Ball? = none\n}\nvar top: Ball? = none\nvar s: i8 = 0\nvar w: u16 = 0\nvar ws: i16[2] = [0, 0]\nvar p: px = 0\n";

/// `ldh_check::check`'s diagnostics for `body` in `proc a(i: u8)` after
/// [`RANDS`], as `CODE message`, and whether it gave a typed AST.
fn rands(body: &str) -> (Vec<String>, bool) {
    let src = format!("{RANDS}proc a(i: u8) {{\n{body}\n}}\n");
    let p = ldh_syntax::check("t.ldh", &src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    let parses = [p];
    let c = ldh_check::check(&parses);
    let said = c
        .diagnostics
        .iter()
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    (said, c.runnable().is_some())
}

/// F6: a shift's right side is its count, any unsigned integer, so the
/// hidden local `s <<= rand(0, 3)` runs into is no `i8` (it was
/// D-TYPE-MISMATCH, `expected an unsigned integer in count of <<=, found
/// i8`), and a shifted `px` takes a count too.
#[test]
fn rv70_f6_a_shift_by_rand_types_its_count_unsigned() {
    for body in [
        "  s <<= rand(0, 3)",
        "  s >>= rand(0, 3)",
        "  ws[i] <<= rand(0, 3)",
        "  p <<= rand(0, 2)",
        "  s <<= 2",
        "  let k = rand(0, 3)\n  s <<= k",
    ] {
        let (said, typed) = rands(body);
        assert!(said.is_empty() && typed, "{body}\n{said:#?}");
    }
}

/// F7: a chain write's effectful right side is typed by the place inside
/// the chain's `if` (it was D-ANNOTATION-NEEDED), so its range is judged
/// there too: 300 is no `i8`.
#[test]
fn rv70_f7_a_chain_write_of_rand_types_by_its_place() {
    for body in [
        "  top?.w = rand(0, 300)",
        "  top?.w += rand(0, 300)",
        "  top?.vx = rand(-3, 3)",
        "  top?.mate?.w = rand(0, 300)",
        "  top?.w = 5",
    ] {
        let (said, typed) = rands(body);
        assert!(said.is_empty() && typed, "{body}\n{said:#?}");
    }
    let (said, _) = rands("  top?.vx = rand(0, 300)");
    assert!(
        said.len() == 1 && said[0].starts_with("D-LITERAL-RANGE 300 does not fit i8"),
        "{said:#?}"
    );
}

/// F3: `rand(a, b)` beside a literal takes its place's type, as `rand(a,
/// b)` alone would, since the literal has none to give; typed by the
/// literal's `u8` it drew a false D-LITERAL-RANGE or D-NARROWING beside the
/// walk's D-PROC-IN-EXPRESSION, the one error such a statement is.
#[test]
fn rv70_f3_rand_beside_a_literal_takes_its_places_type() {
    for body in [
        "  w = rand(0, 300) + 1",
        "  w = 1 + rand(0, 300)",
        "  w = rand(0, w) + 1",
    ] {
        let (said, _) = rands(body);
        assert!(
            said.len() == 1 && said[0].starts_with("D-PROC-IN-EXPRESSION"),
            "{body}\n{said:#?}"
        );
    }
}
