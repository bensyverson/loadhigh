//! Probes from the independent review rv16 of the commits that check
//! template holes as expressions (holes.rs, D-HOLE-FORMAT), the rv15 fixes
//! (events.rs's `Slot`, `game_sram`, D-MEMBER-TWICE on a manifest), and
//! checker gaps 1 and 2 (field_names.rs, returns.rs, mismatch.rs, imports).
//! Each asserts the behavior the design states; the ignored ones are red
//! today, each with its reason.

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

fn of(src: &str, code: &str) -> Vec<Diagnostic> {
    checked(src)
        .into_iter()
        .filter(|d| d.code.name() == code)
        .collect()
}

// ---- events: the pre-pass and the walk -------------------------------------

/// 04 ▸ Events: "Each binder of `on Scored(points)` takes the type of the
/// matching argument of the event's `emit`s, wherever they are in the
/// program". `emit D(c)` passes `c`, a binder typed `u16` by `emit C(w)`,
/// so `z` is a `u16` and `let b: bool = z` is D-TYPE-MISMATCH. events.rs
/// `event_types` types the binders from a pre-pass run with no event types
/// (`Output::default()`, line 110), where `c` is Unknown, so `D`'s value is
/// never typed and the mismatch is lost.
#[test]
fn an_event_emitted_with_a_binder_types_its_own_binder() {
    let src = "var w: u16 = 0\nproc a() {\n  emit C(w)\n}\nactor X 8x8 {\n  on C(c) {\n    emit D(c)\n  }\n  yield\n}\nscene S {\n  on D(z) {\n    let b: bool = z\n  }\n  yield\n}\n";
    assert_eq!(of(src, "D-TYPE-MISMATCH").len(), 1, "{:#?}", all(src));
}

/// The same split, where it gives a false error. In program order the
/// first typed `emit B` passes `x`, a `Mood` (line 10), so `y` is a `Mood`
/// and the later `emit B(Dir.up)` is D-EMIT-MISMATCH, which the walk
/// reports, saying B passes Mood. But the pre-pass saw `x` as Unknown and
/// typed `y` from `Dir.up`, so `let mm: Mood = y`, legal by 04, is also
/// refused, "expected Mood in local mm, found Dir (y)": the two
/// diagnostics contradict each other, and an agent following the second
/// rewrites a correct handler.
#[test]
fn a_binder_has_the_type_the_emit_mismatch_names() {
    let src = "enum Mood { calm, angry }\nvar m: Mood = .calm\nproc a() {\n  emit A(m)\n}\nactor X 8x8 {\n  on A(x) {\n    emit B(x)\n  }\n  yield\n}\nscene S {\n  on B(y) {\n    let mm: Mood = y\n  }\n  yield\n}\nproc c2() {\n  emit B(Dir.up)\n}\n";
    let got = all(src);
    // Rulings ▸ Sixty-seventh round 1: `emit B(Dir.up)` types B, so `y` is
    // a `Dir`, the relay of A's `Mood` is refused at itself, and the
    // binder still has the type the mismatch names.
    if super::shadow::CORE_TYPING {
        assert!(
            got.len() == 2
                && got[0].starts_with(
                    "D-EMIT-MISMATCH: emit B passes Mood as value 1, and the emit at :19 passes Dir"
                )
                && got[1].starts_with("D-TYPE-MISMATCH: expected Mood in local mm, found Dir (y)"),
            "{got:#?}"
        );
        return;
    }
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("D-EMIT-MISMATCH"), "{got:#?}");
}

/// 04 ▸ Events (Revision 38): "A literal agrees with any type it fits
/// (`300` does not fit a `u8`)"; 08: "A literal the typed value's type
/// cannot hold is reported". `300` does not fit an `fx` (its greatest value
/// is 127.996, write.rs `check_value`'s D-LITERAL-RANGE), nor `40000` a
/// `px`, yet events.rs `fits` (line 259) bounds only an integer type and
/// sends the rest to `mismatch`, which lets any number stand for any number.
#[test]
fn a_literal_an_fx_or_px_cannot_hold_disagrees_with_it() {
    let src = "var f: fx = 0.5\nvar q: px = 0\nproc a() {\n  emit Big(f)\n  emit Big(300)\n  emit Far(q)\n  emit Far(40000)\n}\n";
    assert_eq!(of(src, "D-EMIT-MISMATCH").len(), 2, "{:#?}", all(src));
}

