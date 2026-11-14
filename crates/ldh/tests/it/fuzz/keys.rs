//! A failure's key: one class of defect, the same across seeds and
//! programs, and a different one for each rule (leaf NbYktY). The judge
//! codes' cases are keyed from the elaborator's own lines, so each test
//! means the same with shadow mode on (`--features ldh-check/core-typing`,
//! where a judge code the elaborator gives refuses the program) and off.

use ldh_diag::{Code, Diagnostic, Span};
use ldh_fuzz::judge;
use ldh_fuzz::key::{Names, line_class, message_class};
use ldh_fuzz::props::disagreement_of;

fn first_key(src: &str) -> String {
    let j = judge(src);
    assert!(!j.failures.is_empty(), "no failure: {j:?}\n{src}");
    j.failures[0].key.clone()
}

/// The names of `src`, as its checker declares them.
fn names(src: &str) -> Names {
    let files = vec![ldh_syntax::check("k.ldh", src)];
    let checked = ldh_check::check(&files);
    Names::of(src, &checked.program.symbols)
}

const COMPONENT: &str = "game G { target: dmg, edition: 1 }\nactor Hero 16x16 {}\nscene Play {\n  spawn Hero(pos: ((72 as i8), 112))\n  loop { yield }\n}\nstart Play\n";
const COMPONENT_LINE: &str = "D-TYPE-MISMATCH [72 as i8] expected px in component x of ((72 as i8), 112), found i8 (72 as i8) | convert it (as), or change the declaration";

/// The message's own words stay; its holes that hold program text (the
/// expression, the vector it is a component of) are left out; a type is
/// kept whole, its width with it (rv68c F1).
#[test]
fn a_reason_is_its_message_with_the_programs_text_left_out() {
    let want = "D-TYPE-MISMATCH expected px in component x of (…), found i8 (…)";
    assert_eq!(line_class(COMPONENT_LINE, &names(COMPONENT)), want);
    let renamed = COMPONENT.replace("Hero", "Rock");
    let line = COMPONENT_LINE.replace("72", "9");
    assert_eq!(line_class(&line, &names(&renamed)), want);
}

/// A global of a type from a module ldh-std does not embed, which stays
/// unknown and unreported (03 Revision 136), so the elaborator records a
/// defect: since the cut-over (leaf kVipam) an elaborator refusal refuses
/// the program, and only a defect leaves one accepted with no typed AST.
const OPAQUE: &str = "game G { target: dmg, edition: 1 }\nuse std.topdown { Talkable }\nactor Npc: Talkable 16x16 {\n  hp: u8 = 1\n}\nvar t: Talkable? = none\nscene A {\n  loop { yield }\n}\nstart A\n";

/// The whole path: an accepted program with no typed AST, keyed by the
/// elaborator's reason, the same whatever the program's names.
#[test]
fn an_untyped_programs_key_leaves_its_names_out() {
    let want = "untyped: a global of no known type";
    assert_eq!(first_key(OPAQUE), want);
    assert_eq!(
        first_key(&OPAQUE.replace("t:", "tk:").replace('A', "B")),
        want
    );
}

const NARROWING: &str = "game G { target: dmg, edition: 1 }\nvar big: u16 = 300\nfn pan(v: u8, to: u8) -> u8 {\n  return v\n}\nscene A {\n  let k = pan(1, big)\n  loop { yield }\n}\nstart A\n";
const NARROWING_LINE: &str = "D-NARROWING [big] assigning u16 (big) to u8 argument to of pan loses bits | write as u8 (interpreter-checked) or as! u8 (wraps); clamp first if it may be out of range: min(big, 255) as u8";

/// A program name is keyed by what it declares (a parameter, a fn), not
/// by its text: a parameter named `to`, a word of the message's own,
/// keeps the position, and any other name gives the same key.
#[test]
fn a_program_name_is_keyed_by_what_it_is() {
    let want = "D-NARROWING assigning u16 (…) to u8 argument <param> of <fn> loses bits";
    assert_eq!(line_class(NARROWING_LINE, &names(NARROWING)), want);
    let other = NARROWING.replace("to: u8", "w: u8").replace("pan", "tilt");
    let line = NARROWING_LINE
        .replace("argument to", "argument w")
        .replace("of pan", "of tilt");
    assert_eq!(line_class(&line, &names(&other)), want);
}

