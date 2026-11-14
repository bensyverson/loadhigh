//! Review rv61's findings in the two checkers: own-typed relays of a
//! binder only a signed or fixed-point type allows (F1), an array-building
//! relay's event typed alike (F2), a pool kept through a tuple pattern or an
//! array local (F4), a top-level pool `let` (F5), an extra binder of an
//! event the elaborator leaves untyped (F6), a pool `var`'s span (F7) and a
//! pool's `count` (S1).
//!
//! Its probes of the event payload inference went with the inference
//! (rulings ▸ Eighty-first round 1: a payload is declared).

use super::core_elab_stmts::{DECLS, probe};

/// Today's checker's errors after DECLS, as `CODE [text] message | remedy`
/// (the elaborator probe's format).
fn today(src: &str) -> Vec<String> {
    let src = format!("{DECLS}{src}\n");
    let p = ldh_syntax::check("t.ldh", &src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    ldh_check::check(&[p])
        .diagnostics
        .iter()
        .filter(|d| d.code.name().starts_with("D-"))
        .map(|d| {
            let at = src[d.primary.start..d.primary.end].trim();
            match d.remedy.as_deref() {
                Some(r) => format!("{} [{at}] {} | {r}", d.code.name(), d.message),
                None => format!("{} [{at}] {}", d.code.name(), d.message),
            }
        })
        .collect()
}

/// The elaborator's errors and defects after DECLS.
fn elab(src: &str) -> (Vec<String>, Vec<String>) {
    let p = probe(src);
    (p.diags, p.defects)
}

#[track_caller]
fn clean_in_both(src: &str) {
    let (d, f) = elab(src);
    assert!(
        d.is_empty() && f.is_empty(),
        "elaborator: {d:?} {f:?}\n{src}"
    );
    let t = today(src);
    assert!(t.is_empty(), "today's checker: {t:?}\n{src}");
}

/// Both checkers give exactly `want`, and no defect.
#[track_caller]
fn both_give(src: &str, want: &[&str]) {
    let (d, f) = elab(src);
    assert!(f.is_empty(), "defects: {f:?}\n{src}");
    assert_eq!(d, want, "elaborator:\n{src}");
    assert_eq!(today(src), want, "today's checker:\n{src}");
}

// ---- F1: own-typed relays of signed or fixed-point binders --------------------

// ---- F2: an array-building relay's event ------------------------------------

/// An array of a typed value passed from outside types B in both, and one
/// of literals alone leaves today's B untyped and the elaborator's a `u8`
/// array, neither of which `x = b[0]` refuses.
#[test]
fn rv61_f2_outside_array_emits_stay_alike() {
    for value in ["[w, w]", "[1, 2]"] {
        let src = format!(
            "scene S {{\n  on B(b) {{\n    yield\n    x = b[0]\n  }}\n  loop {{ yield }}\n}}\nproc p() {{\n  emit B({value})\n}}"
        );
        assert_eq!(elab(&src).0, today(&src), "{src}");
    }
}

// ---- F4, F5, F7: where a pool can live --------------------------------------

const POOLS: &str = "actor Rock 8x8 {\n  hp: u8 = 1\n}\npool rocks: Rock[2]\n";

fn local_pool(name: &str, at: &str) -> String {
    format!(
        "D-POOL-TYPE-PLACE [{at}] local {name}: pool Rock: a pool can be a parameter's type only | name the pool itself where {name} is used: a pool is passed, never kept"
    )
}

/// Rulings ▸ Seventieth round 2: "the rule is where a pool can live, not
/// how its type was spelled". A tuple pattern's binder and an array local
/// keep the pool as surely as `let p = into` does.
#[test]
fn rv61_f4_a_pool_kept_through_a_tuple_or_array_is_refused() {
    let at_a = local_pool("a", "a");
    for body in [
        "let (a, b) = (into, 1)",
        "let (b, a) = (1, into)",
        "let a = [into, into]",
        "let a = [rocks, into]",
        "var a = [into, into]",
        "let a = [[into], [rocks]]",
    ] {
        let src = format!("{POOLS}proc spray(into: pool Rock) {{\n  {body}\n}}");
        both_give(&src, &[&at_a]);
    }
    let src = format!("{POOLS}proc spray(into: pool Rock) {{\n  let (a, c) = (into, rocks)\n}}");
    both_give(&src, &[&at_a, &local_pool("c", "c")]);
}

/// The same at the top level, where the place is the keyword.
#[test]
fn rv61_f4_a_top_level_array_of_pools_is_refused() {
    let src = format!("{POOLS}let q = [rocks, rocks]");
    both_give(
        &src,
        &[
            "D-POOL-TYPE-PLACE [q] let q: pool Rock: a pool can be a parameter's type only | take the pool as a parameter, proc f(into: pool Rock), and pass it at each call",
        ],
    );
}

/// Controls: a pool element read, a pool passed on, a tuple of members.
#[test]
fn rv61_f4_members_and_passing_on_stay_clean() {
    for body in [
        "let (a, b) = (rocks[0], 1)",
        "let a = [rocks[0], rocks[1]]",
        "for r in into {\n    r.hp = 0\n  }",
        "hit(into)",
    ] {
        let src = format!(
            "{POOLS}proc hit(into: pool Rock) {{\n}}\nproc spray(into: pool Rock) {{\n  {body}\n}}"
        );
        clean_in_both(&src);
    }
}

/// F5: re-checked; refused alike since commit f914d89 added the
/// elaborator's top-level check.
#[test]
fn rv61_f5_a_top_level_pool_let_is_refused_in_both() {
    let src = format!("{POOLS}let q = rocks");
    both_give(
        &src,
        &[
            "D-POOL-TYPE-PLACE [q] let q: pool Rock: a pool can be a parameter's type only | take the pool as a parameter, proc f(into: pool Rock), and pass it at each call",
        ],
    );
}

/// F7: a pool `var` is refused at its name, as a `let` is, in both.
#[test]
fn rv61_f7_a_pool_var_is_refused_at_its_name() {
    for body in ["var p = into", "let p = into", "var p: pool Rock = into"] {
        let src = format!("{POOLS}proc spray(into: pool Rock) {{\n  {body}\n}}");
        both_give(&src, &[&local_pool("p", "p")]);
    }
}

// ---- F6: an extra binder of an event the elaborator leaves untyped -----------

// ---- S1: a pool's count ------------------------------------------------------

/// 03 ▸ Pool parameters: `into.count` reads the pool, as `rocks.count`
/// does a declared pool: a `u8` in both checkers.
#[test]
fn rv61_s1_a_pools_count_elaborates() {
    for read in ["into.count", "rocks.count"] {
        let src = format!("{POOLS}proc spray(into: pool Rock) {{\n  let n = {read}\n  x = n\n}}");
        clean_in_both(&src);
        let src = format!("{POOLS}proc spray(into: pool Rock) {{\n  ok = {read}\n}}");
        let (d, f) = elab(&src);
        assert!(f.is_empty(), "defects: {f:?}");
        assert_eq!(d.len(), 1, "elaborator: {d:?}");
        assert!(d[0].contains("expected bool"), "{d:?}");
    }
}
