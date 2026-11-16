//! Probes from the independent review rv16 of the commits that check
//! template holes as expressions (holes.rs, D-HOLE-FORMAT), the rv15 fixes
//! (events.rs's `Slot`, `game_sram`, D-MEMBER-TWICE on a manifest), and
//! checker gaps 1 and 2 (field_names.rs, returns.rs, mismatch.rs, imports).
//! Each asserts the behavior the design states; the ignored ones are red
//! today, each with its reason.
//!
//! Its probes of the event payload inference went with the inference
//! (rulings ▸ Eighty-first round 1: a payload is declared).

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

// ---- events: the pre-pass and the walk -------------------------------------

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
#[ignore = "pre-release: about 0.8 s alone; a depth probe; depth.rs keeps the limit warm"]
fn prerelease_the_deepest_expression_a_hole_accepts_checks() {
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

// `anim` and `pal` of a kind with no sprite were here; rulings ▸
// Sixty-first round 2 make reading or writing either D-UNKNOWN-NAME, which
// the checker gives since the cut-over (leaf kVipam).
#[test]
fn legal_members_of_known_types_draw_no_unknown_name() {
    let src = "use std.platformer\nrecord Inner { a: u8 }\nrecord Outer { i: Inner, b: u8 }\nrecord Row { n: u8, m: u8 }\ntable t: Row (n, m) {\n  1 2\n}\nactor Foe 8x8 {\n  hp: u8 = 1\n  yield\n}\npool foes: Foe[4]\nprotocol Hp { hp: u8 }\nvar o: Outer = Outer(i: Inner(a: 1), b: 2)\nvar s: platformer.State = platformer.State()\nvar g: u8 = 0\nproc p(h: Hp) {\n  g = o.i.a\n  o.i.a = 3\n  g = t[0].n\n  let gr: bool = s.grounded\n  g = h.hp\n  h.pos.x = 1\n  h.frame = 0\n  for k in foes {\n    k.flip = true\n  }\n  let f = foes.first\n  if let q = f {\n    g = q.hp\n  }\n  let b: bool = any(foes, it.hp > 0)\n}\n";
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