/// A program that declares a word the checkers write into a position
/// (a parameter `a`, a field `x`) keeps the word: the position reads as
/// in every other program.
#[test]
fn a_program_name_that_is_a_word_of_the_position_keeps_the_word() {
    let src = "actor Car 8x8 {}\nactor Bus 8x8 {}\npool cars: Car[2]\nrecord P { x: u8 = 0 }\nfn f(a: u8) -> u8 {\n  return a\n}\n";
    let line = "D-TYPE-MISMATCH [Bus] expected Car in a spawn into cars, a pool Car, found Bus (Bus) | convert it (as), or change the declaration";
    assert_eq!(
        line_class(line, &names(src)),
        "D-TYPE-MISMATCH expected <actor> in a spawn into <pool>, a pool <actor>, found <actor> (…)"
    );
}

fn today(code: Code, message: &str) -> Diagnostic {
    let span = Span {
        file: "k.ldh".into(),
        start: 0,
        end: 0,
        line: 1,
        col: 1,
    };
    Diagnostic::new(code, span, message)
}

/// A disagreement names, for each code only one checker gives, that
/// checker's first diagnostic of it by its class.
#[test]
fn a_disagreement_is_keyed_by_each_differing_diagnostics_class() {
    let src = "var gy: u8\nvar sus: u8 = 0\nactor W 8x8 {on go {if gy {sus += 4095}}}\n";
    let n = names(src);
    let both = today(
        Code::LiteralRange,
        "4095 does not fit u8 (max 255) in var sus",
    );
    let elab = vec![
        "D-LITERAL-RANGE [4095] 4095 does not fit u8 (max 255) in var sus | use px, or a smaller value".to_owned(),
        "D-TYPE-MISMATCH [gy] expected bool in condition of if, found u8 (gy) | convert it (as), or change the declaration".to_owned(),
    ];
    let f = disagreement_of(std::slice::from_ref(&both), &elab, &n).expect("a difference");
    assert_eq!(
        f.key,
        "agree: only the elaborator D-TYPE-MISMATCH expected bool in condition of if, found u8 (…)"
    );
    let mixed = today(
        Code::MixedTypes,
        "gy + 1.5 mixes u8 gy with fx 1.5; two numbers that meet are one type",
    );
    let f = disagreement_of(&[both, mixed], &elab, &n).expect("a difference");
    assert_eq!(
        f.key,
        "agree: only today D-MIXED-TYPES … mixes u8 … with fx …; two numbers that meet are one type; \
         only the elaborator D-TYPE-MISMATCH expected bool in condition of if, found u8 (…)"
    );
}

/// The subject in brackets may hold `] `, and the expression may hold
/// ` | `, the separators of the elaborator's line: the message is where a
/// template of its code matches.
#[test]
fn an_elaborator_line_is_split_where_its_codes_template_matches() {
    let src = "var hs: u8[3]\nvar a: u8\nvar b: i8\n";
    let n = names(src);
    let line = "D-TYPE-MISMATCH [hs[a] + 1] expected bool in condition of if, found u8 (hs[a] + 1) | convert it (as), or change the declaration";
    assert_eq!(
        line_class(line, &n),
        "D-TYPE-MISMATCH expected bool in condition of if, found u8 (…)"
    );
    let line = "D-MIXED-TYPES [a | b] a | b mixes u8 a with i8 b; two numbers that meet are one type | write (a as i16) | (b as i16)";
    assert_eq!(
        line_class(line, &n),
        "D-MIXED-TYPES … mixes u8 … with i8 …; two numbers that meet are one type"
    );
}

/// Where the message does not say what a name is, a top-level
/// declaration is tagged by its kind (one namespace, so its spelling
/// says it), and any other declared name (a parameter, a local, a field,
/// a member), which one spelling may be several of, is `<name>` (rv68c
/// F2); a name the program does not declare (a built-in) keeps its text.
#[test]
fn a_name_is_tagged_by_its_declaration() {
    let src = "game G { target: dmg, edition: 1 }\nprotocol Rival { lane: px }\nenum Mood { calm, cross }\nrecord Pt { px0: u8 = 0 }\nactor Car: Rival 8x8 {\n  lane: px = 0\n}\npool cars: Car[2]\nvar hs: u8[3] = [0, 0, 0]\nfn f(n: u8) -> u8 {\n  let m = n\n  return m\n}\nscene A {\n  loop { yield }\n}\nstart A\n";
    let n = names(src);
    let msg = "Rival Mood Pt Car cars hs f n m lane calm px0 A Actor push 3";
    assert_eq!(
        message_class(Code::UnknownName, msg, &n),
        "D-UNKNOWN-NAME <protocol> <enum> <record> <actor> <pool> <var> <fn> <name> <name> <name> <name> <name> <scene> Actor push N"
    );
}

