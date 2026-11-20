//! Review rv66a's interpreter probes of 9656e9d (statements run from the
//! typed AST), each named by its finding's number. Red probes are ignored
//! with their finding.

use ldh_interp::RunError;
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";
const POOL: &str = "actor K 8x8 {\n  hp: u8 = 4\n  loop { yield }\n}\npool ks: K[2]\n";

fn outcome(src: &str, ticks: u32) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    run(&files, &input(ticks, &[]))
}

fn last(src: &str, ticks: u32, names: &[&str]) -> Vec<i64> {
    let r = outcome(src, ticks).unwrap_or_else(|e| panic!("{e:?}\n{src}"));
    let x = r.last().expect("a record");
    names.iter().map(|n| x.vars[*n]).collect()
}

/// A scene whose script is `stmts`, then waits.
fn scene(decls: &str, stmts: &str) -> String {
    format!("{decls}scene S {{\n{stmts}\n  loop {{ yield }}\n}}\nstart S\n")
}

/// A `race` whose `finally` holds `fin`: run at the race's normal end
/// (`aborted` false), or aborted as the losing branch of an outer race.
fn finally_race(decls: &str, pre: &str, fin: &str, aborted: bool) -> String {
    let race = if aborted {
        format!(
            "  race {{\n    race {{\n      wait 9\n    }} with {{\n      wait 9\n    }} finally {{\n{fin}\n    }}\n  }} with {{\n    yield\n  }}\n"
        )
    } else {
        format!("  race {{\n    yield\n  }} with {{\n    wait 9\n  }} finally {{\n{fin}\n  }}\n")
    };
    scene(
        &format!("{decls}var n: u8 = 0\nvar after: u8 = 0\nvar go: bool = true\n"),
        &format!("{pre}{race}  after = 1"),
    )
}

const IF_RETURN: &str = "      n = 1\n      if go {\n        return\n      }\n      n = 2";
const GUARD_RETURN: &str = "      n = 1\n      guard let k = c else { return }\n      n = 2";
const ABC: &str = "  let a = spawn K in ks\n  let b = spawn K in ks\n  let c = spawn K in ks\n";

/// rv66a F1: a `return` in a `finally` means one thing at the race's
/// normal end and another when the race is aborted. At the normal end the
/// `finally` is pushed onto the trail as a block (exec.rs ▸ race_step,
/// `RaceTurn::Ended(Some(body))`), so its `return` returns from the whole
/// script and `after = 1` never runs; aborted, it runs through
/// race.rs ▸ run_finally, which drops every outcome but Stopped, so the
/// `return` leaves only the `finally` and the script goes on. 04 ▸ 4 says
/// a `finally` "is a proc body", which reads as the second. Pre-existing
/// for `if … { return }` (9656e9d^ gives the same), newly reachable
/// through `guard … else { return }`, which 9656e9d made runnable.
#[test]
fn rv66a_f1_a_return_in_a_finally_means_one_thing() {
    for (decls, pre, fin) in [("", "", IF_RETURN), (POOL, ABC, GUARD_RETURN)] {
        let normal = last(&finally_race(decls, pre, fin, false), 3, &["n", "after"]);
        let aborted = last(&finally_race(decls, pre, fin, true), 3, &["n", "after"]);
        assert_eq!(normal, aborted, "normal end vs aborted, finally:\n{fin}");
    }
}

/// rv66a F1, as ruled (rulings ▸ Seventy-eighth round 4): the `return`
/// leaves only the `finally` either way, so `n = 2` never runs and the
/// script goes on to `after = 1`. This pinned the split before the fix:
/// [1, 0] at the normal end, [1, 1] aborted.
#[test]
fn rv66a_f1_a_return_in_a_finally_leaves_only_the_finally() {
    for (decls, pre, fin) in [("", "", IF_RETURN), (POOL, ABC, GUARD_RETURN)] {
        for aborted in [false, true] {
            assert_eq!(
                last(&finally_race(decls, pre, fin, aborted), 3, &["n", "after"]),
                [1, 1],
                "aborted {aborted}, finally:\n{fin}"
            );
        }
    }
}

/// rv66a F2: a proc whose `suspend others` issues fine stops the run with
/// Unsupported ("`suspend` outside a trail", at "") when it is called from
/// a `finally` run by an abort: run_finally takes the trail's label
/// (race.rs ▸ run_finally, `self.label.take()`), so exec.rs ▸ try_issue
/// has no trail to issue as, though 04 ▸ 5 says a callable's suspension
/// issues as its calling trail. The same `finally` at the race's normal
/// end runs (n = 1). Pre-existing; 9656e9d also lost the location (it
/// named the body before, "" now).
#[test]
fn rv66a_f2_a_procs_suspend_in_an_aborted_finally_issues() {
    let src = "var n: u8 = 0\nproc hold() {\n  suspend others {\n    n += 1\n  }\n}\n\
               scene S {\n  race {\n    race {\n      wait 9\n    } with {\n      wait 9\n    } finally {\n      hold()\n    }\n  } with {\n    yield\n  }\n  n += 10\n  loop { yield }\n}\nstart S\n";
    assert_eq!(last(src, 3, &["n"]), [11]);
}

