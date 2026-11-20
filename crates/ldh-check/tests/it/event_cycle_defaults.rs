//! D-EVENT-CYCLE and D-RECURSION follow the defaults a construction, a
//! call or a spawn leaves out (03 ▸ Records; review rv176 F1, leaf
//! Za5dll). A default runs where it is left out, so `R(b: 2)`, whose
//! field `a` defaults to `p(0)`, calls `p` there: an `emit` in `p` nests
//! inside the handler that builds the record exactly as a direct call
//! does. A placed proc (ldh-lower placed.rs) keeps its parameters in one
//! static frame because no two activations are live at once, which holds
//! only if no default lets one start inside another.

fn full(src: &str) -> Vec<ldh_diag::Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    ldh_check::check(&[parse]).diagnostics
}

fn codes(src: &str) -> Vec<String> {
    full(src).iter().map(|d| d.code.name().to_owned()).collect()
}

#[track_caller]
fn cycle(src: &str) -> ldh_diag::Diagnostic {
    let all = full(src);
    assert_eq!(all.len(), 1, "{:?}", codes(src));
    let d = all.into_iter().next().expect("one diagnostic");
    assert_eq!(d.code.name(), "D-EVENT-CYCLE", "{}", d.message);
    d
}

#[track_caller]
fn clean(src: &str) {
    assert_eq!(codes(src), Vec::<String>::new(), "{src}");
}

const HEAD: &str = "game T { target: dmg, edition: 1 }\nvar got: u8 = 0\nvar inner: u8 = 0\n";

