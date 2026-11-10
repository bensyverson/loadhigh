//! Rulings ▸ Thirty-seventh round 1 to 3, syntax side, as
//! scripts/test_ldh_grammar_thirty_seventh.py pins them for the Python
//! checker: `goto X seamless fade N`, where `fade` and an integer follow
//! `seamless` only; and a sprite's parts after its frame list (on its line
//! until the thirty-ninth round allowed a break before each,
//! thirty_ninth_round.rs), the first with no `from` and every later one with
//! one. `part` is
//! contextual: a keyword only there. What a part may be named is ldh-check's
//! rule, not the parser's.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{GotoStmt, ItemKind, Node};
use ldh_syntax::{NodeKind, check, parse};

const LEAD: &str = "sprite lead 32x32 from \"pulse.png\" (rest, sing)";

fn errors(src: &str) -> Vec<Diagnostic> {
    check("t.ldh", src).errors().to_vec()
}

#[track_caller]
fn assert_parses(src: &str) {
    let errs = errors(src);
    let described: Vec<String> = errs
        .iter()
        .map(|d| format!("{}:{}: {}", d.primary.line, d.primary.col, d.message))
        .collect();
    assert!(errs.is_empty(), "{src:?}: {described:?}");
}

#[track_caller]
fn only_error(src: &str) -> Diagnostic {
    let errs = errors(src);
    assert_eq!(errs.len(), 1, "{src:?}: {errs:#?}");
    errs.into_iter().next().unwrap()
}

#[track_caller]
fn assert_error_at(src: &str, code: Code, at: (u32, u32)) {
    let d = only_error(src);
    assert_eq!(d.code, code, "{src:?}: {d:#?}");
    assert_eq!((d.primary.line, d.primary.col), at, "{src:?}: {d:#?}");
}

fn proc_(stmt: &str) -> String {
    format!("proc p() {{\n  {stmt}\n}}\n")
}

fn lead(rest: &str) -> String {
    format!("{LEAD}{rest}")
}

// ---- `goto X seamless fade N` ----------------------------------------------

#[test]
fn a_seamless_goto_may_fade() {
    assert_parses(&proc_("goto Options seamless fade 4"));
}

#[test]
fn a_seamless_goto_without_fade_still_parses() {
    // Guard.
    assert_parses(&proc_("goto Options seamless"));
    assert_parses(&proc_("goto Options"));
}

#[test]
fn fade_without_seamless_is_refused() {
    // Guard: refused before the change too, and must stay refused.
    assert_error_at(&proc_("goto Options fade 4"), Code::Syntax, (2, 16));
}

#[test]
fn fade_before_seamless_is_refused() {
    // Guard.
    assert_error_at(
        &proc_("goto Options fade 4 seamless"),
        Code::Syntax,
        (2, 16),
    );
}

#[test]
fn fade_needs_a_count() {
    assert_eq!(
        only_error(&proc_("goto Options seamless fade")).code,
        Code::Syntax
    );
}

#[test]
fn the_count_is_an_integer_literal() {
    assert_error_at(
        &proc_("goto Options seamless fade n"),
        Code::Syntax,
        (2, 30),
    );
}

#[test]
fn the_count_cannot_wrap_to_the_next_line() {
    assert!(!errors(&proc_("goto Options seamless fade\n  4")).is_empty());
}

#[test]
fn a_faded_goto_may_stand_in_a_handler() {
    assert_parses("scene Stage {\n  on press select { goto Options seamless fade 4 }\n}\n");
}

#[test]
fn fade_is_still_a_name_elsewhere() {
    // Guard.
    assert_parses(&proc_("let fade = 3\n  x = fade + 1"));
}

