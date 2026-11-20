//! An actor or pool argument against its callee's second fact set (rulings
//! ▸ Forty-ninth round 6, question 272 (2), option (a); leaf `QWKJRw`): the
//! accesses the callee makes not through an actor or pool parameter,
//! carried through the call graph (a callee's access through its parameter
//! is, at a call, an access through the argument: the caller's own
//! parameter's, or else foreign). The argument overlaps what its parameter's
//! type can reach: through a kind, the whole actor; through a protocol, the
//! protocol's fields and the root `Actor`'s (03 ▸ Parameters ▸
//! Exclusivity). A foreign write it overlaps is D-EXCLUSIVITY's second
//! wording; a foreign read is its third, when the callee writes that field
//! through the parameter (question 737's recommended reading).

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn diags(src: &str) -> Vec<(String, u32, String)> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .into_iter()
        .map(|d| (d.code.name().to_owned(), d.primary.line, d.message))
        .collect()
}

/// The 1-based line of the first line of `src` holding `needle`.
fn line_of(src: &str, needle: &str) -> u32 {
    let i = src.lines().position(|l| l.contains(needle));
    u32::try_from(i.expect("the needle") + 1).expect("a short program")
}

#[track_caller]
fn refused(src: &str, at: &str, message: &str) {
    let line = line_of(src, at);
    let got = diags(src);
    assert!(
        got.iter()
            .any(|(c, l, m)| c == "D-EXCLUSIVITY" && *l == line && m == message),
        "want D-EXCLUSIVITY at line {line}: {message}\ngot {got:#?}\n{src}"
    );
}

