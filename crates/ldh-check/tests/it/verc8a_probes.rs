//! Verifier probes for c8a7d07 (one spelling per place in the effect
//! facts). Each test asserts the behavior the design requires; a failing
//! test is a finding.

use ldh_check::Target;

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

#[track_caller]
fn hoist(src: &str, call: &str) -> ldh_diag::Diagnostic {
    full(src)
        .into_iter()
        .filter(|d| d.code.name() == "D-PROC-IN-EXPRESSION")
        .find(|d| d.message.starts_with(call))
        .unwrap_or_else(|| panic!("no hoist of {call}: {:?}", codes(src)))
}

fn apply(src: &str, ds: &[ldh_diag::Diagnostic]) -> String {
    let mut edits: Vec<_> = ds
        .iter()
        .flat_map(|d| d.fixes.iter())
        .map(|e| (e.span.start, e.span.end, e.replacement.clone()))
        .collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    let mut out = src.to_owned();
    for (s, e, r) in edits {
        out.replace_range(s..e, &r);
    }
    out
}

/// The program is accepted apart from its D-PROC-IN-EXPRESSION calls.
#[track_caller]
fn only_hoists(src: &str) {
    // A local hiding a parameter is D-SHADOWS-LOCAL since rulings ▸
    // Forty-first round 2; the hoist under it must still be withheld.
    let got = codes(src);
    assert!(
        got.iter()
            .all(|c| c == "D-PROC-IN-EXPRESSION" || c == "D-SHADOWS-LOCAL"),
        "the program must be accepted apart from the hoist: {got:?}"
    );
}

#[track_caller]
fn withheld(src: &str, call: &str) {
    only_hoists(src);
    let d = hoist(src, call);
    assert!(
        d.fixes.is_empty(),
        "a fix that changes meaning:\n{}",
        apply(src, std::slice::from_ref(&d))
    );
}

#[track_caller]
fn offered(src: &str, call: &str) {
    let d = hoist(src, call);
    assert!(!d.fixes.is_empty(), "fix withheld: {}", d.message);
}

const K: &str = "actor K 8x8 {\n  hp: u8 = 0\n}\npool ks: K[2]\nvar g: u8 = 0\n";

// ---- a predicate of any/all runs once per actor, or not at all -------------

#[test]
fn rand_in_an_all_predicate_is_not_hoisted() {
    // all(ks, …) evaluates its predicate once per live actor (none when
    // the pool is empty, fewer when one fails). Hoisting rand draws once.
    let src =
        format!("{K}scene S {{\n  if all(ks, rand(0, 1) == 0) {{\n    g = 1\n  }}\n  wait 1\n}}\n");
    assert!(parse_ok(&src).errors().is_empty());
    withheld(&src, "rand(0, 1)");
}

#[test]
fn proc_in_an_any_predicate_is_not_hoisted() {
    let src = format!(
        "{K}proc bump() -> u8 {{\n  g += 1\n  return g\n}}\nscene S {{\n  if any(ks, bump() > 3) {{\n    g = 0\n  }}\n  wait 1\n}}\n"
    );
    withheld(&src, "bump()");
}

// ---- template holes and a local that shadows a parameter -------------------

#[test]
fn hole_through_a_local_shadowing_a_parameter() {
    // `k` is a u8 parameter, shadowed by a local holding a K. The hole
    // reads K.hp through the local; hurt(j) writes K.hp. holes.rs resolves
    // the head as the parameter, so the hole reads nothing of K.
    let src = format!(
        "{K}fn f(t: text, x: u8) -> u8 {{\n  return x\n}}\nproc hurt(b: K) -> u8 {{\n  b.hp -= 1\n  return 1\n}}\nproc q(k: u8, j: K) {{\n  let k = j\n  let y = f(\"hp {{k.hp}}\", hurt(j))\n  g = y\n}}\n"
    );
    let got = codes(&src);
    assert!(
        !got.iter()
            .any(|c| c.starts_with("D-") && c != "D-PROC-IN-EXPRESSION" && c != "D-SHADOWS-LOCAL"),
        "the program must be accepted apart from the hoist: {got:?}"
    );
    withheld(&src, "hurt(j)");
}

// ---- D-FN-IMPURE --------------------------------------------------------------

