//! Review rv161's probes of commits 36cc8692 (a table's and a pool's
//! `Index`), 93bd1b14 (D-TYPE-TOO-BIG at a written type,
//! L-SFX-VOICE-OWNED) and 327c1aae (shared closed sets, actor arguments
//! against the second fact set). A red probe is ignored with its finding.

use ldh_diag::Diagnostic;

use super::rv101_probes::diags_files;

fn diags(src: &str) -> Vec<Diagnostic> {
    diags_files(&[("t.ldh", src)])
}

/// Each diagnostic as `line CODE: message`.
fn shown(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| format!("{} {}: {}", d.primary.line, d.code.name(), d.message))
        .collect()
}

fn with_code(src: &str, code: &str) -> Vec<String> {
    shown(src)
        .into_iter()
        .filter(|d| d.contains(&format!(" {code}: ")))
        .collect()
}

const ENEMY: &str = "var g: u8 = 0\nactor Enemy 8x8 {\n  hp: u8 = 3\n  mp: u8 = 1\n  loop { yield }\n}\npool foes: Enemy[4]\n";

fn calls(procs: &str, call: &str) -> String {
    format!(
        "{ENEMY}{procs}scene S {{\n  loop {{\n    for f in foes {{\n      {call}\n    }}\n    yield\n  }}\n}}\nstart S\n"
    )
}

// ---- 327c1aae: the second fact set's origins ----------------------------

/// Control: a local bound once to the parameter's actor writes through
/// the parameter, and the call is clean.
#[test]
fn rv161_control_a_let_of_the_parameter_writes_through_it() {
    let src = calls(
        "proc twice(e: Enemy) {\n  if g == 0 {\n    let x = e\n    x.hp = 0\n  }\n  for o in foes {\n    let y = o\n    g = y.mp\n  }\n}\n",
        "twice(f)",
    );
    assert_eq!(shown(&src), Vec::<String>::new(), "{src}");
}

/// F1: the same program with the second loop's local named `x` too (two
/// sibling scopes, no shadowing, D-SHADOWS-LOCAL does not apply) is
/// refused: scope.rs's `origins` keys a local by name across the whole
/// body, so the second binding (an actor of `foes`) clears the first's
/// origin, and `x.hp = 0` through the parameter's actor is taken for a
/// foreign write of Enemy.hp.
#[test]
#[ignore = "rv161 red probe: a name bound in two sibling scopes loses its origin; false D-EXCLUSIVITY"]
fn rv161_a_name_bound_in_sibling_scopes_keeps_each_bindings_origin() {
    let src = calls(
        "proc twice(e: Enemy) {\n  if g == 0 {\n    let x = e\n    x.hp = 0\n  }\n  for o in foes {\n    let x = o\n    g = x.mp\n  }\n}\n",
        "twice(f)",
    );
    assert_eq!(shown(&src), Vec::<String>::new(), "{src}");
}

/// F2: a `var` local bound once, to the parameter, and never assigned
/// again writes through the parameter as a `let` does; binders.rs gives a
/// `var` no origin, so the call is refused.
#[test]
#[ignore = "rv161 red probe: a var alias of an actor parameter is foreign; false D-EXCLUSIVITY"]
fn rv161_a_var_alias_of_the_parameter_writes_through_it() {
    let src = calls(
        "proc via_var(e: Enemy) {\n  var x = e\n  x.hp = 0\n}\n",
        "via_var(f)",
    );
    assert_eq!(shown(&src), Vec::<String>::new(), "{src}");
}

