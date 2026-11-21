//! The effect facts (writes, reads, waits) and the rules that read them:
//! each rule's code at its position, and a near miss that gives nothing.

use ldh_check::{Device, Target, Waits};

fn diags(src: &str) -> Vec<(String, u32, u32)> {
    full(src)
        .iter()
        .map(|d| (d.code.name().to_owned(), d.primary.line, d.primary.col))
        .collect()
}

fn full(src: &str) -> Vec<ldh_diag::Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

#[track_caller]
fn expect(src: &str, code: &str, line: u32, col: u32) {
    let got = diags(src);
    assert!(
        got.iter()
            .any(|(c, l, k)| c == code && *l == line && *k == col),
        "want {code} at {line}:{col}, got {got:?}"
    );
}

#[track_caller]
fn lacks(src: &str, code: &str) {
    let got = diags(src);
    assert!(
        !got.iter().any(|(c, _, _)| c == code),
        "want no {code}, got {got:?}"
    );
}

/// Checks `src` and hands its effect facts to `f`.
fn facts(src: &str, f: impl FnOnce(&ldh_check::EffectFacts)) {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let parses = [parse];
    let checked = ldh_check::check(&parses);
    f(&checked.program.effects);
}

// ---- facts -----------------------------------------------------------------

#[test]
fn waits_is_three_valued_and_transitive() {
    let src = "task a() { wait 3 }\ntask b() { wait press a }\ntask c() { await a() }\nproc d() { }\ntask e() { yield\n  await b() }\n";
    facts(src, |f| {
        assert_eq!(f.callable("a").unwrap().waits, Waits::Timed);
        assert_eq!(f.callable("b").unwrap().waits, Waits::Untimed);
        assert_eq!(f.callable("c").unwrap().waits, Waits::Timed);
        assert_eq!(f.callable("d").unwrap().waits, Waits::Never);
        assert_eq!(f.callable("e").unwrap().waits, Waits::Untimed);
    });
}

#[test]
fn a_handler_that_never_waits_has_no_waits_and_every_n_is_timed() {
    let src = "actor A 8x8 {\n  on press a { pos.x += 1 }\n  on press b { wait until pos.x > 3 }\n  every 4 { pos.y += 1 }\n  wait 2\n}\n";
    facts(src, |f| {
        let hs: Vec<Waits> = f.handlers("A").iter().map(|e| e.waits).collect();
        assert_eq!(hs, vec![Waits::Never, Waits::Untimed, Waits::Timed]);
        assert_eq!(f.script("A").unwrap().waits, Waits::Timed);
    });
}

#[test]
fn writes_and_reads_name_globals_fields_and_devices() {
    let src = "var hp: u8 = 1\nvar lives: u8 = 3\nsfx ding\nscene Play {\n  hits: u8 = 0\n  wait 1\n}\nproc hurt() {\n  hp -= lives\n  Play.hits += 1\n  play ding\n}\nproc outer() { hurt() }\n";
    facts(src, |f| {
        let hurt = f.callable("hurt").unwrap();
        assert!(hurt.writes_target(&Target::Global("hp".into())));
        assert!(hurt.writes_target(&Target::Field {
            owner: "Play".into(),
            field: "hits".into()
        }));
        assert!(hurt.writes_target(&Target::Device(Device::Sound)));
        assert!(hurt.reads().any(|t| t == &Target::Global("lives".into())));
        assert!(!hurt.writes_target(&Target::Global("lives".into())));
        let outer = f.callable("outer").unwrap();
        assert!(outer.writes_target(&Target::Global("hp".into())));
        assert!(outer.complete);
    });
}

#[test]
fn a_std_callee_makes_the_facts_incomplete() {
    // A module ldh-std does not embed: its callees' facts are unknown.
    let src = "use std.topdown\ntask t() { topdown.step(1) }\n";
    facts(src, |f| assert!(!f.callable("t").unwrap().complete));
}

// ---- callable kinds ----------------------------------------------------------