#[test]
fn fn_writing_through_a_match_binder_is_impure() {
    // A union payload bound in a match arm is an actor reference; the
    // checker types the binder (patterns.rs), the effect scope does not.
    let src = format!(
        "{K}union Aim {{ Foe(t: K), Nobody }}\nfn f(a: Aim) -> u8 {{\n  match a {{\n    .Foe(e) => {{\n      e.hp = 0\n    }}\n    .Nobody => {{\n    }}\n  }}\n  return 1\n}}\n"
    );
    let got = codes(&src);
    assert!(got.contains(&"D-FN-IMPURE".to_owned()), "{got:?}");
}

#[test]
fn fn_writing_through_a_shadowed_local_is_impure() {
    // Two bindings of `j` with different types make the scope's type
    // Unknown, so the write is dropped to "incomplete" and the fn passes.
    let src = format!(
        "{K}fn f(k: K) -> u8 {{\n  if true {{\n    let j: u8 = 1\n  }}\n  let j = k\n  j.hp = 5\n  return 1\n}}\n"
    );
    let got = codes(&src);
    assert!(got.contains(&"D-FN-IMPURE".to_owned()), "{got:?}");
}

#[test]
fn fn_pushing_onto_a_global_ring_is_impure() {
    // A ring method writes the ring; the facts record only "incomplete".
    let src = "var hist: ring<u8, 4>\nfn f(x: u8) -> u8 {\n  hist.push(x)\n  return x\n}\n";
    let got = codes(src);
    assert!(got.contains(&"D-FN-IMPURE".to_owned()), "{got:?}");
}

#[test]
fn fn_reading_through_an_actor_ref_is_pure() {
    let src = format!("{K}fn f(b: K) -> u8 {{\n  return b.hp + 1\n}}\n");
    let got = codes(&src);
    assert!(!got.contains(&"D-FN-IMPURE".to_owned()), "{got:?}");
}

// ---- D-TASK-NEVER-WAITS and "incomplete" ---------------------------------------

#[test]
fn task_that_never_waits_is_reported_though_it_reads_it() {
    // `waits` is an upper bound even when the facts are incomplete
    // (facts.rs ▸ the contract); a read the checker cannot place (`it`)
    // cannot add a wait, so it must not silence D-TASK-NEVER-WAITS.
    let src = format!(
        "{K}task t() {{\n  if any(ks, it.hp == 0) {{\n    g = 1\n  }}\n}}\nscene S {{\n  await t()\n  wait 1\n}}\n"
    );
    let got = codes(&src);
    assert!(got.contains(&"D-TASK-NEVER-WAITS".to_owned()), "{got:?}");
}

#[test]
fn task_that_never_waits_is_reported_though_it_reads_a_shadowed_local_field() {
    let src = format!(
        "{K}task t(k: K) {{\n  if true {{\n    let j: u8 = 1\n  }}\n  let j = k\n  g = j.hp\n}}\nscene S {{\n  let k = spawn K() in ks else {{ goto S }}\n  await t(k)\n  wait 1\n}}\n"
    );
    let got = codes(&src);
    assert!(got.contains(&"D-TASK-NEVER-WAITS".to_owned()), "{got:?}");
}

#[test]
fn the_it_task_waits_never_but_is_incomplete() {
    // The cause of the silence above: the facts say Never (an upper
    // bound) and incomplete, and never_waits demands complete.
    let src = format!("{K}task t() {{\n  if any(ks, it.hp == 0) {{\n    g = 1\n  }}\n}}\n");
    facts(&src, |f| {
        let t = f.callable("t").unwrap();
        assert_eq!(t.waits, ldh_check::Waits::Never, "{t:?}");
        assert!(t.complete, "incomplete only through `it`: {t:?}");
    });
}

#[test]
fn a_local_bound_from_a_rom_row_keeps_the_facts_complete() {
    // blocks.ldh ▸ cell_of: a table row bound to a local and read by field.
    // ROM data holds no reference (storage.rs ▸ in_rom), through a local
    // or not.
    let src = "record Shape { x0: u8, y0: u8 }\ntable shapes: Shape (x0, y0) {\n  0 1\n  2 0\n}\nfn cell_x(i: u8) -> u8 {\n  let s = shapes[i]\n  return s.x0\n}\n";
    facts(src, |f| {
        let c = f.callable("cell_x").unwrap();
        assert!(c.complete, "{c:?}");
    });
}

