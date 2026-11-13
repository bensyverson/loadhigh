//! Review rv54's probes of aed11ce: event relay detection through locals
//! (core_lang/elab/infer_event_flow.rs, infer_event_writes.rs), the
//! rotation backstop (infer_events.rs, infer_event_types.rs) and the
//! classes it joins (infer_event_classes.rs). Each probe asserted what
//! 04:30, part 12 ▸ Inference that stays ▸ Event payloads (Revisions 14
//! to 25) or the rulings say; rulings ▸ Sixty-seventh round 1 replaced the
//! fixed point the backstop chased (payloads typed once along the relays,
//! then every relay checked), so the probes whose verdict the ruling
//! changed now assert its verdict, each saying why (leaf `omQZhc`).
// file-length: exempt (one review's probes, each red one a finding's reproduction)

use super::core_elab_stmts::probe;

/// The elaborator's diagnostics on `src`, no checker defect, each cut
/// before the line it names (`the emit at :N`), so programs that differ
/// only in their length compare.
fn answer(src: &str) -> Vec<String> {
    let p = probe(src);
    assert!(p.defects.is_empty(), "{:?}\n{src}", p.defects);
    p.diags
        .iter()
        .map(|d| {
            d.split(", and the emit at :")
                .next()
                .unwrap_or("")
                .to_owned()
        })
        .collect()
}

fn clean(src: &str) {
    let p = probe(src);
    assert!(
        p.diags.is_empty() && p.defects.is_empty(),
        "{:?} {:?}\n{src}",
        p.diags,
        p.defects
    );
}

/// A legal cycle that builds a value one way and takes it apart the other
/// (`A` is `u16`, `B` is `u16[2]`), with `n` building relays `on A(a) {
/// emit B([a, a]) }` in `n` actors, A typed first by its literal's
/// fallback (`u8`) and then by a later `emit A(q)` of a `u16` that only
/// the fallback of Q types. Each building relay re-records B once when A
/// moves from `u8` to `u16`.
fn many_building(n: usize) -> String {
    let mut s = String::new();
    for i in 0..n {
        s.push_str(&format!(
            "actor K{i} 8x8 {{\n  on A(a) {{\n    yield\n    emit B([a, a])\n  }}\n  loop {{ yield }}\n}}\n"
        ));
    }
    s.push_str("scene S {\n  on Q(q) {\n    yield\n    emit A(q)\n  }\n  on B(b) {\n    yield\n    emit A(b[0])\n  }\n  loop { yield }\n}\nproc p() {\n  emit A(1)\n  emit Q(300)\n}\n");
    s
}

/// `n` plain relays `on A(a) { emit B(a) }`, on no cycle, with A typed
/// first by its literal's fallback (`u8`), then by more literals (`u16`),
/// then by a typed `emit` of an `i16`, each step a drain later: each relay
/// re-records B twice.
fn many_plain(n: usize) -> String {
    let mut s = String::from("var k: i16 = 0\n");
    for i in 0..n {
        s.push_str(&format!(
            "actor K{i} 8x8 {{\n  on A(a) {{\n    yield\n    emit B(a)\n  }}\n  loop {{ yield }}\n}}\n"
        ));
    }
    s.push_str("scene S {\n  on Q(q) {\n    yield\n    emit A(if q > 0 { 300 } else { 1 })\n    emit R(if q > 0 { 1 } else { 2 })\n  }\n  on R(r) {\n    yield\n    emit A(if r > 0 { k } else { k })\n  }\n  loop { yield }\n}\nproc p() {\n  emit A(1)\n  emit Q(1)\n}\n");
    s
}

/// A's typed value (`k`) comes only through relays that literals feed, so
/// A's own literal types it `u8` first, and each relay is then checked
/// (Sixty-seventh round 1): the `if` relay's 300 and the `k` relay's `i16`
/// are refused at themselves, where 04:30's fixed point typed A `i16`.
#[test]
fn few_plain_relays_settle() {
    assert_eq!(
        answer(&many_plain(2)),
        [
            "D-EMIT-MISMATCH [300] emit A passes 300 as value 1",
            "D-EMIT-MISMATCH [k] emit A passes i16 as value 1",
            "D-EMIT-MISMATCH [k] emit A passes i16 as value 1",
        ]
    );
}

