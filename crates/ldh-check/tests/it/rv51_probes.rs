//! Review rv51's probes of b39078a and b2f4b9d: event payload relay
//! classes, the self-building relay, untyped payloads, a second manifest.
//! Each probe asserts what 04:30, part 12 Revisions 14 to 18 or the rulings
//! `--features ldh-check/core-typing` `ldh_check::check` carries the
//! elaborator's diagnostics too, so `check_all` is no oracle for today's
//! checker there; the elaborator dedups identical diagnostics
//! (`Elab::report`), so counts here are of distinct ones.
// file-length: exempt (one review's probes, each red one a finding's reproduction)

use super::core_elab_stmts::probe;

/// rv50's four-event cycle E1 → E3 → E0 → E4 → E1, each relay passing its
/// binder through a local, `let t = <value>` then `emit Ej(t)`, fed by
/// `emit E1(a)`, `emit E4(b)`, `emit E0(c)`.
fn f5_through(value: &str, a: &str, b: &str, c: &str) -> String {
    let relay = |owner: &str, on: &str, to: &str| {
        format!(
            "actor {owner} 8x8 {{\n  on {on}(v) {{\n    yield\n    let t = {value}\n    emit {to}(t)\n  }}\n  loop {{ yield }}\n}}\n"
        )
    };
    format!(
        "{}{}{}{}proc p0() {{\n  emit E1({a})\n}}\nproc p1() {{\n  emit E4({b})\n}}\nproc p2() {{\n  emit E0({c})\n}}",
        relay("R4", "E4", "E1"),
        relay("R2", "E1", "E3"),
        relay("R5", "E0", "E4"),
        relay("R3", "E3", "E0"),
    )
}

// ---- F1: a relay through a local or an `if` is no relay ------------------------

/// rv50 F5's cycle, each relay writing `let t = v; emit Ej(t)` (or `let t =
/// if ok { v } else { v }`): the same values, the same fixed point (every
/// event `u16`), but infer_event_relays.rs reads only an `emit`'s own
/// expression, so `t` is `Reads::Free`, no class forms, and Revision 14's
/// per-`emit` replacement rotates the types to the cap, which reports two
/// relays that build nothing as "builds its value from its own binder",
/// with two checker defects (`[t] no type for t`). Part 12 Revision 18
/// says a relay that transforms its value any other way "still takes
/// Revision 14's path; none such was found to rotate".
#[test]
fn rv51_a_literal_fed_cycle_through_locals_settles() {
    // Rewritten (rulings ▸ Sixty-seventh round 1): no typed value reaches
    // the cycle, so each literal types its own event (E1, E4 `u16`, E0
    // `u8`) and the relays into E4 and E0 are refused at `t`.
    for value in ["v", "if ok { v } else { v }"] {
        let src = f5_through(value, "300", "300", "1");
        let p = probe(&src);
        assert!(
            p.defects.is_empty()
                && p.diags.len() == 2
                && p.diags.iter().all(|d| d.starts_with("D-EMIT-MISMATCH [t]")),
            "{value}: {:?} {:?}",
            p.diags,
            p.defects
        );
    }
}

/// The same cycle fed by typed values that disagree: one D-EMIT-MISMATCH
/// (04:30), no self-building relay, no defect.
#[test]
fn rv51_a_typed_fed_cycle_through_locals_is_an_emit_mismatch() {
    let src = f5_through("v", "w", "w", "x");
    let p = probe(&src);
    assert!(
        p.defects.is_empty()
            && !p.diags.iter().any(|d| d.contains("from its own binder"))
            && p.diags.iter().any(|d| d.starts_with("D-EMIT-MISMATCH")),
        "{:?} {:?}",
        p.diags,
        p.defects
    );
}

/// A guard, green: the cycle through locals with one feed types every
/// event `u16`, clean.
#[test]
fn rv51_a_cycle_through_locals_with_one_feed_types() {
    let p = probe(&f5_through("v", "w", "w", "w"));
    assert!(
        p.diags.is_empty() && p.defects.is_empty(),
        "{:?} {:?}",
        p.diags,
        p.defects
    );
}