/// Sound: a name bound to the parameter in one place and to a foreign
/// actor in another (`if let`, `guard let`, `for`) stays foreign where it
/// names the other actor, so no foreign write is lost.
#[test]
fn rv161_a_name_bound_to_a_foreign_actor_too_stays_foreign() {
    let head = "var boss: Enemy? = none\n";
    for (body, call) in [
        (
            "proc a1(e: Enemy) {\n  if g == 0 {\n    let x = e\n    g = x.mp\n  }\n  if let x = boss {\n    x.hp = 0\n  }\n}\n",
            "a1(f)",
        ),
        (
            "proc a2(e: Enemy) {\n  if g == 0 {\n    let x = e\n    g = x.mp\n  }\n  guard let x = boss else { return }\n  x.hp = 0\n}\n",
            "a2(f)",
        ),
        (
            "proc a3(e: Enemy) {\n  if g == 0 {\n    let x = e\n    g = x.mp\n  }\n  for x in foes {\n    x.hp = 0\n  }\n}\n",
            "a3(f)",
        ),
    ] {
        let src = calls(&format!("{head}{body}"), call);
        let got = with_code(&src, "D-EXCLUSIVITY");
        assert_eq!(got.len(), 1, "{src}\n{got:#?}");
        assert!(got[0].contains("Enemy.hp is written by"), "{got:#?}");
    }
}

/// Sound: `if let`, `guard let` and a typed `let` of an optional or plain
/// actor parameter carry its origin.
#[test]
fn rv161_unwrapping_an_actor_parameter_keeps_its_origin() {
    let src = calls(
        "proc a(e: Enemy?) {\n  if let x = e {\n    x.hp = 0\n  }\n}\nproc b(e: Enemy?) {\n  guard let x = e else { return }\n  x.hp = 0\n}\nproc c(e: Enemy) {\n  let x: Enemy = e\n  x.hp = 0\n}\n",
        "a(f)\n      b(f)\n      c(f)",
    );
    assert_eq!(shown(&src), Vec::<String>::new(), "{src}");
}

// ---- 36cc8692: a table's and a pool's Index ------------------------------

/// F3 (older for arrays; 36cc8692 extends it to tables and pools): a
/// typed index of a collection with no elements has no value, yet a `var`
/// of it with no initializer checks clean and takes 0, which the
/// interpreter stops on (`ldh run`: "index 0 is outside an array of 0").
#[test]
#[ignore = "rv161 red probe: a typed index of an empty table, pool or array is accepted with a default of 0"]
fn rv161_a_typed_index_of_an_empty_collection_is_refused() {
    for decls in [
        "record R { a: u8 }\ntable tb: R (a) {\n}\nvar g: tb.Index\n",
        "actor K 8x8 {\n  hp: u8 = 1\n}\npool ks: K[0]\nvar h: ks.Index\n",
        "var xs: u8[0]\nvar i: xs.Index\n",
    ] {
        let src = format!("game T {{ target: dmg, edition: 1 }}\n{decls}");
        assert!(
            diags(&src)
                .iter()
                .any(|d| d.severity == ldh_diag::Severity::Error),
            "{src}"
        );
    }
}

/// F4: a pair binder over a table gave its row, so comparing it with
/// another table's row was D-TYPE-MISMATCH; it now gives the table's
/// `Index`, which compares with any table's row and any collection's index
/// unrefused (`k == other.P`, `ti == oi`, `ai == tb.X`), though `var i:
/// tb.Index = tb.X` is a mismatch.
#[test]
#[ignore = "rv161 red probe: an Index compares with another table's row or another collection's index"]
fn rv161_an_index_compared_with_another_tables_row_is_a_mismatch() {
    let head = "record R { a: u8 }\ntable tb: R (a) {\n  X: 1\n  Y: 2\n}\ntable other: R (a) {\n  P: 1\n  Q: 2\n}\nvar arr: u8[2] = [0, 0]\nvar ai: arr.Index = 0\nvar oi: other.Index = 0\n";
    for body in [
        "for (k, r) in tb {\n    if k == other.P {\n      g = 1\n    }\n  }\n",
        "for (k, r) in tb {\n    if k == oi {\n      g = 1\n    }\n  }\n",
        "if ai == tb.X {\n    g = 1\n  }\n",
    ] {
        let src = format!("{head}var g: u8 = 0\nproc p() {{\n  {body}}}\n");
        let got = with_code(&src, "D-TYPE-MISMATCH");
        assert_eq!(got.len(), 1, "{src}\n{:#?}", shown(&src));
    }
}