/// F2: the same summed count meets the cap (`units.emits + ROTATING`,
/// infer_event_types.rs ▸ `record`, `self.rechanged[i] >= cap`): sixteen
/// plain relays on no cycle, each re-recording B twice as A goes `u8`,
/// `u16`, `i16`, exceed the program's count of `emit`s plus four, and the
/// legal program is D-ANNOTATION-NEEDED "builds its value from its own
/// binder" (two relays are clean).
// Rewritten (Sixty-seventh round 1): no cap is left to meet, so sixteen
// relays give what two do.
#[test]
fn many_plain_relays_settle() {
    assert_eq!(answer(&many_plain(16)), answer(&many_plain(2)));
}

/// rv51's four-event cycle E1 → E3 → E0 → E4 → E1 of relays that keep
/// their type without being plain, fed by literals of two sizes (it
/// rotates, and the backstop joins it into a class typed `u16`), with E1
/// given a second value, a `u8` cast from E4's binder, that E1's relay
/// reads in its condition `cond`.
fn rotating_with_index(cond: &str) -> String {
    let relay = |owner: &str, on: &str, body: &str| {
        format!(
            "actor {owner} 8x8 {{\n  on {on} {{\n    yield\n    {body}\n  }}\n  loop {{ yield }}\n}}\n"
        )
    };
    format!(
        "{}{}{}{}proc p0() {{\n  emit E1(300, 1)\n}}\nproc p1() {{\n  emit E4(300)\n}}\nproc p2() {{\n  emit E0(1)\n}}",
        relay("R4", "E4(v)", "emit E1(min(v, v), v as u8)"),
        relay(
            "R2",
            "E1(v, i)",
            &format!("emit E3(if {cond} {{ min(v, v) }} else {{ min(v, v) }})")
        ),
        relay("R5", "E0(v)", "emit E4(min(v, v))"),
        relay("R3", "E3(v)", "emit E0(min(v, v))"),
    )
}

/// No typed value reaches the cycle's first values, so literals of two
/// sizes type E1, E4 and E0 each by its own (`u16`, `u16`, `u8`), E3 takes
/// E1's `u16` along R2, and the relays into E4 and E0 are the mismatches
/// (Sixty-seventh round 1; no class pools the literals).
#[test]
fn a_rotating_cycle_beside_a_cast_value_settles() {
    assert_eq!(
        answer(&rotating_with_index("ok")),
        [
            "D-EMIT-MISMATCH [min(v, v)] emit E4 passes u8 as value 1",
            "D-EMIT-MISMATCH [min(v, v)] emit E0 passes u16 as value 1",
        ]
    );
}

/// F5: the backstop joins the rotating position with every binder the
/// relay reads that lies on one cycle of relays with it
/// (infer_events.rs ▸ `Inferring::backstop`, `on_one_cycle`, a strongly
/// connected component of every relay), so E1's second value, read only
/// in R2's condition, joins the `u16` class, and its one typed `emit`,
/// `v as u8`, is a D-EMIT-MISMATCH: a legal program (E1.1 is `u8`, the
/// literal `1` fits) refused. Revision 25 states the join this way; it is
/// no fixed point of 04:30 here.
// Rewritten (Sixty-seventh round 1): nothing is joined, so a value read
// only in a condition changes nothing; E1's second value is the cast's `u8`.
#[test]
fn a_rotating_cycle_whose_relay_reads_a_cast_value_settles() {
    assert_eq!(
        answer(&rotating_with_index("i > 0")),
        answer(&rotating_with_index("ok"))
    );
}

/// A typed `let` whose value is refused keeps its written type (it is
/// known: no Unknown to silence anything), so a later fault at a use of
/// the local is its own error, as today's checker reports it; the
/// elaborator poisons the binder on any error in the value
/// (stmts.rs ▸ `let_stmt`, `.inspect_err(|_| self.poison_binders(pattern))`)
/// and hides it (F3).
#[test]
fn a_typed_let_refused_keeps_its_type() {
    for (src, second) in [
        (
            "proc p() {\n  let t: u8 = w\n  let s: bool = t\n}",
            "expected bool in local s",
        ),
        (
            "proc p() {\n  var t: u8 = w\n  t = f\n}",
            "expected u8 in local t",
        ),
    ] {
        let p = probe(src);
        assert!(
            p.defects.is_empty()
                && p.diags.iter().any(|d| d.starts_with("D-NARROWING"))
                && p.diags.iter().any(|d| d.contains(second)),
            "{src}: {:?} {:?}",
            p.diags,
            p.defects
        );
    }
}