// ---- reads the facts miss -----------------------------------------------------

#[test]
fn a_when_trigger_condition_is_read_by_its_handler() {
    let src = "var g: u8 = 0\nactor A 8x8 {\n  when g > 3 {\n    g = 0\n  }\n}\n";
    facts(src, |f| {
        let hs = f.handlers("A");
        assert_eq!(hs.len(), 1);
        let h = hs[0];
        assert!(
            h.reads().any(|t| t == &Target::Global("g".into())) || !h.complete,
            "{h:?}"
        );
    });
}

#[test]
fn a_proc_call_in_a_when_trigger_is_reported() {
    let src = "var g: u8 = 0\nproc p() -> u8 {\n  g += 1\n  return g\n}\nactor A 8x8 {\n  when 1 + p() > 3 {\n    g = 0\n  }\n}\n";
    let got = codes(src);
    assert!(got.contains(&"D-PROC-IN-EXPRESSION".to_owned()), "{got:?}");
}

// ---- tests that may pass for the wrong reason ------------------------------------

#[test]
fn spawn_facts_name_the_default_reads_and_stay_complete() {
    // hoist_aliasing::spawn_reads_the_globals_of_its_field_defaults asserts
    // only that the hoist is withheld; it is right for its reason only if
    // make()'s facts read `level` and are complete.
    let src = "var level: u8 = 1\nvar g: u8 = 0\nactor K 8x8 {\n  hp: u8 = level\n}\npool ks: K[2]\nproc make() -> u8 {\n  spawn K() in ks\n  return 1\n}\n";
    facts(src, |f| {
        let m = f.callable("make").unwrap();
        assert!(
            m.reads().any(|t| t == &Target::Global("level".into())),
            "{m:?}"
        );
        assert!(m.complete, "{m:?}");
    });
}

#[test]
fn protocol_loop_facts_name_the_protocol_field() {
    // hoist_aliasing::actor_ref_through_a_protocol_loop: right for its
    // reason only if all_hit writes Hurt.hp, not merely if it is incomplete.
    let src = "protocol Hurt { hp: u8 }\nactor K: Hurt 8x8 {\n  hp: u8 = 0\n}\npool ks: K[2]\nproc all_hit() -> u8 {\n  for p in Hurt {\n    p.hp = 0\n  }\n  return 1\n}\n";
    facts(src, |f| {
        let a = f.callable("all_hit").unwrap();
        let want = Target::ProtocolField {
            protocol: "Hurt".into(),
            field: "hp".into(),
        };
        assert!(a.writes_target(&want), "{a:?}");
        assert!(a.complete, "{a:?}");
    });
}

#[test]
fn pool_loop_facts_name_the_kind_field() {
    // verify2_probes::pool_loop_write_is_in_the_facts_or_they_are_incomplete
    // accepts "incomplete"; the facts can name it.
    let src = "actor B 8x8 {\n}\npool bs: B[2]\nproc nudge() {\n  for k in bs {\n    k.pos.x = 9\n  }\n}\n";
    facts(src, |f| {
        let e = f.callable("nudge").unwrap();
        let want = Target::Field {
            owner: "B".into(),
            field: "pos".into(),
        };
        assert!(e.writes_target(&want), "{e:?}");
        assert!(e.complete, "{e:?}");
    });
}

#[test]
fn one_spelling_test_is_not_vacuous() {
    // hoist_aliasing::a_field_has_one_spelling_bare_through_self_and_by_name
    // loops over f.handlers("B"); it proves nothing if there are none.
    let src = "actor B 8x8 {\n  hp: u8 = 3\n  on press a {\n    hp = 1\n  }\n  on press b {\n    self.hp = 2\n  }\n}\n";
    facts(src, |f| assert_eq!(f.handlers("B").len(), 2));
}

#[test]
fn local_alias_of_a_record_param_names_the_kind_field() {
    // verify2_probes::actor_field_read_then_proc_writes_it_through_a_local_alias
    // is right for its reason only if poke writes K.hp, not if incomplete.
    let src = "actor K 8x8 {\n  hp: u8 = 0\n}\nrecord Link { a: K }\nproc poke(m: Link) -> u8 {\n  let l = m\n  l.a.hp = 7\n  return 1\n}\n";
    facts(src, |f| {
        let p = f.callable("poke").unwrap();
        let want = Target::Field {
            owner: "K".into(),
            field: "hp".into(),
        };
        assert!(p.writes_target(&want), "{p:?}");
        assert!(p.complete, "{p:?}");
    });
}

