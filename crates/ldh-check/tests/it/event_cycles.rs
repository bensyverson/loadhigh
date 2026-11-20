//! D-EVENT-CYCLE (04 §3 ▸ `emit`: synchronous, with a compile-time depth
//! bound, ruling 2; 08; leaf `1RMWGH`): an `emit` runs the entry blocks of
//! its event's handlers inside the emitting statement, up to their first
//! wait, so an event whose handlers can reach an `emit` of itself before
//! any wait, directly, through other events or through the callables they
//! call, nests without end (review rv22: factorial growth in a pool). An
//! `emit` after a wait runs in a later turn and nests nothing.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    parse
}

fn full(src: &str) -> Vec<ldh_diag::Diagnostic> {
    ldh_check::check(&[parse_ok(src)]).diagnostics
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
    // The remedy says how to break it (diagnostics audit ▸ Part 1, leaf
    // `KBAUT9`): emit the event where no handler of it reaches.
    let event = d.message["emit ".len()..].split(' ').next().unwrap_or("");
    let want = format!(
        "emit {event} somewhere a handler on {event} cannot reach, or set a field and emit it in the next tick"
    );
    assert_eq!(d.remedy.as_deref(), Some(want.as_str()));
    d
}

#[track_caller]
fn clean(src: &str) {
    assert!(codes(src).is_empty(), "{src}\n{:?}", codes(src));
}

