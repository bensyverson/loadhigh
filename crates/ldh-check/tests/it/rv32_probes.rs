//! Review rv32's probes of commits 0d8a19e (review rv30's shifted-literal
//! fixes, Fifty-first round 9 and 10) and 67ef2e5 (D-FINALLY-EFFECT, review
//! rv29's checker fixes). A probe marked `#[ignore = "rv32 F<n>: …"]`
//! asserts the correct behavior and fails today; the rest pin what was
//! checked and found sound.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    parse
}

/// Each diagnostic as `CODE :line message | remedy`.
fn report(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        // Part 12 Revision 65: D-CHECKER-GAP refuses a program the elaborator
        // cannot type yet (fail closed); these tests ask about the other codes.
        .filter(|d| d.code != ldh_diag::Code::CheckerGap)
        .map(|d| {
            format!(
                "{} :{} {} | {}",
                d.code.name(),
                d.primary.line,
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// Each diagnostic as `CODE :line`.
fn codes(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        // Part 12 Revision 65: D-CHECKER-GAP refuses a program the elaborator
        // cannot type yet (fail closed); these tests ask about the other codes.
        .filter(|d| d.code != ldh_diag::Code::CheckerGap)
        .map(|d| format!("{} :{}", d.code.name(), d.primary.line))
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    assert_eq!(report(src), Vec::<String>::new(), "{src}");
}

/// Whether some diagnostic of `src` has code `code`.
fn has(src: &str, code: &str) -> bool {
    codes(src)
        .iter()
        .any(|c| c.starts_with(&format!("{code} ")))
}

// ---- D-FINALLY-EFFECT: a finally that only writes ---------------------------------

const DECLS: &str = "sprite hero 8x8 (stand, walk1) {
  walk: [stand, walk1] every 8
}
sfx blip from \"a.sfx\"
song tune from \"a.uge\"
actor Foe 8x8 {
  hp: u8 = 1
}
pool foes: Foe[4]
var g: u8 = 0
";

/// An actor's own finally: `anim`, `play`, `music`, a field written bare,
/// through `self`, a ring field pushed, `frame` set.
#[test]
fn an_actors_finally_that_writes_its_own_fields_and_sounds_checks_clean() {
    clean(&format!(
        "{DECLS}actor Hero 8x8 sprite hero {{
  trail: ring<u8, 4>
  hp: u8 = 0
  race {{
    wait 1
  }} with {{
    wait 2
  }} finally {{
    anim walk
    play blip
    music tune
    hp = 0
    self.hp = 1
    trail.push(1)
    frame = stand
  }}
  loop {{ yield }}
}}
"
    ));
}

/// A scene's finally writing pool elements, a reference parameter's field
/// through a proc, a ring local, and calling procs that do the same.
#[test]
fn a_finally_writing_through_pools_references_and_writer_procs_checks_clean() {
    clean(&format!(
        "{DECLS}proc wipe() {{
  for f in foes {{
    f.hp = 0
  }}
}}
proc hurt(f: Foe) {{
  f.hp = 0
}}
proc beep() {{
  play blip
}}
proc fill(inout r: ring<u8, 4>) {{
  r.push(1)
}}
task t(f: Foe) {{
  var r: ring<u8, 4> = []
  race {{
    wait 1
  }} with {{
    wait 2
  }} finally {{
    for e in foes {{
      e.hp = 2
    }}
    f.hp = 3
    hurt(f)
    wipe()
    beep()
    fill(&r)
    g = r.len
  }}
}}
"
    ));
}

/// A finally reading `alive` and a pool's count: reads of the actor slots,
/// not writes.
#[test]
fn a_finally_reading_the_actor_slots_checks_clean() {
    clean(&format!(
        "{DECLS}task t(f: Foe) {{
  race {{
    wait 1
  }} with {{
    wait 2
  }} finally {{
    if f.alive {{
      g = 1
    }}
    for e in foes {{
      g += 1
    }}
  }}
}}
"
    ));
}

/// Nested races, each with a finally that only writes, in the branches of
/// an outer race with a finally of its own, in a task.
#[test]
fn nested_races_whose_finally_bodies_only_write_check_clean() {
    clean(&format!(
        "{DECLS}task t() {{
  race {{
    race {{
      wait 1
    }} with {{
      wait 3
    }} finally {{
      g = 1
    }}
  }} with {{
    par {{
      wait 2
    }} with {{
      wait 4
    }} finally {{
      g = 2
    }}
  }} finally {{
    g = 3
  }}
}}
"
    ));
}

