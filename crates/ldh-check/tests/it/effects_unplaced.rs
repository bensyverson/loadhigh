//! Reads and writes the effect facts must not lose (verification of
//! c8a7d07, findings 2, 3, 4 and 6 and their siblings): a template hole
//! whose head is bound twice, a write the facts cannot place (it still
//! makes a fn impure), a task that never waits though its facts are
//! incomplete, and a local holding ROM data.

use ldh_check::Target;

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn full(src: &str) -> Vec<ldh_diag::Diagnostic> {
    ldh_check::check(&[parse_ok(src)]).diagnostics
}

fn codes(src: &str) -> Vec<String> {
    full(src).iter().map(|d| d.code.name().to_owned()).collect()
}

fn facts(src: &str, f: impl FnOnce(&ldh_check::EffectFacts)) {
    let parses = [parse_ok(src)];
    f(&ldh_check::check(&parses).program.effects);
}

/// `call` is reported with no fix, and nothing else is reported but the
/// D-SHADOWS-LOCAL a hiding local has been since rulings ▸ Forty-first
/// round 2 (these programs were clean before it).
#[track_caller]
fn withheld(src: &str, call: &str) {
    let ds = full(src);
    let others: Vec<_> = ds
        .iter()
        .map(|d| d.code.name())
        .filter(|c| *c != "D-PROC-IN-EXPRESSION" && *c != "D-SHADOWS-LOCAL")
        .collect();
    assert!(others.is_empty(), "{others:?}\n{src}");
    let d = ds
        .iter()
        .find(|d| d.message.starts_with(call))
        .unwrap_or_else(|| panic!("no hoist of {call}: {ds:?}"));
    assert!(
        d.fixes.is_empty(),
        "a fix that changes meaning: {:?}",
        d.fixes
    );
}

#[track_caller]
fn impure(src: &str) -> ldh_diag::Diagnostic {
    full(src)
        .into_iter()
        .find(|d| d.code.name() == "D-FN-IMPURE")
        .unwrap_or_else(|| panic!("no D-FN-IMPURE: {:?}", codes(src)))
}

#[track_caller]
fn pure(src: &str) {
    let got = codes(src);
    assert!(!got.contains(&"D-FN-IMPURE".to_owned()), "{got:?}");
}

const K: &str = "actor K 8x8 {\n  hp: u8 = 0\n}\npool ks: K[2]\nvar g: u8 = 0\nfn f(t: text, x: u8) -> u8 {\n  return x\n}\nproc hurt(b: K) -> u8 {\n  b.hp -= 1\n  return 1\n}\n";

// ---- finding 2: a hole whose head is bound twice -------------------------------------

#[test]
fn hole_through_a_var_shadowing_a_parameter() {
    let src = format!(
        "{K}proc q(k: u8, j: K) {{\n  var k = j\n  let y = f(\"hp {{k.hp}}\", hurt(j))\n  g = y\n}}\n"
    );
    withheld(&src, "hurt(j)");
}

#[test]
fn hole_through_a_for_binder_shadowing_a_parameter() {
    let src = format!(
        "{K}proc q(k: u8) {{\n  for k in ks {{\n    let y = f(\"hp {{k.hp}}\", hurt(k))\n    g = y\n  }}\n}}\n"
    );
    withheld(&src, "hurt(k)");
}

#[test]
fn hole_through_an_if_let_binder_shadowing_a_parameter() {
    let src = format!(
        "{K}proc q(k: u8, m: K?) {{\n  if let k = m {{\n    let y = f(\"hp {{k.hp}}\", hurt(k))\n    g = y\n  }}\n}}\n"
    );
    withheld(&src, "hurt(k)");
}

#[test]
fn hole_through_a_match_binder_shadowing_a_parameter() {
    let src = format!(
        "{K}union Aim {{ Foe(t: K), Nobody }}\nproc q(k: u8, a: Aim) {{\n  match a {{\n    .Foe(k) => {{\n      let y = f(\"hp {{k.hp}}\", hurt(k))\n      g = y\n    }}\n    .Nobody => {{\n    }}\n  }}\n}}\n"
    );
    withheld(&src, "hurt(k)");
}

#[test]
fn hole_through_a_local_bound_twice_with_different_types() {
    let src = format!(
        "{K}proc q(j: K) {{\n  if true {{\n    let k: u8 = 1\n    g = k\n  }}\n  let k = j\n  let y = f(\"hp {{k.hp}}\", hurt(j))\n  g = y\n}}\n"
    );
    withheld(&src, "hurt(j)");
}

// ---- finding 3: a write the facts cannot place still makes a fn impure --------------

