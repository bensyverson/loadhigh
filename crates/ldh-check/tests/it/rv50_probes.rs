//! Review rv50's probes of `is` on an enum and untyped relay payloads
//! (commit 47b35bf) and rv49's fixes (0e8b35c). Each probe asserts what
//! the rulings, the design or today's checker says. `old_diags` is today's
//! checker only without `--features ldh-check/core-typing`: under shadow
//! mode `ldh_check::check` also carries the elaborator's judges.
// file-length: exempt (one review's probes, each red one a finding's reproduction)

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

const SIGNED: &str = "var s8: i8 = 0\nvar s16: i16 = 0\nvar u32v: u32 = 0\n";

// ---- compound widening ------------------------------------------------------

/// Rulings ▸ Sixty-fourth round 1: `x op= y` widens a narrower integer `y`
/// when `x`'s type holds all of `y`'s values, through every one-type
/// compound operator.
#[test]
fn rv50_compound_widening_accepts_what_the_place_holds() {
    for s in [
        "w += x",
        "w -= x",
        "w *= x",
        "w /= x",
        "w %= x",
        "w &= x",
        "w |= x",
        "w ^= x",
        "s16 += x",
        "s16 -= s8",
        "u32v += w",
        "u32v -= x",
    ] {
        let src = format!("{SIGNED}proc go() {{\n  {s}\n}}");
        let p = probe(&src);
        assert!(
            p.diags.is_empty() && p.defects.is_empty(),
            "{s}: {:?} {:?}",
            p.diags,
            p.defects
        );
    }
}

/// ... and nothing wider, nor across signedness the place does not hold.
#[test]
fn rv50_compound_widening_refuses_what_the_place_does_not_hold() {
    for s in [
        "x += w",
        "s8 += x",
        "x += s8",
        "w += s8",
        "w -= s16",
        "s16 += w",
        "s8 -= s16",
        "f += x",
        "u32v += s8",
    ] {
        let src = format!("{SIGNED}proc go() {{\n  {s}\n}}");
        let p = probe(&src);
        assert!(
            p.diags.len() == 1 && p.defects.is_empty(),
            "{s}: {:?} {:?}",
            p.diags,
            p.defects
        );
    }
}

/// Only the compound operator widens: the same sum written out, a
/// `min`/`max`, and clamp's bounds stay D-MIXED-TYPES.
#[test]
fn rv50_only_the_compound_operator_widens() {
    for s in [
        "w = w + x",
        "w = max(w, x)",
        "w = min(x, w)",
        "w = clamp(x, w, 300)",
        "w += w + x",
        "w = clamp(w, 0, x)",
    ] {
        let src = format!("proc go() {{\n  {s}\n}}");
        let p = probe(&src);
        assert!(
            p.diags.iter().any(|d| d.starts_with("D-MIXED-TYPES")),
            "{s}: {:?}",
            p.diags
        );
    }
}

/// A compound write through a field, an index and an optional chain widens
/// the same way.
#[test]
fn rv50_compound_widening_through_a_place_path() {
    let decls = "record R { n: u16 }\nvar r: R = R(n: 0)\nvar a: u16[4] = [0, 0, 0, 0]\n";
    for s in ["r.n += x", "a[x] += x", "a[1] -= x"] {
        let src = format!("{decls}proc go() {{\n  {s}\n}}");
        let p = probe(&src);
        assert!(
            p.diags.is_empty() && p.defects.is_empty(),
            "{s}: {:?} {:?}",
            p.diags,
            p.defects
        );
    }
}

/// The wrapping and saturating compound operators widen alike; a shift's
/// count is no operand of the place's type, so `w <<= x` stays what it was.
#[test]
fn rv50_compound_widening_through_wrap_and_saturation() {
    for s in [
        "w +%= x", "w -%= x", "w +|= x", "w -|= x", "w *%= x", "w <<= x", "w >>= x",
    ] {
        let src = format!("{SIGNED}proc go() {{\n  {s}\n}}");
        let parse = ldh_syntax::check("t.ldh", &format!("{DECLS}{src}\n"));
        if !parse.errors().is_empty() {
            eprintln!("{s}: does not parse");
            continue;
        }
        let p = probe(&src);
        let old = old_diags(&src);
        eprintln!("{s}: new {:?} old {old:?}", p.diags);
        assert!(
            p.diags.is_empty() && p.defects.is_empty(),
            "{s}: {:?} {:?}",
            p.diags,
            p.defects
        );
    }
}

/// Literal `emit`s before the typed one: one that fits is clean; two that
/// do not fit are refused once each at the typed `emit` or once in all,
/// never at the literal `emit` and never silently.
#[test]
fn rv50_early_literal_emits() {
    let h = "actor H 8x8 {\n  on E(v) { w = v }\n  loop { yield }\n}\n";
    let clean = format!("{h}proc e() {{\n  emit E(3)\n  emit E(x)\n}}");
    let p = probe(&clean);
    assert!(
        p.diags.is_empty() && p.defects.is_empty(),
        "{:?} {:?}",
        p.diags,
        p.defects
    );
    for body in [
        "  emit E(300)\n  emit E(-1)\n  emit E(x)",
        "  emit E(-1)\n  emit E(x)",
        "  emit E(1.5)\n  emit E(x)",
    ] {
        let src = format!("{h}proc e() {{\n{body}\n}}");
        let old = old_diags(&src);
        let new = probe(&src).diags;
        assert!(
            !new.is_empty() && new.iter().all(|d| d.starts_with("D-EMIT-MISMATCH [x]")),
            "{body}\nold {old:?}\nnew {new:?}"
        );
        assert_eq!(new.len(), old.len(), "{body}\nold {old:?}\nnew {new:?}");
    }
}