/// A finally in an `on` handler of an actor, writing its field.
#[test]
fn a_finally_in_a_handler_that_only_writes_draws_no_finally_effect() {
    let src = format!(
        "{DECLS}actor Hero 8x8 {{
  hp: u8 = 0
  on press a {{
    race {{
      wait 1
    }} with {{
      wait 2
    }} finally {{
      hp = 0
    }}
  }}
  loop {{ yield }}
}}
"
    );
    assert!(!has(&src, "D-FINALLY-EFFECT"), "{:#?}", report(&src));
}

/// A race without a finally whose last branch holds a race with one: the
/// outer last branch is no finally, so its `goto` and wait are not refused.
#[test]
fn a_race_without_finally_holding_one_in_its_last_branch_is_not_a_finally() {
    clean(
        "var g: u8 = 0\nscene T {\n  loop { yield }\n}\nscene S {\n  race {\n    wait 1\n  } with {\n    race {\n      wait 1\n    } with {\n      wait 2\n    } finally {\n      g = 1\n    }\n    goto T\n  }\n  loop { yield }\n}\nstart S\n",
    );
}

// ---- D-FINALLY-EFFECT: what must be refused -----------------------------------------

/// 08 names `cut` among the waits a finally may not hold.
#[test]
fn a_cut_in_a_finally_is_refused() {
    let src = "scene S {\n  race {\n    wait 1\n  } with {\n    wait 2\n  } finally {\n    cut {\n    }\n  }\n  loop { yield }\n}\nstart S\n";
    assert!(has(src, "D-FINALLY-EFFECT"), "{:#?}", report(src));
}

/// A proc that kills another actor, called from a finally: 04 §3 forbids
/// `kill` reached through a call.
#[test]
fn a_finally_calling_a_proc_that_kills_another_actor_is_refused() {
    let src = format!(
        "{DECLS}proc zap(f: Foe) {{\n  kill f\n}}\ntask t(f: Foe) {{\n  race {{\n    wait 1\n  }} with {{\n    wait 2\n  }} finally {{\n    zap(f)\n  }}\n}}\n"
    );
    assert!(has(&src, "D-FINALLY-EFFECT"), "{:#?}", report(&src));
}

/// Waits a finally may not hold: an awaited `say` and `fade`, a task called
/// without `await`, a `wait until`.
#[test]
fn awaited_built_ins_and_tasks_in_a_finally_are_refused() {
    for stmt in [
        "await say \"hi\"",
        "await fade out 8",
        "pause()",
        "wait until g > 0",
        "await pause()",
    ] {
        let src = format!(
            "var g: u8 = 0\ntask pause() {{\n  wait 1\n}}\nscene S {{\n  race {{\n    wait 1\n  }} with {{\n    wait 2\n  }} finally {{\n    {stmt}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
        );
        let p = ldh_syntax::check("t.ldh", &src);
        if !p.errors().is_empty() {
            println!("{stmt}: does not parse");
            continue;
        }
        let got = codes(&src);
        println!("{stmt}: {got:?}");
        assert!(!got.is_empty(), "{stmt}");
    }
}