// ---- F2: a self-relay through a local, with no other emit, is silent ---------

/// `on A(a) { let t = a; emit A(t) }` and no other `emit A`: Sixty-fifth
/// round 2 makes it D-ANNOTATION-NEEDED at the event (no `emit` outside a
/// relay cycle types it). The `emit` reads no binder in its own
/// expression, so `emitted_in` records it as an outside body
/// (infer_event_relays.rs ▸ body), infer_events_untyped.rs drops A from
/// the needy set as "left untyped by an emit refused for another reason",
/// and nothing is said; the loud walk then records a checker defect
/// (`[t] no type for t`). Today's checker accepts it too.
#[test]
fn rv51_a_self_relay_through_a_local_needs_an_annotation() {
    let src =
        "scene S {\n  on A(a) {\n    yield\n    let t = a\n    emit A(t)\n  }\n  loop { yield }\n}";
    let p = probe(src);
    assert!(p.defects.is_empty(), "{:?} {:?}", p.diags, p.defects);
    assert!(
        p.diags.len() == 1 && p.diags[0].starts_with("D-ANNOTATION-NEEDED [A]"),
        "{:?}",
        p.diags
    );
}

/// The same with a two-event cycle through locals.
#[test]
fn rv51_a_cycle_through_locals_needs_an_annotation() {
    let src = "scene S {\n  on A(a) {\n    yield\n    let t = a\n    emit B(t)\n  }\n  on B(b) {\n    yield\n    let u = b\n    emit A(u)\n  }\n  loop { yield }\n}";
    let p = probe(src);
    assert!(p.defects.is_empty(), "{:?} {:?}", p.diags, p.defects);
    assert!(
        p.diags.iter().any(|d| d.starts_with("D-ANNOTATION-NEEDED")),
        "{:?}",
        p.diags
    );
}

// ---- F3: the self-building relay through a local -----------------------------

/// `on A(a) { let t = [a, a]; emit A(t) }` with an outside `emit A(x)`: rv50
/// F1 again, through a local. With the relay first it is the cap's
/// D-ANNOTATION-NEEDED (plus a checker defect, `[t] no type for t`); with
/// the outside `emit` first it is D-EMIT-MISMATCH at `t`. Revision 18 says
/// it is seen at the `emit` "whatever the source order".
#[test]
fn rv51_a_self_building_relay_through_a_local_in_either_order() {
    let relay = "scene S {\n  on A(a) {\n    yield\n    let t = [a, a]\n    emit A(t)\n  }\n  loop { yield }\n}\n";
    let first = format!("{relay}proc p() {{\n  emit A(x)\n}}");
    let after = format!("proc p() {{\n  emit A(x)\n}}\n{relay}");
    // Rewritten (rulings ▸ Sixty-seventh round 1): `emit A(x)` types A, and
    // the relay's array is refused at itself, in either order.
    for src in [first, after] {
        let p = probe(&src);
        assert!(
            p.defects.is_empty()
                && p.diags.len() == 1
                && p.diags[0].starts_with("D-EMIT-MISMATCH [t] emit A passes u8[2] as value 1"),
            "{src}\n{:?} {:?}",
            p.diags,
            p.defects
        );
    }
}

