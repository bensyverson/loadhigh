//! Review rv68c's probes of the fuzzer's keys (commit 88a0fca5). Each
//! fails today and is ignored with the finding it shows.

use ldh_diag::{Code, Diagnostic, Span};
use ldh_fuzz::key::{Names, line_class};
use ldh_fuzz::props::disagreement_of;

fn names(src: &str) -> Names {
    let files = vec![ldh_syntax::check("k.ldh", src)];
    let checked = ldh_check::check(&files);
    Names::of(src, &checked.program.symbols)
}

const SRC: &str = "game G { target: dmg, edition: 1 }\nvar big: u16 = 300\nvar small: u8 = 3\nvar k: u8 = 0\nvar w: u16 = 0\nlet T: u8[4] = [0, 0, 0, 0]\nscene A {\n  loop { yield }\n}\nstart A\n";

/// A type's width is written `N`, so a rightful refusal and a defect that
/// refuses a widening, or a value of the very type its place has, key
/// alike: the defect hides behind the rightful refusal's KNOWN row.
#[test]
#[ignore = "rv68c F1: widths abstracted to N let a refusal of equal or wider types key as a rightful narrowing"]
fn a_refusal_between_equal_or_wider_types_keys_apart_from_a_narrowing() {
    let n = names(SRC);
    let pairs = [
        // A narrowing u16 -> u8 (rightful) and a "narrowing" u8 -> u16 (a
        // widening refused: a defect).
        (
            "D-NARROWING [big] assigning u16 (big) to u8 var k loses bits | write as u8",
            "D-NARROWING [small] assigning u8 (small) to u16 var w loses bits | write as u16",
        ),
        // Arrays of two lengths (rightful) and of one type (a defect).
        (
            "D-TYPE-MISMATCH [x] expected u8[4] in let T, found u8[3] (x) | convert it (as), or change the declaration",
            "D-TYPE-MISMATCH [x] expected u8[4] in let T, found u8[4] (x) | convert it (as), or change the declaration",
        ),
        // Two numbers of two types (rightful) and of one type (a defect).
        (
            "D-MIXED-TYPES [a + b] a + b mixes u8 a with u16 b; two numbers that meet are one type | write x",
            "D-MIXED-TYPES [a + b] a + b mixes u8 a with u8 b; two numbers that meet are one type | write x",
        ),
    ];
    for (rightful, defect) in pairs {
        assert_ne!(
            line_class(rightful, &n),
            line_class(defect, &n),
            "\n{rightful}\n{defect}"
        );
    }
}

/// One class (a narrowing into a fn's parameter) keys by what else the
/// program happens to declare with the parameter's spelling: `<param>`
/// alone, `<field>` when a record has a field of that name, `<var>` when
/// a global does, and the bare word when it is in VOCABULARY. The mutator
/// moves names between places, so mutants of one seed give each.
#[test]
#[ignore = "rv68c F2: a name's tag depends on unrelated declarations of its spelling, so one class has several keys"]
fn a_parameter_keys_alike_whatever_else_shares_its_name() {
    let base = "game G { target: dmg, edition: 1 }\nvar big: u16 = 300\nfn pan(v: u8, w: u8) -> u8 {\n  return v\n}\n";
    let line =
        "D-NARROWING [big] assigning u16 (big) to u8 argument w of pan loses bits | write as u8";
    let alone = line_class(line, &names(base));
    let with_field = line_class(line, &names(&format!("{base}record R {{ w: u8 = 0 }}\n")));
    let with_var = line_class(line, &names(&format!("{base}var w: u8 = 0\n")));
    let vocab_src = base.replace("w: u8)", "count: u8)");
    let vocab = line_class(
        &line.replace("argument w", "argument count"),
        &names(&vocab_src),
    );
    assert_eq!(
        [&with_field, &with_var, &vocab],
        [&alone, &alone, &alone],
        "one class, four keys"
    );
}

/// A built-in's parameter keeps its text unless the program declares a
/// local of that spelling: `argument col of blit` and `argument <local>
/// of blit` are one class.
#[test]
#[ignore = "rv68c F2: a built-in's parameter is tagged <local> when a local shares its spelling"]
fn a_builtins_parameter_keys_alike_whatever_locals_share_its_name() {
    let base = "game G { target: dmg, edition: 1 }\nscene A {\n  loop { yield }\n}\nstart A\n";
    let with_local = "game G { target: dmg, edition: 1 }\nscene A {\n  let col = 1\n  loop { yield }\n}\nstart A\n";
    let line =
        "D-NARROWING [x] assigning i8 (x) to u8 argument col of blit loses bits | write as u8";
    assert_eq!(
        line_class(line, &names(with_local)),
        line_class(line, &names(base))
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

/// A disagreement keys each one-sided code by that side's first
/// diagnostic of it, so a new class of a code is hidden whenever a known
/// class of the same code comes first.
#[test]
#[ignore = "rv68c F3: a disagreement keys only the first diagnostic of each code, hiding a later new class"]
fn a_disagreement_names_every_class_of_a_one_sided_code() {
    let src = "game G { target: dmg, edition: 1 }\nvar sus: u8 = 0\nvar f: fx = 0\n";
    let n = names(src);
    let known = today(Code::TypeMismatch, "expected u8 in var sus, found fx (f)");
    let new = today(
        Code::TypeMismatch,
        "expected bool in condition of if, found u8 (sus)",
    );
    let alone = disagreement_of(std::slice::from_ref(&known), &[], &n).expect("a difference");
    let both = disagreement_of(&[known, new], &[], &n).expect("a difference");
    assert_ne!(alone.key, both.key, "the second class is not in the key");
}