/// The typing `emit` in another body (a later proc, a handler), the early
/// literal in a scene's script: still refused at the typed `emit`.
#[test]
fn rv50_an_early_literal_emit_in_another_body() {
    let src = "actor H 8x8 {\n  on E(v) { w = v }\n  loop { yield }\n}\nscene S {\n  emit E(300)\n  loop { yield }\n}\nproc e() {\n  emit E(x)\n}";
    let old = old_diags(src);
    let new = probe(src).diags;
    assert!(
        new.len() == 1 && new[0].starts_with("D-EMIT-MISMATCH [x]"),
        "old {old:?}\nnew {new:?}"
    );
}

// ---- a failed place -----------------------------------------------------------

/// After a failed place (or an `emit` of another count), a variant built
/// with a payload, `.Move(by: w + x)`, still says its payload's own error
/// (rv49 F2's reading: "still judged for its own errors"), and adds no
/// D-ANNOTATION-NEEDED for the variant only the place could type (rv48 F4,
/// which judged_alone keeps for a bare `.member` but not for a `.member`
/// called with a payload: operands.rs ▸ needs_context lists Member, Tuple
/// and rand only).
#[test]
fn rv50_a_variant_payloads_own_error_after_a_failed_place() {
    let decls = "union Act { Idle, Move(by: u16) }\nvar p: v2 = (0, 0)\n";
    for s in [
        "p.nope = .Move(by: w + x)",
        "p.nope = Act.Move(by: w + x)",
        "p.nope = (.Move(by: w + x), 1)",
    ] {
        let src = format!("{decls}proc go() {{\n  {s}\n}}");
        let old = old_diags(&src);
        let p = probe(&src);
        assert!(p.defects.is_empty(), "{s}: {:?}", p.defects);
        assert!(
            p.diags.iter().any(|d| d.starts_with("D-MIXED-TYPES"))
                == old.iter().any(|d| d.starts_with("D-MIXED-TYPES")),
            "{s}\nold {old:?}\nnew {:?}",
            p.diags
        );
        assert!(
            !p.diags.iter().any(|d| d.starts_with("D-ANNOTATION-NEEDED")),
            "{s}\nold {old:?}\nnew {:?}",
            p.diags
        );
    }
}

/// `rand` of three values, or of one, after a failed place: its own arity
/// error or nothing, never a D-ANNOTATION-NEEDED only the place could
/// cure; compared with today's checker.
#[test]
fn rv50_a_rand_of_another_arity_after_a_failed_place() {
    // `rand(1, 2, 3)` and `rand(1)` are a checker defect in any place
    // (pre-existing, "not yet elaborated: the built-in rand with these
    // arguments") and today's checker accepts both; left out.
    for s in ["p.nope = rand(w, x)", "p.nope = rand(w, 5)"] {
        let src = format!("var p: v2 = (0, 0)\nproc go() {{\n  {s}\n}}");
        let old = old_diags(&src);
        let p = probe(&src);
        eprintln!("{s}\n  old {old:?}\n  new {:?} {:?}", p.diags, p.defects);
        assert!(p.defects.is_empty(), "{s}: {:?}", p.defects);
        assert!(
            !p.diags.iter().any(|d| d.starts_with("D-ANNOTATION-NEEDED")),
            "{s}\nold {old:?}\nnew {:?}",
            p.diags
        );
        assert_eq!(
            p.diags.len(),
            old.len(),
            "{s}\nold {old:?}\nnew {:?}",
            p.diags
        );
    }
}

// ---- depth --------------------------------------------------------------------

/// Elaborates `src`, syntax errors and all, as shadow mode does.
fn elaborate_any(src: &str) {
    let files = [ldh_syntax::check("t.ldh", src)];
    let _ = ldh_check::check(&files);
    let _ = ldh_check::core_lang::debug::elaborated(&files);
}

/// The new paths at the parser's limits (depth.rs's sizes): a nested tuple
/// judged alone after a failed place or an `emit` of another count, a
/// deep sum in an untyped event's `emit` and in a compound assignment,
/// and a refused `is` under a long `!` chain.
fn depth_src(case: usize, n: usize) -> String {
    let tuple = format!("{}1{}", "(1, ".repeat(n), ")".repeat(n));
    let sum = format!("x{}", " + x".repeat(n));
    let nots = format!("{}(mood is .calm)", "!".repeat(n));
    let body = match case {
        0 => format!("  p.nope = ({tuple}, w + x)"),
        1 => format!("  emit E(w, w)\n  emit E({tuple})"),
        2 => format!("  w += {sum}"),
        3 => format!("  ok = {nots}"),
        4 => format!("  p = ({tuple}, w + x)"),
        5 => format!("  emit E({tuple})"),
        _ => {
            return format!(
                "{DECLS}scene S {{\n  on A(a) {{\n    yield\n    emit A(a)\n    emit A({sum})\n  }}\n  loop {{ yield }}\n}}\n"
            );
        }
    };
    format!(
        "{DECLS}enum Mood {{ calm, mad }}\nvar mood: Mood = .calm\nvar p: v2 = (0, 0)\nproc go() {{\n{body}\n}}\n"
    )
}