/// A position word says what the name after it is, whether it sits in
/// the same hole (`var n`), in an earlier one (`{what}` `argument`), or in
/// the template's text (`writes field {field}`); a word of prose after it
/// (`argument of pan`) is no name.
#[test]
fn a_position_word_tags_the_name_after_it() {
    let src = "game G { target: dmg, edition: 1 }\nvar big: u16 = 300\nvar n: u8 = 0\nfn pan(v: u8) -> u8 {\n  return v\n}\n";
    let n = names(src);
    let cases = [
        (
            "D-TYPE-MISMATCH [x] expected bool in var n, found u8 (x) | r",
            "D-TYPE-MISMATCH expected bool in var <var>, found u8 (…)",
        ),
        (
            "D-TYPE-MISMATCH [x] expected bool in local n, found u8 (x) | r",
            "D-TYPE-MISMATCH expected bool in local <local>, found u8 (…)",
        ),
        (
            "D-TYPE-MISMATCH [x] expected bool in argument of pan, found u8 (x) | r",
            "D-TYPE-MISMATCH expected bool in argument of <fn>, found u8 (…)",
        ),
        (
            "D-NARROWING [big] assigning u16 (big) to u8 field n loses bits | r",
            "D-NARROWING assigning u16 (…) to u8 field <field> loses bits",
        ),
        (
            "D-FN-IMPURE [pan] fn pan writes field n at :3 | r",
            "D-FN-IMPURE fn <fn> writes field <field> at :…",
        ),
    ];
    for (line, want) in cases {
        assert_eq!(line_class(line, &n), want, "\n{line}");
    }
}

/// A hole named for a parameter holds one, declared or a built-in's; a
/// type hole keeps an array's length and tags a declared type by its kind.
#[test]
fn a_holes_name_and_a_type_hole_say_what_they_hold() {
    let src = "game G { target: dmg, edition: 1 }\nrecord Cell { v: u8 = 0 }\ntask slide(c: Cell) {\n  yield\n}\n";
    let n = names(src);
    assert_eq!(
        message_class(
            Code::InoutInTask,
            "task slide takes inout c: Cell[3]; a task would hold the caller's address across a wait",
            &n
        ),
        "D-INOUT-IN-TASK task <task> takes inout <param>: <record>[3]; a task would hold the caller's address across a wait"
    );
    assert_eq!(
        message_class(
            Code::InoutInTask,
            "task slide takes inout q: Cell; a task would hold the caller's address across a wait",
            &n
        ),
        "D-INOUT-IN-TASK task <task> takes inout <param>: <record>; a task would hold the caller's address across a wait"
    );
}

/// A typed-AST failure keys by its rule and the types the walk names,
/// each standalone number `N` (a declaration's index, a literal's value,
/// an array's length) and a scalar's width kept, so a violation a seed
/// holds hides only its own types' class of the rule.
#[test]
fn a_typed_ast_failure_keys_by_its_rule_and_types() {
    let v = |what: &str| ldh_fuzz::typed_ast::Violation {
        rule: "a value of another type than its place",
        at: format!("[x] {what}"),
        what: what.to_owned(),
    };
    let key = |what: &str| ldh_fuzz::props::typed_ast_failure(&v(what)).key;
    assert_eq!(
        key("Scalar(U8), not Kind(KindId(3))"),
        "typed-ast: a value of another type than its place: Scalar(U8), not Kind(KindId(N))"
    );
    assert_eq!(
        key("Scalar(U8), not Kind(KindId(7))"),
        key("Scalar(U8), not Kind(KindId(3))")
    );
    assert_ne!(
        key("Scalar(U16), not Scalar(U8)"),
        key("Scalar(U8), not Scalar(U16)")
    );
}
