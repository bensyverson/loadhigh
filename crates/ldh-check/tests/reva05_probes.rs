//! Reviewer probes for a05d2be (no hoist out of any/all predicates or
//! handler conditions; unplaced writes still count). Each test asserts the
//! behavior the design requires; a failing test is a finding.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn full(src: &str) -> Vec<ldh_diag::Diagnostic> {
    let parses = [parse_ok(src)];
    ldh_check::check(&parses).diagnostics
}

fn codes(src: &str) -> Vec<String> {
    full(src)
        .iter()
        .map(|d| format!("{} :{} {}", d.code.name(), d.primary.line, d.message))
        .collect()
}

#[track_caller]
fn impure(src: &str) {
    let got = codes(src);
    assert!(
        got.iter().any(|c| c.starts_with("D-FN-IMPURE")),
        "no D-FN-IMPURE: {got:#?}\n{src}"
    );
}

const K: &str = "actor K 8x8 {\n  hp: u8 = 0\n  trail: ring<u8, 4>\n}\npool ks: K[2]\nvar g: u8 = 0\nvar hist: ring<u8, 4>\n";

// ---- a ring method as a call statement whose base this cannot resolve ----------

#[test]
fn fn_pushing_a_parameters_ring_after_an_inner_shadow_is_impure() {
    // `k` is the parameter where the push stands (the inner `let k` is out
    // of scope); scope.rs ▸ resolve says None for a name that is both, so
    // method_stmt falls back to a module call with an unknown callee,
    // which D-FN-IMPURE does not count.
    let src = format!(
        "{K}fn w(k: K) -> u8 {{\n  if true {{\n    let k: u8 = 1\n    return k\n  }}\n  k.trail.push(1)\n  return 1\n}}\n"
    );
    impure(&src);
}

#[test]
fn fn_pushing_a_global_ring_after_an_inner_shadow_is_impure() {
    let src = format!(
        "{K}fn w() -> u8 {{\n  if true {{\n    let hist: u8 = 1\n    return hist\n  }}\n  hist.push(1)\n  return 1\n}}\n"
    );
    impure(&src);
}

// ---- unknown effects in a fn ----------------------------------------------------

#[test]
#[ignore = "F4: a provisional built-in's effects are undesigned (set_bgp has no effect facts yet)"]
fn fn_calling_a_provisional_builtin_that_writes_hardware_is_impure() {
    // `set_bgp` (S4's GAP G4) writes the background palette; its effects
    // are not designed (local_calls.rs ▸ builtin: incomplete), so the fn
    // cannot be shown pure.
    let src = "fn w() -> u8 {\n  set_bgp(0)\n  return 1\n}\n";
    impure(src);
}

#[test]
#[ignore = "F3: std.grid is not embedded in ldh-std, so grid.place is still an unknown callee; leaf 2mxZBI types embedded modules' members, and std_modules.rs ▸ a_fn_calling_a_std_proc_is_impure is this probe on std.platformer. Un-ignore when std.grid is embedded"]
fn fn_calling_a_module_proc_is_impure() {
    // `grid.place` is a std proc that writes the mover's cell (05 ▸ grid);
    // its facts are unknown, so the fn cannot be shown pure.
    let src = "use std.grid { Cell, Gridded }\nfn w(m: Gridded, c: Cell) -> u8 {\n  grid.place(m, c)\n  return 1\n}\n";
    impure(src);
}

#[test]
fn fn_popping_a_ring_through_a_computed_receiver_is_impure() {
    // The receiver is an if-expression of two actor references:
    // local_methods.rs ▸ method_expr's `receiver` is None, which records
    // only "incomplete", not an unplaced write.
    let src = format!(
        "{K}fn w(a: K, b: K, c: bool) -> u8 {{\n  let t = (if c {{ a }} else {{ b }}).trail.pop() else {{\n    return 0\n  }}\n  return t\n}}\n"
    );
    impure(&src);
}

// ---- a ring method on a read-only parameter ----------------------------------------