/// rv66a F2 at the race's normal end, which ran before the fix too: the
/// same `finally`, now run as a proc body there as well, still issues.
#[test]
fn rv66a_f2_a_procs_suspend_in_a_finally_at_the_normal_end_issues() {
    let src = "var n: u8 = 0\nproc hold() {\n  suspend others {\n    n += 1\n  }\n}\n\
               scene S {\n  race {\n    yield\n  } with {\n    wait 9\n  } finally {\n    hold()\n  }\n  n += 10\n  loop { yield }\n}\nstart S\n";
    assert_eq!(last(src, 3, &["n"]), [11]);
}

/// rv66a F2's location: a `suspend` still outside a trail (a killed
/// actor's `finally`, run by phase 5's abort, which runs for no trail)
/// stops naming the `suspend` statement, not "" (9656e9d lost it). That
/// this is Unsupported at all is as built, not a ruling.
#[test]
fn rv66a_f2_a_suspend_outside_a_trail_names_its_statement() {
    let src = "var n: u8 = 0\nproc hold() {\n  suspend others {\n    n += 1\n  }\n}\n\
               actor K 8x8 {\n  race {\n    wait 9\n  } with {\n    wait 9\n  } finally {\n    hold()\n  }\n}\npool ks: K[2]\n\
               scene S {\n  let k = spawn K in ks\n  yield\n  yield\n  if let k {\n    kill k\n  }\n  loop { yield }\n}\nstart S\n";
    match outcome(src, 4) {
        Err(RunError::Unsupported(u)) => {
            assert!(u.what.contains("outside a trail"), "{}", u.what);
            assert!(u.at.contains("suspend others"), "at {:?}", u.at);
        }
        other => panic!("{other:?}"),
    }
}

/// rv66a note: 9656e9d changed `xs[k] += p()` (an index and an effectful
/// right side): 9656e9d^ evaluated the index first (xs[0] became 251);
/// now `p` runs first and moves `k`, so xs[1] = 0 + 1 and xs[0] stays
/// 250. The new order is part 12 ▸ The sugar table's row (`let t = e; x =
/// x op t`, rulings ▸ Fifty-fifth round 1), but no test pinned it and the
/// commit message does not name it. Green: the pin.
#[test]
fn rv66a_a_compound_assignment_runs_an_effectful_right_side_before_its_index() {
    let src = scene(
        "var xs: u8[3] = [250, 0, 0]\nvar k: u8 = 0\nvar x0: u8 = 0\nvar x1: u8 = 0\n\
         proc p() -> u8 {\n  k = 1\n  return 1\n}\n",
        "  xs[k] += p()\n  x0 = xs[0]\n  x1 = xs[1]",
    );
    assert_eq!(last(&src, 1, &["x0", "x1"]), [250, 1]);
}

/// Coverage (green): fixed point's `+ - * /` at the exact boundaries,
/// both signs, fx with px, and an integer literal beside fx (04 ▸ 6,
/// question 399 (a)).
#[test]
fn rv66a_fixed_point_overflow_at_the_boundaries() {
    let cases: &[(&str, &str, &str, &str, bool)] = &[
        ("fx", "127.0", "0.99609375", "+", false),
        ("fx", "127.99609375", "0.00390625", "+", true),
        ("fx", "-127.0", "1.0", "-", false),
        ("fx", "-128.0", "0.00390625", "-", true),
        ("fx", "-128.0", "1.0", "*", false),
        ("fx", "-128.0", "-1.0", "*", true),
        ("fx", "63.99609375", "2.0", "*", false),
        ("fx", "64.0", "2.0", "*", true),
        ("fx", "64.0", "-2.0", "*", false),
        ("fx", "64.00390625", "-2.0", "*", true),
        ("fx", "-0.00390625", "0.5", "*", false),
        ("fx", "-64.0", "0.5", "/", false),
        ("fx", "64.0", "0.5", "/", true),
        ("fx", "-128.0", "-1.0", "/", true),
        ("fx", "127.0", "0.99609375", "/", false),
        ("px", "32766.0", "1.0", "+", false),
        ("px", "32767.0", "1.0", "+", true),
        ("px", "-32768.0", "0.00390625", "-", true),
        ("px", "16384.0", "-2.0", "*", false),
        ("px", "16384.0", "2.0", "*", true),
        ("px", "-32768.0", "-1.0", "/", true),
    ];
    for &(ty, a, b, op, over) in cases {
        let src = scene(
            &format!("var a: {ty} = {a}\nvar b: {ty} = {b}\nvar r: {ty} = 0.0\n"),
            &format!("  r = a {op} b"),
        );
        let got = matches!(
            outcome(&src, 1),
            Err(RunError::Debug {
                check: ldh_interp::DebugCheck::Overflow { .. },
                ..
            })
        );
        assert_eq!(got, over, "{ty}: {a} {op} {b}");
    }
    // fx with px meets in px; an integer literal beside fx is an fx.
    for (decls, stmt, over) in [
        (
            "var f: fx = 1.0\nvar p: px = 32767.0\nvar r: px = 0.0\n",
            "  r = p + f",
            true,
        ),
        (
            "var f: fx = 1.0\nvar p: px = 32766.0\nvar r: px = 0.0\n",
            "  r = f + p",
            false,
        ),
        ("var f: fx = 127.0\nvar r: fx = 0.0\n", "  r = f + 1", true),
        ("var f: fx = 126.0\nvar r: fx = 0.0\n", "  r = f + 1", false),
        ("var f: fx = 127.0\n", "  f += 1.0", true),
        ("var f: fx = 127.0\n", "  f +%= 1.0", false),
        ("var f: fx = 127.0\n", "  f +|= 1.0", false),
    ] {
        let got = matches!(
            outcome(&scene(decls, stmt), 1),
            Err(RunError::Debug {
                check: ldh_interp::DebugCheck::Overflow { .. },
                ..
            })
        );
        assert_eq!(got, over, "{stmt}");
    }
}