#[test]
fn rv50_depth_a_tuple_after_a_failed_place() {
    elaborate_any(&depth_src(0, 250));
}
#[test]
fn rv50_depth_a_tuple_in_an_emit_of_another_count() {
    elaborate_any(&depth_src(1, 250));
}
#[test]
fn rv50_depth_a_compound_sum() {
    elaborate_any(&depth_src(2, 250));
}
#[test]
fn rv50_depth_a_compound_sum_recovered() {
    elaborate_any(&depth_src(2, 600));
}
/// The deepest left chain `x + x + …` the parser accepts, written as
/// `w += …`: a clean program today's checker accepts, so shadow mode
/// elaborates it (1019 links at review, found by a search like depth.rs's).
#[test]
fn rv50_depth_the_deepest_accepted_compound_sum() {
    let src = depth_src(2, 1019);
    let files = [ldh_syntax::check("t.ldh", &src)];
    assert!(files[0].errors().is_empty());
    let d = ldh_check::check(&files);
    // Only shadow mode (`--features ldh-check/core-typing`) elaborates in
    // `check`.
    if cfg!(feature = "core-typing") {
        assert!(d.typed.is_some());
    }
}

/// The same program through the debug hook, which prints the typed AST:
/// overflows (test tooling only; `check` itself survives, above).
#[test]
fn rv50_depth_the_debug_hook_on_the_deepest_accepted_sum() {
    let src = depth_src(2, 1019);
    let files = [ldh_syntax::check("t.ldh", &src)];
    assert!(files[0].errors().is_empty());
    let _ = ldh_check::core_lang::debug::elaborated(&files);
}

/// Not the compound: `let y: u16 = x + x + …` (a typed AST) overflows the
/// hook alike, and `w = w + x + …` (D-MIXED-TYPES, no typed AST, nothing
/// printed) does not, and `check` itself survives the deepest accepted
/// size: the overflow is the hook's work on a deep typed AST (likely its
/// printer, not traced), which predates the commits under review.
#[test]
fn rv50_depth_the_debug_hook_on_a_typed_let_chain() {
    let src = depth_src(2, 600).replace("w += ", "let y: u16 = ");
    elaborate_any(&src);
}
#[test]
fn rv50_depth_the_debug_hook_on_a_refused_chain() {
    let src = depth_src(2, 600).replace("w += ", "w = w + ");
    elaborate_any(&src);
}
#[test]
fn rv50_depth_a_refused_is_under_nots() {
    elaborate_any(&depth_src(3, 250));
    elaborate_any(&depth_src(3, 600));
}
#[test]
fn rv50_depth_baseline_a_tuple_in_a_good_place() {
    elaborate_any(&depth_src(4, 250));
}
#[test]
fn rv50_depth_baseline_a_tuple_in_an_emit() {
    elaborate_any(&depth_src(5, 250));
}
/// Through the debug hook, which overflows at 600 (S2's hook, a recovered
/// tree); `check` at the deepest accepted size is below.
#[test]
fn rv50_depth_a_sum_in_an_untyped_events_emit() {
    elaborate_any(&depth_src(6, 250));
    elaborate_any(&depth_src(6, 600));
}

/// The deepest accepted size of each new path, through `check` itself
/// (shadow mode elaborates what today's checker accepts).
#[test]
fn rv50_depth_check_at_the_deepest_accepted_size() {
    // The deepest each parses clean at review (a search like depth.rs's).
    for (case, n) in [(0usize, 255usize), (1, 256), (3, 255), (6, 1015)] {
        let files = [ldh_syntax::check("t.ldh", &depth_src(case, n))];
        assert!(files[0].errors().is_empty(), "case {case}");
        let _ = ldh_check::check(&files);
    }
}

// ---- is on an enum ------------------------------------------------------------

const TYPES: &str = "enum Mood { calm, mad }\nunion Act { Idle, Move(by: i8) }\n\
var mood: Mood = .calm\nvar act: Act = .Idle\nvar d: Dir = .up\n";

/// `is` on an enum is one D-TYPE-MISMATCH, and the `if` it conditions says
/// nothing more of it but still judges its body.
#[test]
fn rv50_is_on_an_enum_is_one_report_and_the_body_is_still_judged() {
    let src = format!("{TYPES}proc go() {{\n  if mood is .calm {{\n    x = w\n  }}\n}}");
    let p = probe(&src);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(p.diags.len(), 2, "{:?}", p.diags);
    assert!(
        p.diags[0].starts_with("D-TYPE-MISMATCH [mood is .calm]"),
        "{:?}",
        p.diags
    );
    assert!(p.diags[1].starts_with("D-NARROWING"), "{:?}", p.diags);
}

/// Inside a larger condition (`&&`, `!`, a `while`, an assignment to a
/// bool) the refused `is` is still one report.
#[test]
fn rv50_is_on_an_enum_inside_larger_expressions() {
    for s in [
        "ok = mood is .calm && ok",
        "ok = !(mood is .mad)",
        "while d is .up {\n    yield\n  }",
        "ok = (mood is .calm) == ok",
        "ok = d is Dir.up",
    ] {
        let src = format!("{TYPES}proc go() {{\n  {s}\n}}");
        let p = probe(&src);
        assert!(
            p.diags.len() == 1 && p.diags[0].starts_with("D-TYPE-MISMATCH"),
            "{s}: {:?} {:?}",
            p.diags,
            p.defects
        );
    }
}

/// `is` on a union stays legal, and on an optional union compared to
/// what today's checker says.
#[test]
fn rv50_is_on_a_union_stays_legal() {
    for s in [
        "ok = act is .Idle",
        "ok = act is Act.Move",
        "ok = !(act is .Move) && ok",
    ] {
        let src = format!("{TYPES}proc go() {{\n  {s}\n}}");
        let p = probe(&src);
        assert!(
            p.diags.is_empty() && p.defects.is_empty(),
            "{s}: {:?} {:?}",
            p.diags,
            p.defects
        );
    }
}