#[test]
fn a_task_that_never_waits_is_reported_with_its_fix() {
    let src = "var n: u8 = 0\ntask add() {\n  n += 1\n}\nscene S {\n  await add()\n  wait 1\n}\n";
    expect(src, "D-TASK-NEVER-WAITS", 2, 1);
    let d = full(src)
        .into_iter()
        .find(|d| d.code.name() == "D-TASK-NEVER-WAITS")
        .unwrap();
    let edits: Vec<(&str, &str)> = d
        .fixes
        .iter()
        .map(|e| (e.old.as_str(), e.replacement.as_str()))
        .collect();
    assert_eq!(edits, vec![("task", "proc"), ("await ", "")]);
    lacks("task w() { wait 1 }\n", "D-TASK-NEVER-WAITS");
    lacks(
        "use std.topdown\ntask w() { topdown.walk(1) }\n",
        "D-TASK-NEVER-WAITS",
    );
}

#[test]
fn a_proc_that_waits_is_reported_at_the_wait() {
    expect("proc p() {\n  wait 3\n}\n", "D-PROC-WAITS", 2, 3);
    expect(
        "task t() { wait 1 }\nproc p() {\n  await t()\n}\n",
        "D-PROC-WAITS",
        3,
        3,
    );
    lacks("proc p() { }\nproc q() { p() }\n", "D-PROC-WAITS");
}

/// A `fn` is evaluated for its value within one tick, so it cannot wait
/// either: `ldh check` accepted one that did, and `ldh run` then stopped as
/// Unsupported (leaf fQNYYl).
#[test]
fn a_fn_that_waits_is_reported_at_the_wait() {
    expect(
        "fn f() -> u8 {\n  wait 1\n  return 1\n}\n",
        "D-PROC-WAITS",
        2,
        3,
    );
    // A wait in a nested block is the fn's too.
    expect(
        "fn f() -> u8 {\n  if true {\n    yield\n  }\n  return 1\n}\n",
        "D-PROC-WAITS",
        3,
        5,
    );
    // A `cut` waits, as it does in a proc.
    expect(
        "scene T {\n  loop { yield }\n}\nfn f() {\n  cut {\n  }\n}\n",
        "D-PROC-WAITS",
        5,
        3,
    );
    lacks("fn f() -> u8 {\n  return 1\n}\n", "D-PROC-WAITS");
}

/// A call costs no tick, so a callee that waits waits in the `fn`'s frame:
/// the fn waits at its first such call, a bare one included.
#[test]
fn a_fn_that_waits_through_a_call_is_reported_at_the_call() {
    expect(
        "proc p() {\n  wait 1\n}\nfn f() -> u8 {\n  p()\n  return 1\n}\n",
        "D-PROC-WAITS",
        5,
        3,
    );
    // A fn calling a fn that waits: both are refused, each at its own wait.
    let chain = "fn a() -> u8 {\n  wait 1\n  return 1\n}\nfn b() -> u8 {\n  return a()\n}\n";
    expect(chain, "D-PROC-WAITS", 2, 3);
    expect(chain, "D-PROC-WAITS", 6, 10);
    // A call inside an expression counts too.
    expect(
        "proc p() -> u8 {\n  wait 1\n  return 1\n}\nfn f() -> u8 {\n  let v = p()\n  return v\n}\n",
        "D-PROC-WAITS",
        6,
        11,
    );
    // A call of a proc that never waits is fine.
    lacks(
        "proc p() { }\nfn f() -> u8 {\n  p()\n  return 1\n}\n",
        "D-PROC-WAITS",
    );
}

/// A callee whose facts are incomplete is not judged on its upper bound
/// (`Timed`, facts.rs's contract), so one fault is reported once: `g`
/// below is refused at its own wait, and `f`, which runs out of facts to
/// tell whether `g` waits, is not refused again. A cycle is the other way
/// facts come out incomplete, and D-RECURSION owns that (rv111_fixes.rs,
/// rv28_probes.rs).
#[test]
fn a_fn_calling_a_callee_with_incomplete_facts_is_not_refused() {
    let src =
        "fn g() -> u8 {\n  wait 1\n  nosuch()\n  return 1\n}\nfn f() -> u8 {\n  return g()\n}\n";
    let waits: Vec<_> = full(src)
        .into_iter()
        .filter(|d| d.code.name() == "D-PROC-WAITS")
        .collect();
    assert_eq!(waits.len(), 1, "{waits:#?}");
    assert!(
        waits[0].message.starts_with("fn g waits at :2"),
        "{}",
        waits[0].message
    );
}