/// rv66a M1: the items the interpreter did not run were refused from the
/// typed AST's lists, not the CST, each naming its declaration. Leaf
/// qNbiK8 built records, assets and programs holding `test` blocks, and
/// leaf vCXL0o unions, tables and rasters, the last three this test
/// refused (tests/it/unions.rs, tables.rs, rasters.rs), so no item is
/// refused any more: each runs.
#[test]
fn rv66a_m1_unions_tables_and_rasters_are_no_longer_refused() {
    for decl in [
        "union U { a, b(x: u8) }\n",
        "table t: R (n) {\n  A: 1\n}\nrecord R { n: u8 }\n",
        "raster road scroll.x {\n  lines 0..16: 0\n}\n",
    ] {
        let src = scene(decl, "  yield");
        if let Err(e) = outcome(&src, 1) {
            panic!("{decl}: {e:?}");
        }
    }
}

/// rv66a M1: the typed AST holds no `asm` item, and a program that calls
/// one was accepted with no typed AST, so it was refused before the model
/// was read; since part 12 Revision 65 the checker refuses it too
/// (D-CHECKER-GAP: an `asm` call is a form the elaborator cannot type
/// yet), and the interpreter still does not run it. One never called
/// changes nothing the interpreter runs, so it runs.
#[test]
fn rv66a_m1_an_asm_item_is_refused_only_when_called() {
    let decl = "asm proc nop1() {\n  model { }\n  gb \"\"\"\n  nop\n  \"\"\"\n}\nvar n: u8 = 0\n";
    let files = parse_clean("t.ldh", &format!("{HEAD}{}", scene(decl, "  nop1()")));
    crate::support::not_run(&files, "D-CHECKER-GAP");
    assert_eq!(last(&scene(decl, "  n = 1"), 1, &["n"]), [1]);
}

/// rv66a M1: a std module's own records are not the program's items, so a
/// program that uses std.sound's functions still runs (green before the
/// change: the CST walk read the program's files alone).
#[test]
fn rv66a_m1_a_std_modules_records_are_not_refused() {
    let src = format!(
        "use std.sound\n{}",
        scene("var p: u16 = 0\n", "  p = sound.pitch(3)")
    );
    assert_eq!(last(&src, 1, &["p"]), [3 << 8]);
}

/// rv66a M1: the interpreter reads the typed AST alone, so no source file
/// of it names the CST's crate (design part 12 ▸ The typed AST).
#[test]
fn rv66a_m1_the_interpreter_reads_no_cst() {
    // Every file, a module's folder's included (src/rom_reads/ since leaf
    // OwhaGj; the walk read src/ alone and failed on a folder).
    let mut todo = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    let mut files = Vec::new();
    while let Some(dir) = todo.pop() {
        for entry in std::fs::read_dir(&dir).expect("a source folder") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                todo.push(path);
            } else {
                files.push(path);
            }
        }
    }
    assert!(files.len() > 50, "{files:?}");
    for path in files {
        let text = std::fs::read_to_string(&path).expect("a source file");
        assert!(
            !text.contains("ldh_syntax"),
            "{} names ldh_syntax",
            path.display()
        );
    }
}

/// rv66a F2: a `finally` is a proc body at the race's normal end too, so
/// its own `suspend others` that would have to wait to issue (a handler
/// the branch's `emit` entered issued first and holds it) is 04 ▸ 5's
/// debug check, as in a proc; it waited before, as the trail would.
#[test]
fn rv66a_f2_a_finallys_suspend_that_must_wait_is_the_debug_check() {
    let src = "var n: u8 = 0\n\
               scene S {\n  on hold {\n    suspend others {\n      wait 5\n    }\n  }\n\
               race {\n    emit hold\n  } with {\n    wait 9\n  } finally {\n    suspend others {\n      n += 1\n    }\n  }\n  loop { yield }\n}\nstart S\n";
    let r = outcome(src, 3);
    assert!(
        matches!(
            r,
            Err(RunError::Debug {
                check: ldh_interp::DebugCheck::ProcSuspendWaits,
                ..
            })
        ),
        "{r:?}"
    );
}