/// An optional union (`Act?` is no type: only actor references and `Dir`
/// are optional): today's checker's verdict and the elaborator's agree.
#[test]
fn rv50_is_on_an_optional_union_agrees_with_todays_checker() {
    let src = format!("{TYPES}var oa: Act? = none\nproc go() {{\n  ok = oa is .Idle\n}}");
    let old = old_diags(&src);
    let p = probe(&src);
    assert_eq!(
        old.is_empty(),
        p.diags.is_empty(),
        "old {old:?}\nnew {:?} {:?}",
        p.diags,
        p.defects
    );
}

/// `is` on an optional `Dir` (only actor references and `Dir` are
/// optional): refused (03 Revision 105: `is` tests a union only; on a
/// `Dir` it is D-TYPE-MISMATCH, remedy `compare an enum with ==`), once.
/// Today's checker accepts it; the elaborator says D-UNKNOWN-NAME `Dir?.up
/// is not declared | declare it, or fix the spelling`, a remedy no author
/// can follow (constructs.rs ▸ is_test's `_` arm: Optional(Dir) is not
/// matched with Enum | Dir).
#[test]
fn rv50_is_on_an_optional_dir_is_one_refusal() {
    let src = format!("{TYPES}var om: Dir? = none\nproc go() {{\n  ok = om is .up\n}}");
    let old = old_diags(&src);
    let p = probe(&src);
    assert!(
        p.diags.len() == 1 && p.defects.is_empty() && p.diags[0].starts_with("D-TYPE-MISMATCH"),
        "old {old:?}\nnew {:?} {:?}",
        p.diags,
        p.defects
    );
}

/// A misspelled enum variant under `is`: still one report.
#[test]
fn rv50_is_on_an_enum_with_an_unknown_variant_is_one_report() {
    let src = format!("{TYPES}proc go() {{\n  ok = mood is .glad\n}}");
    let p = probe(&src);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
}

// ---- untyped relay payloads ---------------------------------------------------