/// Order of emits across items and a negative literal, which work.
#[test]
fn a_negative_literal_and_a_later_item_are_held_to_the_first_typed_emit() {
    let src = "var p: u8 = 0\nproc a() {\n  emit Neg(-1)\n  emit Neg(p)\n}\n";
    let got = of(src, "D-EMIT-MISMATCH");
    assert_eq!(got.len(), 1, "{:#?}", all(src));
    assert_eq!(got[0].primary.line, 4);
    let src = "var p: u8 = 0\nvar w: u16 = 0\nactor A 8x8 {\n  emit E(p)\n  yield\n}\nscene S {\n  emit E(w)\n  yield\n}\n";
    let got = of(src, "D-EMIT-MISMATCH");
    assert_eq!(got.len(), 1, "{:#?}", all(src));
    assert_eq!(got[0].primary.line, 8);
}

// ---- selective imports beside a declaration ---------------------------------

/// A program's own `proc step` and `use std.platformer { step }`: which
/// one `step(3)` calls depends on which item comes later in the file.
/// symbols.rs `declare` inserts `Def::Imported` for the import's name and
/// `Def::Proc` for the item into one map (lines 204 and 265), the later
/// overwriting the earlier, so with the `use` second the call is checked
/// against `platformer.step` (D-ARG-COUNT, D-TYPE-MISMATCH) and with it
/// first the call is clean. 03 ▸ Scopes and names does not say whether a
/// name both declared and imported is legal; whatever it rules, the order
/// of two top-level items must not decide it (items are order-free).
/// Question 155 (rulings ▸ Forty-third round 6): the pair is D-MEMBER-TWICE
/// at the later of the two, and the bare name means the declaration.
#[test]
fn a_declared_and_imported_name_does_not_depend_on_item_order() {
    let body = "proc p() {\n  step(3)\n}\n";
    let decl = "proc step(x: u8) {\n}\n";
    let import = "use std.platformer { step }\n";
    let before = all(&format!("{import}{decl}{body}"));
    let after = all(&format!("{decl}{import}{body}"));
    let codes = |v: &[String]| -> Vec<String> {
        v.iter()
            .map(|d| d.split(':').next().unwrap_or("").to_owned())
            .collect()
    };
    assert_eq!(codes(&before), codes(&after), "{before:#?}\n{after:#?}");
}

#[test]
fn a_local_or_parameter_hides_an_ambiguous_import() {
    let src = "use std.platformer { step }\nuse std.sequencer { step }\nproc q(step: u8) {\n  let c: u8 = step\n}\nfn r() -> u8 {\n  let step: u8 = 1\n  return step\n}\n";
    assert_eq!(all(src), Vec::<String>::new());
}

// ---- holes in a top-level `let` --------------------------------------------

/// 03 ▸ Templates: "A template stored in a variable ... keeps references
/// to its holes' sources ... the compiler therefore allows holes that are
/// variables, fields, table cells and constants". A top-level `let` of a
/// template whose hole names a `var` is such a stored template. Since holes
/// are checked as expressions (holes.rs), the hole's `n` reaches
/// D-LET-NOT-CONSTANT, which 08 words for every top-level `let` ("cannot
/// read var"), so `let T: text = "hp {n}"` is now refused; before, a hole
/// was resolved by its head only and this was clean. The two rules
/// conflict and the design does not say which wins: this probe takes 03 ▸
/// Templates' side, and needs a ruling.
#[test]
fn a_stored_template_in_a_top_level_let_may_name_a_var() {
    let src = "var n: u8 = 0\nlet T: text = \"hp {n}\"\nproc p() {\n  text T at (0, 0)\n}\n";
    assert_eq!(all(src), Vec::<String>::new());
}

