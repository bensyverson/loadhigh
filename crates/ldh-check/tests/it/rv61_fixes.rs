//! Review rv61's findings in the two checkers: own-typed relays of a
//! binder only a signed or fixed-point type allows (F1), an array-building
//! relay's event typed alike (F2), a pool kept through a tuple pattern or an
//! array local (F4), a top-level pool `let` (F5), an extra binder of an
//! event the elaborator leaves untyped (F6), a pool `var`'s span (F7) and a
//! pool's `count` (S1).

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

/// A scene relaying A into B with `value`, B's handler writing `w` (a
/// `u16`), and a proc emitting `A(a)` and `B(b)`.
fn relay(value: &str, a: &str, b: &str) -> String {
    format!(
        "scene S {{\n  on A(a) {{\n    yield\n    emit B({value})\n  }}\n  on B(b) {{\n    yield\n    w = b\n  }}\n  loop {{ yield }}\n}}\nproc p() {{\n  emit A({a})\n  emit B({b})\n}}"
    )
}

/// 04:30 (Revision 118): a relay whose value reads its binder but takes no
/// type from it types its position in step 1. The elaborator found such a
/// value by reading the binder as `u8`, then `u16`; a value only a signed
/// or fixed-point binder allows (`a > -1`, `a > 0.25`) was refused under
/// both, counted as nothing, and once literals typed A no step-2 run came
/// before step 3 typed B by its own literal, so the relay was refused.
#[test]
fn rv61_f1_own_relays_of_signed_or_fixed_binders_count() {
    for (value, a, b) in [
        ("if a > -1 { 1 } else { 300 }", "-1", "7"),
        ("if a > -1 { w } else { w }", "-1", "1"),
        ("if a > 0.25 { 1 } else { 300 }", "0.5", "7"),
        ("if a > 0.25 { w } else { w }", "0.5", "1"),
        ("if a < -0.25 { 1 } else { 300 }", "-0.5", "7"),
        ("if a > -200 { w } else { w }", "-200", "1"),
    ] {
        clean_in_both(&relay(value, a, b));
    }
}

/// The same through a chain: B typed by the own relay out of A, then C
/// along B's relay, before C's literal could type it.
#[test]
fn rv61_f1_a_chain_from_a_signed_own_relay_types_alike() {
    let src = "scene S {\n  on A(a) {\n    yield\n    emit B(if a > -1 { w } else { w })\n  }\n  on B(b) {\n    yield\n    emit C(b)\n  }\n  on C(c) {\n    yield\n    w = c\n  }\n  loop { yield }\n}\nproc p() {\n  emit A(-1)\n  emit C(1)\n}";
    clean_in_both(src);
}

/// Controls: an unsigned condition was counted already, and a relay typed
/// by its signed binder (`a`, `-a`, `a + 1`) still waits for step 2, so B
/// is A's `i16` (`s`) there before its literal could type it.
#[test]
fn rv61_f1_relays_typed_by_a_signed_binder_still_wait() {
    clean_in_both(&relay("if a > 0 { 1 } else { 300 }", "5", "7"));
    for value in ["a", "-a", "a + 1"] {
        let src = format!(
            "var s: i16 = 0\nscene S {{\n  on A(a) {{\n    yield\n    emit B({value})\n  }}\n  on B(b) {{\n    yield\n    s = b\n  }}\n  loop {{ yield }}\n}}\nproc p() {{\n  emit A(s)\n  emit B(-1)\n}}"
        );
        clean_in_both(&src);
    }
}

// ---- F2: an array-building relay's event ------------------------------------

/// `emit B([a, a])` with A a `u16`: B is `u16[2]` in both checkers, so
/// `x = b[0]` narrows. Today's checker types an array literal only against
/// an expected array, so the relay's value was Unknown however `a` was
/// typed, B was Unknown and its handler unjudged (the review read it as
/// `Unknown[2]` kept by `is_known`; the first pass records plain Unknown).
#[test]
fn rv61_f2_an_array_building_relay_types_its_event_in_both() {
    for value in ["[a, a]", "[a, 1]", "[1, a]"] {
        let src = format!(
            "scene S {{\n  on A(a) {{\n    yield\n    emit B({value})\n  }}\n  on B(b) {{\n    yield\n    x = b[0]\n  }}\n  loop {{ yield }}\n}}\nproc p() {{\n  emit A(w)\n}}"
        );
        let t = today(&src);
        assert!(
            t.len() == 1 && t[0].starts_with("D-NARROWING [x = b[0]] assigning u16"),
            "today's checker: {t:?}\n{src}"
        );
        let (d, f) = elab(&src);
        assert!(f.is_empty(), "defects: {f:?}");
        assert_eq!(d, t, "elaborator\n{src}");
    }
}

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

/// The control: a relay of the binder itself was reported alike already.
#[test]
fn rv61_f2_a_plain_relay_is_reported_alike() {
    let src = "scene S {\n  on A(a) {\n    yield\n    emit B(a)\n  }\n  on B(b) {\n    yield\n    x = b\n  }\n  loop { yield }\n}\nproc p() {\n  emit A(w)\n}";
    let t = today(src);
    assert_eq!(t.len(), 1, "{t:?}");
    assert_eq!(elab(src).0, t);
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

/// A cycle with no outside `emit` leaves A and B untyped in the elaborator
/// (D-ANNOTATION-NEEDED at each); `z`, a binder no `emit A` passes, is
/// D-ANNOTATION-NEEDED at itself in both, not only once the cycle is fixed.
#[test]
fn rv61_f6_extra_binder_of_an_untyped_event_is_reported_in_both() {
    let src = "scene S {\n  on A(a, z) {\n    yield\n    emit B(a)\n  }\n  on B(b) {\n    yield\n    emit A(b)\n  }\n  loop { yield }\n}";
    let t = today(src);
    let at_z: Vec<&String> = t.iter().filter(|d| d.contains(" [z] ")).collect();
    assert_eq!(at_z.len(), 1, "today's checker: {t:?}");
    let (d, _) = elab(src);
    assert!(d.contains(at_z[0]), "elaborator: {d:?}\nwant {}", at_z[0]);
}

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