/// A `fn` that leaves its body is already refused, as a write beyond it:
/// a `goto` writes the scene and a `kill` the actor slots (D-FN-IMPURE), so
/// the family the interpreter names needs nothing new. A `return` is the
/// fn's own.
#[test]
fn a_fn_that_leaves_its_body_is_impure_not_proc_waits() {
    expect(
        "scene T { loop { yield } }\nfn f() -> u8 {\n  goto T\n  return 1\n}\n",
        "D-FN-IMPURE",
        3,
        3,
    );
    expect(
        "actor A 8x8 {\n  loop { yield }\n}\nfn f() -> u8 {\n  kill\n  return 1\n}\n",
        "D-FN-IMPURE",
        5,
        3,
    );
    lacks(
        "scene T { loop { yield } }\nfn f() -> u8 {\n  goto T\n  return 1\n}\n",
        "D-PROC-WAITS",
    );
}

/// The effect pass judges the `fn`'s wait, and the elaborator agrees: it
/// reports no defect and hands no runnable tree on, since the checker
/// refused the program (it judges no effect, as D-DEFAULT-NEEDS-TRAIL's row
/// says). Before leaf fQNYYl the checker accepted this and the interpreter
/// stopped at `f()`.
#[test]
fn a_waiting_fn_is_refused_and_the_elaborator_agrees() {
    let src = "fn f() -> u8 {\n  wait 1\n  return 1\n}\nscene S {\n  loop {\n    let v = f()\n    yield\n  }\n}\nstart S\n";
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = [parse];
    let checked = ldh_check::check(&files);
    let errors: Vec<String> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code.name().to_owned())
        .collect();
    assert_eq!(errors, ["D-PROC-WAITS"]);
    assert!(
        checked.runnable().is_none(),
        "a refused program is runnable"
    );
    let elab = ldh_check::core_lang::debug::elaborated(&files);
    assert!(elab.defects.is_empty(), "{:?}", elab.defects);
    assert!(elab.diags.is_empty(), "{:?}", elab.diags);
}

#[test]
fn a_fn_that_writes_is_impure_and_fixable_when_every_call_is_whole() {
    let src =
        "var hp: u8 = 1\nfn f() -> u8 {\n  hp = 2\n  return hp\n}\nproc g() {\n  let a = f()\n}\n";
    expect(src, "D-FN-IMPURE", 3, 3);
    let d = full(src)
        .into_iter()
        .find(|d| d.code.name() == "D-FN-IMPURE")
        .unwrap();
    assert_eq!(d.fixes.len(), 1);
    assert_eq!(d.fixes[0].replacement, "proc");
}

#[test]
fn a_fn_called_inside_an_expression_is_not_fixable() {
    let src = "var hp: u8 = 1\nfn f() -> u8 {\n  hp = 2\n  return hp\n}\nproc g() {\n  let a = f() + 1\n}\n";
    let d = full(src)
        .into_iter()
        .find(|d| d.code.name() == "D-FN-IMPURE")
        .unwrap();
    assert!(d.fixes.is_empty());
    assert!(
        d.message
            .ends_with("; not fixable: f() is called inside an expression at :7"),
        "{}",
        d.message
    );
}

#[test]
fn a_fn_that_calls_a_proc_or_plays_is_impure() {
    expect(
        "proc p() { }\nfn f() -> u8 {\n  p()\n  return 1\n}\n",
        "D-FN-IMPURE",
        3,
        3,
    );
    expect(
        "sfx ding\nfn f() -> u8 {\n  play ding\n  return 1\n}\n",
        "D-FN-IMPURE",
        3,
        3,
    );
    lacks(
        "fn f(a: u8) -> u8 {\n  let b = a + 1\n  return b\n}\n",
        "D-FN-IMPURE",
    );
}

#[test]
fn a_task_called_bare_and_a_proc_awaited_are_reported() {
    let task = "task t() { wait 1 }\nscene S {\n  t()\n  wait 1\n}\n";
    expect(task, "D-TASK-WITHOUT-AWAIT", 3, 3);
    let proc_ = "proc p() { }\nscene S {\n  await p()\n  wait 1\n}\n";
    expect(proc_, "D-AWAIT-NOT-TASK", 3, 3);
    lacks(
        "task t() { wait 1 }\nscene S {\n  await t()\n}\n",
        "D-TASK-WITHOUT-AWAIT",
    );
}