/// The program of rv50's linearity probe, the relay writing `let t = [a,
/// a]; emit A(t)` (and `let t = a` for the baseline): the cap let it run
/// once per `emit` of the program on a type a level deeper each time, as
/// rv50 F3 measured before its fix (7.3 s at n = 2000, debug); leaf
/// qxjUwv's relay detection follows the value through `t`, so the
/// self-building relay is stopped at its `emit`.
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_rv51_a_self_building_relay_through_a_local_stays_linear() {
    let program = |n: usize, value: &str| {
        let mut s = format!(
            "scene S {{\n  on A(a) {{\n    yield\n    let t = {value}\n    emit A(t)\n  }}\n  emit A(x)\n  loop {{ yield }}\n}}\n"
        );
        s.push_str("actor H 8x8 {\n  on E(v) { w = v }\n  loop { yield }\n}\nproc p() {\n");
        for _ in 0..n {
            s.push_str("  emit E(w)\n");
        }
        s.push_str("}\n");
        s
    };
    let time = |s: &str| {
        let t = std::time::Instant::now();
        let _ = probe(s);
        t.elapsed().as_secs_f64()
    };
    let n = 2000;
    let plain = time(&program(n, "a"));
    let building = time(&program(n, "[a, a]"));
    eprintln!("n={n}: plain {plain:.3}s, building {building:.3}s");
    assert!(
        building < plain * 4.0,
        "plain {plain:.3}s, building {building:.3}s"
    );
}

// ---- F4: a class's type chosen by hash order ---------------------------------

/// `on A(a, b) { emit A(b, a) }` makes A's two values one class; the one
/// outside `emit A(x, w)` types both from one `emit`, a tie that
/// `Relays::pool` breaks by the order of the class's members, which comes
/// from iterating a HashMap (`Relays::classify`): run to run, the one
/// D-EMIT-MISMATCH is at `x` ("passes u8 as value 1 … passes u16") or at
/// `w` ("passes u16 as value 2 … passes u8"). Either is a legal reading of
/// Revision 40's note, but the same source must give the same diagnostic.
/// (Both wordings also name the `emit` itself as "the emit at :13".)
#[test]
fn rv51_a_class_typed_by_one_emit_is_deterministic() {
    let src = "scene S {\n  on A(a, b) {\n    yield\n    emit A(b, a)\n  }\n  loop { yield }\n}\nproc p() {\n  emit A(x, w)\n}";
    let first = probe(src).diags;
    for _ in 0..40 {
        let again = probe(src).diags;
        assert_eq!(first, again);
    }
}

/// The D-EMIT-MISMATCH above names its own `emit` as the one it disagrees
/// with: `emit A passes u16 as value 2, and the emit at :13 passes u8`,
/// where :13 is that `emit`.
///
/// Rewritten (rulings ▸ Sixty-seventh round 1): `emit A(x, w)` (:13) types
/// A at once, and the relay (:8) is refused at both its values, each
/// naming :13, never itself.
#[test]
fn rv51_a_class_mismatch_does_not_name_its_own_emit() {
    let src = "scene S {\n  on A(a, b) {\n    yield\n    emit A(b, a)\n  }\n  loop { yield }\n}\nproc p() {\n  emit A(x, w)\n}";
    let d = probe(src).diags;
    assert!(
        d.len() == 2
            && d[0].starts_with(
                "D-EMIT-MISMATCH [b] emit A passes u16 as value 1, and the emit at :13"
            )
            && d[1].starts_with(
                "D-EMIT-MISMATCH [a] emit A passes u8 as value 2, and the emit at :13"
            ),
        "{d:?}"
    );
}

// ---- F5: an untyped event's binder through a local ---------------------------

/// A relay cycle no outside `emit` reaches is D-ANNOTATION-NEEDED, and its
/// binders read Unknown (part 12 Revision 15: "never a checker defect").
/// A local initialized from such a binder is no typed local and reads as a
/// checker defect at its use (names.rs ▸ name_type), beside the one
/// diagnostic.
#[test]
fn rv51_an_untyped_binder_through_a_local_is_no_defect() {
    let src = "scene S {\n  on A(a) {\n    yield\n    emit A(a)\n    let t = a\n    w = t\n  }\n  loop { yield }\n}";
    let p = probe(src);
    assert!(
        p.defects.is_empty() && p.diags.len() == 1,
        "{:?} {:?}",
        p.diags,
        p.defects
    );
}

// ---- guards, green -----------------------------------------------------------

