//! Leaf bclJUH (5), rv262's gaps: `pad.pending` is run-time state (the
//! dirty bits the trickle clears), so a top-level `let` that reads it,
//! directly, through a handle, through a `fn` or through a left-out field
//! default, is D-LET-NOT-CONSTANT as `ink_at` is (const_let/reads/walk.rs,
//! effects/storage.rs ▸ field_read). `shown` was already refused in a
//! `let` (D-TEST-ONLY at the call, D-LET-NOT-CONSTANT beside it); the last
//! test pins that.

use ldh_diag::Severity;

fn errors(src: &str) -> Vec<(&'static str, String)> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| (d.code.name(), d.message.clone()))
        .collect()
}

fn codes(src: &str) -> Vec<&'static str> {
    errors(src).into_iter().map(|(c, _)| c).collect()
}

/// `decls` after a canvas, then a scene that runs.
fn program(decls: &str) -> String {
    format!("canvas pad 16x16\n{decls}scene Main {{\n  loop {{ yield }}\n}}\nstart Main\n")
}

#[test]
fn a_let_reading_pending_is_not_constant() {
    let src = program("let k: bool = pad.pending\n");
    let got = errors(&src);
    assert_eq!(got.len(), 1, "{got:#?}\n{src}");
    assert_eq!(got[0].0, "D-LET-NOT-CONSTANT");
    assert!(
        got[0].1.contains("cannot read canvas (pad.pending)"),
        "{got:#?}"
    );
}

/// A handle's `pending` reads whichever canvas the handle holds, and a
/// `fn` that reads it, by name or through a parameter, carries the read.
#[test]
fn pending_through_a_handle_a_fn_or_a_default_is_not_constant() {
    for decls in [
        "let h: canvas = pad\nlet k: bool = h.pending\n",
        "fn r() -> bool { return pad.pending }\nlet k: bool = r()\n",
        "fn rh(c: canvas) -> bool { return c.pending }\nlet k: bool = rh(pad)\n",
        "record R { v: bool = pad.pending }\nlet r: R = R()\nlet k: bool = r.v\n",
        "fn f(ok: bool = pad.pending) -> bool {\n  return ok\n}\nlet k: bool = f()\n",
        "let k: bool = !pad.pending && true\n",
    ] {
        let src = program(decls);
        assert_eq!(codes(&src), ["D-LET-NOT-CONSTANT"], "{src}");
    }
}

/// A table is ROM too: a row's left-out field whose default reads
/// `pending` is D-TABLE-NOT-CONSTANT, as one reading `ink_at` is.
#[test]
fn a_table_defaulting_to_pending_is_not_constant() {
    for read in ["pad.pending", "ink_at(pad, 0, 0) == 1"] {
        let src = program(&format!(
            "record L {{ t: u8, b: bool = {read} }}\ntable ls: L (t) {{\n  A: 1\n}}\n"
        ));
        let got = codes(&src);
        assert_eq!(got, ["D-TABLE-NOT-CONSTANT"], "{read}: {src}");
    }
}

/// The state is the same one `ink_at` names, through a `fn` or direct.
#[test]
fn pending_names_the_canvas_state_as_ink_at_does() {
    let state = |src: &str| {
        let got = errors(src);
        assert_eq!(got.len(), 1, "{got:#?}\n{src}");
        let after = got[0].1.split("cannot read ").nth(1).unwrap_or("");
        after.split(" (").next().unwrap_or("").to_owned()
    };
    let pending = state(&program("let k: bool = pad.pending\n"));
    let ink = state(&program("let k: u8 = ink_at(pad, 0, 0)\n"));
    assert_eq!(pending, ink);
}

/// What still checks clean: the sides (constants), `pending` read at run
/// time, and a `fn` that reads it, called at run time.
#[test]
fn pending_read_at_run_time_and_the_sides_stay_clean() {
    for decls in [
        "let k: u8 = pad.width\n",
        "let h: canvas = pad\nlet k: u8 = h.height\n",
        "fn r(c: canvas) -> bool { return c.pending }\nvar k: bool = false\n",
        "var busy: bool = false\n",
    ] {
        let src = program(decls);
        assert_eq!(codes(&src), Vec::<&str>::new(), "{src}");
    }
    let run_time = "canvas pad 16x16\nvar busy: bool = false\nfn r(c: canvas) -> bool { return c.pending }\nscene Main {\n  let a = pad.pending\n  let h: canvas = pad\n  busy = h.pending || r(pad)\n  loop { yield }\n}\nstart Main\n";
    assert_eq!(codes(run_time), Vec::<&str>::new(), "{run_time}");
}

/// `shown` in a `let`, direct or through a `fn`, is refused twice over:
/// where it stands outside a test, and as a read of the screen.
#[test]
fn shown_in_a_let_is_test_only_and_not_constant() {
    for decls in [
        "let k: bool = shown(\"hi\")\n",
        "fn s() -> bool { return shown(\"hi\") }\nlet k: bool = s()\n",
    ] {
        let src = program(decls);
        let got = codes(&src);
        assert!(got.contains(&"D-TEST-ONLY"), "{got:?}\n{src}");
        assert!(got.contains(&"D-LET-NOT-CONSTANT"), "{got:?}\n{src}");
    }
}

/// The effect facts agree with the `let` rule: a callable that reads
/// `pending`, by the canvas's name or through a handle, reads the canvas
/// as one that calls `ink_at` does; a side reads nothing.
#[test]
fn the_effect_facts_count_pending_as_a_canvas_read() {
    use ldh_check::{Device, Target};
    let canvas = Target::Device(Device::Canvas);
    let src = "canvas pad 16x16\nfn by_name() -> bool { return pad.pending }\nfn by_handle(c: canvas) -> bool { return c.pending }\nfn by_local() -> bool {\n  let h: canvas = pad\n  return h.pending\n}\nfn by_ink() -> u8 { return ink_at(pad, 0, 0) }\nfn sides(c: canvas) -> u8 { return c.width +| pad.height }\nscene S {\n  loop { yield }\n}\nstart S\n";
    let parses = [ldh_syntax::check("t.ldh", src)];
    let c = ldh_check::check(&parses);
    let facts = &c.program.effects;
    let reads = |name: &str| facts.callable(name).unwrap().reads().any(|t| *t == canvas);
    for name in ["by_ink", "by_name", "by_handle", "by_local"] {
        assert!(reads(name), "{name}");
    }
    assert!(!reads("sides"));
}
