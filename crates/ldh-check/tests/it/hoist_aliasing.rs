//! The hoist for D-PROC-IN-EXPRESSION against every way two names reach
//! one place: actor references (in locals, parameters, pools, protocols,
//! records, scene fields, fn results), `inout` through a wrapper, and the
//! state that statements and built-ins read and write without naming it
//! (the camera, template holes, actor slots, field defaults, the
//! background, save slots, a `goto`). Each test asserts the behavior the
//! design requires: a fix that would change meaning is withheld.

use ldh_check::{Device, Target};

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
    full(src).iter().map(|d| d.code.name().to_owned()).collect()
}

fn facts(src: &str, f: impl FnOnce(&ldh_check::EffectFacts)) {
    let parses = [parse_ok(src)];
    let checked = ldh_check::check(&parses);
    f(&checked.program.effects);
}

/// The hoist diagnostic whose message starts with `call`.
#[track_caller]
fn hoist(src: &str, call: &str) -> ldh_diag::Diagnostic {
    full(src)
        .into_iter()
        .filter(|d| d.code.name() == "D-PROC-IN-EXPRESSION")
        .find(|d| d.message.starts_with(call))
        .unwrap_or_else(|| panic!("no hoist of {call}: {:?}", codes(src)))
}

#[track_caller]
fn withheld(src: &str, call: &str) {
    let d = hoist(src, call);
    assert!(d.fixes.is_empty(), "a fix that changes meaning: {d:?}");
}

#[track_caller]
fn offered(src: &str, call: &str) {
    let d = hoist(src, call);
    assert!(!d.fixes.is_empty(), "fix withheld: {}", d.message);
}

const K: &str = "actor K 8x8 {\n  hp: u8 = 0\n}\npool ks: K[2]\nvar g: u8 = 0\n";

/// A scene that reads `k.hp` and then calls `call` in one statement.
fn reads_hp_then(call: &str) -> String {
    format!(
        "scene S {{\n  let k = spawn K() in ks else {{ goto S }}\n  let y = k.hp + {call}\n  k.hp = y\n  wait 1\n}}\n"
    )
}

// ---- actor references ---------------------------------------------------------

#[test]
fn actor_ref_passed_through_two_calls() {
    let src = format!(
        "{K}proc hurt(b: K) {{\n  b.hp -= 1\n}}\nproc via(b: K) -> u8 {{\n  hurt(b)\n  return 1\n}}\n{}",
        reads_hp_then("via(k)")
    );
    withheld(&src, "via(k)");
}

#[test]
fn actor_ref_in_a_pool_element() {
    let src = format!(
        "{K}proc zap() -> u8 {{\n  ks[0].hp = 0\n  return 1\n}}\n{}",
        reads_hp_then("zap()")
    );
    withheld(&src, "zap()");
}

#[test]
fn actor_ref_returned_from_a_fn() {
    let src = format!(
        "{K}fn pick(k: K) -> K {{\n  return k\n}}\nproc hit(k: K) -> u8 {{\n  let j = pick(k)\n  j.hp = 0\n  return 1\n}}\n{}",
        reads_hp_then("hit(k)")
    );
    withheld(&src, "hit(k)");
}

#[test]
fn actor_ref_through_a_protocol_loop() {
    let src = format!(
        "protocol Hurt {{ hp: u8 }}\nactor K: Hurt 8x8 {{\n  hp: u8 = 0\n}}\npool ks: K[2]\nproc all_hit() -> u8 {{\n  for p in Hurt {{\n    p.hp = 0\n  }}\n  return 1\n}}\n{}",
        reads_hp_then("all_hit()")
    );
    withheld(&src, "all_hit()");
}

#[test]
fn inout_record_holding_an_actor_ref() {
    // poke writes K.hp through the reference in its inout record, and the
    // record itself: a read of K.hp blocks it, a scene field does not.
    let scene = |first: &str| {
        format!(
            "{K}record Link {{ a: K }}\nproc poke(inout l: Link) -> u8 {{\n  l.a.hp = 7\n  return 1\n}}\nscene S {{\n  n: u8 = 0\n  let k = spawn K() in ks else {{ goto S }}\n  var lk = Link(a: k)\n  let y = {first} + poke(&lk)\n  k.hp = y\n  wait 1\n}}\n"
        )
    };
    withheld(&scene("k.hp"), "poke(&lk)");
    withheld(&scene("lk.a.hp"), "poke(&lk)");
    offered(&scene("n"), "poke(&lk)");
}