#[test]
fn a_write_through_a_protocol_ref_blocks_a_kind_field_read() {
    // ProtocolField vs Field of the same name, the one cross-spelling
    // moves.rs relates, without a loop.
    let src = "protocol Hurt { hp: u8 }\nactor K: Hurt 8x8 {\n  hp: u8 = 0\n}\npool ks: K[2]\nvar g: u8 = 0\nproc zap(h: Hurt) -> u8 {\n  h.hp = 0\n  return 1\n}\nscene S {\n  let k = spawn K() in ks else { goto S }\n  let y = k.hp + zap(k)\n  g = y\n  wait 1\n}\n";
    withheld(src, "zap(k)");
}

#[test]
fn an_unrelated_kind_field_does_not_block() {
    // Precision: L.hp is not K.hp.
    let src = "actor K 8x8 {\n  hp: u8 = 0\n}\nactor L 8x8 {\n  hp: u8 = 0\n}\npool ks: K[2]\npool ls: L[2]\nvar g: u8 = 0\nproc zap(l: L) -> u8 {\n  l.hp = 0\n  return 1\n}\nscene S {\n  let k = spawn K() in ks else { goto S }\n  let l = spawn L() in ls else { goto S }\n  let y = k.hp + zap(l)\n  g = y\n  wait 1\n}\n";
    offered(src, "zap(l)");
}

#[test]
fn inout_actor_ref_param_write_reaches_the_kind_field() {
    let src = format!(
        "{K}proc hurt(inout b: K) -> u8 {{\n  b.hp = 0\n  return 1\n}}\nscene S {{\n  let k0 = spawn K() in ks else {{ goto S }}\n  var k = k0\n  var j = k\n  let y = j.hp + hurt(&k)\n  g = y\n  wait 1\n}}\n"
    );
    withheld(&src, "hurt(&k)");
}

#[test]
fn fixes_applied_recheck_clean() {
    let src = format!(
        "{K}proc pa() -> u8 {{\n  g += 1\n  return 1\n}}\nproc pb(x: u8) -> u8 {{\n  return x\n}}\nscene S {{\n  let y = 1 + pb(pa())\n  g = y\n  if 1 + pa() > 2 {{\n    g = 0\n  }}\n  wait 1\n}}\n"
    );
    only_hoists(&src);
    let ds = full(&src);
    let out = apply(&src, &ds);
    let after: Vec<String> = full(&out)
        .iter()
        .map(|d| format!("{} :{} {}", d.code.name(), d.primary.line, d.message))
        .collect();
    assert!(after.is_empty(), "{out}\n{after:#?}");
}

// ---- open question 38, ruled (b) -----------------------------------------------

#[test]
fn passing_a_global_the_callee_writes_by_value_is_refused() {
    // Rulings ▸ Twenty-eighth round 8: a by-value argument is not copied,
    // and the checker refuses a call that passes a place the callee writes.
    let src = "record Stats { hp: u8 }\nvar stats: Stats = Stats(hp: 3)\nvar g: u8 = 0\nproc p(r: Stats) -> u8 {\n  stats.hp = 0\n  return r.hp\n}\nproc q() {\n  g = p(stats)\n}\n";
    let got = codes(src);
    assert!(got.iter().any(|c| c.starts_with("D-")), "{got:?}");
}

// ---- the corpus ---------------------------------------------------------------