fn gotos(src: &str) -> Vec<(String, bool, Option<u64>)> {
    let p = parse("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    p.root()
        .descendants()
        .into_iter()
        .filter(|n| n.kind == NodeKind::GotoStmt)
        .map(|n| {
            let g = GotoStmt::cast(Node::new(n, p.source())).expect("a goto");
            (
                g.target().unwrap().text.to_owned(),
                g.is_seamless(),
                g.fade(),
            )
        })
        .collect()
}

#[test]
fn a_goto_reads_its_target_seamless_and_fade() {
    let got = gotos(&proc_(
        "goto A\n  goto B seamless\n  goto C seamless fade 4\n  goto D seamless fade 0",
    ));
    assert_eq!(
        got,
        [
            ("A".to_owned(), false, None),
            ("B".to_owned(), true, None),
            ("C".to_owned(), true, Some(4)),
            ("D".to_owned(), true, Some(0)),
        ]
    );
}

#[test]
fn a_fade_too_large_for_any_integer_reads_as_its_text() {
    // The value is ldh-check's to range-check (D-LITERAL-RANGE); a count no
    // u64 holds reads as u64::MAX, so it is still out of range there.
    let got = gotos(&proc_("goto C seamless fade 99999999999999999999999"));
    assert_eq!(got[0].2, Some(u64::MAX));
}

// ---- a sprite's parts --------------------------------------------------------

#[test]
fn a_sprite_may_declare_one_part() {
    assert_parses(&lead(" part hat (bare, narrow, half, wide)\n"));
}

#[test]
fn later_parts_name_their_sheets() {
    assert_parses(&lead(
        " part who (froggy, mimi) part hat from \"hats.png\" (bare, wide) part trick from \"tricks.png\" (plain, shades)\n",
    ));
}

#[test]
fn a_part_may_have_one_variant() {
    assert_parses(&lead(" part who (froggy)\n"));
}

#[test]
fn parts_come_before_the_animations() {
    assert_parses(&lead(
        " part hat (bare, wide) {\n  bop: [rest, sing] every 8\n}\n",
    ));
}

#[test]
fn a_sprite_without_a_file_may_have_parts() {
    assert_parses("sprite lead 16x16 (rest) part hat (bare, wide)\n");
}

#[test]
fn a_sprite_with_an_override_may_have_parts() {
    assert_parses(
        "sprite lead 16x16 from \"a.png\" dmg \"a.dmg.png\" (rest) part hat (bare, wide)\n",
    );
}

#[test]
fn a_variant_list_may_wrap_after_a_comma() {
    assert_parses(&lead(" part hat (bare,\n  narrow, wide)\n"));
}

#[test]
fn the_first_part_takes_no_file() {
    assert_error_at(
        &lead(" part hat from \"hats.png\" (bare, wide)\n"),
        Code::Syntax,
        (1, 58),
    );
}

#[test]
fn a_later_part_needs_a_file() {
    assert_error_at(
        &lead(" part who (froggy) part hat (bare, wide)\n"),
        Code::Syntax,
        (1, 76),
    );
}

#[test]
fn a_part_on_its_own_line_is_accepted() {
    // Was refused until rulings ▸ Thirty-ninth round 2 (open question 95,
    // option b) allowed a break before `part`; thirty_ninth_round.rs pins it.
    assert_parses(&lead("\n  part hat (bare, wide)\n"));
}

#[test]
fn a_part_needs_variants() {
    assert_eq!(only_error(&lead(" part hat ()\n")).code, Code::Syntax);
}

#[test]
fn a_part_needs_a_name() {
    assert_eq!(only_error(&lead(" part (bare, wide)\n")).code, Code::Syntax);
}

#[test]
fn a_trailing_comma_after_the_variants_is_refused() {
    assert_eq!(
        only_error(&lead(" part hat (bare, wide,)\n")).code,
        Code::Syntax
    );
}

#[test]
fn parts_after_the_animations_are_refused() {
    // Guard.
    assert!(!errors(&lead(" {\n  bop: [rest, sing]\n} part hat (bare, wide)\n")).is_empty());
}

#[test]
fn a_reserved_word_as_a_part_is_a_reserved_name() {
    assert_eq!(
        only_error(&lead(" part song (a, b)\n")).code,
        Code::ReservedName
    );
}

#[test]
fn part_is_a_name_elsewhere() {
    // Guard.
    assert_parses(&proc_("let part = 3\n  part = part + 1"));
    assert_parses("record R { part: u8 }\nsprite part 8x8 (a)\n");
}

#[test]
fn a_later_parts_name_and_file_are_not_an_override() {
    assert_parses(&lead(
        " part who (a) part dmg from \"x.png\" (b) part gbc from \"y.png\" (c)\n",
    ));
}

#[test]
fn a_broken_part_is_reported_once_and_the_next_item_still_parses() {
    // Recovery: the error is the part's, and the item after it is read.
    let src = format!(
        "{}var x: u8 = 0\n",
        lead(" part hat from \"h.png\" (bare)\n")
    );
    let p = check("t.ldh", &src);
    assert_eq!(p.errors().len(), 1, "{:?}", p.errors());
    let kinds: Vec<_> = p.file().items().map(|i| i.kind).collect();
    assert!(kinds.contains(&ItemKind::Var), "{kinds:?}");
}

#[test]
fn two_broken_sprites_report_two_errors() {
    // Recovery goes on to the next item after each.
    let src = format!(
        "{}{}",
        lead(" part hat from \"h.png\" (bare)\n"),
        lead(" part who (a) part hat (b)\n")
    );
    assert_eq!(errors(&src).len(), 2, "{:?}", errors(&src));
}

#[test]
fn a_sprite_reads_its_frames_parts_and_animations() {
    let src = lead(
        " part who (froggy, mimi) part hat from \"hats.png\" (bare, wide) {\n  bop: [rest, sing] every 8\n}\n",
    );
    let p = parse("t.ldh", &src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let file = p.file();
    let sprite = file.items().next().unwrap();
    let frames: Vec<_> = sprite.sprite_frames().iter().map(|n| n.text).collect();
    assert_eq!(frames, ["rest", "sing"]);
    let anims: Vec<_> = sprite.sprite_anims().iter().map(|n| n.text).collect();
    assert_eq!(anims, ["bop"]);
    let parts = sprite.sprite_parts();
    let read: Vec<_> = parts
        .iter()
        .map(|part| {
            (
                part.name().unwrap().text,
                part.file(),
                part.variants().iter().map(|n| n.text).collect::<Vec<_>>(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            ("who", None, vec!["froggy", "mimi"]),
            ("hat", Some("\"hats.png\""), vec!["bare", "wide"]),
        ]
    );
}

#[test]
fn a_variant_may_be_named_from() {
    // `from` is contextual; the variants are the words inside the list.
    let p = parse(
        "t.ldh",
        &lead(" part a (x) part b from \"b.png\" (from, to)\n"),
    );
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let file = p.file();
    let parts = file.items().next().unwrap().sprite_parts();
    let names: Vec<_> = parts[1].variants().iter().map(|n| n.text).collect();
    assert_eq!(names, ["from", "to"]);
}

#[test]
fn a_sprite_without_parts_reads_none() {
    // Guard.
    let p = parse("t.ldh", &lead("\n"));
    let file = p.file();
    assert!(file.items().next().unwrap().sprite_parts().is_empty());
}