#[test]
fn actor_ref_held_in_a_scene_field() {
    let src = format!(
        "{K}scene T {{\n  boss: K? = none\n  wait 1\n}}\nproc zap() -> u8 {{\n  if let j = T.boss {{\n    j.hp = 0\n  }}\n  return 1\n}}\n{}",
        reads_hp_then("zap()")
    );
    withheld(&src, "zap()");
}

#[test]
fn inout_write_through_a_wrapper_proc() {
    // a() writes g through inc's inout parameter: the facts of a must say
    // so, or the hoist moves a() ahead of the read of g.
    let src = "var g: u8 = 0\nproc inc(inout v: u8) {\n  v += 1\n}\nproc a() -> u8 {\n  inc(&g)\n  return 1\n}\nproc q() {\n  let y = g + a()\n  g = y\n}\n";
    withheld(src, "a()");
    facts(src, |f| {
        let a = f.callable("a").unwrap();
        assert!(a.writes_target(&Target::Global("g".into())), "{a:?}");
    });
}

#[test]
fn write_through_an_actor_ref_does_not_block_a_scene_field_read() {
    let src = format!(
        "{K}proc damage(e: K) -> u8 {{\n  e.hp -= 1\n  return 1\n}}\nscene S {{\n  n: u8 = 0\n  let k = spawn K() in ks else {{ goto S }}\n  let y = n + damage(k)\n  n = y\n  wait 1\n}}\n"
    );
    offered(&src, "damage(k)");
}

// ---- state no name spells -----------------------------------------------------

#[test]
fn camera_written_by_a_proc_after_a_read() {
    let src = "proc pan() -> u8 {\n  camera.x = 5\n  return 1\n}\nscene S {\n  let y = camera.x + pan()\n  wait 1\n}\n";
    withheld(src, "pan()");
}

#[test]
fn template_hole_reads_what_the_proc_writes() {
    let src = "var g: u8 = 0\nfn f(t: text, x: u8) -> u8 {\n  return x\n}\nproc bump() -> u8 {\n  g += 1\n  return 1\n}\nproc q() {\n  let y = f(\"hp {g}\", bump())\n  g = y\n}\n";
    withheld(src, "bump()");
}

#[test]
fn pool_iteration_before_a_spawn() {
    let src = format!(
        "{K}fn count() -> u8 {{\n  var n: u8 = 0\n  for k in ks {{\n    n += 1\n  }}\n  return n\n}}\nproc add() -> u8 {{\n  spawn K() in ks\n  return 1\n}}\nproc q() {{\n  let y = count() + add()\n  g = y\n}}\n"
    );
    withheld(&src, "add()");
}

#[test]
fn spawn_reads_the_globals_of_its_field_defaults() {
    let src = "var level: u8 = 1\nvar g: u8 = 0\nactor K 8x8 {\n  hp: u8 = level\n}\npool ks: K[2]\nproc make() -> u8 {\n  spawn K() in ks\n  return 1\n}\nproc up() -> u8 {\n  level += 1\n  return 1\n}\nproc q() {\n  let y = make() + up()\n  g = y\n}\n";
    withheld(src, "up()");
}

#[test]
fn tile_at_reads_what_settile_writes() {
    let src = "var g: u8 = 0\nproc put() -> u8 {\n  settile(1, 1, 0)\n  return 1\n}\nproc q() {\n  let y = tile_at(1, 1) + put()\n  g = y\n}\n";
    withheld(src, "put()");
}

#[test]
fn a_goto_in_a_callee_is_a_barrier() {
    // bail() stops the trail: moved ahead of rand, it stops rand drawing.
    let src = "var g: u8 = 0\nproc bail() -> u8 {\n  goto S\n}\nscene S {\n  let y = rand(0, 3) + bail()\n  g = y\n  wait 1\n}\n";
    withheld(src, "bail()");
}

