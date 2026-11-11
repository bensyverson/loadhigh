//! Probes from the independent review rv15 of the commits that parse
//! template holes into the tree and add L-SHADOWS-FRAME, D-SHADOWS-LOCAL,
//! D-EMIT-MISMATCH and D-SRAM-SIZE (and of nfc.rs/strings.rs). Each asserts
//! the behavior the design states and is `#[ignore]`d because the code
//! does not do it yet; run them with
//! `cargo test -p ldh-check --test rv15_probes -- --ignored`.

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

// ---- D-SRAM-SIZE ---------------------------------------------------------------

/// 08 ▸ D-SRAM-SIZE: `sram:` is "a byte count from the save memory sizes
/// the target's cartridge offers ... any other number, or anything not a
/// number, is refused". `0x2000` is the number 8192 (02 ▸ Literals: a hex
/// literal is an integer), yet items.rs `game_sram` reads the value with
/// `str::parse::<u32>`, which takes only decimal digits, and reports
/// `sram: 0x2000 is no size a dmg cartridge offers`: false.
#[test]
#[ignore = "rv15: game_sram parses only decimal, so 0x2000 (8192) is refused"]
fn sram_written_in_hex_is_the_byte_count_it_spells() {
    let src = "game G { target: dmg, edition: 1, sram: 0x2000 }\n";
    assert_eq!(all(src), Vec::<String>::new());
}

// ---- events --------------------------------------------------------------------

/// 04 ▸ Events (Revision 37): "a value whose type is not known, or an
/// integer literal, constrains nothing". Here the first emit passes `1`
/// and the second a `u16`, so the binder is a `u16` and `let b: bool = n`
/// is D-TYPE-MISMATCH, as it is when the two emits are swapped. events.rs
/// `emit` stores the literal as the first known value (`t.is_known()` is
/// true of `IntLit`), fills a value only while it is `None`, and
/// `event_types` then maps that `IntLit` to Unknown: the binder is untyped
/// and the mismatch is lost.
#[test]
#[ignore = "rv15: a literal emitted first leaves the binder untyped despite a typed later emit"]
fn a_literal_emitted_first_constrains_nothing() {
    let src = "var p: u16 = 0\nproc a() {\n  emit Scored(1)\n  emit Scored(p)\n}\nscene S {\n  on Scored(n) {\n    let b: bool = n\n  }\n}\n";
    let got = of(src, "D-TYPE-MISMATCH");
    assert_eq!(got.len(), 1, "{:#?}", all(src));
}

/// 04 ▸ Events: "emits of one name that disagree in count or type are
/// D-EMIT-MISMATCH at the later one"; 08's row lets only "an integer
/// literal against an integer type" agree with anything. A `u8` and an
/// `fx` disagree, but events.rs compares them with `Checker::mismatch`,
/// which returns None for any two numeric types (mismatch.rs, the
/// `numeric(w) && numeric(g)` arm), so nothing is reported and the
/// binder is silently a `u8` that an `fx` is passed to.
#[test]
#[ignore = "rv15: numeric types never disagree, so u8 and fx emits pass"]
fn emits_of_a_u8_and_an_fx_disagree_in_type() {
    let src = "var p: u8 = 0\nvar f: fx = 0.5\nproc a() {\n  emit Scored(p)\n  emit Scored(f)\n}\n";
    let got = of(src, "D-EMIT-MISMATCH");
    assert_eq!(got.len(), 1, "{:#?}", all(src));
}

// ---- D-UNKNOWN-DECOMPOSED ------------------------------------------------------

/// A combining mark right after a hole whose expression holds braces: the
/// unit before the mark is the hole, so the message must name it (as it
/// does for `{1}`). strings.rs `units` ends a hole at the first `}`
/// (`text[i..stop].find('}')`), not the one that matches, as 02 ▸
/// Literals and the parser read it (question 140 (2)), so it names `}` as
/// the base: "holds } followed by U+0301 ... does not join to }".
#[test]
#[ignore = "rv15: strings.rs units ends a hole at its first }, not the matching one"]
fn a_mark_after_a_hole_holding_braces_names_the_hole() {
    let src = "let A = \"{if true {1} else {2}}\u{301}\"\n";
    let got = of(src, "D-UNKNOWN-DECOMPOSED");
    assert_eq!(got.len(), 1, "{:#?}", all(src));
    assert!(
        got[0]
            .message
            .contains("holds {if true {1} else {2}} followed by U+0301"),
        "{}",
        got[0].message
    );
}

// ---- template holes in the checker --------------------------------------------

/// 08 ▸ L-SHADOWS-FRAME: "once per actor and name, at the first bare use
/// (a read or a place's base) that resolves to the declaration". A hole is
/// an expression (03 ▸ Templates), so `{stand}` is such a read of the
/// field; the lint is raised only from `name_value` and the write path
/// (shadows_frame.rs), which expr.rs `template` never reaches, so a field
/// read only in a hole hides the frame silently.
#[test]
#[ignore = "rv15: a bare use inside a template hole never reaches shadows_frame"]
fn a_field_read_in_a_hole_names_the_frame_it_hides() {
    let src = "game Drawing { target: dmg, edition: 1 }\nsprite hero 8x8 (stand, walk1) {\n  walk: [stand, walk1] every 8\n}\nactor Hero 8x8 sprite hero {\n  stand: u8 = 0\n  every frame {\n    text \"{stand}\" at (0, 0)\n  }\n}\n";
    assert_eq!(of(src, "L-SHADOWS-FRAME").len(), 1, "{:#?}", all(src));
}

/// `true`, `false` and `back` are literal words (02 ▸ Literals; ldh.lark
/// `literal`), and the parser now parses `{true}` into a Literal; 03 ▸
/// Templates: "A template shown immediately may hold any expression".
/// expr.rs `template` still reads a simple hole's head as a name and
/// reports `true is not declared`, which is false. (This textual path is
/// older than the hole commit; the probe stands for part (b) of question
/// 133, which types a hole as any expression.)
#[test]
#[ignore = "rv15: expr.rs template calls a literal word in a hole undeclared"]
fn a_literal_word_in_a_hole_is_no_undeclared_name() {
    let src = "proc p() {\n  text \"{true} {false}\" at (0, 0)\n}\n";
    assert_eq!(of(src, "D-UNKNOWN-NAME").len(), 0, "{:#?}", all(src));
}
