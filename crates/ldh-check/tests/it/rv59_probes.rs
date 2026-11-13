//! Review rv59's probes of 3d03fab (the shared inout alias rule, the
//! left-hand mixed `if`, the animation index) and 182a87c (nested `it`,
//! pool parameters, n-ary min/max, bool/text arguments, returned
//! literals). The elaborator's verdict through `elaborated`; today's
//! checker through `ldh_check::check`. A failing probe is
//! `#[ignore = "rv59 F<n>: …"]` (`S<n>` for a suspected one).

use ldh_check::core_lang::debug::{ProgramProbe, elaborated};

fn parse(src: &str) -> [ldh_syntax::Parse; 1] {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    [p]
}

fn elab(src: &str) -> ProgramProbe {
    elaborated(&parse(src))
}

fn today(src: &str) -> Vec<String> {
    let parses = parse(src);
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .filter(|d| d.code.name().starts_with("D-"))
        .map(|d| format!("{} :{} {}", d.code.name(), d.primary.line, d.message))
        .collect()
}

// ---- F1: the inout fix beside the callee's own writes (3d03fab) ----

/// Whether the elaborator offers `&` (a `fix: &`) for D-INOUT-UNMARKED.
fn offers_fix(src: &str) -> bool {
    elab(src)
        .diags
        .iter()
        .any(|d| d.starts_with("D-INOUT-UNMARKED") && d.contains("fix: &"))
}

/// F1: 08 Revision 105 / 12 Revision 26 withhold D-INOUT-UNMARKED's fix
/// where the marked place would overlap another argument, judged by
/// exclusivity.rs ▸ clashes alone. D-EXCLUSIVITY has a second half, the
/// callee's own writes (effects/by_value.rs: "a call may pass neither as a
/// place its callee writes otherwise, its callees' writes included"), which
/// call_alias.rs ▸ lent_beside never consults. So `bump(x)` where `bump`
/// writes the global `x` (itself or through a callee), or `heal(hp)` in an
/// actor where `heal` writes `hp` of every Hero, is offered `&x`, and the
/// fixed call is D-EXCLUSIVITY: the fix teaches an aliasing call.
#[test]
fn rv59_inout_fix_not_offered_where_the_callee_writes_the_place() {
    let cases = [
        (
            "var x: u8 = 0\nproc bump(inout n: u8) {\n  n += 1\n  x = 1\n}\nproc go() {\n  bump(x)\n}\n",
            ("bump(x)", "bump(&x)"),
        ),
        (
            "var x: u8 = 0\nproc bump(inout n: u8) {\n  n += 1\n  poke()\n}\nproc poke() {\n  x = 3\n}\nproc go() {\n  bump(x)\n}\n",
            ("bump(x)", "bump(&x)"),
        ),
        (
            "actor Hero 8x8 {\n  hp: u8 = 3\n  every frame {\n    heal(hp)\n  }\n}\npool heroes: Hero[2]\nproc heal(inout n: u8) {\n  for h in heroes {\n    h.hp = 0\n  }\n  n += 1\n}\n",
            ("heal(hp)", "heal(&hp)"),
        ),
    ];
    let mut bad = Vec::new();
    for (src, (call, fixed)) in cases {
        let fixed_src = src.replace(call, fixed);
        let after = today(&fixed_src);
        let aliases = after.iter().any(|d| d.starts_with("D-EXCLUSIVITY"));
        assert!(
            aliases,
            "control: the fixed call aliases: {after:?}\n{fixed_src}"
        );
        if offers_fix(src) {
            bad.push(format!("{call} -> {fixed}: {after:?}"));
        }
    }
    assert!(bad.is_empty(), "fix offered, fixed call refused: {bad:#?}");
}

/// Control: the fix is still offered where the callee writes some other
/// global, and the fixed call checks clean.
#[test]
fn rv59_ok_inout_fix_beside_an_unrelated_global_write() {
    let src = "var x: u8 = 0\nvar y: u8 = 0\nproc bump(inout n: u8) {\n  n += 1\n  y = 1\n}\nproc go() {\n  bump(x)\n}\n";
    assert!(offers_fix(src), "{:?}", elab(src).diags);
    let fixed = src.replace("bump(x)", "bump(&x)");
    assert!(today(&fixed).is_empty(), "{:?}", today(&fixed));
}

/// Where the fix is withheld for the callee's own write, the remedy names
/// that write, written in parentheses or after a label as well (fix59).
#[test]
fn rv59_withheld_inout_fix_names_the_callees_write() {
    let head = "var x: u8 = 0\nproc bump(inout n: u8) {\n  n += 1\n  x = 1\n}\n";
    for call in ["bump(x)", "bump((x))", "bump(n: x)"] {
        let src = format!("{head}proc go() {{\n  {call}\n}}\n");
        let d = elab(&src).diags;
        let want =
            "pass a place bump does not write itself: bump writes x, and inout may not overlap it";
        assert!(
            d.iter().any(|d| d.starts_with("D-INOUT-UNMARKED")
                && d.contains(want)
                && !d.contains("fix:")),
            "{call}: {d:?}"
        );
    }
}

// ---- F2: a returned fixed-point literal's wording (182a87c) ----