const CYC: &str = "scene S {\n  on A(a) {\n    yield\n    emit B(a)\n  }\n  on B(b) {\n    yield\n    emit A(b)\n  }\n  loop { yield }\n}\n";

/// Literals that the class's type does not hold, before or after its typed
/// `emit`, are refused once each, never silently.
#[test]
fn rv51_a_class_refuses_a_literal_its_type_does_not_hold() {
    for src in [
        format!("proc p() {{\n  emit A(300)\n}}\n{CYC}proc q() {{\n  emit B(x)\n}}"),
        format!("proc p() {{\n  emit B(70000)\n}}\n{CYC}proc q() {{\n  emit A(w)\n}}"),
        format!("proc q() {{\n  emit B(x)\n}}\n{CYC}proc p() {{\n  emit A(300)\n}}"),
    ] {
        let p = probe(&src);
        assert!(
            p.defects.is_empty() && p.diags.len() == 1 && p.diags[0].starts_with("D-EMIT-MISMATCH"),
            "{src}\n{:?} {:?}",
            p.diags,
            p.defects
        );
    }
}

/// A class fed by literals of two signs takes the smallest type holding
/// them all.
#[test]
fn rv51_a_literal_class_of_two_signs() {
    // Rewritten (rulings ▸ Sixty-seventh round 1): no class pools the
    // literals; no typed value reaches A or B, so each takes its own
    // literal's type (`u16`, `i8`), and both relays are refused.
    let p = probe(&format!(
        "{CYC}proc p() {{\n  emit A(300)\n  emit B(-1)\n}}"
    ));
    assert!(
        p.defects.is_empty()
            && p.diags.len() == 2
            && p.diags[0].starts_with("D-EMIT-MISMATCH [a] emit B passes u16")
            && p.diags[1].starts_with("D-EMIT-MISMATCH [b] emit A passes i8"),
        "{:?} {:?}",
        p.diags,
        p.defects
    );
}

/// A transforming relay in a class whose operation changes the type is
/// refused at the operation, once (`a + 300` on a `u8`, `-a`, `a + 0.5`).
#[test]
fn rv51_a_type_changing_operation_in_a_class_is_refused_at_itself() {
    for (value, code) in [
        ("a + 300", "D-LITERAL-RANGE"),
        ("-a", "D-NEGATE-UNSIGNED"),
        ("a + 0.5", "D-MIXED-TYPES"),
    ] {
        let src = format!(
            "scene S {{\n  on A(a) {{\n    yield\n    emit B({value})\n  }}\n  on B(b) {{\n    yield\n    emit A(b)\n  }}\n  loop {{ yield }}\n}}\nproc p() {{\n  emit A(x)\n}}"
        );
        let p = probe(&src);
        assert!(
            p.defects.is_empty() && p.diags.len() == 1 && p.diags[0].starts_with(code),
            "{value}: {:?} {:?}",
            p.diags,
            p.defects
        );
    }
}

// ---- random relay graphs -------------------------------------------------------

