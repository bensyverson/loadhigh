//! Programs today's checker accepts that gave no typed AST, so could not
//! run (leaf hNndjM; scripts/untyped_survey.py lists them): each now has
//! one, or both checkers refuse it with the same code.

use ldh_check::core_lang::debug::elaborated;
use ldh_ir::ast::{Builtin, Callee, ExprKind, Program, StmtKind, Trigger, Type};

const HEAD: &str = "game T { target: dmg, edition: 1 }\nvar w: u8 = 0\n";

fn parse(src: &str) -> Vec<ldh_syntax::Parse> {
    let src = format!("{HEAD}{src}");
    let p = ldh_syntax::check("t.ldh", &src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    vec![p]
}

/// Today's checker's error codes.
fn today(files: &[ldh_syntax::Parse]) -> Vec<String> {
    ldh_check::check(files)
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| {
            format!(
                "{} {} | {}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// The typed AST of a program both checkers accept.
#[track_caller]
fn typed(src: &str) -> Program {
    let files = parse(src);
    let checked = ldh_check::check(&files);
    let errors = today(&files);
    assert!(errors.is_empty(), "today: {errors:?}");
    match checked.runnable().cloned() {
        Some(p) => p,
        None => panic!("no typed AST: {:?}", elaborated(&files)),
    }
}

/// The elaborator's diagnostics and today's checker's errors, for a
/// program with no typed AST.
#[track_caller]
fn refused(src: &str) -> (Vec<String>, Vec<String>) {
    let files = parse(src);
    let p = elaborated(&files);
    assert!(p.defects.is_empty(), "defects: {:?}", p.defects);
    assert!(p.program.is_none());
    (p.diags, today(&files))
}

const ACTOR: &str = "actor B 8x8 {\n  hp: u8 = 1\n  loop { yield }\n}\nvar b: B? = none\n";

#[test]
fn if_let_and_guard_let_binders_are_plain_references() {
    // Part 12 ▸ The typed AST: a let clause's binder holds the optional's
    // inner type; narrowing by comparison is gone (rulings ▸ Seventy-sixth
    // round 1), so these are the only places a `B?` becomes a `B`.
    let p = typed(&format!(
        "{ACTOR}proc go(q: B?) {{\n  if let c = b {{ c.hp = 2 }}\n  if let q {{ q.hp = 4 }}\n  guard let d = b else {{ return }}\n  d.hp = 3\n}}"
    ));
    let go = p.callables.iter().find(|c| c.name == "go").expect("go");
    let kinds: Vec<(&str, &Type)> = go
        .body
        .locals
        .iter()
        .filter_map(|l| l.name.as_deref().map(|n| (n, &l.ty)))
        .collect();
    for name in ["c", "q", "d"] {
        let (_, ty) = kinds
            .iter()
            .find(|(n, _)| *n == name)
            .unwrap_or_else(|| panic!("{name} in {kinds:?}"));
        assert!(matches!(ty, Type::Kind(_)), "{name}: {ty:?}");
    }
}

#[test]
fn every_of_the_largest_count_is_typed() {
    // 04 ▸ 3: a count is a u32, D-LITERAL-RANGE past it (rv25 F9).
    let p =
        typed("scene S {\n  every 4294967295 {\n    w += 1\n  }\n  loop { yield }\n}\nstart S\n");
    let s = &p.scenes[0];
    assert!(
        s.handlers
            .iter()
            .any(|h| matches!(h.trigger, Trigger::Every(4_294_967_295))),
        "{:?}",
        s.handlers.iter().map(|h| &h.trigger).collect::<Vec<_>>()
    );
}

#[test]
fn a_handler_of_an_event_no_emit_names_and_no_binders_is_typed() {
    // It never runs, and has nothing to type (rv28 stack's `on boom`).
    let p = typed(
        "actor K 8x8 {\n  on quiet {\n    w = 1\n  }\n  loop { yield }\n}\nscene S {\n  spawn K\n  loop { yield }\n}\nstart S\n",
    );
    let quiet = p.events.iter().find(|e| e.name == "quiet").expect("quiet");
    assert!(quiet.payload.is_empty());
}

#[test]
fn a_handler_with_binders_of_an_undeclared_event_is_refused_by_both() {
    // Rulings ▸ Eighty-first round 4: an undeclared event carries no
    // values, so binding one is D-UNKNOWN-NAME at the handler's event name,
    // the declaration its remedy. (It was D-ANNOTATION-NEEDED, no `emit`
    // typing the values: Sixty-seventh round 5.)
    let (elab, today) = refused(
        "actor K 8x8 {\n  on boom(x) {\n    w = x\n  }\n  loop { yield }\n}\nscene S {\n  spawn K\n  loop { yield }\n}\nstart S\n",
    );
    let want = "D-UNKNOWN-NAME [boom] boom is not declared | declare it at the top level with a type per value: event boom(…)";
    assert_eq!(elab, [want]);
    assert_eq!(
        today,
        [
            "D-UNKNOWN-NAME boom is not declared | declare it at the top level with a type per value: event boom(…)"
        ]
    );
}

/// The `rand` call in `w = …` of scene S's script.
fn rand_callee(p: &Program) -> Callee {
    let s = &p.scenes[0];
    for st in &s.script.block {
        if let StmtKind::Assign { value, .. } = &st.kind
            && let ExprKind::Call(c) = &value.kind
        {
            return c.callee;
        }
    }
    panic!("no call in {:?}", s.script.block);
}

#[test]
fn a_named_streams_rand_draws_from_that_stream() {
    // 04 ▸ 6, `rand` streams: `bag.rand(a, b)` uses the stream `bag`.
    let p = typed(
        "rng bag seeded 7\nrng dice seeded 9\nscene S {\n  w = dice.rand(1, 6)\n  loop { yield }\n}\nstart S\n",
    );
    let dice = p.rngs.iter().position(|r| r.name == "dice").expect("dice");
    assert_eq!(
        rand_callee(&p),
        Callee::Builtin(Builtin::Rand(Some(ldh_ir::ast::RngId(dice as u32))))
    );
}

#[test]
fn a_bare_rand_draws_from_the_default_stream() {
    let p = typed("scene S {\n  w = rand(1, 6)\n  loop { yield }\n}\nstart S\n");
    assert_eq!(rand_callee(&p), Callee::Builtin(Builtin::Rand(None)));
}

#[test]
fn a_streams_rand_is_typed_as_rand_is() {
    // The bounds' rules are `rand`'s: its result an integer of the
    // bounds' type, wider than its place is D-NARROWING.
    let (elab, _) = refused(
        "rng bag seeded 7\nvar k: u16 = 0\nscene S {\n  w = bag.rand(k, k)\n  loop { yield }\n}\nstart S\n",
    );
    assert_eq!(elab.len(), 1, "{elab:?}");
    assert!(elab[0].starts_with("D-NARROWING"), "{elab:?}");
}

#[test]
fn a_method_of_a_number_is_an_unknown_name_in_both_checkers() {
    // Today's checker gives `y.push(1)` D-UNKNOWN-NAME, `u8.push is not
    // declared` (ring_method.rs ▸ method_on_scalar); the elaborator gave a
    // defect, "not yet elaborated: a method of u8"; through a path, today's
    // checker accepted it.
    for (call, m) in [
        ("w.push(1)", "push"),
        ("self.hp.push(1)", "push"),
        ("hs[0].push(1)", "push"),
        ("let v = self.hp.top()", "top"),
    ] {
        let (elab, today) = refused(&format!(
            "actor K 8x8 {{\n  hp: u8 = 3\n  hs: u8[2]\n  on press a {{\n    {call}\n  }}\n  loop {{ yield }}\n}}\nscene S {{\n  spawn K\n  loop {{ yield }}\n}}\nstart S\n"
        ));
        assert_eq!(elab.len(), 1, "{call}: {elab:?}");
        assert!(
            elab[0].starts_with(&format!("D-UNKNOWN-NAME [{m}] u8.{m} is not declared")),
            "{call}: {elab:?}"
        );
        assert_eq!(
            today,
            [format!(
                "D-UNKNOWN-NAME u8.{m} is not declared | declare it, or fix the spelling"
            )],
            "{call}"
        );
    }
}

#[test]
fn a_method_of_a_number_through_a_chain_is_an_unknown_name() {
    // round51_chains.rs's old stand-in for a ring call through a chain.
    let (elab, _) = refused(
        "actor K 8x8 {\n  hp: u8 = 3\n  loop { yield }\n}\npool ks: K[2]\nscene S {\n  spawn K in ks\n  ks[0]?.hp.push(1)\n  loop { yield }\n}\nstart S\n",
    );
    assert_eq!(elab.len(), 1, "{elab:?}");
    assert!(
        elab[0].starts_with("D-UNKNOWN-NAME [push] u8.push is not declared"),
        "{elab:?}"
    );
}

#[test]
fn a_ring_call_through_a_chain_is_typed() {
    typed(
        "actor K 8x8 {\n  hist: ring<u8, 4>\n  loop { yield }\n}\npool ks: K[2]\nscene S {\n  spawn K in ks\n  ks[0]?.hist.push(1)\n  loop { yield }\n}\nstart S\n",
    );
}

/// Today's checker's error codes for `src`.
fn today_codes(src: &str) -> Vec<&'static str> {
    ldh_check::check(&parse(src))
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code.name())
        .collect()
}

#[test]
fn a_streams_rand_is_a_proc_call_as_rand_is() {
    // `rand` reads the stream's state and writes it, so it is no constant
    // and stands only where a proc call may; `bag.rand` too. Today's
    // checker read `bag.rand(…)` as a method of an unknown callee and
    // accepted both, which the typed AST would then have run.
    let k = "rng bag seeded 7\nlet K: u8 = bag.rand(0, 9)\nscene S {\n  w = K\n  loop { yield }\n}\nstart S\n";
    assert_eq!(today_codes(k), ["D-LET-NOT-CONSTANT"]);
    let e = "rng bag seeded 7\nscene S {\n  w = 1 + bag.rand(0, 9)\n  loop { yield }\n}\nstart S\n";
    assert_eq!(today_codes(e), ["D-PROC-IN-EXPRESSION"]);
}

const SPARKS: &str =
    "actor Spark 8x8 {\n  hp: u8 = 1\n  loop { yield }\n}\npool sparks: Spark[2] recycle\n";

/// Review rv66c F2: a spawn into a `recycle` pool cannot fail, so binding
/// it in `if let` or `guard let` is D-NEVER-NONE in today's checker; the
/// elaborator took it for `let … else`'s spawn and typed it. It now treats
/// it as any other value that is no optional in a let clause: refused,
/// with today's checker's diagnostic.
#[test]
fn rv66c_f2_if_let_of_a_recycling_spawn_is_clean_in_the_elaborator() {
    for stmt in [
        "if let b = spawn Spark() in sparks { b.hp = 2 }",
        "guard let b = spawn Spark() in sparks else { return }",
    ] {
        let files = parse(&format!(
            "{SPARKS}scene S {{\n  {stmt}\n  loop {{ yield }}\n}}\nstart S\n"
        ));
        let p = elaborated(&files);
        assert!(p.program.is_none(), "{stmt}: the elaborator typed it");
        assert!(p.defects.is_empty(), "{stmt}: {:?}", p.defects);
        let codes: Vec<String> = today(&files)
            .iter()
            .map(|d| d.split(' ').next().unwrap_or("").to_owned())
            .collect();
        assert_eq!(codes, ["D-NEVER-NONE"], "{stmt}");
    }
}

#[test]
fn let_else_of_a_recycling_spawn_stays_typed() {
    // `let … else` of one is W-UNREACHABLE at its `else`, a warning.
    typed(&format!(
        "{SPARKS}scene S {{\n  let b = spawn Spark() in sparks else {{ return }}\n  b.hp = 2\n  loop {{ yield }}\n}}\nstart S\n"
    ));
}