#[test]
fn fn_writing_through_an_if_let_variant_binder_is_impure() {
    let src = format!(
        "{K}union Aim {{ Foe(t: K), Nobody }}\nfn w(a: Aim) -> u8 {{\n  if let .Foe(e) = a {{\n    e.hp = 0\n  }}\n  return 1\n}}\n"
    );
    let d = impure(&src);
    assert!(d.message.contains("K.hp"), "{}", d.message);
}

#[test]
fn a_match_binder_write_is_placed_in_the_facts() {
    let src = format!(
        "{K}union Aim {{ Foe(t: K), Nobody }}\nproc w(a: Aim) {{\n  match a {{\n    .Foe(e) => {{\n      e.hp = 0\n    }}\n    .Nobody => {{\n    }}\n  }}\n}}\n"
    );
    facts(&src, |f| {
        let w = f.callable("w").unwrap();
        let want = Target::Field {
            owner: "K".into(),
            field: "hp".into(),
        };
        assert!(w.writes_target(&want), "{w:?}");
        assert!(w.complete, "{w:?}");
    });
}

#[test]
fn an_unplaced_write_names_its_place_and_says_it_cannot_be_placed() {
    let src = format!(
        "{K}fn w(k: K) -> u8 {{\n  if true {{\n    let j: u8 = 1\n  }}\n  let j = k\n  j.hp = 5\n  return 1\n}}\n"
    );
    let d = impure(&src);
    assert!(d.message.contains("j.hp"), "{}", d.message);
    assert_eq!(d.primary.line, 18, "{}", d.message);
}

#[test]
fn fn_popping_a_global_ring_in_an_expression_is_impure() {
    let src = "var hist: ring<u8, 4>\nfn w() -> u8 {\n  let t = hist.pop() else {\n    return 0\n  }\n  return t\n}\n";
    let d = impure(src);
    assert!(d.message.contains("hist"), "{}", d.message);
}

#[test]
fn a_ring_push_writes_the_global_ring_in_the_facts() {
    let src = "var hist: ring<u8, 4>\nproc w(x: u8) {\n  hist.push(x)\n}\n";
    facts(src, |f| {
        let w = f.callable("w").unwrap();
        assert!(w.writes_target(&Target::Global("hist".into())), "{w:?}");
        assert!(w.complete, "{w:?}");
    });
}

#[test]
fn fn_pushing_onto_its_own_local_ring_is_pure() {
    let src = "fn w(x: u8) -> u8 {\n  var h: ring<u8, 4> = []\n  h.push(x)\n  return x\n}\n";
    pure(src);
}

#[test]
fn fn_calling_a_fn_with_an_unplaced_write_is_impure_too() {
    let src = format!(
        "{K}fn w(k: K) -> u8 {{\n  if true {{\n    let j: u8 = 1\n  }}\n  let j = k\n  j.hp = 5\n  return 1\n}}\nfn v(k: K) -> u8 {{\n  return w(k)\n}}\n"
    );
    let n = full(&src)
        .iter()
        .filter(|d| d.code.name() == "D-FN-IMPURE")
        .count();
    assert_eq!(n, 2, "{:?}", codes(&src));
}

// ---- finding 4: never-waits on incomplete facts -----------------------------------

#[test]
fn task_reading_it_in_an_all_predicate_is_complete_and_names_the_field() {
    let src = "actor K 8x8 {\n  hp: u8 = 0\n}\npool ks: K[2]\nvar g: u8 = 0\ntask t() {\n  if all(ks, it.hp > 0) {\n    g = 1\n  }\n}\n";
    facts(src, |f| {
        let t = f.callable("t").unwrap();
        let want = Target::Field {
            owner: "K".into(),
            field: "hp".into(),
        };
        assert!(t.reads().any(|t| t == &want), "{t:?}");
        assert!(t.complete, "{t:?}");
    });
}

#[test]
fn task_whose_only_unknown_is_a_place_still_never_waits() {
    // Two bindings of `j` make j.hp unplaceable; no callee is unknown.
    let src = "actor K 8x8 {\n  hp: u8 = 0\n}\npool ks: K[2]\nvar g: u8 = 0\ntask t(k: K) {\n  if true {\n    let j: u8 = 1\n    g = j\n  }\n  let j = k\n  j.hp = 2\n}\nscene S {\n  let k = spawn K() in ks else { goto S }\n  await t(k)\n  wait 1\n}\n";
    assert!(
        codes(src).contains(&"D-TASK-NEVER-WAITS".to_owned()),
        "{:?}",
        codes(src)
    );
}

// ---- finding 6: ROM data through a local -----------------------------------------

#[test]
fn a_local_bound_from_a_const_record_keeps_the_facts_complete() {
    let src = "record P { x: u8, y: u8 }\nlet origin: P = P(x: 1, y: 2)\nfn ox() -> u8 {\n  let o = origin\n  return o.x\n}\n";
    facts(src, |f| {
        let c = f.callable("ox").unwrap();
        assert!(c.complete, "{c:?}");
    });
}