/// The self-building relay `on A(a) { emit A([a, a]) }` with a typed
/// outside `emit A(x)`: rulings ▸ Sixty-fifth round 2 names this relay
/// D-ANNOTATION-NEEDED at the event. With the relay first in source order
/// it is (the cap stops it); with the outside `emit` first the relay is
/// D-TYPE-MISMATCH at `[a, a]` against `u8`: one program shape, two codes,
/// chosen by source order. (A literal outside `emit A(1)` gives
/// D-ANNOTATION-NEEDED in both orders.)
#[test]
fn rv50_a_self_building_relay_after_its_outside_emit_needs_an_annotation() {
    let before = "scene S {\n  on A(a) {\n    yield\n    emit A([a, a])\n  }\n  emit A(x)\n  loop { yield }\n}";
    let after = "proc p() {\n  emit A(x)\n}\nscene S {\n  on A(a) {\n    yield\n    emit A([a, a])\n  }\n  loop { yield }\n}";
    let b = probe(before);
    let a = probe(after);
    let code = |v: &Vec<String>| {
        v.iter()
            .map(|d| d.split(' ').next().unwrap_or("").to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        code(&b.diags),
        code(&a.diags),
        "relay first {:?}\nemit first {:?}",
        b.diags,
        a.diags
    );
}

/// An event typed by an outside `emit` types normally through a relay
/// chain and a cycle it feeds, in either source order.
#[test]
fn rv50_an_outside_emit_types_a_cycle_in_either_order() {
    let cycle = "scene S {\n  on A(a) {\n    yield\n    emit B(a)\n  }\n  on B(b) {\n    yield\n    emit A(b)\n    w = b\n  }\n  loop { yield }\n}";
    for src in [
        format!("proc p() {{\n  emit A(x)\n}}\n{cycle}"),
        format!("{cycle}\nproc p() {{\n  emit A(x)\n}}"),
        format!("{cycle}\nproc p() {{\n  emit B(x)\n}}"),
    ] {
        let p = probe(&src);
        assert!(
            p.diags.is_empty() && p.defects.is_empty(),
            "{src}\n{:?} {:?}",
            p.diags,
            p.defects
        );
        let t = p.program.unwrap_or_default();
        assert!(
            t.contains("event A(u8)") && t.contains("event B(u8)"),
            "{t}"
        );
    }
}

/// An event emitted both from inside a cycle and from a script outside
/// is typed by the outside `emit`, even when the cycle's emit is earlier.
#[test]
fn rv50_an_event_emitted_in_and_out_of_a_cycle_types() {
    let src = "actor H 8x8 {\n  on A(a) { emit B(a) }\n  on B(b) { emit A(b) }\n  loop { yield }\n}\nactor K 8x8 {\n  loop {\n    emit B(w)\n    yield\n  }\n}";
    let p = probe(src);
    assert!(
        p.diags.is_empty() && p.defects.is_empty(),
        "{:?} {:?}",
        p.diags,
        p.defects
    );
}

/// An untyped payload's handler body is still judged for its own errors.
#[test]
fn rv50_an_untyped_events_handler_body_is_still_judged() {
    let src =
        "scene S {\n  on A(a) {\n    yield\n    emit A(a)\n    x = w\n  }\n  loop { yield }\n}";
    let p = probe(src);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert!(
        p.diags
            .iter()
            .any(|d| d.starts_with("D-ANNOTATION-NEEDED [A]"))
            && p.diags.iter().any(|d| d.starts_with("D-NARROWING")),
        "{:?}",
        p.diags
    );
    assert_eq!(p.diags.len(), 2, "{:?}", p.diags);
}

/// An untyped event's `emit` with an independent error in its value: the
/// value's own error is still said.
#[test]
fn rv50_an_untyped_events_emit_still_judges_its_value() {
    let src = "scene S {\n  on A(a) {\n    yield\n    emit A(a)\n    emit A(w + x)\n  }\n  loop { yield }\n}";
    let p = probe(src);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert!(
        p.diags.iter().any(|d| d.starts_with("D-MIXED-TYPES")),
        "{:?}",
        p.diags
    );
}

/// A two-value event typed at one position by an outside `emit` and only
/// by the cycle at the other: the untyped position is the one named.
#[test]
fn rv50_a_partly_typed_payload_names_the_untyped_value() {
    let src = "scene S {\n  on A(a, b) {\n    yield\n    emit A(w, b)\n  }\n  loop { yield }\n}";
    let p = probe(src);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    assert!(
        p.diags[0].starts_with("D-ANNOTATION-NEEDED [A]") && p.diags[0].contains("its value 2"),
        "{:?}",
        p.diags
    );
}

/// An event handled but never emitted: today's checker says nothing; the
/// elaborator records two checker defects (pre-existing, handlers.rs:104;
/// not from the two commits under review).
///
/// Now D-ANNOTATION-NEEDED at the handler's `Z` (rulings ▸ Sixty-seventh
/// round 5), no defect.
#[test]
fn rv50_a_handled_event_no_emit_names_is_no_defect() {
    let src = "scene S {\n  on Z(z) { w = z }\n  loop { yield }\n}";
    let old = old_diags(src);
    let p = probe(src);
    assert!(
        p.defects.is_empty(),
        "old {old:?}\nnew {:?} {:?}",
        p.diags,
        p.defects
    );
}

/// Two `emit`s of one event that disagree, the later passing an array: the
/// elaborator refuses the array once (D-TYPE-MISMATCH at it). Today's
/// checker alone (no feature) accepts the program, a false accept of its
/// own, frozen until the cut-over; under shadow mode `ldh_check::check`
/// carries the elaborator's refusal, so an `old_diags` comparison under
/// `--features ldh-check/core-typing` is no oracle.
#[test]
fn rv50_an_array_emit_after_a_typed_one_is_refused_once() {
    let src = "actor H 8x8 {\n  on A(a) { w = 1 }\n  loop { yield }\n}\nproc p() {\n  emit A(x)\n  emit A([x, x])\n}";
    let new = probe(src).diags;
    assert!(
        new.len() == 1 && new[0].starts_with("D-TYPE-MISMATCH [[x, x]]"),
        "{new:?}"
    );
}

/// A cycle fed only by an outside literal `emit` is typed by the literal
/// (04:30, Revision 98) and clean.
#[test]
fn rv50_a_cycle_fed_by_a_literal_is_typed() {
    let src = "scene S {\n  on A(a) {\n    yield\n    emit B(a)\n  }\n  on B(b) {\n    yield\n    emit A(b)\n  }\n  emit A(1)\n  loop { yield }\n}";
    let p = probe(src);
    assert!(
        p.diags.is_empty() && p.defects.is_empty(),
        "{:?} {:?}",
        p.diags,
        p.defects
    );
}

/// An event emitted only inside a handler of an untyped event, whose value
/// is refused for its own reason (an unknown name, mixed types): 04:30 says
/// a value left untyped by an `emit` refused for another reason is that
/// refusal's alone, so B is not D-ANNOTATION-NEEDED; only A is. The code
/// reports B too (infer_events_untyped.rs keeps an event needy when every
/// body emitting it binds a needy event, whatever the value is).
#[test]
fn rv50_a_refused_value_inside_an_untyped_events_handler_is_that_refusals_alone() {
    for value in ["w + x", "nope"] {
        let src = format!(
            "scene S {{\n  on A(a) {{\n    yield\n    emit A(a)\n    emit B({value})\n  }}\n  on B(b) {{ w = 1 }}\n  loop {{ yield }}\n}}"
        );
        let p = probe(&src);
        assert!(p.defects.is_empty(), "{:?}", p.defects);
        assert!(
            !p.diags
                .iter()
                .any(|d| d.starts_with("D-ANNOTATION-NEEDED [B]")),
            "{value}: {:?}\nearlier {:?}\nold {:?}",
            p.diags,
            p.earlier,
            old_diags(&src)
        );
    }
}

/// The self-building relay's cap is the program's count of `emit`s, and
/// each round nests the payload's type one level deeper (`[a, a]` of `a`):
/// a program with many other `emit`s builds a type nested that deep
/// before the cap stops it. It must still be one D-ANNOTATION-NEEDED,
/// promptly, with no panic (an overflowing size, a deep recursion).
#[test]
fn rv50_a_self_building_relay_in_a_program_of_many_emits() {
    for n in [10usize, 70, 300] {
        let mut s = String::from(
            "scene S {\n  on A(a) {\n    yield\n    emit A([a, a])\n  }\n  emit A(x)\n  loop { yield }\n}\n",
        );
        s.push_str("actor H 8x8 {\n  on E(v) { w = v }\n  loop { yield }\n}\nproc p() {\n");
        for _ in 0..n {
            s.push_str("  emit E(w)\n");
        }
        s.push_str("}\n");
        let t = std::time::Instant::now();
        let p = probe(&s);
        let secs = t.elapsed().as_secs_f64();
        eprintln!("n={n}: {secs:.3}s");
        assert!(p.defects.is_empty(), "n={n}: {:?}", p.defects);
        assert_eq!(p.diags.len(), 1, "n={n}: {:?}", p.diags);
        // Rewritten (rulings ▸ Sixty-seventh round 1): `emit A(x)` types A,
        // and the relay's array is refused at itself, once.
        assert!(
            p.diags[0].starts_with("D-TYPE-MISMATCH [[a, a]]"),
            "{:?}",
            p.diags
        );
    }
}

/// The program of the probe above, with and without the self-building
/// relay's `[a, a]` (`emit A(a)` instead, a plain self-relay typed by the
/// outside `emit`): the cap lets the relay run once per `emit` in the
/// program, each run on a type one level deeper, so the refused program
/// costs the square of its `emit`s. At review (debug build, load ~5):
/// n=300 0.145 s, n=3000 11.8 s with `[a, a]`.
fn many_emits(n: usize, building: bool) -> String {
    let value = if building { "[a, a]" } else { "a" };
    let mut s = format!(
        "scene S {{\n  on A(a) {{\n    yield\n    emit A({value})\n  }}\n  emit A(x)\n  loop {{ yield }}\n}}\n"
    );
    s.push_str("actor H 8x8 {\n  on E(v) { w = v }\n  loop { yield }\n}\nproc p() {\n");
    for _ in 0..n {
        s.push_str("  emit E(w)\n");
    }
    s.push_str("}\n");
    s
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_rv50_a_self_building_relay_stays_linear_in_the_programs_emits() {
    let time = |s: &str| {
        let t = std::time::Instant::now();
        let _ = probe(s);
        t.elapsed().as_secs_f64()
    };
    let n = 2000;
    let plain = time(&many_emits(n, false));
    let building = time(&many_emits(n, true));
    eprintln!("n={n}: plain {plain:.3}s, building {building:.3}s");
    assert!(
        building < plain * 4.0,
        "plain {plain:.3}s, building {building:.3}s"
    );
}

/// A two-event relay cycle fed by two outside `emit`s that disagree (A from
/// a `u8`, B from a `u16`), the relays first in source order. 04:30
/// (Revision 40's note): a cycle that allows two typings takes the one the
/// worklist reaches, "either way the one D-EMIT-MISMATCH is reported at the
/// later emit". Neither relay builds a type from its own binder, so this is
/// no D-ANNOTATION-NEEDED. Compared with today's checker too.
///
/// Rewritten (rulings ▸ Sixty-seventh round 1): each outside `emit` types
/// its event at once, and each relay is checked, so both relays are the
/// D-EMIT-MISMATCH, each at itself; no two typings, no order to choose.
#[test]
fn rv50_a_cycle_fed_by_two_disagreeing_emits_is_one_emit_mismatch() {
    let src = "scene S {\n  on A(a) {\n    yield\n    emit B(a)\n  }\n  on B(b) {\n    yield\n    emit A(b)\n  }\n  loop { yield }\n}\nproc p() {\n  emit A(x)\n  emit B(w)\n}";
    let old = old_diags(src);
    let p = probe(src);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert!(
        p.diags.len() == 2
            && p.diags[0].starts_with("D-EMIT-MISMATCH [a] emit B passes u8")
            && p.diags[1].starts_with("D-EMIT-MISMATCH [b] emit A passes u16"),
        "old {old:?}\nnew {:?}",
        p.diags
    );
}

/// A relay cycle's one-value `emit` is the event's earliest, and the only
/// outside `emit` passes two values (D-EMIT-MISMATCH, its count): the value
/// is left untyped by an `emit` refused for another reason, that refusal's
/// alone (04:30), and no checker defect. The code gives today's
/// D-EMIT-MISMATCH and four defects (the event is dropped from the needy
/// set by its outside body, yet nothing types it).
#[test]
fn rv50_a_cycle_whose_outside_emit_has_another_count_is_no_defect() {
    let src = "scene S {\n  on A(a) {\n    yield\n    emit A(a)\n  }\n  loop { yield }\n}\nproc p() {\n  emit A(x, x)\n}";
    let old = old_diags(src);
    let p = probe(src);
    assert!(
        p.defects.is_empty() && p.diags.len() == 1,
        "old {old:?}\nnew {:?} {:?}",
        p.diags,
        p.defects
    );
}

/// A four-event relay cycle E1 → E3 → E0 → E4 → E1 of plain relays (none
/// builds a type), fed only by literals: `emit E1(300)`, `emit E0(1)`,
/// `emit E4(300)`, the relays first. Every event taking `u16` is a fixed
/// point (every literal fits, every relay carries its binder's type), but
/// the worklist's waves rotate the literals' fallback types around the
/// cycle (u16, u16, u8, u16, then shifted), never settling, until the cap
/// stops it and reports "the emit at :N builds its value from its own
/// binder" of a relay that builds nothing. Found by the random probe below
/// (round 1196 of 4000 at its seed). The verdict asserted is the fixed
/// point: clean, each event `u16`.
#[test]
fn rv50_a_literal_fed_relay_cycle_is_no_self_building_relay() {
    let src = "actor R4 8x8 {\n  on E4(v) {\n    yield\n    emit E1(v)\n  }\n  loop { yield }\n}\n\
actor R2 8x8 {\n  on E1(v) {\n    yield\n    emit E3(v)\n  }\n  loop { yield }\n}\n\
actor R5 8x8 {\n  on E0(v) {\n    yield\n    emit E4(v)\n  }\n  loop { yield }\n}\n\
actor R3 8x8 {\n  on E3(v) {\n    yield\n    emit E0(v)\n  }\n  loop { yield }\n}\n\
proc p0() {\n  emit E1(300)\n}\nproc p1() {\n  emit E4(300)\n}\nproc p2() {\n  emit E0(1)\n}";
    let p = probe(src);
    let old = old_diags(src);
    assert!(
        !p.diags.iter().any(|d| d.contains("from its own binder")),
        "old {old:?}\nnew {:?} {:?}",
        p.diags,
        p.defects
    );
    // Rewritten (rulings ▸ Sixty-seventh round 1): no typed value reaches
    // the cycle, so each literal types its own event (E1, E4 `u16`, E0
    // `u8`) and the relays into E4 and E0 are refused at themselves; no
    // class pools the literals.
    assert!(
        p.defects.is_empty()
            && p.diags.len() == 2
            && p.diags[0].starts_with("D-EMIT-MISMATCH [v] emit E4 passes u8")
            && p.diags[1].starts_with("D-EMIT-MISMATCH [v] emit E0 passes u16"),
        "old {old:?}\nnew {:?} {:?}",
        p.diags,
        p.defects
    );
}

/// The same cycle fed by typed `emit`s that disagree (`w` and `x`): the
/// program is wrong, but by D-EMIT-MISMATCH (04:30, one at the later
/// `emit`), not by a self-building relay none of its relays is.
#[test]
fn rv50_a_typed_fed_relay_cycle_is_an_emit_mismatch() {
    let src = "actor R4 8x8 {\n  on E4(v) {\n    yield\n    emit E1(v)\n  }\n  loop { yield }\n}\n\
actor R2 8x8 {\n  on E1(v) {\n    yield\n    emit E3(v)\n  }\n  loop { yield }\n}\n\
actor R5 8x8 {\n  on E0(v) {\n    yield\n    emit E4(v)\n  }\n  loop { yield }\n}\n\
actor R3 8x8 {\n  on E3(v) {\n    yield\n    emit E0(v)\n  }\n  loop { yield }\n}\n\
proc p0() {\n  emit E1(w)\n}\nproc p1() {\n  emit E4(w)\n}\nproc p2() {\n  emit E0(x)\n}";
    let p = probe(src);
    let old = old_diags(src);
    assert!(
        !p.diags.iter().any(|d| d.contains("from its own binder"))
            && p.diags.iter().any(|d| d.starts_with("D-EMIT-MISMATCH")),
        "old {old:?}\nnew {:?} {:?}",
        p.diags,
        p.defects
    );
}

/// Random relay graphs of plain relays (`on Ei(v) { emit Ej(v) }`, none
/// building a type) and outside `emit`s of `x`, `w`, `1` or `300`, items in
/// random order. No relay builds its payload from its own binder, so the
/// cap's D-ANNOTATION-NEEDED ("builds its value from its own binder") must
/// never appear, nor a checker defect, and a D-ANNOTATION-NEEDED only for
/// an event no outside `emit` reaches. Each relay yields before its
/// `emit`, so no program is D-EVENT-CYCLE. At review, 2000 rounds: F5's
/// false cap in some, and F4/S3's defects where a relay's event is never
/// emitted. Those `dead` programs are checked for the cap and the
/// annotation only: S3 waits on a decision and has its own probe
/// (rv50_a_handled_event_no_emit_names_is_no_defect).
#[test]
fn rv50_random_plain_relay_graphs_never_hit_the_cap() {
    let mut seed: u64 = 0x5eed_1234_abcd;
    let mut next = |m: u64| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) % m
    };
    let mut bad: Vec<(&str, String)> = Vec::new();
    for round in 0..3000 {
        let events = 2 + next(4) as usize;
        let mut items: Vec<String> = Vec::new();
        let mut fed = vec![false; events];
        let mut edges: Vec<(usize, usize)> = Vec::new();
        for k in 0..(1 + next(6)) {
            let (a, b) = (next(events as u64) as usize, next(events as u64) as usize);
            edges.push((a, b));
            // Rounds past 2000 make every other relay keep its type by an
            // operation, `v + 0` (no extra draw, so rounds 0..2000 are the
            // review's).
            let value = if round >= 2000 && k % 2 == 1 {
                "v + 0"
            } else {
                "v"
            };
            items.push(format!(
                "actor R{k} 8x8 {{\n  on E{a}(v) {{\n    yield\n    emit E{b}({value})\n  }}\n  loop {{ yield }}\n}}\n"
            ));
        }
        for k in 0..next(4) {
            let e = next(events as u64) as usize;
            fed[e] = true;
            let v = ["x", "w", "1", "300"][next(4) as usize];
            items.push(format!("proc p{k}() {{\n  emit E{e}({v})\n}}\n"));
        }
        // Shuffle.
        for i in (1..items.len()).rev() {
            let j = next(i as u64 + 1) as usize;
            items.swap(i, j);
        }
        // Which events an outside emit reaches through the relays.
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
        let capped = p.diags.iter().any(|d| d.contains("from its own binder"));
        let wrong_annotation = p.diags.iter().any(|d| {
            d.starts_with("D-ANNOTATION-NEEDED [E")
                && d["D-ANNOTATION-NEEDED [E".len()..]
                    .split(']')
                    .next()
                    .and_then(|n| n.parse::<usize>().ok())
                    .is_some_and(|n| reached[n])
        });
        // An event some relay handles but nothing emits leaves its relays
        // dead (S3's defect); those programs are checked for the cap only.
        let emitted: Vec<bool> = (0..events)
            .map(|e| fed[e] || edges.iter().any(|&(_, b)| b == e))
            .collect();
        let dead = edges.iter().any(|&(a, _)| !emitted[a]);
        let what = if capped {
            "capped"
        } else if wrong_annotation {
            "annotation on a reached event"
        } else if !p.defects.is_empty() && !dead {
            "defects"
        } else {
            continue;
        };
        bad.push((
            what,
            format!("round {round}:\n{src}\n{:?}\n{:?}", p.diags, p.defects),
        ));
    }
    let mut summary = String::new();
    for what in ["capped", "annotation on a reached event", "defects"] {
        let of: Vec<&String> = bad.iter().filter(|b| b.0 == what).map(|b| &b.1).collect();
        if let Some(first) = of.first() {
            summary.push_str(&format!("== {what}: {}\n{first}\n", of.len()));
        }
    }
    assert!(bad.is_empty(), "{summary}");
}