/// F5: matching a pair binder (now the table's `Index`) on row names is
/// refused, as Revision 640 says, but the message names the table where
/// the row type is meant: `found tb (tb.X)`, not `found tb.Row`.
#[test]
#[ignore = "rv161 red probe: the pattern mismatch names the table, not its row type"]
fn rv161_a_row_pattern_against_an_index_names_the_row_type() {
    let src = "record R { a: u8 }\ntable tb: R (a) {\n  X: 1\n  Y: 2\n}\nvar g: u8 = 0\nproc p() {\n  for (k, r) in tb {\n    match k {\n      tb.X => { g = 1 }\n      tb.Y => { g = 2 }\n    }\n  }\n}\n";
    let got = with_code(src, "D-TYPE-MISMATCH");
    assert!(!got.is_empty(), "{:#?}", shown(src));
    assert!(
        got.iter().all(|d| d.contains("found tb.Row (tb.")),
        "{got:#?}"
    );
}

/// Sound: the width follows the rows at the 256/257 boundary, and a
/// literal is judged against the rows.
#[test]
fn rv161_a_tables_index_width_follows_its_rows() {
    let table = |rows: usize, lit: usize| {
        let mut s = String::from("record R { a: u8 }\ntable tb: R (a) {\n");
        for i in 0..rows {
            s.push_str(&format!("  R{i}: {}\n", i % 256));
        }
        s.push_str(&format!(
            "}}\nvar i: tb.Index = {lit}\nvar out: u16 = 0\nproc p() {{\n  out = i\n}}\n"
        ));
        s
    };
    assert_eq!(
        shown(&table(256, 256)),
        ["260 D-LITERAL-RANGE: 256 does not fit tb.Index (max 255) in i"]
    );
    assert_eq!(shown(&table(257, 256)), Vec::<String>::new());
}

// ---- 93bd1b14: D-TYPE-TOO-BIG at a written type -------------------------

/// F6: a task's parameter written too big is one mistake, and draws both
/// W-TASK-COPIES-ARG and D-TYPE-TOO-BIG at the same written type.
#[test]
#[ignore = "rv161 red probe: a too-big task parameter draws W-TASK-COPIES-ARG beside D-TYPE-TOO-BIG"]
fn rv161_a_too_big_task_parameter_draws_one_diagnostic() {
    let src = "game T { target: dmg, edition: 1 }\ntask t(a: u8[9000]) {\n  wait 1\n}\n";
    assert_eq!(
        diags(src).iter().map(|d| d.code.name()).collect::<Vec<_>>(),
        ["D-TYPE-TOO-BIG"],
        "{:#?}",
        shown(src)
    );
}

/// Sound: a ring and an event's payload written too big are judged once,
/// and an array built with no written type is refused for want of one.
#[test]
fn rv161_written_rings_and_payloads_are_judged() {
    let src = "game T { target: dmg, edition: 1 }\nvar r: ring<u8, 9000>\nevent bump(x: u8[100][100])\nproc p() {\n  let m = [for i in 0..255: [for j in 0..255: [for k in 0..255: 0]]]\n}\n";
    let codes: Vec<_> = diags(src).iter().map(|d| d.code.name()).collect();
    assert_eq!(
        codes,
        ["D-TYPE-TOO-BIG", "D-TYPE-TOO-BIG", "D-ANNOTATION-NEEDED"],
        "{:#?}",
        shown(src)
    );
}

// ---- 93bd1b14: L-SFX-VOICE-OWNED's reach ----------------------------------

