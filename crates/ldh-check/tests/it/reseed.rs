//! `bag.reseed(n)` sets a named stream's state to `n`, a `u16` (04 §6 ▸
//! `rand` streams, Revision 1554; 03 Revision 1553): a proc-level effect,
//! a statement with no result. A constant 0 is D-RNG-SEED-ZERO at check
//! time (rulings ▸ Hundred-twenty-eighth round 2); a computed 0 stops the
//! interpreter.

use ldh_check::core_lang::debug::elaborated;
use ldh_ir::ast::{Builtin, Callee, Program, RngId, StmtKind};

const HEAD: &str = "rng bag seeded 7\nrng dice seeded 9\nvar w: u16 = 3\nvar n: u8 = 0\n";

fn parse(src: &str) -> Vec<ldh_syntax::Parse> {
    let src = format!("{HEAD}{src}");
    let p = ldh_syntax::check("t.ldh", &src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    vec![p]
}

fn scene(body: &str) -> String {
    format!("scene S {{\n{body}\n  loop {{ yield }}\n}}\nstart S\n")
}

/// Every diagnostic, as `CODE line:col message | remedy`.
fn diags(src: &str) -> Vec<String> {
    ldh_check::check(&parse(src))
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} {}:{} {} | {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

fn codes(src: &str) -> Vec<String> {
    ldh_check::check(&parse(src))
        .diagnostics
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect()
}

#[track_caller]
fn typed(src: &str) -> Program {
    let files = parse(src);
    let checked = ldh_check::check(&files);
    assert!(checked.diagnostics.is_empty(), "{:?}", diags(src));
    match checked.runnable().cloned() {
        Some(p) => p,
        None => panic!("no typed AST: {:?}", elaborated(&files)),
    }
}

/// The scene's first call statement's callee and its one argument's type.
fn first_call(p: &Program) -> (Callee, ldh_ir::ast::Type) {
    for st in &p.scenes[0].script.block {
        if let StmtKind::Call(c) = &st.kind {
            let ldh_ir::ast::Arg::Value(a) = &c.args[0] else {
                panic!("an inout argument")
            };
            return (c.callee, a.ty.clone());
        }
    }
    panic!("no call in {:?}", p.scenes[0].script.block);
}

#[test]
fn a_reseed_is_a_call_of_the_built_in_on_its_stream_with_a_u16() {
    let p = typed(&scene("  dice.reseed(w)"));
    let dice = p.rngs.iter().position(|r| r.name == "dice").expect("dice");
    let (callee, ty) = first_call(&p);
    assert_eq!(callee, Callee::Builtin(Builtin::Reseed(RngId(dice as u32))));
    assert_eq!(ty, ldh_ir::ast::Type::U16);
}

#[test]
fn a_literal_seed_and_a_narrower_value_are_accepted() {
    typed(&scene(
        "  bag.reseed(65535)\n  bag.reseed(n)\n  bag.reseed(1)",
    ));
}

#[test]
fn a_reseed_in_a_proc_is_accepted() {
    typed(
        "proc again(s: u16) {\n  bag.reseed(s)\n}\nscene S {\n  again(w)\n  loop { yield }\n}\nstart S\n",
    );
}

#[test]
fn a_seed_past_a_u16_is_a_literal_range_error() {
    assert_eq!(codes(&scene("  bag.reseed(70000)")), ["D-LITERAL-RANGE"]);
}

#[test]
fn a_seed_of_another_type_is_a_mismatch() {
    assert_eq!(codes(&scene("  bag.reseed(true)")), ["D-TYPE-MISMATCH"]);
}

#[test]
fn a_reseed_takes_one_argument() {
    assert_eq!(codes(&scene("  bag.reseed()")), ["D-ARG-COUNT"]);
    assert_eq!(codes(&scene("  bag.reseed(1, 2)")), ["D-ARG-COUNT"]);
}

#[test]
fn a_reseed_in_a_fn_is_impure() {
    let got = codes(
        "fn f(s: u16) -> u8 {\n  bag.reseed(s)\n  return 1\n}\nscene S {\n  n = f(w)\n  loop { yield }\n}\nstart S\n",
    );
    assert_eq!(got, ["D-FN-IMPURE"]);
}

#[test]
fn a_reseed_gives_no_value() {
    // 04 ▸ 6 names D-PROC-IN-EXPRESSION for a reseed inside an expression;
    // having no result, it is D-NO-RESULT there, as any call of no result.
    assert_eq!(codes(&scene("  w = bag.reseed(1)")), ["D-NO-RESULT"]);
    assert_eq!(
        codes(&format!("let K = bag.reseed(1)\n{}", scene(""))),
        ["D-NO-RESULT"]
    );
}

#[test]
fn a_reseed_uncalled_names_nothing() {
    assert_eq!(codes(&scene("  w = bag.reseed")), ["D-UNKNOWN-NAME"]);
}

#[test]
fn reseed_is_no_global_built_in_and_no_member_of_a_raster() {
    assert_eq!(codes(&scene("  reseed(1)")), ["D-UNKNOWN-NAME"]);
    let band = "raster road scroll.x {\n  lines 0..8: 0\n}\n";
    assert_eq!(
        codes(&format!("{band}{}", scene("  road.reseed(1)"))),
        ["D-UNKNOWN-NAME"]
    );
}

/// Rulings ▸ Hundred-twenty-eighth round 2: a constant `reseed(0)` is
/// D-RNG-SEED-ZERO at check time, in the row's third wording, at the
/// argument, with a suggestion that writes 1.
mod seed_zero {
    use super::*;

    const REMEDY: &str = "reseed it with any other value, such as bag.reseed(1)";

    #[test]
    fn a_literal_zero_is_refused_at_the_argument() {
        let got = diags(&scene("  bag.reseed(0)"));
        assert_eq!(
            got,
            [format!(
                "D-RNG-SEED-ZERO 6:14 bag.reseed(0) seeds 0, which never changes: a stream at state 0 stays at 0 | {REMEDY}"
            )]
        );
        let files = parse(&scene("  bag.reseed(0)"));
        let checked = ldh_check::check(&files);
        let d = &checked.diagnostics[0];
        assert!(d.fixes.is_empty(), "a suggestion, not a fix: {:?}", d.fixes);
        let s = d.suggestions.first().expect("a suggestion");
        assert_eq!((s.old.as_str(), s.replacement.as_str()), ("0", "1"));
    }

    #[test]
    fn a_constant_zero_is_refused_too() {
        let got = codes(&format!(
            "let ZERO: u16 = 0\n{}",
            scene("  bag.reseed(ZERO)\n  dice.reseed(1 - 1)")
        ));
        assert_eq!(got, ["D-RNG-SEED-ZERO", "D-RNG-SEED-ZERO"]);
    }

    #[test]
    fn it_is_kept_beside_another_error() {
        let got = codes(&scene("  bag.reseed(0)\n  n = 300"));
        assert!(got.contains(&"D-RNG-SEED-ZERO".to_owned()), "{got:?}");
        assert!(got.contains(&"D-LITERAL-RANGE".to_owned()), "{got:?}");
    }

    #[test]
    fn a_computed_seed_is_not_refused() {
        typed(&scene("  w = 0\n  bag.reseed(w)\n  bag.reseed(w - 3)"));
    }
}