/// The remedy's cast wraps the whole value: `emit A(a + 1)` in a cycle
/// gets `emit A((a + 1) as T)`, since `a + 1 as T` casts only the `1`
/// (as the shifted literal's remedy parenthesizes a sum, 08 Revision 78).
#[test]
fn rv50_the_untyped_payloads_remedy_parenthesizes_a_sum() {
    let src = "scene S {\n  on A(a) {\n    yield\n    emit A(a + 1)\n  }\n  loop { yield }\n}";
    let p = probe(src);
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    assert!(
        p.diags[0].ends_with("emit A((a + 1) as T)"),
        "{:?}",
        p.diags
    );
}

/// The unknown name in an untyped event's `emit` inside a handler of an
/// untyped event is reported (by today's checker, and by the elaborator or
/// its resolver).
#[test]
fn rv50_an_unknown_name_in_an_untyped_events_emit_is_reported() {
    let src = "scene S {\n  on A(a) {\n    yield\n    emit A(a)\n    emit B(nope)\n  }\n  on B(b) { w = 1 }\n  loop { yield }\n}";
    let p = probe(src);
    let old = old_diags(src);
    assert!(
        p.diags
            .iter()
            .chain(&p.earlier)
            .any(|d| d.starts_with("D-UNKNOWN-NAME")),
        "new {:?}\nearlier {:?}\nold {old:?}",
        p.diags,
        p.earlier
    );
}