/// Random relay graphs mixing plain (`v`), transforming (`v + 0`) and
/// building (`[v, v]`) relays, dead ones (a handler of an event nothing
/// emits), typed and literal feeds (`x`, `w`, `1`, `300`), handlers spread
/// over actors and scenes, items shuffled. Each program is elaborated
/// twice and must give the same diagnostics; with no building relay no
/// "from its own binder" may appear and a D-ANNOTATION-NEEDED only for an
/// event no outside `emit` reaches; no checker defect where no relay is
/// dead (rv50 S3).
#[test]
fn rv51_random_mixed_relay_graphs() {
    let mut seed: u64 = 0x0051_c0de_7777;
    let mut next = |m: u64| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) % m
    };
    let mut bad: Vec<(&str, String)> = Vec::new();
    for round in 0..400 {
        let events = 2 + next(4) as usize;
        let mut items: Vec<String> = Vec::new();
        let mut fed = vec![false; events];
        let mut edges: Vec<(usize, usize)> = Vec::new();
        let mut building = false;
        for k in 0..(1 + next(6)) {
            let (a, b) = (next(events as u64) as usize, next(events as u64) as usize);
            edges.push((a, b));
            let value = match next(5) {
                0 | 1 => "v",
                2 | 3 => "v + 0",
                _ => {
                    building = true;
                    "[v, v]"
                }
            };
            let body = format!(
                "  on E{a}(v) {{\n    yield\n    emit E{b}({value})\n  }}\n  loop {{ yield }}\n"
            );
            items.push(if next(2) == 0 {
                format!("actor R{k} 8x8 {{\n{body}}}\n")
            } else {
                format!("scene R{k} {{\n{body}}}\n")
            });
        }
        for k in 0..next(4) {
            let e = next(events as u64) as usize;
            fed[e] = true;
            let v = ["x", "w", "1", "300"][next(4) as usize];
            items.push(format!("proc p{k}() {{\n  emit E{e}({v})\n}}\n"));
        }
        for i in (1..items.len()).rev() {
            let j = next(i as u64 + 1) as usize;
            items.swap(i, j);
        }
        let mut reached = fed.clone();
        loop {
            let mut grew = false;
            for &(a, b) in &edges {
                if reached[a] && !reached[b] {
                    reached[b] = true;
                    grew = true;
                }
            }
            if !grew {
                break;
            }
        }
        let src: String = items.concat();
        let p = probe(&src);
        let again = probe(&src);
        let emitted: Vec<bool> = (0..events)
            .map(|e| fed[e] || edges.iter().any(|&(_, b)| b == e))
            .collect();
        let dead = edges.iter().any(|&(a, _)| !emitted[a]);
        let capped = p.diags.iter().any(|d| d.contains("from its own binder"));
        let wrong_annotation = !building
            && p.diags.iter().any(|d| {
                d.starts_with("D-ANNOTATION-NEEDED [E")
                    && d["D-ANNOTATION-NEEDED [E".len()..]
                        .split(']')
                        .next()
                        .and_then(|n| n.parse::<usize>().ok())
                        .is_some_and(|n| reached[n])
            });
        let what = if p.diags != again.diags || p.defects != again.defects {
            "nondeterministic"
        } else if capped && !building {
            "capped with no building relay"
        } else if wrong_annotation {
            "annotation on a reached event"
        } else if !p.defects.is_empty() && !dead {
            "defects"
        } else {
            continue;
        };
        bad.push((
            what,
            format!(
                "round {round}:\n{src}\n{:?}\n{:?}\nagain {:?}",
                p.diags, p.defects, again.diags
            ),
        ));
    }
    let mut summary = String::new();
    for what in [
        "nondeterministic",
        "capped with no building relay",
        "annotation on a reached event",
        "defects",
    ] {
        let of: Vec<&String> = bad.iter().filter(|b| b.0 == what).map(|b| &b.1).collect();
        if let Some(first) = of.first() {
            summary.push_str(&format!("== {what}: {}\n{first}\n", of.len()));
        }
    }
    assert!(bad.is_empty(), "{summary}");
}

/// n building relays `on Fi(a) { emit G0([a, a]) }`, each fed `emit Fi(w)`,
/// into a chain of n plain relays G0 → G1 → … → Gn: a legal program (every
/// G is `u16[2]`). Each building relay's `emit` asked `Relays::reaches`
/// whether the chain carries `G0` back into `Fi`, a breadth-first search of
/// the whole chain each time, so the work was n·n; the search is now done
/// once per `emit` before the worklist, confined to the cycle the relay
/// could close (none here).
/// `value` is what each Fi relay passes: `[a, a]`, or `ar`, a global of
/// the same type, for the baseline with no search.
fn fan_into_chain(n: usize, value: &str) -> String {
    let mut s = String::from("var ar: u16[2] = [0, 0]\n");
    for i in 0..n {
        s.push_str(&format!(
            "actor F{i}r 8x8 {{\n  on F{i}(a) {{\n    yield\n    emit G0({value})\n  }}\n  loop {{ yield }}\n}}\nproc f{i}() {{\n  emit F{i}(w)\n}}\n"
        ));
    }
    for k in 0..n {
        s.push_str(&format!(
            "actor G{k}r 8x8 {{\n  on G{k}(g) {{\n    yield\n    emit G{}(g)\n  }}\n  loop {{ yield }}\n}}\n",
            k + 1
        ));
    }
    s.push_str(&format!(
        "actor End 8x8 {{\n  on G{n}(g) {{ w = g[0] }}\n  loop {{ yield }}\n}}\n"
    ));
    s
}