#[test]
fn corpus_incomplete_callables() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/parse/s4");
    let mut paths: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "ldh"))
        .collect();
    paths.sort();
    let (mut total, mut incomplete, mut silenced) = (0, 0, 0);
    let (mut bodies, mut bodies_incomplete) = (0, 0);
    for p in &paths {
        let src = std::fs::read_to_string(p).unwrap();
        let parses = [ldh_syntax::check(&p.display().to_string(), &src)];
        let checked = ldh_check::check(&parses);
        let f = &checked.program.effects;
        for d in checked.diagnostics.iter().filter(|d| {
            matches!(
                d.code.name(),
                "D-PROC-IN-EXPRESSION" | "D-FN-IMPURE" | "D-TASK-NEVER-WAITS"
            )
        }) {
            eprintln!(
                "  {} :{} fix={} {}",
                d.code.name(),
                d.primary.line,
                !d.fixes.is_empty(),
                d.message
            );
        }
        let mut names: Vec<_> = f.callables.keys().cloned().collect();
        names.sort();
        let mut bad = Vec::new();
        for n in &names {
            total += 1;
            let e = f.callable(n).unwrap();
            if !e.complete {
                incomplete += 1;
                bad.push(n.clone());
                if e.waits == ldh_check::Waits::Never && src.contains(&format!("task {n}(")) {
                    silenced += 1;
                    eprintln!("  silenced D-TASK-NEVER-WAITS candidate: task {n}");
                }
            }
        }
        for e in f.bodies.values() {
            bodies += 1;
            if !e.complete {
                bodies_incomplete += 1;
            }
        }
        eprintln!(
            "{}: {}/{} incomplete: {}",
            p.file_name().unwrap().to_string_lossy(),
            bad.len(),
            names.len(),
            bad.join(", ")
        );
    }
    eprintln!(
        "CALLABLES incomplete {incomplete} of {total}; BODIES incomplete {bodies_incomplete} of {bodies}; incomplete tasks with waits Never {silenced}"
    );
}

// ---- time ---------------------------------------------------------------------

fn time(src: &str) -> std::time::Duration {
    let parses = [parse_ok(src)];
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            let _ = ldh_check::check(&parses);
            t.elapsed()
        })
        .min()
        .unwrap()
}

/// One body of `n` statements, each binding a local, reading a field
/// through a reference, a template hole, and a proc call in an expression.
fn wide(n: usize) -> String {
    let mut s = format!(
        "{K}fn f(t: text, x: u8) -> u8 {{\n  return x\n}}\nproc hurt(b: K) -> u8 {{\n  b.hp -= 1\n  return 1\n}}\nscene S {{\n  let k = spawn K() in ks else {{ goto S }}\n"
    );
    for i in 0..n {
        s.push_str(&format!(
            "  let y{i} = f(\"hp {{k.hp}}\", k.hp + hurt(k))\n  g = y{i}\n"
        ));
    }
    s.push_str("  wait 1\n}\n");
    s
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_a_wide_body_is_linear() {
    let a = time(&wide(500));
    let b = time(&wide(2000));
    eprintln!("wide: 500 -> {a:?}, 2000 -> {b:?}");
    let a = a.max(std::time::Duration::from_millis(2));
    assert!(b.as_secs_f64() <= a.as_secs_f64() * 8.0, "{a:?} then {b:?}");
}

/// Control: the same body with plain globals, no references, holes or
/// procs.
fn wide_plain(n: usize) -> String {
    let mut s = format!("{K}scene S {{\n");
    for i in 0..n {
        s.push_str(&format!("  let y{i} = g + 1\n  g = y{i}\n"));
    }
    s.push_str("  wait 1\n}\n");
    s
}

/// A report, not a check (about 10 s): run with `--ignored --nocapture`.
#[test]
#[ignore]
fn wide_scaling_report() {
    for n in [1000, 2000, 4000] {
        let a = time(&wide(n));
        let b = time(&wide_plain(n));
        eprintln!("n={n}: wide {a:?}, plain {b:?}");
    }
}

/// `n` callables, each calling the previous one and binding many locals.
fn chain(n: usize) -> String {
    let mut s = String::from(K);
    s.push_str("proc c0(b: K) -> u8 {\n  b.hp = 1\n  return 1\n}\n");
    for i in 1..n {
        s.push_str(&format!(
            "proc c{i}(b: K) -> u8 {{\n  let a{i} = b\n  let y = a{i}.hp + c{}(a{i})\n  return y\n}}\n",
            i - 1
        ));
    }
    s
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_a_long_chain_is_linear() {
    let a = time(&chain(500));
    let b = time(&chain(2000));
    eprintln!("chain: 500 -> {a:?}, 2000 -> {b:?}");
    let a = a.max(std::time::Duration::from_millis(2));
    assert!(b.as_secs_f64() <= a.as_secs_f64() * 8.0, "{a:?} then {b:?}");
}