#[track_caller]
fn refused(src: &str) {
    let got = codes(src);
    assert!(
        got.iter().any(|c| c.starts_with("D-")),
        "accepted: {got:#?}\n{src}"
    );
}

#[test]
fn fn_pushing_onto_a_read_only_ring_parameter_is_refused() {
    // 03 ▸ Parameters: rings are passed read-only, without copying, and a
    // write to the parameter is D-PARAM-READONLY (`h = []` gets it). The
    // push lands as Storage::Local (storage.rs ▸ param_root), so the fn
    // is also called pure while it changes its caller's ring.
    refused("fn w(h: ring<u8, 4>) -> u8 {\n  h.push(1)\n  return 1\n}\n");
}

#[test]
fn proc_pushing_onto_a_read_only_record_parameters_ring_is_refused() {
    refused("record R { h: ring<u8, 4> }\nproc w(r: R) {\n  r.h.push(1)\n}\n");
}

#[test]
#[ignore = "F6: whether a ring method through a `let` binding is allowed is undesigned"]
fn pushing_onto_a_let_bound_ring_is_refused() {
    // SUSPECTED: a `let` is not reassignable (D-LET-REASSIGNED); whether a
    // ring method on one is a write the design refuses is not stated.
    refused("var hist: ring<u8, 4>\nproc w() {\n  let h = hist\n  h.push(1)\n}\n");
}

// ---- controls: the same shapes without the shadow are caught ---------------------

#[test]
fn control_fn_pushing_a_parameters_ring_is_impure() {
    let src = format!("{K}fn w(k: K) -> u8 {{\n  k.trail.push(1)\n  return 1\n}}\n");
    impure(&src);
}

// ---- hoists past a ring read: must be withheld -------------------------------------

#[track_caller]
fn hoist_withheld(src: &str, call: &str) {
    let ds = full(src);
    let others: Vec<_> = ds
        .iter()
        .filter(|d| d.code.name() != "D-PROC-IN-EXPRESSION")
        .map(|d| d.message.clone())
        .collect();
    assert!(others.is_empty(), "{others:?}\n{src}");
    let d = ds
        .iter()
        .find(|d| d.message.starts_with(call))
        .unwrap_or_else(|| panic!("no hoist of {call}: {:?}", codes(src)));
    assert!(
        d.fixes.is_empty(),
        "a fix that changes meaning: {:?}",
        d.fixes
    );
}

#[test]
fn control_a_proc_not_touching_the_ring_is_hoisted_past_its_size() {
    // Shows the three probes below withhold for the conflict, not for an
    // effect the facts cannot see.
    let src = format!(
        "{K}proc p() -> u8 {{\n  g = 2\n  return 1\n}}\nproc q(k: K) {{\n  g = k.trail.size() + hist.size() + p()\n}}\n"
    );
    let d = full(&src)
        .into_iter()
        .find(|d| d.message.starts_with("p()"))
        .expect("a hoist");
    assert!(!d.fixes.is_empty(), "{}", d.message);
}

#[test]
fn a_proc_pushing_a_global_ring_after_its_size_is_not_hoisted() {
    let src = format!(
        "{K}proc p() -> u8 {{\n  hist.push(1)\n  return 1\n}}\nproc q() {{\n  g = hist.size() + p()\n}}\n"
    );
    hoist_withheld(&src, "p()");
}

#[test]
fn a_proc_pushing_an_actors_ring_after_its_size_is_not_hoisted() {
    let src = format!(
        "{K}proc p(k: K) -> u8 {{\n  k.trail.push(1)\n  return 1\n}}\nproc q(k: K) {{\n  g = k.trail.size() + p(k)\n}}\n"
    );
    hoist_withheld(&src, "p(k)");
}

#[test]
fn a_proc_pushing_its_own_ring_after_its_size_in_an_actor_is_not_hoisted() {
    let src = "var g: u8 = 0\nproc p(k: K) -> u8 {\n  k.trail.push(1)\n  return 1\n}\nactor K 8x8 {\n  trail: ring<u8, 4>\n  g = trail.size() + p(self)\n  wait 1\n}\n";
    hoist_withheld(src, "p(self)");
}