/// The fan-in above against its baseline (`ar` for `[a, a]`, no search),
/// at n = 1600 (8.9 s against 1.5 s before leaf qxjUwv, debug, load ~4).
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_rv51_a_fan_of_building_relays_into_a_chain_stays_linear() {
    let time = |s: String| {
        let t = std::time::Instant::now();
        let p = probe(&s);
        let secs = t.elapsed().as_secs_f64();
        assert!(
            p.diags.is_empty() && p.defects.is_empty(),
            "{:?} {:?}",
            p.diags,
            p.defects
        );
        secs
    };
    let n = 1600;
    let base = time(fan_into_chain(n, "ar"));
    let building = time(fan_into_chain(n, "[a, a]"));
    eprintln!("n={n}: baseline {base:.3}s, building {building:.3}s");
    assert!(
        building < base * 4.0,
        "baseline {base:.3}s, building {building:.3}s"
    );
}

/// A guard, green: the operations with literals that infer_event_relays.rs
/// ▸ carried counts as keeping their operand's type do keep it (a `let`
/// of each, written back to the operand's own type, is clean), so a class
/// joining them widens nothing silently.
#[test]
fn rv51_the_operations_carried_counts_keep_their_type() {
    for (decl, e) in [
        ("x", "x * 2"),
        ("x", "x * x"),
        ("f", "f * 2"),
        ("f", "f * f"),
        ("f", "f / 2"),
        ("x", "x / 2"),
        ("x", "x % 3"),
        ("x", "x & 3"),
        ("x", "x +| 1"),
        ("x", "x +% 1"),
        ("x", "x *% 2"),
        ("x", "x << 1"),
        ("x", "~x"),
        ("ok", "!ok"),
        ("ok", "ok && true"),
        ("f", "-f"),
    ] {
        let src = format!("proc p() {{\n  let q = {e}\n  {decl} = q\n}}");
        let p = probe(&src);
        assert!(
            p.diags.is_empty() && p.defects.is_empty(),
            "{e}: {:?} {:?}",
            p.diags,
            p.defects
        );
    }
}

// ---- F7: an early literal into a class is refused at itself --------------------

/// `emit A(300)` (line 6), the cycle A ⇄ B, then `emit B(x)` (line 20): the
/// class takes `u8` from `x`, and the literal does not fit. 04:30 refuses
/// emits that disagree "at the later one", and rv49 F4 (part 12 Revision
/// 16) made a literal before the typed `emit` refused at the typed one; for
/// a single event the code does so (rv50_early_literal_emits). In a class
/// it is refused at the literal, the earlier `emit`, naming :20, since
/// infer_events.rs clears a non-owning member's early literals.
#[test]
fn rv51_an_early_literal_into_a_class_is_refused_at_the_later_emit() {
    // Rewritten (rulings ▸ Sixty-seventh round 1): `emit B(x)` types B, A
    // takes B's `u8` along the relay at :15, and every other `emit` of A is
    // then checked against it: the literal is refused at itself, naming
    // the relay that typed A.
    let src = format!("proc p() {{\n  emit A(300)\n}}\n{CYC}proc q() {{\n  emit B(x)\n}}");
    let p = probe(&src);
    assert!(
        p.diags.len() == 1
            && p.diags[0].starts_with(
                "D-EMIT-MISMATCH [300] emit A passes 300 as value 1, and the emit at :15 passes u8"
            ),
        "{:?}",
        p.diags
    );
}