/// Sound: an `every` handler, a `race` arm and a `while` body of the
/// scene's own script are its own; a proc, an actor and a test after the
/// scene are not judged.
#[test]
fn rv161_the_tone_lint_reaches_the_scenes_own_blocks_only() {
    let head = "game G { target: dmg, edition: 1 }\nsfx blip: tone E6 to A6 for 4\n";
    let src = format!(
        "{head}scene S {{\n  voices pulse2\n  var n: u8 = 0\n  every frame {{\n    play blip\n  }}\n  race {{\n    wait 3\n    play blip\n  }} with {{\n    wait 90\n  }}\n  loop {{\n    if n < 3 {{\n      play blip\n      n += 1\n    }}\n    yield\n  }}\n}}\nstart S\n"
    );
    assert_eq!(
        with_code(&src, "L-SFX-VOICE-OWNED").len(),
        3,
        "{:#?}",
        shown(&src)
    );
    let after = format!(
        "{head}scene S {{\n  voices pulse2\n  loop {{\n    yield\n  }}\n}}\nproc ring() {{\n  play blip\n}}\nactor Bell 8x8 {{\n  play blip\n  loop {{ yield }}\n}}\nstart S\n"
    );
    assert_eq!(shown(&after), Vec::<String>::new());
}

// ---- 327c1aae: linearity --------------------------------------------------

fn time(src: &str) -> std::time::Duration {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            let _ = ldh_check::check(&parses);
            t.elapsed()
        })
        .min()
        .expect("three runs")
}

/// Eight times the size checks in at most sixteen times as long (linear
/// with room); quadratic would be sixty-four.
fn grows_at_most_16x(small: &str, large: &str) {
    let (a, b) = (time(small), time(large));
    let a = a.max(std::time::Duration::from_millis(2));
    eprintln!("small {a:?} large {b:?}");
    assert!(
        b.as_secs_f64() <= a.as_secs_f64() * 16.0,
        "{a:?} then {b:?}"
    );
}

/// A chain of procs passing one actor down, each writing a distinct field
/// of another kind not through its parameter: clean, but by_value.rs ▸
/// actor_overlap reads each callee's foreign field list, and the lists
/// hold n, n-1, ... entries (release `ldh check`: 4000 links 1.28 s, 8000
/// links 4.86 s).
fn field_chain(n: usize) -> String {
    let fields: String = (0..n).map(|i| format!("  f{i}: u8 = 0\n")).collect();
    let mut s = format!(
        "actor Other 8x8 {{\n{fields}  loop {{ yield }}\n}}\npool others: Other[2]\nactor Enemy 8x8 {{\n  hp: u8 = 3\n  loop {{ yield }}\n}}\npool foes: Enemy[4]\n"
    );
    for i in 0..n {
        let next = if i + 1 < n {
            format!("  p{}(e)\n", i + 1)
        } else {
            String::new()
        };
        s.push_str(&format!(
            "proc p{i}(e: Enemy) {{\n  for o in others {{\n    o.f{i} = 1\n  }}\n  e.hp = 1\n{next}}}\n"
        ));
    }
    s.push_str("scene S {\n  loop {\n    for f in foes {\n      p0(f)\n    }\n    yield\n  }\n}\nstart S\n");
    s
}

#[test]
#[ignore = "pre-release: a timing bound; rv161 red probe: an actor chain over distinct foreign fields is quadratic"]
fn prerelease_rv161_actor_chain_over_distinct_fields_is_linear() {
    grows_at_most_16x(&field_chain(500), &field_chain(4000));
}

/// A chain of procs each calling the next inside an expression (the
/// D-PROC-IN-EXPRESSION hoist), each writing its own global: moves.rs ▸
/// call_access lists each callee's whole closed writes and reads (release
/// `ldh check`: 4000 links 2.56 s, 8000 links 10.56 s).
fn hoist_chain(n: usize) -> String {
    let mut s = String::new();
    for i in 0..n {
        s.push_str(&format!("var v{i}: u8 = 0\n"));
    }
    for i in 0..n {
        let next = if i + 1 < n {
            format!("  let x = p{}() + 1\n", i + 1)
        } else {
            String::new()
        };
        s.push_str(&format!(
            "proc p{i}() -> u8 {{\n  v{i} = 1\n{next}  return v{i}\n}}\n"
        ));
    }
    s
}

#[test]
#[ignore = "pre-release: a timing bound; rv161 red probe: a chain of hoisted proc calls is quadratic"]
fn prerelease_rv161_hoisted_proc_chain_is_linear() {
    grows_at_most_16x(&hoist_chain(500), &hoist_chain(4000));
}
