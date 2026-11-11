//! Rulings ▸ Twenty-eighth round, as scripts/test_ldh_grammar_check.py ▸
//! TwentyEighthRound pins it for the Python checker: `x is Fire` is
//! D-BARE-MEMBER at the name with the fix `.Fire` (1, open question 35);
//! one leading byte-order mark is accepted silently (3); a reserved word
//! never ends an operand, so a `.` after one starts an implicit member, and
//! `...` is D-RANGE-SPELLING, fixed to `..=` (5, open question 36); `struct`
//! at an item's start is D-RECORD-SPELLING, fixed to `record` (10). Each
//! recovers, so the rest of the file still parses.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::ItemKind;
use ldh_syntax::{check, parse};

const UNION: &str = "union Action { Fight(target: u8), Fire, Heal(target: u8), Run }\n";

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

/// The one error `src` has; it must have exactly one.
#[track_caller]
fn only_error(src: &str) -> Diagnostic {
    let errs = errors(src);
    assert_eq!(errs.len(), 1, "{src:?}: {errs:#?}");
    errs.into_iter().next().unwrap()
}

/// `src` with every fix of every error applied.
fn fixed(src: &str) -> String {
    let mut edits: Vec<_> = errors(src).into_iter().flat_map(|d| d.fixes).collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    let mut out = src.to_owned();
    for e in edits {
        out.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    out
}

// ---- `x is Fire` (ruling 1) ------------------------------------------------

#[test]
fn is_with_a_bare_name_is_bare_member_at_the_name() {
    let src = format!("{UNION}fn f(a: Action) -> bool {{\n  return a is Fire\n}}\n");
    let d = only_error(&src);
    assert_eq!(d.code, Code::BareMember);
    assert_eq!((d.primary.line, d.primary.col), (3, 15));
    assert_eq!(
        d.message,
        "Fire after is names a variant, written .Fire; a bare name is never a member or variant"
    );
    assert_eq!(d.fixes.len(), 1);
    assert_eq!(d.fixes[0].replacement, ".");
    assert_eq!(d.fixes[0].span.start, d.primary.start);
    assert_parses(&fixed(&src));
}

#[test]
fn is_with_a_bare_name_recovers_before_a_block() {
    // The case the ruling quotes: before 43d5326's successor it was a
    // D-SYNTAX at `{`. The block and the rest of the file still parse.
    let src =
        format!("{UNION}proc f(a: Action) {{\n  if a is Fire {{ step() }}\n  let x = = 1\n}}\n");
    let errs = errors(&src);
    let codes: Vec<(Code, u32)> = errs.iter().map(|d| (d.code, d.primary.line)).collect();
    assert_eq!(
        codes,
        [(Code::BareMember, 3), (Code::Syntax, 4)],
        "{errs:#?}"
    );
}

#[test]
fn is_with_a_qualified_or_dotted_variant_still_parses() {
    assert_parses(&format!(
        "{UNION}fn f(a: Action) -> bool {{\n  return a is .Fire || a is Action.Run\n}}\n"
    ));
}

// ---- a reserved word never ends an operand (ruling 5) ----------------------

#[test]
fn a_dot_touching_a_reserved_word_starts_a_member() {
    assert_parses("enum E { x, y }\nfn f() -> E {\n  return.x\n}\n");
    assert_parses("enum E { x, y }\nproc p(e: E) {\n  if let.x = e { }\n}\n");
    assert_parses("enum E { x, y }\nfn f(e: E) -> bool {\n  return e is.x\n}\n");
}

#[test]
fn a_dot_touching_a_contextual_keyword_is_still_a_field_access() {
    // Guard: `dialog` is contextual, a name here, so the `.` touches it and
    // the Twenty-third round's named error stands.
    let d = errors("scene S {\n  await dialog.show()\n}\n");
    assert_eq!(
        d.first().map(|d| d.code),
        Some(Code::KeywordAsName),
        "{d:#?}"
    );
}

// ---- `...` (ruling 5) ------------------------------------------------------

#[test]
fn three_dots_are_range_spelling_fixed_to_a_closed_range() {
    let src = "proc f(k: u8) {\n  for i in 0...k { step(i) }\n}\n";
    let d = only_error(src);
    assert_eq!(d.code, Code::RangeSpelling);
    assert_eq!((d.primary.line, d.primary.col), (2, 13));
    assert_eq!(d.message, "... is spelled ..= in LoadHigh");
    assert_eq!(d.fixes[0].replacement, "..=");
    assert_eq!(
        fixed(src),
        "proc f(k: u8) {\n  for i in 0..=k { step(i) }\n}\n"
    );
    assert_parses(&fixed(src));
}

#[test]
fn three_dots_before_a_fraction_are_range_spelling_too() {
    let d = only_error("proc f() {\n  for i in 0...5 { step(i) }\n}\n");
    assert_eq!(d.code, Code::RangeSpelling);
}

#[test]
fn three_dots_where_no_range_stands_are_range_spelling() {
    let d = only_error("proc f() {\n  g(...)\n}\n");
    assert_eq!(d.code, Code::RangeSpelling);
}

// ---- `struct` (ruling 10) --------------------------------------------------

#[test]
fn struct_at_an_item_start_is_record_spelling_and_the_record_parses() {
    let src = "struct Stats { hp: u8, atk: u8 }\nvar s: Stats = Stats(hp: 1, atk: 2)\n";
    let d = only_error(src);
    assert_eq!(d.code, Code::RecordSpelling);
    assert_eq!((d.primary.line, d.primary.col), (1, 1));
    assert_eq!(d.message, "struct is not a declaration in LoadHigh");
    assert_eq!(d.remedy.as_deref(), Some("write record Stats"));
    assert_eq!(d.fixes[0].replacement, "record");
    let p = parse("t.ldh", src);
    let kinds: Vec<ItemKind> = p.file().items().map(|i| i.kind).collect();
    assert_eq!(kinds[0], ItemKind::Record);
    assert_parses(&fixed(src));
}

#[test]
fn struct_is_not_reserved() {
    assert_parses("proc f() {\n  let struct = 3\n  step(struct)\n}\n");
    assert_parses("record R { struct: u8 }\n");
}

#[test]
fn struct_not_followed_by_a_name_is_a_plain_syntax_error() {
    let d = only_error("struct = 3\n");
    assert_eq!(d.code, Code::Syntax);
}

// ---- table rows, as ldh.lark reads them (leaf uqoIRB's drift) --------------

const TABLE: &str = "record S { hp: u8, atk: u8, def: u8 }\ntable foes: S (hp, atk, def) {\n";

#[test]
fn a_contextual_keyword_as_a_table_cell_is_a_name() {
    // Guard: the Python checker refused this until leaf uqoIRB.
    assert_parses(&format!("{TABLE}  SLIME: 12 at 2\n}}\n"));
}

#[test]
fn a_size_in_a_table_row_is_a_number_cell_then_a_name_cell() {
    // Lark's contextual lexer takes no SIZE where a cell goes, so `8x8`
    // there is INT `8` and IDENT `x8` (`ldh_syntax_drift.py --seed 7
    // --n 20000`); `0x16` stays one hex cell.
    assert_parses(&format!("{TABLE}  SLIME: 12 5 8x8\n  BAT: 0x16 6 1\n}}\n"));
    let d = only_error(&format!("{TABLE}  SLIME: 12 (5, 8x8)\n}}\n"));
    assert_eq!(d.code, Code::Syntax);
}

// ---- a leading byte-order mark (ruling 3) ----------------------------------

const BOM: &str = "\u{feff}";

#[test]
fn one_leading_byte_order_mark_is_accepted_silently() {
    let src = format!("{BOM}let X: u8 = 1\n");
    assert_parses(&src);
    assert_eq!(parse("t.ldh", &src).reprint(), src);
}

#[test]
fn columns_on_the_first_line_do_not_count_the_mark() {
    let d = only_error(&format!("{BOM}let = 1\n"));
    assert_eq!((d.primary.line, d.primary.col), (1, 5));
}

#[test]
fn a_mark_anywhere_else_is_a_syntax_error_printed_as_an_escape() {
    let d = only_error(&format!("let X: u8 = 1\n{BOM}let Y: u8 = 2\n"));
    assert_eq!(d.code, Code::Syntax);
    assert!(d.message.contains("`\\u{feff}`"), "{}", d.message);
    assert!(!d.message.contains(BOM), "{}", d.message);
}

#[test]
fn a_second_leading_mark_is_an_error() {
    let d = only_error(&format!("{BOM}{BOM}let X: u8 = 1\n"));
    assert_eq!(d.code, Code::Syntax);
}

#[test]
fn syntax_messages_escape_every_non_printing_character() {
    for (ch, shown) in [
        ("\u{0}", "\\u{0}"),
        ("\u{7}", "\\u{7}"),
        ("\u{200b}", "\\u{200b}"),
        ("\u{a0}", "\\u{a0}"),
        ("\r", "\\r"),
    ] {
        let d = only_error(&format!("let X: u8 = 1{ch}2\n"));
        assert!(
            d.message.contains(&format!("`{shown}`")),
            "{ch:?}: {}",
            d.message
        );
        assert!(!d.message.contains(ch), "{ch:?}: {}", d.message);
    }
}