#[test]
fn a_proc_call_inside_an_expression_is_reported() {
    let src = "var n: u8 = 0\nproc p() -> u8 {\n  n += 1\n  return n\n}\nproc q() {\n  if p() == 0 { n = 1 }\n}\n";
    expect(src, "D-PROC-IN-EXPRESSION", 7, 6);
    lacks(
        "var n: u8 = 0\nproc p() -> u8 {\n  n += 1\n  return n\n}\nproc q() {\n  let a = p()\n}\n",
        "D-PROC-IN-EXPRESSION",
    );
}

#[test]
fn recursion_is_reported() {
    expect(
        "proc a() {\n  b()\n}\nproc b() {\n  a()\n}\n",
        "D-RECURSION",
        1,
        6,
    );
    lacks("proc a() { b() }\nproc b() { }\n", "D-RECURSION");
}

// ---- references across waits -----------------------------------------------

#[test]
fn a_killable_reference_held_across_a_wait_is_reported_at_its_use() {
    let src = "actor B 8x8 {\n  on press a { kill }\n}\npool bs: B[2]\nscene S {\n  let b = spawn B() in bs else { goto S }\n  wait 3\n  b.pos.x = 1\n}\n";
    expect(src, "D-REF-ACROSS-WAIT", 8, 3);
    // Never killed: legal.
    lacks(
        "actor B 8x8 { wait 1 }\npool bs: B[2]\nscene S {\n  let b = spawn B() in bs else { goto S }\n  wait 3\n  b.pos.x = 1\n}\n",
        "D-REF-ACROSS-WAIT",
    );
    // Optional: legal (narrowed later).
    lacks(
        "actor B 8x8 {\n  on press a { kill }\n}\npool bs: B[2]\nscene S {\n  let b = spawn B() in bs\n  wait 3\n}\n",
        "D-REF-ACROSS-WAIT",
    );
}

// ---- awaited calls are calls -----------------------------------------------

#[test]
fn an_awaited_call_resolves_its_callee_and_checks_exclusivity() {
    // A misspelled task, as a statement and as a value.
    expect(
        "task walk() { wait 1 }\nscene S {\n  await wakl()\n}\n",
        "D-UNKNOWN-NAME",
        3,
        9,
    );
    expect(
        "task walk() -> u8 {\n  wait 1\n  return 1\n}\nscene S {\n  let n = await wakl()\n}\n",
        "D-UNKNOWN-NAME",
        6,
        17,
    );
    lacks(
        "task walk() { wait 1 }\nscene S {\n  await walk()\n}\n",
        "D-UNKNOWN-NAME",
    );
    // The callee writes its actor argument, passed beside its own field: a
    // task copies the field at the call (rulings ▸ Thirty-third round 3), so
    // the call is clean; the same call to a proc is refused.
    lacks(
        "record Body { vy: fx = 0 }\ntask hop(h: Hero, b: Body) {\n  h.pos.y = 1\n  wait 1\n}\nactor Hero 8x8 {\n  body: Body = Body()\n  on press a {\n    await hop(self, self.body)\n  }\n}\n",
        "D-EXCLUSIVITY",
    );
    expect(
        "record Body { vy: fx = 0 }\nproc hop(h: Hero, b: Body) {\n  h.pos.y = 1\n}\nactor Hero 8x8 {\n  body: Body = Body()\n  on press a {\n    hop(self, self.body)\n  }\n}\n",
        "D-EXCLUSIVITY",
        8,
        5,
    );
}

#[test]
fn an_awaited_callee_is_resolved() {
    let src = "task walk() { wait 1 }\nscene S {\n  await walk()\n}\n";
    let parses = [ldh_syntax::check("t.ldh", src)];
    let checked = ldh_check::check(&parses);
    let at = src.find("walk()\n").unwrap();
    let got: Vec<_> = checked
        .program
        .resolutions
        .iter()
        .filter(|(k, _)| k.start == at)
        .map(|(_, r)| r.clone())
        .collect();
    assert_eq!(got, vec![ldh_check::Resolution::Item(ldh_check::Def::Task)]);
}