/// A finally reaching an emit through a proc that reaches it through a
/// long chain: one diagnostic, at the call.
#[test]
fn a_long_chain_of_calls_to_an_emit_is_one_finally_effect() {
    let mut decls = String::from("proc p0() {\n  emit ping\n}\n");
    for i in 1..200 {
        decls.push_str(&format!("proc p{i}() {{\n  p{}()\n}}\n", i - 1));
    }
    let src = format!(
        "{decls}scene S {{\n  race {{\n    wait 1\n  }} with {{\n    wait 2\n  }} finally {{\n    p199()\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let got: Vec<String> = codes(&src)
        .into_iter()
        .filter(|c| c.starts_with("D-FINALLY-EFFECT"))
        .collect();
    assert_eq!(got.len(), 1, "{got:#?}");
}

// ---- remedies that check once written -------------------------------------------------

const GLOBALS: &str = "var g8: u8 = 0\nvar g16: u16 = 0\nvar gi: i16 = 0\nvar gs: i8 = 0\nvar f: fx = 0\nvar p: px = 0\nlet SH: u8 = 3\nlet ONE = 1\n";

/// `body` inside `proc pr(n: u8, m: i8, ok: bool, w: u8)` after the globals.
fn in_proc(body: &str) -> String {
    format!("{GLOBALS}proc pr(n: u8, m: i8, ok: bool, w: u8) {{\n{body}}}\n")
}

/// The remedy's written form (the text after `: ` up to `;` or ` (`) of the
/// one diagnostic `body` draws, put in place of `shift`, checks clean.
#[track_caller]
fn remedy_checks(body: &str, shift: &str) -> String {
    let got = ldh_check::check(&[parse_ok(&in_proc(body))])
        .diagnostics
        .into_iter()
        // Part 12 Revision 65: D-CHECKER-GAP refuses a program the elaborator
        // cannot type yet (fail closed); these tests ask about the other codes.
        .filter(|d| d.code != ldh_diag::Code::CheckerGap)
        .collect::<Vec<_>>();
    assert_eq!(got.len(), 1, "{body}: {:#?}", report(&in_proc(body)));
    let remedy = got[0].remedy.clone().expect("a remedy");
    let after = remedy.split_once(": ").map_or(remedy.as_str(), |(_, r)| r);
    let written = after
        .split(';')
        .next()
        .unwrap()
        .split(" (interpreter")
        .next()
        .unwrap()
        .trim()
        .to_owned();
    let fixed = body.replace(shift, &written);
    assert_eq!(
        report(&in_proc(&fixed)),
        Vec::<String>::new(),
        "{remedy}\n{fixed}"
    );
    written
}

#[test]
fn shifted_literal_remedies_check_once_written() {
    for (body, shift) in [
        (
            "  g8 = (if ok { 1 } else { 200 }) << n\n",
            "(if ok { 1 } else { 200 }) << n",
        ),
        (
            "  gi = (if ok { -1 } else { 200 }) << n\n",
            "(if ok { -1 } else { 200 }) << n",
        ),
        ("  gs = ~0 >> n\n", "~0 >> n"),
        ("  gs = -(1 + 1) << n\n", "-(1 + 1) << n"),
        ("  g8 = ONE + 1 << n\n", "ONE + 1 << n"),
        ("  f = -(1.5) >> n\n", "-(1.5) >> n"),
        ("  p = (-200.0) >> n\n", "(-200.0) >> n"),
    ] {
        remedy_checks(body, shift);
    }
}

#[test]
fn signed_count_remedies_check_once_written() {
    for (body, shift) in [
        ("  g8 = w << -m\n", "w << -m"),
        ("  g8 = w << m * 2\n", "w << m * 2"),
        ("  g8 = w << (m)\n", "w << (m)"),
        ("  g8 = w <<\n    m - 1\n", "w <<\n    m - 1"),
    ] {
        remedy_checks(body, shift);
    }
}

/// An `if` of literal values straight into a place is the place's type
/// where it holds every value, and out of range where it does not: 300 in
/// a `u8` (SUSPECTED here; it was Unknown, and clean), through `else if`
/// and beside a value of the place's type. By a constant shift it folds
/// value by value (part 12 Revision 7; rulings ▸ Fifty-ninth round 4), so
/// 200 << 2 is 800, which no `u8` holds, as `200 << 2` alone is refused;
/// today's checker leaves it unchecked until the cut-over.
#[test]
fn an_if_of_literals_past_its_place_is_out_of_range() {
    for body in [
        "  g8 = if ok { 300 } else { 2 }\n",
        "  let y: u8 = if ok { 300 } else { 2 }\n",
        "  g8 = if ok { 2 } else if n > 1 { 3 } else { 300 }\n",
        "  g8 = if ok { w } else { 300 }\n",
    ] {
        assert_eq!(codes(&in_proc(body)), ["D-LITERAL-RANGE :10"], "{body}");
    }
    for body in [
        "  g8 = if ok { 255 } else { 2 }\n",
        "  gs = if ok { -1 } else { 2 }\n",
        "  g8 = if ok { w } else { 0 }\n",
    ] {
        assert_eq!(codes(&in_proc(body)), Vec::<String>::new(), "{body}");
    }
    assert_eq!(
        codes(&in_proc("  g8 = (if ok { 200 } else { 2 }) << 2\n")),
        vec!["D-LITERAL-RANGE :10".to_owned()]
    );
}

// ---- const_cycles.rs: a row named whole ----------------------------------------------

/// A table whose rows name each other as `foes.Row` values (a linked ring
/// of rows), written `.B` or `foes.B`: no cycle (sound).
#[test]
fn rows_naming_each_other_as_row_values_check_clean() {
    for (a, b) in [(".B", ".A"), ("foes.B", "foes.A")] {
        clean(&format!(
            "record Foe {{ hp: u8, next: foes.Row }}\ntable foes: Foe (hp, next) {{\n  A: 1 {a}\n  B: 2 {b}\n}}\nscene Main {{\n  yield\n}}\n"
        ));
    }
}

/// A `foes.Row` constant naming row `B` reads no cell of `B` (its value is
/// the row, not the record), so `B`'s cell may read it: `.B` checks clean,
/// `foes.B` was a D-RECURSION, since const_cycles.rs ▸ reads took every
/// two-segment `table.ROW` for the whole record (review rv29 F5's fix),
/// whatever its type (rv32 F4; fixed in leaf `6AdeSK`).
#[test]
fn a_row_typed_let_naming_a_row_reads_none_of_its_cells() {
    for init in [".B", "foes.B"] {
        clean(&format!(
            "record Foe {{ hp: u8, next: foes.Row }}\nlet R: foes.Row = {init}\ntable foes: Foe (hp, next) {{\n  A: 1 R\n  B: 2 R\n}}\nscene Main {{\n  yield\n}}\n"
        ));
    }
}

// ---- literal_locals.rs: a write of another kind (rv29 F9) ------------------------------

/// 03 ▸ `let` and `var`: no promotion across kinds. A typed `fx` value
/// written to a literal-only integer local is checked as a write to a `u8`,
/// as it is to a `var x: u8` (both silent today: question 213's family,
/// leaf `6BdOqA`; this pins that the two agree).
#[test]
fn a_typed_fixed_point_value_written_to_a_literal_only_integer_local_is_judged_as_a_u8_write() {
    let typed = codes("proc s(f: fx) {\n  var x: u8 = 0\n  x = f\n}\n");
    let literal = codes("proc s(f: fx) {\n  var c = 0\n  c = f\n}\n");
    assert_eq!(typed, literal);
}

// ---- const_values.rs: typed constants -----------------------------------------------

/// `~` on a literal in a typed `let`: `~0` is -1 in an `i8` and `~(-4)` is
/// 3, so neither `w / M` nor `w << S` is a constant zero or an
/// out-of-range count (rv32 F1: const_values.rs folded `~` on a literal to
/// the literal itself; fixed in leaf `6AdeSK`).
#[test]
fn a_typed_let_of_a_complemented_literal_folds_to_its_complement() {
    clean("let M: i8 = ~0\nproc p(w: i8) {\n  let a: i8 = w / M\n}\n");
    clean("let S: u8 = ~(-4)\nproc p(w: u8) {\n  let a: u8 = w << S\n}\n");
}

/// The other way: `~(-1)` is 0, a constant zero divisor, which the checker
/// read as 255 (rv32 F1).
#[test]
fn a_typed_let_of_a_complement_that_is_zero_is_a_constant_zero() {
    assert_eq!(
        codes("let M: u8 = ~(-1)\nproc p(w: u8) {\n  let a: u8 = w / M\n}\n"),
        ["D-DIVIDE-BY-ZERO :3"]
    );
}

/// A complement of a typed constant folds in its type (built, rv29 F2).
#[test]
fn a_complement_of_a_typed_constant_folds_in_its_type() {
    assert_eq!(
        codes("let Z: u8 = 255\nlet M: u8 = ~Z\nproc p(w: u8) {\n  let a: u8 = w / M\n}\n"),
        ["D-DIVIDE-BY-ZERO :4"]
    );
}

/// A `u8` sum in a `u16` `let` is computed in `u8`, not the `let`'s `u16`
/// (rv32 F2). It wrapped to 0 there; since question 401 (provisional, the
/// hard line) a folded sum past its type is D-LITERAL-RANGE at the
/// initializer, naming the `u8`.
#[test]
fn a_u8_sum_in_a_u16_let_is_out_of_range_in_u8() {
    let src = "let A: u8 = 156\nlet C: u16 = A + 100\n";
    let p = ldh_syntax::check("t.ldh", src);
    let got: Vec<String> = ldh_check::check(&[p])
        .diagnostics
        .iter()
        // Part 12 Revision 65: D-CHECKER-GAP refuses a program the elaborator
        // cannot type yet (fail closed); these tests ask about the other codes.
        .filter(|d| d.code != ldh_diag::Code::CheckerGap)
        .map(|d| format!("{}: {} :{}", d.code.name(), d.message, d.primary.line))
        .collect();
    assert_eq!(
        got,
        ["D-LITERAL-RANGE: A + 100 does not fit u8 (max 255) in let C :2"]
    );
}