// ---- holes: depth ------------------------------------------------------------

/// review_probes2's deepest accepted right-nested expressions, inside a
/// hole of a `text` statement: the hole's frames (`descend`, the literal,
/// `template`) sit under the same walk. No overflow, and no diagnostic but
/// the checker's own depth limit.
#[test]
fn the_deepest_expression_a_hole_accepts_checks() {
    let mk = |n: usize, open: &str, close: &str| {
        let (open, close) = (open.repeat(n), close.repeat(n));
        format!(
            "fn g(x: i8) -> i8 {{ return x }}\nproc f() {{\n  let y: i8 = 2\n  text \"{{{open}y{close}}}\" at (0, 0)\n}}\n"
        )
    };
    for (open, close) in [("g(", ")"), ("(1 + ", ")"), ("-(", ")"), ("[", "][0]")] {
        let mut n = 1;
        while ldh_syntax::check("t.ldh", &mk(n + 1, open, close))
            .errors()
            .is_empty()
            && n < 2000
        {
            n += 1;
        }
        let src = mk(n, open, close);
        let parses = [ldh_syntax::check("t.ldh", &src)];
        let got = ldh_check::check(&parses).diagnostics;
        // Past its guard the checker reports its own limit, once, and
        // nothing else (rulings ▸ Forty-ninth round 16; leaf `1RMWGH`).
        let only_limit = got.len() == 1 && got[0].code == ldh_diag::Code::NestingTooDeep;
        assert!(got.is_empty() || only_limit, "{open} x{n}: {got:?}");
    }
}

// ---- unknown fields stay silent on legal members ---------------------------

#[test]
fn legal_members_of_known_types_draw_no_unknown_name() {
    let src = "use std.platformer\nrecord Inner { a: u8 }\nrecord Outer { i: Inner, b: u8 }\nrecord Row { n: u8, m: u8 }\ntable t: Row (n, m) {\n  1 2\n}\nactor Foe 8x8 {\n  hp: u8 = 1\n  yield\n}\npool foes: Foe[4]\nprotocol Hp { hp: u8 }\nvar o: Outer = Outer(i: Inner(a: 1), b: 2)\nvar s: platformer.State = platformer.State()\nvar g: u8 = 0\nproc p(h: Hp) {\n  g = o.i.a\n  o.i.a = 3\n  g = t[0].n\n  let gr: bool = s.grounded\n  g = h.hp\n  h.pos.x = 1\n  h.frame = 0\n  for k in foes {\n    k.anim = 0\n    k.pal = 1\n    k.flip = true\n  }\n  let f = foes.first\n  if let q = f {\n    g = q.hp\n  }\n  let b: bool = any(foes, it.hp > 0)\n}\n";
    let got: Vec<String> = all(src)
        .into_iter()
        .filter(|d| d.starts_with("D-UNKNOWN-NAME"))
        .collect();
    assert!(got.is_empty(), "{got:#?}");
}

// ---- long member chains --------------------------------------------------------

/// A member chain is postfix, not nesting, so the parser takes any length;
/// members.rs `field` recurses once per `.` (line 133), now through
/// field_names.rs `checked_member` too. Long chains on a record base and
/// on an unknown one, read, written and in a hole, must not overflow.
#[test]
fn a_long_member_chain_checks() {
    for n in [600, 10000] {
        let chain = ".i".repeat(n);
        for src in [
            format!(
                "record R {{ i: u8 }}\nvar r: R = R(i: 1)\nproc f() {{\n  let x = r{chain}\n}}\n"
            ),
            format!("proc f() {{\n  let x = held{chain}\n}}\n"),
            format!("record R {{ i: u8 }}\nvar r: R = R(i: 1)\nproc f() {{\n  r{chain} = 1\n}}\n"),
            format!("proc f() {{\n  text \"{{held{chain}}}\" at (0, 0)\n}}\n"),
        ] {
            let parse = ldh_syntax::check("t.ldh", &src);
            eprintln!("n {n}: {} parse errors", parse.errors().len());
            let parses = [parse];
            let _ = ldh_check::check(&parses);
        }
    }
}