/// A cast at an `emit` is the way to write a payload's type (rulings ▸
/// Sixty-sixth round 2), and the D-ANNOTATION-NEEDED remedy says so:
/// `write the type: emit B(a as T)`. A plain relay cycle A ⇄ B beside the
/// cast `emit B(a as u16)` (or `emit A(b as u16)`) is legal, both `u16`;
/// infer_events.rs ▸ `capture_emit` makes every non-plain `emit` that
/// reads a binder of its own class type nothing ("a cycle the backstop
/// joined"), the cast included, so the program is refused with the very
/// remedy it already follows (F4; new in aed11ce: the parent made only a
/// plain relay type nothing).
#[test]
fn a_cast_in_a_relay_cycle_types_it() {
    for (on_a, on_b) in [
        ("emit B(a)\n    emit B(a as u16)", "emit A(b)"),
        ("emit B(a)", "emit A(b)\n    emit A(b as u16)"),
    ] {
        clean(&format!(
            "scene S {{\n  on A(a) {{\n    yield\n    {on_a}\n  }}\n  on B(b) {{\n    yield\n    {on_b}\n  }}\n  loop {{ yield }}\n}}"
        ));
    }
}

/// The same cycle with an outside `emit A(x)` of a `u8` after the cast:
/// the class's typed `emit`s are the cast (:9) and `emit A(x)` (:18), so
/// the later one, `emit A(x)`, is the D-EMIT-MISMATCH (Revision 25:
/// "inside a class the later one is the later typed emit"); it is
/// reported at the cast (F4).
// Rewritten (Sixty-seventh round 1): the cast types B `u16` and `emit A(x)`
// types A `u8`, each at once, so the two relays are the mismatches.
#[test]
fn a_cast_in_a_relay_cycle_is_the_earlier_typed_emit() {
    let src = "scene S {\n  on A(a) {\n    yield\n    emit B(a)\n    emit B(a as u16)\n  }\n  on B(b) {\n    yield\n    emit A(b)\n  }\n  loop { yield }\n}\nproc p() {\n  emit A(x)\n}";
    assert_eq!(
        answer(src),
        [
            "D-EMIT-MISMATCH [a] emit B passes u8 as value 1",
            "D-EMIT-MISMATCH [b] emit A passes u16 as value 1",
        ]
    );
}

/// `d * 1` with `d: Dir` is a `v2` (03 ▸ Enums: `Dir` converts to a unit
/// `v2` under `*` beside a scalar), but infer_event_flow.rs counts any
/// operation with literals as keeping its operand's type, so `on A(d) {
/// emit A(d * 1) }` is a plain self-relay, a class typed by the outside
/// `emit A(Dir.up)`. 04:30: the relay is the earliest `emit` and types A
/// as `v2`, which it keeps (`v2 * 1`), so the one fixed point refuses the
/// later `emit A(Dir.up)`; the elaborator refuses the relay instead (F8;
/// today's checker words it the same, and the program is illegal either
/// way: only the site is wrong).
// Rewritten (Sixty-seventh round 1): no relay is "plain" any more; the
// outside `emit A(Dir.up)` types A and the relay's `v2` is refused at itself.
#[test]
fn a_dir_times_a_literal_is_no_plain_relay() {
    let src = "scene S {\n  on A(d) {\n    yield\n    emit A(d * 1)\n  }\n  loop { yield }\n}\nproc p() {\n  emit A(Dir.up)\n}";
    assert_eq!(
        answer(src),
        ["D-EMIT-MISMATCH [d * 1] emit A passes v2 as value 1"]
    );
}

/// A ring of `n` relays E0 → E1 → … → E(n-1) → E0 written `body` (with
/// `{to}` for the next event), fed by `emit E0(w)`.
fn ring(n: usize, body: &str) -> String {
    let mut s = String::new();
    for i in 0..n {
        let to = format!("E{}", (i + 1) % n);
        s.push_str(&format!(
            "actor K{i} 8x8 {{\n  on E{i}(v) {{\n    yield\n    {}\n  }}\n  loop {{ yield }}\n}}\n",
            body.replace("{to}", &to)
        ));
    }
    s.push_str("proc p() {\n  emit E0(w)\n}\n");
    s
}

/// rv51's four-event cycle E1 → E3 → E0 → E4 → E1 of relays written
/// `body`, fed by `emit E1(300)`, `emit E4(300)`, `emit E0(1)`, its relays
/// declared in the order `order` (indexes into R4, R2, R5, R3).
fn cycle_in_order(body: &str, order: [usize; 4]) -> String {
    let relays = [
        ("R4", "E4", "E1"),
        ("R2", "E1", "E3"),
        ("R5", "E0", "E4"),
        ("R3", "E3", "E0"),
    ];
    let mut s = String::new();
    for k in order {
        let (owner, on, to) = relays[k];
        s.push_str(&format!(
            "actor {owner} 8x8 {{\n  on {on}(v) {{\n    yield\n    {}\n  }}\n  loop {{ yield }}\n}}\n",
            body.replace("{to}", to)
        ));
    }
    s.push_str("proc p0() {\n  emit E1(300)\n}\nproc p1() {\n  emit E4(300)\n}\nproc p2() {\n  emit E0(1)\n}");
    s
}

