//! Review rv49's probes of compound widening, the manifest's and a scene's
//! map's typing (commit 35c3dd2) and rv48's inference fixes (bb9ef7a). Each
//! probe asserts what the design or today's checker says.

use super::core_elab_stmts::{DECLS, probe};

/// Today's checker's error diagnostics.
fn old_diags(src: &str) -> Vec<String> {
    let src = format!("{DECLS}{src}\n");
    let p = ldh_syntax::check("t.ldh", &src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    ldh_check::check(&[p])
        .diagnostics
        .iter()
        .filter(|d| d.code.name().starts_with("D-"))
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

// ---- compound widening ------------------------------------------------------

/// `clamp(v, lo, hi)` desugars to `min(max(v, lo), hi)` whose inner `max`
/// call has a hidden-copy origin (desugar/args.rs ▸ clamp). Rulings ▸
/// Sixty-fourth round 1 widens only `x op= y`; `max`'s arguments meet as
/// `+`'s operands do and two integer types are D-MIXED-TYPES, as today's
/// checker says.
#[test]
fn rv49_clamps_inner_max_does_not_widen_as_a_compound() {
    let src = "proc go() {\n  w = clamp(w, x, 300)\n}";
    let old = old_diags(src);
    let p = probe(src);
    assert!(
        p.diags.iter().any(|d| d.starts_with("D-MIXED-TYPES")),
        "old: {old:?}\nnew: {:?}\nprogram: {:?}",
        p.diags,
        p.program
    );
}

// ---- emit ---------------------------------------------------------------------

/// The new event names and types from the printed typed AST, as
/// `E0(u16)` words.
fn new_events(printed: &str) -> String {
    let mut v: Vec<String> = printed
        .lines()
        .filter_map(|l| l.strip_prefix("event "))
        .map(str::to_owned)
        .collect();
    v.sort();
    v.join(" ")
}

/// A literal that does not fit, in an `emit` earlier than the typed one
/// that types the value: 04:30 says `emit`s that disagree are
/// D-EMIT-MISMATCH "at the later one", and today's checker reports at the
/// typed `emit` on line 11, naming the literal's line 10 ("emit E passes
/// u8 as value 1, and the emit at :10 passes 300").
#[test]
fn rv49_a_literal_before_the_typing_emit_is_refused_at_the_later_emit() {
    let src = "actor H 8x8 {\n  on E(v) { w = v }\n  loop { yield }\n}\n\
proc e() {\n  emit E(300)\n  emit E(x)\n}";
    let old = old_diags(src);
    let new = probe(src).diags;
    assert_eq!(old.len(), 1, "{old:?}");
    assert_eq!(new.len(), 1, "{new:?}");
    let message = old[0].trim_start_matches("D-EMIT-MISMATCH ");
    assert!(
        new[0].starts_with("D-EMIT-MISMATCH [x]") && new[0].contains(message),
        "old {old:?}\nnew {new:?}"
    );
}

/// The same with two values, the literal second: the later, typed `emit`
/// is the one refused, naming the literal's value number and line.
#[test]
fn rv49_a_literal_second_value_is_refused_at_the_later_emit() {
    let src = "actor H 8x8 {\n  on E(v, u) { w = v }\n  loop { yield }\n}\n\
proc e() {\n  emit E(w, 300)\n  emit E(w, x)\n}";
    let old = old_diags(src);
    let new = probe(src).diags;
    assert_eq!(old.len(), 1, "{old:?}");
    assert_eq!(new.len(), 1, "{new:?}");
    let message = old[0].trim_start_matches("D-EMIT-MISMATCH ");
    assert!(
        new[0].starts_with("D-EMIT-MISMATCH [x]") && new[0].contains(message),
        "old {old:?}\nnew {new:?}"
    );
}

/// An `emit` of another count still types its values: today's checker
/// types them before it compares the count (events.rs ▸ `vals`) and gives
/// both.
#[test]
fn rv49_an_emit_of_another_count_still_judges_its_values() {
    let src = "actor H 8x8 {\n  on E(v, u) { w = v }\n  loop { yield }\n}\n\
proc e() {\n  emit E(w, w)\n  emit E(w + x)\n}";
    let old = old_diags(src);
    assert!(
        old.iter().any(|d| d.starts_with("D-MIXED-TYPES")),
        "{old:?}"
    );
    let new = probe(src).diags;
    assert!(
        new.iter().any(|d| d.starts_with("D-MIXED-TYPES")),
        "old {old:?}\nnew {new:?}"
    );
}

/// A legal chain built to make one `emit` change its type at its own rank
/// many times: X0 ← X1 ← … ← Xm by relays, each Xi also emitted with a
/// literal (1 or 300 alternately), so the literal fallback types each Xi
/// at once (u8 or u16) and the relays then carry Xm's u16 down one link at
/// a time, and E ← X0 sees each wave. 04:30 and Revision 98: Xm is u16
/// (300), each Xi takes its relay's value, u16, and every literal fits.
/// The order puts the relays nearest E first.
#[test]
fn rv49_a_long_literal_relay_chain_types_every_link() {
    for m in [3usize, 12, 40] {
        let mut s = String::from("actor H 8x8 {\n  on E(v) { w = v }\n  loop { yield }\n}\n");
        s.push_str("actor R 8x8 {\n  on X0(v) { emit E(v) }\n  loop { yield }\n}\n");
        for i in 0..m {
            let next = i + 1;
            s.push_str(&format!(
                "actor R{i} 8x8 {{\n  on X{next}(v) {{ emit X{i}(v) }}\n  loop {{ yield }}\n}}\n"
            ));
        }
        for i in 0..=m {
            let lit = if (m - i) % 2 == 0 { "300" } else { "1" };
            s.push_str(&format!("proc p{i}() {{\n  emit X{i}({lit})\n}}\n"));
        }
        // Rewritten (rulings ▸ Sixty-seventh round 1): no typed value
        // reaches the chain, so each Xi takes its own literal's type, and
        // every relay between two sizes, all m of them, is refused at
        // itself; nothing re-types, whatever m is.
        let p = probe(&s);
        assert!(
            p.defects.is_empty()
                && p.diags.len() == m
                && p.diags.iter().all(|d| d.starts_with("D-EMIT-MISMATCH [v]")),
            "m={m}: diags {:?} defects {:?}\n{}",
            p.diags,
            p.defects,
            new_events(&p.program.clone().unwrap_or_default())
        );
    }
}

// ---- event inference: cost --------------------------------------------------------

/// Seconds the elaborator takes on `src` (best of two), refused or not.
fn secs_any(src: &str) -> f64 {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}", &p.errors()[..1]);
    let files = [p];
    (0..2)
        .map(|_| {
            // The probe elaborates whatever today's checker says, as shadow
            // mode does; `check` alone skips a program it refuses.
            let t = std::time::Instant::now();
            let _ = ldh_check::core_lang::debug::elaborated(&files);
            t.elapsed().as_secs_f64()
        })
        .fold(f64::MAX, f64::min)
}

/// `n` relays `on Xi(v) { emit E(v) }` in source order, the `emit Xi(…)`
/// that type them in reverse order and alternating `u16`/`u8`, and `k`
/// handlers of E that each hold an `emit`: each of E's n moves to an
/// earlier `emit` changes its type, and a re-run of all k handlers per
/// change would be n·k quiet runs for a program of n + k bodies.
fn relay_storm(n: usize, k: usize) -> String {
    let mut s = String::from("var w: u16 = 0\nvar x: u8 = 0\n");
    for j in 0..k {
        s.push_str(&format!(
            "actor H{j} 8x8 {{\n  on E(v) {{ emit F(v) }}\n  loop {{ yield }}\n}}\n"
        ));
    }
    for i in 0..n {
        s.push_str(&format!(
            "actor R{i} 8x8 {{\n  on X{i}(v) {{ emit E(v) }}\n  loop {{ yield }}\n}}\n"
        ));
    }
    for i in (0..n).rev() {
        let v = if i % 2 == 0 { "w" } else { "x" };
        s.push_str(&format!("proc p{i}() {{\n  emit X{i}({v})\n}}\n"));
    }
    s
}

/// At review: n=k=200 0.355 s, n=k=800 4.702 s (13x for 4x the bodies);
/// with a changed event's handlers re-run once the queue drains, 0.084 s
/// and 0.335 s.
#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_rv49_a_relay_storm_stays_linear() {
    let per = |n: usize| {
        let t = secs_any(&relay_storm(n, n));
        eprintln!("n=k={n}: {t:.3}s");
        t / (2 * n) as f64
    };
    let (small, big) = (per(200), per(800));
    assert!(
        big < small * 2.0,
        "per body: n=200 {small:e}, n=800 {big:e}"
    );
}