// ---- F8: a self-building value's provisional type cascades -------------------

/// `on A(a, b) { emit A(b, [b, b]) }` with `emit A(x, w)`: value 2 has no
/// one type (D-ANNOTATION-NEEDED, right), so its binder `b` reads Unknown
/// (part 12 Revision 15), and an Unknown value agrees with anything
/// (04:30): value 1 is then typed by `x` alone. The code also types value 1
/// from `b`'s provisional `u16` (the outside `w`) and adds D-EMIT-MISMATCH
/// at `x`, a second report of the one fault.
#[test]
fn rv51_a_self_building_value_is_one_report() {
    // Rewritten (rulings ▸ Sixty-seventh round 1): `emit A(x, w)` types A
    // at once, and the relay is checked at each value: `b` is no `u8`, and
    // `[b, b]` no `u16`; nothing reaches the outside `emit`.
    let src = "scene S {\n  on A(a, b) {\n    yield\n    emit A(b, [b, b])\n  }\n  loop { yield }\n}\nproc p() {\n  emit A(x, w)\n}";
    let p = probe(src);
    assert!(
        p.defects.is_empty()
            && p.diags.len() == 2
            && p.diags[0].starts_with("D-EMIT-MISMATCH [b]")
            && p.diags[1].starts_with("D-TYPE-MISMATCH [[b, b]]"),
        "{:?} {:?}",
        p.diags,
        p.defects
    );
}

/// The same with the relay carrying the self-built event's binder on to
/// another event, B, typed by its own later outside `emit B(w)`: the code
/// types B `u8` from `a`'s provisional type (the outside `emit A(x)`) and
/// refuses the correct `emit B(w)` as D-EMIT-MISMATCH.
#[test]
fn rv51_a_relay_out_of_a_self_built_event_is_no_mismatch() {
    // Rewritten (rulings ▸ Sixty-seventh round 1): the outside `emit`s type
    // A and B at once; the relays are refused at themselves, `emit B(w)`
    // never.
    let src = "scene S {\n  on A(a) {\n    yield\n    emit A([a, a])\n    emit B(a)\n  }\n  on B(b) { w = b }\n  loop { yield }\n}\nproc p() {\n  emit A(x)\n  emit B(w)\n}";
    let p = probe(src);
    assert!(
        p.defects.is_empty()
            && p.diags.len() == 2
            && p.diags[0].starts_with("D-TYPE-MISMATCH [[a, a]]")
            && p.diags[1].starts_with("D-EMIT-MISMATCH [a] emit B passes u8"),
        "{:?} {:?}",
        p.diags,
        p.defects
    );
}

/// A doc comment and a title that say "game" do not move the second
/// manifest's report off its keyword.
#[test]
fn rv51_a_second_manifest_with_game_in_its_text() {
    let src = "game A { edition: 1 }\n// the game\ngame B { title: \"game\", edition: 1 }\nscene S {\n  wait 1\n}\nstart S";
    let p = probe(src);
    assert!(
        p.diags.len() == 1 && p.diags[0].starts_with("D-MEMBER-TWICE [game]"),
        "{:?}",
        p.diags
    );
}

// ---- random relay graphs through locals and ifs (leaf qxjUwv) ---------------