/// rv51_fixes ▸ `a_literal_fed_cycle_of_relays_that_are_not_plain_settles`
/// holds for rv51's declaration order, where the worklist rotates the
/// types and the backstop joins the cycle into a class typed `u16` by its
/// literals. Declared in the cycle's own order the worklist does not
/// rotate: E0's literal fallback `u8` runs around the cycle once and
/// settles, each `300` then a D-EMIT-MISMATCH. The plain spelling
/// (`emit {to}(v)`) is a class from the start and clean in every order.
/// So which programs the backstop rescues depends on the order the
/// relays are declared in (and on the worklist's path), where Revision
/// 25 says the class is the cycle's answer (F6).
// Rewritten (Sixty-seventh round 1): one answer in every order and either
// spelling: each literal types its own event and the relays into E4 and E0
// are the mismatches.
#[test]
fn a_literal_fed_cycle_settles_in_any_declaration_order() {
    for (body, value) in [("emit {to}(v)", "v"), ("emit {to}(min(v, v))", "min(v, v)")] {
        for order in [[0, 1, 2, 3], [1, 3, 2, 0], [2, 0, 1, 3], [3, 2, 0, 1]] {
            let mut got = answer(&cycle_in_order(body, order));
            got.sort();
            assert_eq!(
                got,
                [
                    format!("D-EMIT-MISMATCH [{value}] emit E0 passes u16 as value 1"),
                    format!("D-EMIT-MISMATCH [{value}] emit E4 passes u8 as value 1"),
                ],
                "{body} {order:?}"
            );
        }
    }
}

fn time(src: &str) -> f64 {
    let t = std::time::Instant::now();
    let p = probe(src);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert!(p.diags.is_empty(), "{:?}", &p.diags[..p.diags.len().min(3)]);
    t.elapsed().as_secs_f64()
}

/// One cycle of n plain relays is one class of n values; each relay's
/// captured `emit` repools its event's classes (infer_events.rs ▸
/// `infer_events`, `classes.repool(…, Some(&event), false)`), and
/// `Classes::pool` walks every member of the class, so the inference is
/// n·n (release: n = 500 0.10 s, 2,000 1.32 s, 4,000 5.1 s). A ring of
/// relays that are not plain (`min(v, v)`, through `t[0]`) has no class
/// and stays linear (ratio 4.4 for 4× n). The parent commit's
/// `Relays::pool` walked the members the same way: not new in aed11ce.
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_rv54_a_ring_of_plain_relays_stays_linear() {
    let small = time(&ring(250, "emit {to}(v)"));
    let large = time(&ring(1000, "emit {to}(v)"));
    let free_small = time(&ring(250, "emit {to}(min(v, v))"));
    let free_large = time(&ring(1000, "emit {to}(min(v, v))"));
    eprintln!(
        "plain: 250 {small:.3}s, 1000 {large:.3}s; min: 250 {free_small:.3}s, 1000 {free_large:.3}s"
    );
    assert!(
        large / small < 8.0,
        "plain ring: 250 {small:.3}s, 1000 {large:.3}s"
    );
}

/// No typed value reaches A or Q, so their literals type them together
/// (`u8`, `u16`; Sixty-seventh round 1), B is `u8[2]`, and the relay `emit
/// A(q)` of Q's `u16` is the one mismatch: a relay never widens the type a
/// position was given.
#[test]
fn three_building_relays_in_a_legal_cycle_settle() {
    assert_eq!(
        answer(&many_building(3)),
        ["D-EMIT-MISMATCH [q] emit A passes u16 as value 1"]
    );
}

/// F1: `EventTypes::rechanged` counts per position, summed over every
/// `emit`, not per `emit` as Revision 25 says ("a position an `emit`
/// re-types at its own place four times"; infer_event_types.rs ▸
/// `record`, `self.rechanged[i] += 1`), so four relays that each
/// re-record B once as A settles reach `ROTATING`, and the backstop joins
/// A.0 and B.0 into one class though nothing rotates; the class's one
/// type then refuses each `[a, a]`, and `b[0]` is a checker defect.
// Rewritten (Sixty-seventh round 1): nothing counts re-types, so four
// relays give what three do.
#[test]
fn four_building_relays_in_a_legal_cycle_settle() {
    assert_eq!(answer(&many_building(4)), answer(&many_building(3)));
}