/// A cycle of relays that transform their value but keep its type (`a + 0`
/// is no plain relay, so no class pools it), fed from outside by literals
/// of two sizes, the relays first: 04:30's fixed point is both `u16`, clean,
/// with no rotation to the cap (part 12 Revision 18's known gap).
#[test]
fn rv50_a_literal_fed_cycle_of_transforming_relays_settles() {
    let src = format!("{TRANSFORMING}proc p() {{\n  emit A(300)\n  emit B(1)\n}}");
    let p = probe(&src);
    // Rewritten (rulings ▸ Sixty-seventh round 1): no typed value reaches
    // the cycle, so each literal types its own event (A `u16`, B `u8`), and
    // both relays are refused.
    assert!(
        p.defects.is_empty()
            && p.diags.len() == 2
            && p.diags[0].starts_with("D-EMIT-MISMATCH [a + 0] emit B passes u16")
            && p.diags[1].starts_with("D-EMIT-MISMATCH [b + 0] emit A passes u8"),
        "{:?} {:?}",
        p.diags,
        p.defects
    );
}

/// F5's four-event cycle, each relay `emit Ej(v + 0)`, fed by literals of
/// two sizes and then by two typed values.
#[test]
fn rv50_f5s_cycle_of_transforming_relays() {
    let relays = "actor R4 8x8 {\n  on E4(v) {\n    yield\n    emit E1(v + 0)\n  }\n  loop { yield }\n}\n\
actor R2 8x8 {\n  on E1(v) {\n    yield\n    emit E3(v + 0)\n  }\n  loop { yield }\n}\n\
actor R5 8x8 {\n  on E0(v) {\n    yield\n    emit E4(v + 0)\n  }\n  loop { yield }\n}\n\
actor R3 8x8 {\n  on E3(v) {\n    yield\n    emit E0(v + 0)\n  }\n  loop { yield }\n}\n";
    let feeds = |a: &str, b: &str, c: &str| {
        format!(
            "{relays}proc p0() {{\n  emit E1({a})\n}}\nproc p1() {{\n  emit E4({b})\n}}\nproc p2() {{\n  emit E0({c})\n}}"
        )
    };
    // Rewritten (rulings ▸ Sixty-seventh round 1): no typed value reaches
    // the cycle, so each literal types its own event and the relays into
    // E4 and E0 are refused.
    let lit = probe(&feeds("300", "300", "1"));
    assert!(
        lit.defects.is_empty()
            && lit.diags.len() == 2
            && lit
                .diags
                .iter()
                .all(|d| d.starts_with("D-EMIT-MISMATCH [v + 0]")),
        "literals: {:?} {:?}",
        lit.diags,
        lit.defects
    );
    let typed = probe(&feeds("w", "w", "x"));
    assert!(
        typed.defects.is_empty()
            && !typed
                .diags
                .iter()
                .any(|d| d.contains("from its own binder"))
            && typed.diags.iter().any(|d| d.starts_with("D-EMIT-MISMATCH")),
        "typed: {:?} {:?}",
        typed.diags,
        typed.defects
    );
}

const TRANSFORMING: &str = "scene S {\n  on A(a) {\n    yield\n    emit B(a + 0)\n  }\n  on B(b) {\n    yield\n    emit A(b + 0)\n  }\n  loop { yield }\n}\n";

/// The same cycle fed by two typed values that disagree: one
/// D-EMIT-MISMATCH, no self-building relay.
#[test]
fn rv50_a_typed_fed_cycle_of_transforming_relays_is_an_emit_mismatch() {
    let src = format!("{TRANSFORMING}proc p() {{\n  emit A(x)\n  emit B(w)\n}}");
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