#[track_caller]
fn clean(src: &str) {
    let got = diags(src);
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

/// A kind with two fields, a pool of it, and a scene that passes each
/// actor of the pool to `call`.
fn program(decls: &str, call: &str) -> String {
    format!(
        "var g: u8 = 0\nprotocol Tagged {{ tag: u8 }}\nactor Enemy: Tagged 8x8 {{\n  hp: u8 = 3\n  mp: u8 = 1\n  tag: u8 = 0\n  loop {{ yield }}\n}}\npool foes: Enemy[4]\n{decls}scene S {{\n  loop {{\n    for f in foes {{\n      {call}\n    }}\n    yield\n  }}\n}}\nstart S\n"
    )
}

#[test]
fn a_foreign_write_of_the_argument_kind_is_refused() {
    let src = program(
        "proc hurt(e: Enemy) {\n  for o in foes {\n    o.hp = 0\n  }\n  g = e.hp\n}\n",
        "hurt(f)",
    );
    refused(
        &src,
        "      hurt(f)",
        "hurt(f): Enemy.hp is written by hurt, and f is passed beside it",
    );
}

#[test]
fn a_write_only_through_the_parameter_is_accepted() {
    // Green before the rule too: the guard that it does not over-refuse.
    clean(&program(
        "proc hurt(e: Enemy) {\n  e.hp -= 1\n}\n",
        "hurt(f)",
    ));
}

#[test]
fn a_foreign_read_of_a_field_written_through_the_parameter_is_the_third_wording() {
    let src = program(
        "proc push(e: Enemy) {\n  for o in foes {\n    if o.hp == 0 {\n      g = 1\n    }\n  }\n  e.hp = 2\n}\n",
        "push(f)",
    );
    refused(
        &src,
        "      push(f)",
        "push(f): f is written through push's parameter, and push reads Enemy.hp",
    );
}

#[test]
fn a_foreign_read_of_a_field_not_written_through_the_parameter_is_accepted() {
    clean(&program(
        "proc push(e: Enemy) {\n  for o in foes {\n    g = o.mp\n  }\n  e.hp = 2\n}\n",
        "push(f)",
    ));
}

#[test]
fn a_foreign_read_with_no_write_through_the_parameter_is_accepted() {
    clean(&program(
        "proc look(e: Enemy) {\n  for o in foes {\n    g = o.hp\n  }\n  g = e.hp\n}\n",
        "look(f)",
    ));
}

#[test]
fn a_foreign_write_two_calls_down_reaches_the_caller() {
    let src = program(
        "proc c(y: Enemy) {\n  for o in foes {\n    o.hp = 0\n  }\n}\nproc b(x: Enemy) {\n  c(x)\n}\nproc a(e: Enemy) {\n  b(e)\n}\n",
        "a(f)",
    );
    refused(
        &src,
        "      a(f)",
        "a(f): Enemy.hp is written by a, and f is passed beside it",
    );
    refused(
        &src,
        "  c(x)",
        "c(x): Enemy.hp is written by c, and x is passed beside it",
    );
}

#[test]
fn a_write_through_a_parameter_passed_on_stays_the_callers_parameters() {
    // b writes through x, which a binds to its own e: a writes through e,
    // so a's read of every Enemy's hp is the third wording at a(f), and
    // b(e) itself is clean.
    let src = program(
        "proc b(x: Enemy) {\n  x.hp = 0\n}\nproc a(e: Enemy) {\n  for o in foes {\n    g = o.hp\n  }\n  b(e)\n}\n",
        "a(f)",
    );
    refused(
        &src,
        "      a(f)",
        "a(f): f is written through a's parameter, and a reads Enemy.hp",
    );
    let got = diags(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
}

#[test]
fn a_write_through_a_parameter_bound_to_another_actor_is_foreign_in_the_caller() {
    let src = program(
        "proc b(x: Enemy) {\n  x.hp = 0\n}\nproc a(e: Enemy) {\n  for o in foes {\n    b(o)\n  }\n  g = e.hp\n}\n",
        "a(f)",
    );
    refused(
        &src,
        "      a(f)",
        "a(f): Enemy.hp is written by a, and f is passed beside it",
    );
}

#[test]
fn a_pool_parameter_written_through_is_accepted() {
    // Green before the rule too: the guard that a pool parameter's binder
    // is the parameter's.
    let src = "var g: u8 = 0\nactor Enemy 8x8 {\n  hp: u8 = 3\n  loop { yield }\n}\npool foes: Enemy[4]\nproc clear(es: pool Enemy) {\n  for e in es {\n    e.hp = 0\n  }\n}\nscene S {\n  loop {\n    clear(foes)\n    yield\n  }\n}\nstart S\n";
    clean(src);
}

#[test]
fn a_pool_argument_against_a_foreign_read_is_the_third_wording() {
    let src = "var g: u8 = 0\nactor Enemy 8x8 {\n  hp: u8 = 3\n  loop { yield }\n}\npool foes: Enemy[4]\nproc clear(es: pool Enemy) {\n  for e in es {\n    e.hp = 0\n  }\n  for o in foes {\n    g = o.hp\n  }\n}\nscene S {\n  loop {\n    clear(foes)\n    yield\n  }\n}\nstart S\n";
    refused(
        src,
        "    clear(foes)",
        "clear(foes): foes is written through clear's parameter, and clear reads Enemy.hp",
    );
}

#[test]
fn a_pool_argument_against_a_foreign_write_is_refused() {
    let src = "var g: u8 = 0\nactor Enemy 8x8 {\n  hp: u8 = 3\n  loop { yield }\n}\npool foes: Enemy[4]\nproc zap(es: pool Enemy) {\n  for o in foes {\n    o.hp = 0\n  }\n  for e in es {\n    g = e.hp\n  }\n}\nscene S {\n  loop {\n    zap(foes)\n    yield\n  }\n}\nstart S\n";
    refused(
        src,
        "    zap(foes)",
        "zap(foes): Enemy.hp is written by zap, and foes is passed beside it",
    );
}

#[test]
fn a_protocol_parameter_reaches_only_the_protocols_and_the_root_fields() {
    // hp is beyond what t: Tagged reaches; tag and pos are within it.
    clean(&program(
        "proc mark(t: Tagged) {\n  for o in foes {\n    o.hp = 0\n  }\n  t.tag = 1\n}\n",
        "mark(f)",
    ));
    let tag = program(
        "proc mark(t: Tagged) {\n  for o in foes {\n    o.tag = 0\n  }\n  t.tag = 1\n}\n",
        "mark(f)",
    );
    refused(
        &tag,
        "      mark(f)",
        "mark(f): Enemy.tag is written by mark, and f is passed beside it",
    );
    let pos = program(
        "proc mark(t: Tagged) {\n  for o in foes {\n    o.pos.x = 0\n  }\n  t.tag = 1\n}\n",
        "mark(f)",
    );
    refused(
        &pos,
        "      mark(f)",
        "mark(f): Enemy.pos is written by mark, and f is passed beside it",
    );
}

#[test]
fn a_foreign_write_through_a_protocol_overlaps_a_conforming_argument() {
    let src = program(
        "proc m(e: Enemy) {\n  for o in Tagged {\n    o.tag = 0\n  }\n  g = e.hp\n}\n",
        "m(f)",
    );
    refused(
        &src,
        "      m(f)",
        "m(f): Tagged.tag is written by m, and f is passed beside it",
    );
}

#[test]
fn self_passed_is_checked_by_its_kind() {
    let src = "var g: u8 = 0\nactor Enemy 8x8 {\n  hp: u8 = 3\n  on press a {\n    hurt(self)\n  }\n}\npool foes: Enemy[4]\nproc hurt(e: Enemy) {\n  for o in foes {\n    o.hp = 0\n  }\n  g = e.hp\n}\n";
    refused(
        src,
        "    hurt(self)",
        "hurt(self): Enemy.hp is written by hurt, and self is passed beside it",
    );
}

#[test]
fn an_actor_argument_to_a_task_is_checked_too() {
    // A task copies a by-value argument at the call, but never an actor
    // (03 ▸ Parameters): the actor is the caller's for the whole call.
    let src = "var g: u8 = 0\nactor Enemy 8x8 {\n  hp: u8 = 3\n  loop { yield }\n}\npool foes: Enemy[4]\ntask t(e: Enemy) {\n  for o in foes {\n    o.hp = 0\n  }\n  wait 1\n}\nactor Boss 8x8 {\n  loop {\n    for f in foes {\n      await t(f)\n    }\n    yield\n  }\n}\n";
    let line = line_of(src, "await t(f)");
    let got = diags(src);
    assert!(
        got.iter().any(|(c, l, m)| c == "D-EXCLUSIVITY"
            && *l == line
            && m.ends_with("Enemy.hp is written by t, and f is passed beside it")),
        "{got:#?}"
    );
}

#[test]
fn the_facts_carry_the_second_set_for_the_backend() {
    let src = program(
        "proc b(x: Enemy) {\n  x.hp = 0\n}\nproc a(e: Enemy) {\n  b(e)\n  for o in foes {\n    b(o)\n    g = o.mp\n  }\n}\n",
        "g = 1",
    );
    let parses = [parse_ok(&src)];
    let checked = ldh_check::check(&parses);
    let facts = &checked.program.effects;
    let field = |f: &str| ldh_check::Target::Field {
        owner: "Enemy".into(),
        field: f.into(),
    };
    let b = facts.callable("b").expect("b's facts");
    assert!(b.foreign_writes().next().is_none(), "{b:?}");
    assert_eq!(
        b.writes_through("x").map(|(t, _)| t).collect::<Vec<_>>(),
        [&field("hp")]
    );
    let a = facts.callable("a").expect("a's facts");
    assert_eq!(
        a.writes_through("e").map(|(t, _)| t).collect::<Vec<_>>(),
        [&field("hp")]
    );
    // Its own write of g first, then b's write through x, bound to o.
    assert_eq!(
        a.foreign_writes().map(|(t, _)| t).collect::<Vec<_>>(),
        [&ldh_check::Target::Global("g".into()), &field("hp")]
    );
    assert!(a.foreign_reads().any(|t| *t == field("mp")), "{a:?}");
    assert!(a.reads_through("e").next().is_none(), "{a:?}");
    // The first set holds every access, as it did.
    assert!(a.writes_target(&field("hp")), "{a:?}");
}

/// A chain of `n` procs, each reading one global, writing its actor's
/// `hp` and passing the actor on to the next: every call is judged
/// against a callee whose second set reaches the rest of the chain.
fn actor_chain(n: usize) -> String {
    let mut s = String::from("var g: u8 = 0\n");
    for i in 0..n {
        s.push_str(&format!("var v{i}: u8 = {}\n", i % 200));
    }
    s.push_str("actor Enemy 8x8 {\n  hp: u8 = 3\n  loop { yield }\n}\npool foes: Enemy[4]\n");
    for i in 0..n {
        let next = if i + 1 < n {
            format!("  p{}(e)\n", i + 1)
        } else {
            String::new()
        };
        s.push_str(&format!(
            "proc p{i}(e: Enemy) {{\n  g = v{i}\n  e.hp = v{i}\n{next}}}\n"
        ));
    }
    s.push_str("scene S {\n  loop {\n    for f in foes {\n      p0(f)\n    }\n    yield\n  }\n}\nstart S\n");
    s
}

fn millis(src: &str) -> u128 {
    let parses = [ldh_syntax::check("t.ldh", src)];
    let start = std::time::Instant::now();
    let _ = ldh_check::check(&parses);
    start.elapsed().as_millis()
}

/// The check at each call walks only the actors' fields of the callee's
/// second set (effects/closed.rs ▸ field_writes), so a chain whose second
/// sets hold only globals costs linear time (leaf `QWKJRw`).
#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_timing_qwkjrw_an_actor_passed_down_a_chain_is_linear() {
    assert!(diags(&actor_chain(20)).is_empty());
    let small = millis(&actor_chain(1000)).max(20);
    let big = millis(&actor_chain(4000));
    eprintln!("actor chain 1000: {small} ms, 4000: {big} ms");
    assert!(big <= small * 8, "1000: {small} ms, 4000: {big} ms");
}
