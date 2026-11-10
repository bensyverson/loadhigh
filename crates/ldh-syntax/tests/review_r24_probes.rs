//! Independent review of 43d5326 (open question 36: where a leading dot
//! starts an implicit member). A `probe_` test asserts the behavior that
//! agrees with scripts/ldh_grammar_check.py and fails today where the two
//! checkers disagree.

use ldh_syntax::check;

fn accepted(src: &str) -> bool {
    check("t.ldh", src).errors().is_empty()
}

/// `scripts/ldh_syntax_drift.py --n 20000 --seed 11` found it: in a pattern
/// the Rust parser takes any `.` as an implicit member
/// (`parser/forms.rs` ▸ `pattern`, `Some(T::Dot)` with no
/// `dot_touches_operand` test), while the Python postlexer retags a `.`
/// touching a word as a field-access `DOT`, so `let.x = 0` is D-SYNTAX
/// there and a member pattern here. The expression path of the Rust parser
/// treats a keyword before a `.` as touching (`return.up` is refused), so
/// the pattern path disagrees with it too.
///
/// Rewritten to the ruling (rulings ▸ Twenty-eighth round 5, 2026-11-09):
/// the probe asked for Python's reading, a refusal, but the ruling is that
/// a keyword never ends an operand, so a `.` after `let` starts a member in
/// both checkers (scripts/test_ldh_grammar_twenty_eighth.py pins Python's).
#[test]
fn probe_a_dot_touching_let_starts_a_member_as_in_the_python_checker() {
    assert!(accepted("proc p() {\n  let.x = 0\n}\n"));
    assert!(accepted(
        "enum E { x, y }\nproc p(e: E) {\n  if let.x = e { }\n}\n"
    ));
}

/// Guard: with a space, both checkers take a member pattern.
#[test]
fn guard_a_spaced_member_pattern_after_let_parses() {
    assert!(accepted(
        "enum E { x, y }\nproc p(e: E) {\n  if let .x = e { }\n}\n"
    ));
}
