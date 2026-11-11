//! The fixes of review rv17 (leaf `va2Fvz`): each value position of an
//! event is typed on its own, by the earliest `emit` in source order whose
//! value there has a known type, whatever its other values do (04 ▸
//! Events); arrays of different number types disagree; a proc or task in a
//! hole of a top-level `let` or `var`, bare or qualified, draws the code it
//! draws in a body.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

/// Each diagnostic as `CODE: message | remedy :line`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| {
            format!(
                "{}: {} | {} :{}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or(""),
                d.primary.line
            )
        })
        .collect()
}

// ---- each value position on its own ----------------------------------------

/// `emit E(w, w)` is refused at value 1 (a `u16` where `p`, a `u8`, came
/// first), yet it is the earliest emit with a typed value 2, so `b` is a
/// `u16`: the refusal at value 1 does not untype value 2.
#[test]
fn an_emit_refused_at_one_value_still_types_the_others() {
    let src = "var p: u8 = 0\nvar w: u16 = 0\nproc a() {\n  emit E(p, 0)\n  emit E(w, w)\n}\nscene S {\n  on E(a, b) {\n    let z: bool = b\n  }\n  yield\n}\n";
    let got = all(src);
    assert_eq!(got.len(), 2, "{got:#?}");
    assert!(
        got.iter().any(
            |d| d.starts_with("D-EMIT-MISMATCH: emit E passes u16 as value 1") && d.ends_with(":5")
        ),
        "{got:#?}"
    );
    assert!(
        got.iter()
            .any(|d| d.starts_with("D-TYPE-MISMATCH") && d.contains("found u16 (b)")),
        "{got:#?}"
    );
}

/// A literal before the first typed value that the type cannot hold is
/// refused at the typed emit, which still types the binder.
#[test]
fn a_typed_value_refused_by_an_earlier_literal_still_types_the_binder() {
    let src = "var p: u8 = 0\nproc a() {\n  emit E(300)\n  emit E(p)\n}\nscene S {\n  on E(e) {\n    let z: bool = e\n  }\n  yield\n}\n";
    let got = all(src);
    assert_eq!(got.len(), 2, "{got:#?}");
    assert!(
        got.iter()
            .any(|d| d.starts_with("D-EMIT-MISMATCH") && d.ends_with(":4")),
        "{got:#?}"
    );
    assert!(
        got.iter()
            .any(|d| d.starts_with("D-TYPE-MISMATCH") && d.contains("found u8 (e)")),
        "{got:#?}"
    );
}

/// An emit that passes another count of values than the first types
/// nothing: it is refused whole.
#[test]
fn an_emit_of_another_count_types_nothing() {
    let src = "var p: u8 = 0\nvar w: u16 = 0\nproc a() {\n  emit E(p)\n  emit E(w, w)\n}\nscene S {\n  on E(a, b) {\n    let z: bool = b\n  }\n  yield\n}\n";
    let got = all(src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("D-EMIT-MISMATCH"), "{got:#?}");
    assert!(got[0].contains("passes 2 values"), "{got:#?}");
}

/// Around a relay, the refused emit still types its other value, so an
/// event fed by the relay keeps a type the walk agrees with.
#[test]
fn a_relay_through_a_refused_emit_keeps_its_type() {
    let src = "var p: u8 = 0\nvar w: u16 = 0\nproc a() {\n  emit E(p, 0)\n  emit E(w, w)\n}\nscene S {\n  on E(a, b) {\n    emit F(b)\n  }\n  on F(f) {\n    let z: bool = f\n  }\n  yield\n}\n";
    let got = all(src);
    assert_eq!(got.len(), 2, "{got:#?}");
    assert!(
        got.iter()
            .any(|d| d.starts_with("D-TYPE-MISMATCH") && d.contains("found u16 (f)")),
        "{got:#?}"
    );
}

/// Many emits of many values, relayed through many handlers, settle with
/// every binder typed: nothing is given up.
#[test]
fn many_relays_of_a_wide_event_keep_every_binder_typed() {
    let names: Vec<String> = (0..16).map(|i| format!("a{i}")).collect();
    let mut s = String::from("var w: u16 = 0\nscene S {\n");
    for _ in 0..300 {
        s.push_str(&format!(
            "  on Big({}) {{\n    emit Z(a15)\n  }}\n",
            names.join(", ")
        ));
    }
    s.push_str("  yield\n}\n");
    for j in 0..16 {
        let vals: Vec<&str> = (0..16).map(|i| if i == j { "x" } else { "0" }).collect();
        s.push_str(&format!(
            "actor P{j} 8x8 {{\n  on P{j}(x) {{\n    emit Big({})\n  }}\n  yield\n}}\n",
            vals.join(", ")
        ));
    }
    s.push_str("proc seed() {\n");
    for j in 0..16 {
        s.push_str(&format!("  emit P{j}(w)\n"));
    }
    s.push_str("}\nscene T {\n  on Z(z) {\n    let q: bool = z\n  }\n  yield\n}\n");
    let got = all(&s);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("found u16 (z)"), "{got:#?}");
}

// ---- arrays ------------------------------------------------------------------

#[test]
fn rings_and_nested_arrays_of_different_number_types_disagree() {
    for (da, db) in [
        ("var a: ring<u8, 4>", "var b: ring<u16, 4>"),
        ("var a: ring<fx, 4>", "var b: ring<px, 4>"),
    ] {
        let src = format!("{da}\n{db}\nproc p() {{\n  emit E(a)\n  emit E(b)\n}}\n");
        let got = all(&src);
        assert_eq!(got.len(), 1, "{da} / {db}: {got:#?}");
        assert!(got[0].starts_with("D-EMIT-MISMATCH"), "{got:#?}");
    }
    // The same type agrees.
    let src = "var a: ring<u8, 4>\nvar b: ring<u8, 4>\nproc p() {\n  emit E(a)\n  emit E(b)\n}\n";
    assert_eq!(all(src), Vec::<String>::new());
}

// ---- holes of top-level lets and vars ----------------------------------------

#[test]
fn a_proc_in_a_hole_of_a_top_level_var_has_the_top_level_remedy() {
    let src = "use std.sequencer\nvar T: text = \"a {sequencer.load(1)} {rand(0, 3)}\"\n";
    // `sequencer.load` has no result, so its hole is D-NO-RESULT (rulings ▸
    // Forty-sixth round 9), and that alone: a call with no result is not
    // D-PROC-IN-EXPRESSION as well (rulings ▸ Forty-seventh round 1; this
    // expected both before). `rand` keeps the top-level remedy.
    let mut got = all(src);
    assert!(
        got[0].starts_with("D-NO-RESULT: sequencer.load(1) has no result"),
        "{got:#?}"
    );
    got.remove(0);
    assert_eq!(got.len(), 1, "{got:#?}");
    for d in &got {
        assert!(d.starts_with("D-PROC-IN-EXPRESSION"), "{got:#?}");
        assert!(
            d.contains("call it in a proc, keep its result in a var, and name the var in the hole"),
            "{got:#?}"
        );
    }
}

#[test]
fn a_qualified_member_that_is_no_proc_in_a_hole_is_clean() {
    let src = "use std.sound\nlet T: text = \"{sound.P2} {sound.fresh}\"\n";
    assert_eq!(all(src), Vec::<String>::new());
}