/// As `rv51_random_mixed_relay_graphs`, each relay written through the
/// forms the fix follows a value through, or one it does not count as
/// plain: a `let`, an `if` of the binder twice, a `var` written twice with
/// the binder, a `var` of a global then the binder, `min(v, v)`, an `if`
/// with a literal arm, and a building `[t, t]` through a local. The same
/// checks: deterministic, no "from its own binder" with no building relay,
/// no D-ANNOTATION-NEEDED on an event an outside `emit` reaches, and no
/// checker defect where no relay is dead.
#[test]
fn rv51_random_relay_graphs_through_locals_and_ifs() {
    let mut seed: u64 = 0x0051_f10e_2222;
    let mut next = |m: u64| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) % m
    };
    let mut bad: Vec<(&str, String)> = Vec::new();
    for round in 0..300 {
        let events = 2 + next(4) as usize;
        let mut items: Vec<String> = Vec::new();
        let mut fed = vec![false; events];
        let mut edges: Vec<(usize, usize)> = Vec::new();
        let mut building = false;
        for k in 0..(1 + next(6)) {
            let (a, b) = (next(events as u64) as usize, next(events as u64) as usize);
            edges.push((a, b));
            let body = match next(8) {
                0 => format!("let t = v\n    emit E{b}(t)"),
                1 => format!("let t = if ok {{ v }} else {{ v }}\n    emit E{b}(t)"),
                2 => format!("var t = v\n    t = v + 0\n    emit E{b}(t)"),
                3 => format!("var t = w\n    t = v\n    emit E{b}(t)"),
                4 => format!("emit E{b}(min(v, v))"),
                5 => format!("emit E{b}(if ok {{ v }} else {{ 0 }})"),
                6 => {
                    building = true;
                    format!("let t = [v, v]\n    emit E{b}(t)")
                }
                _ => format!("emit E{b}(v)"),
            };
            let body =
                format!("  on E{a}(v) {{\n    yield\n    {body}\n  }}\n  loop {{ yield }}\n");
            items.push(if next(2) == 0 {
                format!("actor R{k} 8x8 {{\n{body}}}\n")
            } else {
                format!("scene R{k} {{\n{body}}}\n")
            });
        }
        for k in 0..next(4) {
            let e = next(events as u64) as usize;
            fed[e] = true;
            let v = ["x", "w", "1", "300"][next(4) as usize];
            items.push(format!("proc p{k}() {{\n  emit E{e}({v})\n}}\n"));
        }
        for i in (1..items.len()).rev() {
            let j = next(i as u64 + 1) as usize;
            items.swap(i, j);
        }
        let mut reached = fed.clone();
        loop {
            let mut grew = false;
            for &(a, b) in &edges {
                if reached[a] && !reached[b] {
                    reached[b] = true;
                    grew = true;
                }
            }
            if !grew {
                break;
            }
        }
        let src: String = items.concat();
        let p = probe(&src);
        let again = probe(&src);
        let emitted: Vec<bool> = (0..events)
            .map(|e| fed[e] || edges.iter().any(|&(_, b)| b == e))
            .collect();
        let dead = edges.iter().any(|&(a, _)| !emitted[a]);
        let capped = p.diags.iter().any(|d| d.contains("from its own binder"));
        let wrong_annotation = !building
            && p.diags.iter().any(|d| {
                d.starts_with("D-ANNOTATION-NEEDED [E")
                    && d["D-ANNOTATION-NEEDED [E".len()..]
                        .split(']')
                        .next()
                        .and_then(|n| n.parse::<usize>().ok())
                        .is_some_and(|n| reached[n])
            });
        let what = if p.diags != again.diags || p.defects != again.defects {
            "nondeterministic"
        } else if capped && !building {
            "capped with no building relay"
        } else if wrong_annotation {
            "annotation on a reached event"
        } else if !p.defects.is_empty() && !dead {
            "defects"
        } else {
            continue;
        };
        bad.push((
            what,
            format!(
                "round {round}:\n{src}\n{:?}\n{:?}\nagain {:?}",
                p.diags, p.defects, again.diags
            ),
        ));
    }
    let mut summary = String::new();
    for what in [
        "nondeterministic",
        "capped with no building relay",
        "annotation on a reached event",
        "defects",
    ] {
        let of: Vec<&String> = bad.iter().filter(|b| b.0 == what).map(|b| &b.1).collect();
        if let Some(first) = of.first() {
            summary.push_str(&format!("== {what}: {}\n{first}\n", of.len()));
        }
    }
    assert!(bad.is_empty(), "{summary}");
}