/// `p` emits `ping` when `n > 0`; `body` is the handler's.
fn conditional(items: &str, handler: &str) -> String {
    format!(
        "{HEAD}proc p(n: u8) -> u8 {{\n  let m = n + 1\n  if n > 0 {{\n    emit ping\n  }}\n  return m\n}}\n{items}scene S {{\n  on ping {{\n{handler}  }}\n  got = p(5)\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

/// The handler calls `p` directly.
#[test]
fn a_handler_calling_the_proc_is_a_cycle() {
    let d = cycle(&conditional("", "    inner = p(0)\n"));
    assert_eq!(d.message, "emit ping → on ping emits ping via p");
}

/// Through a K1 wrapper.
#[test]
fn a_handler_calling_a_wrapper_of_the_proc_is_a_cycle() {
    let items = "proc wrap(k: u8) -> u8 {\n  let v = p(k)\n  return v + 1\n}\n";
    let d = cycle(&conditional(items, "    inner = wrap(0)\n"));
    assert_eq!(d.message, "emit ping → on ping emits ping via wrap");
}

/// rv176's program: the call is in a record field's default.
#[test]
fn a_handler_building_a_record_whose_default_calls_the_proc_is_a_cycle() {
    let items = "record R { a: u8 = p(0), b: u8 = 1 }\n";
    let d = cycle(&conditional(
        items,
        "    let r = R(b: 2)\n    inner = r.a\n",
    ));
    assert_eq!(
        d.message,
        "emit ping → on ping emits ping via the default of R.a"
    );
    assert_eq!(d.item.as_deref(), Some("scene S, handler on ping"));
    assert_eq!((d.primary.line, d.primary.col), (14, 13));
}

/// The same with the proc emitting every time.
#[test]
fn an_unconditional_emit_through_a_record_default_is_a_cycle() {
    let src = format!(
        "{HEAD}proc p(n: u8) -> u8 {{\n  emit ping\n  return n\n}}\nrecord R {{ a: u8 = p(0), b: u8 = 1 }}\nscene S {{\n  on ping {{\n    let r = R(b: 2)\n    inner = r.a\n  }}\n  got = p(5)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    assert_eq!(cycle(&src).code.name(), "D-EVENT-CYCLE");
}

/// A record built where it is the whole right side of an assignment, an
/// argument, and a field of another construction.
#[test]
fn a_construction_in_any_position_of_the_handler_is_a_cycle() {
    let items = "record R { a: u8 = p(0), b: u8 = 1 }\nfn read(r: R) -> u8 {\n  return r.b\n}\n";
    for handler in [
        "    inner = R(b: 2).a\n",
        "    inner = read(R(b: 2))\n",
        "    let xs = [R(b: 2), R(b: 3)]\n",
    ] {
        let d = cycle(&conditional(items, handler));
        assert!(d.message.ends_with("via the default of R.a"), "{handler}");
    }
}

/// A field whose default is another record's construction, which leaves
/// out a default that calls the proc: through two defaults.
#[test]
fn a_default_that_builds_a_record_with_a_proc_default_is_a_cycle() {
    let items = "record R { a: u8 = p(0), b: u8 = 1 }\nrecord W { r: R = R(b: 4), c: u8 = 0 }\n";
    let d = cycle(&conditional(items, "    let w = W(c: 1)\n"));
    assert_eq!(
        d.message,
        "emit ping → on ping emits ping via the default of W.r"
    );
}

/// A union variant's payload default.
#[test]
fn a_union_payload_default_that_calls_the_proc_is_a_cycle() {
    let items = "union U { A(x: u8 = p(0), y: u8), B }\n";
    let d = cycle(&conditional(items, "    let u = U.A(y: 2)\n"));
    assert!(d.message.contains("via the default of"), "{}", d.message);
}

/// A call's left-out parameter whose default builds a record that leaves
/// out a default calling the proc (a proc call is no parameter default
/// itself: D-PROC-IN-EXPRESSION).
#[test]
fn a_parameter_default_that_builds_a_record_with_a_proc_default_is_a_cycle() {
    let items = "record R { a: u8 = p(0), b: u8 = 1 }\nproc show(k: u8, r: R = R(b: 1)) {\n  inner = k\n}\n";
    let d = cycle(&conditional(items, "    show(3)\n"));
    assert!(d.message.contains("via the default of"), "{}", d.message);
}

/// A spawn leaving out an actor field whose default calls the proc: the
/// field defaults run at the spawn.
#[test]
fn a_spawn_leaving_out_a_field_whose_default_calls_the_proc_is_a_cycle() {
    let items = "actor K 8x8 {\n  w: u8 = p(0)\n  loop { yield }\n}\npool ks: K[4]\n";
    let d = cycle(&conditional(items, "    spawn K() in ks else { return }\n"));
    assert!(
        d.message.contains("via the default of K.w"),
        "{}",
        d.message
    );
}

/// Controls: a construction that gives the field runs no default, and a
/// default after a wait on every path nests nothing.
#[test]
fn a_construction_that_gives_the_field_is_clean() {
    let items = "record R { a: u8 = p(0), b: u8 = 1 }\n";
    clean(&conditional(
        items,
        "    let r = R(a: 1, b: 2)\n    inner = r.a\n",
    ));
}

#[test]
fn a_default_built_after_a_wait_nests_nothing() {
    let items = "record R { a: u8 = p(0), b: u8 = 1 }\n";
    clean(&conditional(
        items,
        "    wait 1\n    let r = R(b: 2)\n    inner = r.a\n",
    ));
}

/// A default whose proc emits an event nothing handles in a cycle is not
/// a cycle: the handler builds the record, `p` emits `pong`, and no
/// handler of `pong` reaches `ping`.
#[test]
fn a_default_reaching_another_event_without_a_cycle_is_clean() {
    let src = format!(
        "{HEAD}proc q() -> u8 {{\n  emit pong\n  return 1\n}}\nrecord R {{ a: u8 = q(), b: u8 = 1 }}\nscene S {{\n  on ping {{\n    let r = R(b: 2)\n    inner = r.a\n  }}\n  on pong {{\n    got += 1\n  }}\n  emit ping\n  loop {{ yield }}\n}}\nstart S\n"
    );
    clean(&src);
}

// ---- D-RECURSION through the same defaults ---------------------------------

#[track_caller]
fn refused(src: &str) {
    let got = codes(src);
    assert!(
        got.iter().any(|c| c == "D-DEFAULT-SPAWNS-OWN-KIND"),
        "{got:?}"
    );
}

#[track_caller]
fn recursion(src: &str) {
    let got = codes(src);
    assert!(got.iter().any(|c| c == "D-RECURSION"), "{got:?}\n{src}");
}

#[test]
fn a_proc_reaching_itself_through_a_record_default_is_recursion() {
    recursion(&format!(
        "{HEAD}proc p(n: u8) -> u8 {{\n  let r = R(b: 2)\n  return r.a\n}}\nrecord R {{ a: u8 = p(0), b: u8 = 1 }}\nscene S {{\n  got = p(5)\n  loop {{ yield }}\n}}\nstart S\n"
    ));
}

#[test]
fn a_proc_reaching_itself_through_a_union_payload_default_is_recursion() {
    recursion(&format!(
        "{HEAD}proc p(n: u8) -> u8 {{\n  let u = U.A(y: 2)\n  return n\n}}\nunion U {{ A(x: u8 = p(0), y: u8), B }}\nscene S {{\n  got = p(5)\n  loop {{ yield }}\n}}\nstart S\n"
    ));
}

#[test]
fn a_proc_reaching_itself_through_a_parameter_default_is_recursion() {
    recursion(&format!(
        "{HEAD}record R {{ a: u8 = p(0), b: u8 = 1 }}\nproc show(k: u8, r: R = R(b: 1)) {{\n  inner = k\n}}\nproc p(n: u8) -> u8 {{\n  show(1)\n  return n\n}}\nscene S {{\n  got = p(5)\n  loop {{ yield }}\n}}\nstart S\n"
    ));
}

/// A spawn of a kind whose default calls the proc is its own rule's
/// (D-DEFAULT-SPAWNS-OWN-KIND: the default spawns its own kind).
#[test]
fn a_proc_spawning_a_kind_whose_default_calls_it_is_refused() {
    refused(&format!(
        "{HEAD}actor K 8x8 {{\n  w: u8 = p(0)\n  loop {{ yield }}\n}}\npool ks: K[4]\nproc p(n: u8) -> u8 {{\n  if n > 0 {{\n    spawn K() in ks else {{ return 0 }}\n  }}\n  return n\n}}\nscene S {{\n  got = p(5)\n  loop {{ yield }}\n}}\nstart S\n"
    ));
}