#[test]
fn an_emit_in_a_callee_is_a_barrier() {
    // An emit enters the event's handlers at the statement (04 ▸ 5), and
    // they write what they like: here g, read before ping() runs.
    let src = "var g: u8 = 0\nactor A 8x8 {\n  on ping {\n    g = 9\n  }\n}\nproc ping_all() -> u8 {\n  emit ping\n  return 1\n}\nproc q() {\n  let y = g + ping_all()\n  g = y\n}\n";
    withheld(src, "ping_all()");
}

#[test]
fn restore_writes_the_saved_globals() {
    let src = "var gold: u8 = 0 saved\nproc load() -> u8 {\n  let ok = restore(0)\n  return 1\n}\nproc q() {\n  let y = gold + load()\n  gold = y\n}\n";
    withheld(src, "load()");
}

// ---- the facts ----------------------------------------------------------------

#[test]
fn a_field_has_one_spelling_bare_through_self_and_by_name() {
    let src = "actor B 8x8 {\n  hp: u8 = 3\n  on press a {\n    hp = 1\n  }\n  on press b {\n    self.hp = 2\n  }\n}\n";
    let want = Target::Field {
        owner: "B".into(),
        field: "hp".into(),
    };
    facts(src, |f| {
        for h in f.handlers("B") {
            assert!(h.writes_target(&want), "{h:?}");
        }
    });
}

#[test]
fn a_camera_write_is_in_the_facts() {
    let src = "proc pan() {\n  camera.x = 5\n}\n";
    facts(src, |f| {
        let p = f.callable("pan").unwrap();
        assert!(p.writes_target(&Target::Device(Device::Camera)), "{p:?}");
    });
}

#[test]
fn a_write_through_an_actor_ref_names_the_kind_field() {
    let src = format!("{K}proc hurt(b: K) {{\n  b.hp -= 1\n}}\n");
    let want = Target::Field {
        owner: "K".into(),
        field: "hp".into(),
    };
    facts(&src, |f| {
        let p = f.callable("hurt").unwrap();
        assert!(p.writes_target(&want), "{p:?}");
        assert!(p.reads().any(|t| t == &want), "{p:?}");
        assert!(p.complete, "{p:?}");
    });
}

#[test]
fn a_fn_writing_through_an_actor_ref_is_impure() {
    // 03 ▸ Callables: a fn may not write non-locals, and an actor's field
    // is not the fn's.
    let src = format!("{K}fn f(b: K) -> u8 {{\n  b.hp = 1\n  return 1\n}}\n");
    assert!(
        codes(&src).contains(&"D-FN-IMPURE".to_owned()),
        "{:?}",
        codes(&src)
    );
}

// ---- conditional evaluation -----------------------------------------------------

const P: &str = "var g: u8 = 0\nvar h: u8 = 0\nproc p() -> u8 {\n  g += 1\n  return g\n}\nproc pb() -> u8 {\n  h += 1\n  return h\n}\n";

#[test]
fn an_if_expression_condition_always_runs_and_its_branches_do_not() {
    let src = format!(
        "{P}proc q() {{\n  let y = if 1 + p() > 2 {{ 1 + pb() }} else {{ 0 }}\n  g = y\n}}\n"
    );
    offered(&src, "p()");
    withheld(&src, "pb()");
}

#[test]
fn the_left_operand_of_or_always_runs_and_the_right_does_not() {
    let src = format!("{P}proc q() {{\n  if 1 + p() > 2 || 1 + pb() > 2 {{\n    g = 0\n  }}\n}}\n");
    offered(&src, "p()");
    withheld(&src, "pb()");
}

#[test]
fn a_wait_count_runs_once_and_a_wait_until_condition_repeats() {
    let src = format!("{P}scene S {{\n  wait 1 + p()\n  wait until 1 + pb() > 2\n}}\n");
    offered(&src, "p()");
    withheld(&src, "pb()");
}