/// F2 (low, wording): returns.rs now sends a returned literal through
/// write.rs ▸ check_value with `what` "return" and `name` "return of f";
/// check_value's mismatch arm formats `"{what} {name}"`, so `return 1.5`
/// from a `u8` fn says "expected u8 in return return of f". Before
/// 182a87c, and in the elaborator, it is "in return of f".
#[test]
fn rv59_returned_fixed_literal_mismatch_says_return_once() {
    let src = "fn f() -> u8 {\n  return 1.5\n}\n";
    let t = today(src);
    let e = elab(src).diags;
    assert!(
        e.iter().any(|d| d.contains("in return of f,")),
        "control: {e:?}"
    );
    assert!(
        t.iter().all(|d| !d.contains("return return")),
        "today: {t:?} | elab: {e:?}"
    );
}

// ---- S3: a pool parameter held in a local (not these commits) ----

/// S3 (suspected, outside 3d03fab/182a87c): 03 ▸ Pool parameters says
/// `pool P` as a local is D-POOL-TYPE-PLACE, "so a pool value never
/// outlives the call it was passed to"; an untyped `let p = into` makes
/// such a local and both checkers accept it. Whether an inferred local
/// counts is unruled.
#[test]
fn rv59_pool_parameter_in_a_local_is_refused() {
    let src = "actor Rock 8x8 {\n  hp: u8 = 1\n}\npool rocks: Rock[2]\nproc spray(into: pool Rock) {\n  let p = into\n}\n";
    let t = today(src);
    let e = elab(src).diags;
    assert!(!t.is_empty() && !e.is_empty(), "today {t:?} | elab {e:?}");
}

/// Rulings ▸ Seventieth round 2: a local whose type, written or inferred,
/// is a pool is D-POOL-TYPE-PLACE in both checkers, one diagnostic each,
/// worded alike (fix59).
#[test]
fn rv59_pool_typed_locals_are_refused_alike() {
    let head =
        "actor Rock 8x8 {\n  hp: u8 = 1\n}\npool rocks: Rock[2]\nproc spray(into: pool Rock) {\n";
    for (body, name) in [
        ("  let p = into\n", "p"),
        ("  var q = rocks\n", "q"),
        ("  let r: pool Rock = into\n", "r"),
    ] {
        let src = format!("{head}{body}}}\n");
        let msg = format!("local {name}: pool Rock: a pool can be a parameter's type only");
        let t = today(&src);
        assert!(
            t.len() == 1 && t[0].starts_with("D-POOL-TYPE-PLACE") && t[0].ends_with(&msg),
            "{body}: today {t:?}"
        );
        let e = elab(&src).diags;
        assert!(
            e.len() == 1 && e[0].starts_with("D-POOL-TYPE-PLACE") && e[0].contains(&msg),
            "{body}: elab {e:?}"
        );
    }
}

// ---- S1: pool parameters in today's checker (182a87c) ----

/// S1 (suspected, low): pool_param.rs types `into: pool Shot` as
/// `Shot[?]`, "as a declared pool is", but today's checker still accepts
/// an actor reference or an array of optional references passed for it,
/// which the elaborator refuses (D-TYPE-MISMATCH). Shadow mode reports
/// the elaborator's; the default build checks both clean.
#[test]
fn rv59_pool_parameter_refuses_what_is_no_pool_in_both() {
    let head = "actor Shot 8x8 {\n  hp: u8 = 1\n}\npool shots: Shot[4]\nvar one: Shot? = none\nvar xs: Shot?[4]\nproc b(into: pool Shot) {\n}\n";
    let mut bad = Vec::new();
    for body in ["  if let s = one {\n    b(s)\n  }\n", "  b(xs)\n"] {
        let src = format!("{head}proc a() {{\n{body}}}\n");
        let t = today(&src);
        let e = elab(&src).diags;
        let refused = |v: &[String]| v.iter().any(|d| d.starts_with("D-TYPE-MISMATCH"));
        assert!(refused(&e), "control: {e:?}\n{src}");
        if !refused(&t) {
            bad.push(format!("{body:?}: today {t:?} | elab {e:?}"));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// Today's refusal of what is no pool reads as the elaborator's, and a
/// declared pool or a pool parameter passed on still stands (fix59).
#[test]
fn rv59_pool_parameter_mismatch_reads_as_the_elaborators() {
    let head = "actor Shot 8x8 {\n  hp: u8 = 1\n}\npool shots: Shot[4]\nvar xs: Shot?[4]\nproc b(into: pool Shot) {\n}\nproc c(into: pool Shot) {\n  b(into)\n}\n";
    let src = format!("{head}proc a() {{\n  b(xs)\n}}\n");
    let t = today(&src);
    let msg = "expected Shot[?] in argument into of b, found Shot?[4] (xs)";
    assert!(t.iter().any(|d| d.ends_with(msg)), "{t:?}");
    let e = elab(&src).diags;
    assert!(e.iter().any(|d| d.contains(msg)), "{e:?}");
    let ok = format!("{head}proc a() {{\n  b(shots)\n  c(shots)\n}}\n");
    assert!(today(&ok).is_empty(), "{:?}", today(&ok));
}