// ---- a failed place ---------------------------------------------------------------

/// After a failed place, a tuple or `rand(a, b)` value's own error is
/// still said: only the D-ANNOTATION-NEEDED a bare `(1, 2)` would draw is
/// kept off (rv48 F4); `w + x` inside the tuple and `rand(w, x)`'s typed
/// bounds are independent errors today's checker reports beside the
/// place's (D-MIXED-TYPES).
#[test]
fn rv49_a_tuples_own_error_is_said_after_a_failed_place() {
    for s in [
        "p.nope = (w + x, 1)",
        "K = (w + x, 1)",
        "p.nope = rand(w, x)",
    ] {
        let src = format!("let K: v2 = (0, 0)\nvar p: v2 = (0, 0)\nproc go() {{\n  {s}\n}}");
        let old = old_diags(&src);
        assert!(
            old.iter().any(|d| d.starts_with("D-MIXED-TYPES")),
            "{old:?}"
        );
        let new = probe(&src).diags;
        assert!(
            new.iter().any(|d| d.starts_with("D-MIXED-TYPES")),
            "{s}\nold {old:?}\nnew {new:?}"
        );
    }
}

/// What only the failed place could type still adds nothing to the
/// place's one report, inside a tuple too (rv48 F4 kept).
#[test]
fn rv49_a_value_only_its_place_could_type_stays_quiet_after_a_failed_place() {
    for s in [
        "p.nope = rand(1, 5)",
        "p.nope = (1, (2, 3))",
        "p.nope = (.left, 1)",
        "p.nope = .left",
    ] {
        let src = format!("var p: v2 = (0, 0)\nproc go() {{\n  {s}\n}}");
        let new = probe(&src).diags;
        assert!(
            new.len() == 1 && new[0].starts_with("D-UNKNOWN-NAME"),
            "{s}\n{new:?}"
        );
    }
}