/// A program of an actor `P` with handler bodies `handlers`, pooled two
/// deep, a scene that emits `ping` on a press, and the items `extra`.
fn program(handlers: &str, extra: &str) -> String {
    format!(
        "var n: u8 = 0\npool ps: P[2]\nactor P 8x8 {{\n{handlers}\n  loop {{ yield }}\n}}\n{extra}scene S {{\n  on press a {{ emit ping }}\n  repeat 2 {{\n    spawn P in ps\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

#[test]
fn a_handler_that_emits_its_own_event_is_a_cycle() {
    let d = cycle(&program("  on ping {\n    n += 1\n    emit ping\n  }", ""));
    assert_eq!(d.message, "emit ping → on ping emits ping");
    assert_eq!(d.item.as_deref(), Some("actor P, handler on ping"));
    assert_eq!((d.primary.line, d.primary.col), (6, 5));
}

#[test]
fn a_cycle_through_two_events_is_reported_once_at_its_first_emit() {
    let d = cycle(&program(
        "  on ping {\n    emit pong\n  }\n  on pong {\n    emit ping\n  }",
        "",
    ));
    assert_eq!(
        d.message,
        "emit pong → on pong emits ping → on ping emits pong"
    );
    assert_eq!(d.primary.line, 5);
}

#[test]
fn a_cycle_through_a_proc_names_it() {
    let d = cycle(&program(
        "  on ping {\n    relay()\n  }",
        "proc relay() {\n  emit ping\n}\n",
    ));
    assert_eq!(d.message, "emit ping → on ping emits ping via relay");
}

#[test]
fn a_cycle_through_a_task_before_its_first_wait_is_reported() {
    let d = cycle(&program(
        "  on ping {\n    await t()\n  }",
        "task t() {\n  emit ping\n  wait 1\n}\n",
    ));
    assert_eq!(d.message, "emit ping → on ping emits ping via t");
}

#[test]
fn an_emit_on_a_path_that_skips_the_wait_is_a_cycle() {
    cycle(&program(
        "  on ping {\n    if n > 3 {\n      wait 1\n    }\n    emit ping\n  }",
        "",
    ));
}

#[test]
fn a_guarded_self_emit_is_still_a_cycle() {
    let src = "var n: u8 = 0\nevent tick(x: u8)\nactor P 8x8 {\n  on tick(x) when x > 3 {\n    emit tick(x - 1)\n  }\n  loop { yield }\n}\nscene S {\n  spawn P\n  on press a { emit tick(9) }\n  loop { yield }\n}\nstart S\n";
    let d = cycle(src);
    assert_eq!(d.message, "emit tick → on tick emits tick");
}

#[test]
fn two_separate_cycles_are_reported_each() {
    let src = program(
        "  on ping {\n    emit ping\n  }\n  on pong {\n    emit pong\n  }",
        "",
    );
    assert_eq!(codes(&src), ["D-EVENT-CYCLE", "D-EVENT-CYCLE"]);
}

#[test]
fn an_emit_after_a_wait_nests_nothing_and_stays_clean() {
    clean(&program("  on ping {\n    wait 1\n    emit ping\n  }", ""));
    clean(&program(
        "  on ping {\n    if n > 3 {\n      wait 1\n    } else {\n      yield\n    }\n    emit ping\n  }",
        "",
    ));
}

#[test]
fn an_emit_after_a_task_that_waits_stays_clean() {
    clean(&program(
        "  on ping {\n    await t()\n    emit ping\n  }",
        "task t() {\n  wait 1\n}\n",
    ));
    clean(&program(
        "  on ping {\n    await t()\n  }",
        "task t() {\n  wait 1\n  emit ping\n}\n",
    ));
}

#[test]
fn a_chain_of_events_without_a_cycle_stays_clean() {
    clean(&program(
        "  on ping {\n    emit pong\n  }\n  on pong {\n    n += 1\n  }",
        "",
    ));
}

#[test]
fn a_script_that_emits_in_a_loop_is_no_cycle() {
    let src = "var n: u8 = 0\nactor P 8x8 {\n  on ping {\n    n += 1\n  }\n  loop {\n    emit ping\n    yield\n  }\n}\nscene S {\n  spawn P\n  loop { yield }\n}\nstart S\n";
    clean(src);
}

/// A cycle of `n` events in one scene's handlers, each relayed through a
/// proc of its own, `E0` emitted again by the last.
fn cycle_through_procs(n: usize) -> String {
    let mut s = String::from("scene S {\n");
    for i in 0..n {
        s.push_str(&format!("  on E{i} {{\n    relay{i}()\n  }}\n"));
    }
    s.push_str("  yield\n}\n");
    for i in 0..n {
        s.push_str(&format!(
            "proc relay{i}() {{\n  emit E{}\n}}\n",
            (i + 1) % n
        ));
    }
    s
}

#[test]
fn a_long_cycle_is_reported_once() {
    assert_eq!(codes(&cycle_through_procs(300)), ["D-EVENT-CYCLE"]);
}

/// The best of three checks of `src`: load from other tests only adds time.
fn best(src: &str) -> std::time::Duration {
    let parses = [parse_ok(src)];
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            let _ = ldh_check::check(&parses);
            t.elapsed()
        })
        .min()
        .expect("three runs")
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_a_long_cycle_through_procs_is_linear() {
    let a = best(&cycle_through_procs(500)).max(std::time::Duration::from_millis(2));
    let b = best(&cycle_through_procs(2000));
    eprintln!("small {a:?} large {b:?}");
    assert!(b.as_secs_f64() <= a.as_secs_f64() * 8.0, "{a:?} then {b:?}");
}

/// A handler that calls the first of `n` procs, each of which emits an
/// event of its own and calls the next: the handler's entry block reaches
/// all `n` events, through a chain of calls the graph follows as edges.
fn chain_of_calls(n: usize) -> String {
    let mut s = String::from("scene S {\n  on Go {\n    p0()\n  }\n  yield\n}\n");
    for i in 0..n {
        let next = if i + 1 < n {
            format!("  p{}()\n", i + 1)
        } else {
            "  emit Go\n".to_owned()
        };
        s.push_str(&format!("proc p{i}() {{\n  emit E{i}\n{next}}}\n"));
    }
    s
}

#[test]
fn a_cycle_at_the_end_of_a_chain_of_calls_names_the_first_callee() {
    let d = cycle(&chain_of_calls(3));
    assert_eq!(d.message, "emit Go → on Go emits Go via p0");
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_a_long_chain_of_calls_is_linear() {
    let a = best(&chain_of_calls(500)).max(std::time::Duration::from_millis(2));
    let b = best(&chain_of_calls(2000));
    eprintln!("small {a:?} large {b:?}");
    assert!(b.as_secs_f64() <= a.as_secs_f64() * 8.0, "{a:?} then {b:?}");
}

/// An `emit` inside blocks nested as deep as the parser allows: the walk
/// of the entry block stays within the test thread's stack (tests/depth.rs).
#[test]
fn an_emit_in_the_deepest_nested_blocks_is_found() {
    let n = 255;
    let src = format!(
        "var n: u8 = 0\nscene S {{\n  on ping {{\n{}emit ping\n{}  }}\n  yield\n}}\n",
        "if n > 0 {\n".repeat(n),
        "}\n".repeat(n)
    );
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let got = ldh_check::check(&[parse]).diagnostics;
    let names: Vec<&str> = got.iter().map(|d| d.code.name()).collect();
    assert!(names.contains(&"D-EVENT-CYCLE"), "{names:?}");
}

/// A `break` out of an `allow` or a `suspend`, or out of a `let … else`,
/// leaves its loop before the loop's wait, so the `emit` after the loop
/// is reached wait-free (review rv26 F1: the prefix walk kept only the
/// block's normal end, as cfg.rs did).
#[test]
fn a_break_out_of_allow_suspend_or_let_else_reaches_an_emit() {
    for body in [
        "    loop {\n      allow tear {\n        if n > 0 { break }\n      }\n      wait 1\n    }",
        "    loop {\n      suspend P {\n        if n > 0 { break }\n      }\n      wait 1\n    }",
        "    loop {\n      let q = maybe() else { break }\n      n = 1\n      wait 1\n    }",
    ] {
        let handlers = format!("  on ping {{\n{body}\n    emit ping\n  }}");
        cycle(&program(
            &handlers,
            "fn maybe() -> P? {\n  return none\n}\n",
        ));
    }
}

/// A `for` or `repeat n` whose body waits is read as running it, as
/// cfg.rs reads it for D-LOOP-WITHOUT-WAIT (rulings ▸ Twenty-fifth round
/// 6, question 24): an `emit` after it runs in a later turn, though an
/// empty pool or a count of 0 would skip the wait (question 334).
#[test]
fn an_emit_after_a_loop_whose_body_waits_is_not_a_cycle() {
    clean(&program(
        "  on ping {\n    for p in ps {\n      wait 1\n    }\n    repeat n {\n      wait 1\n    }\n    emit ping\n  }",
        "",
    ));
}
