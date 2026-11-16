//! D-LET-NOT-CONSTANT through a stored template a `fn` reads (leaf
//! `NtXRvA`): a stored template's holes are read where it is shown (08 ▸
//! D-LET-NOT-CONSTANT ▸ Revision 45), so a `fn` a top-level `let` calls
//! that reads one, to show it in its own template or only to copy it,
//! reads its holes at compile time, as D-SCENE-NOT-CURRENT names a scene's
//! field there (03 ▸ Naming a scene's field, Revision 208). The plain
//! stored template, and the `let` that copies it, stay clean.

use ldh_diag::Severity;

use super::rv101_probes::diags_files;

/// Lines 1 to 5: a scene and a counter. A test's own declarations start
/// on line 6.
const BASE: &str = "scene S {\n  level: u8 = 1\n  loop { yield }\n}\nstart S\n";

/// Each error as `line:col CODE: message`.
fn errors(decls: &str) -> Vec<String> {
    diags_files(&[("t.ldh", &format!("{BASE}{decls}"))])
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| {
            format!(
                "{}:{} {}: {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message
            )
        })
        .collect()
}

/// `let V` holding `template`, `fn f` copying it through a local into its
/// own template, and `let T` calling `f`, after `pre`; `let T` is on line
/// 11 plus `pre`'s lines, its call at column 15.
fn copied(pre: &str, template: &str) -> String {
    format!(
        "{pre}let V: text = \"{template}\"\nfn f() -> text {{\n  let s: text = V\n  return \"{{s}}\"\n}}\nlet T: text = f()\n"
    )
}

const HP: &str = "var hp: u8 = 3\n";
const ACTOR: &str = "actor P 8x8 {\n  hp: u8 = 3\n  loop { yield }\n}\n";

#[test]
fn a_var_in_a_copied_templates_hole_is_not_constant() {
    assert_eq!(
        errors(&copied(HP, "HP {hp}")),
        [
            "12:15 D-LET-NOT-CONSTANT: let T is evaluated at compile time, so it cannot read var hp (f())"
        ]
    );
}

/// A single kind's field, or the kind's actor itself, in the hole: no
/// actor is live at compile time (it was D-LET-FAULTS from the
/// interpreter's constant pass, ldh-interp's rv127_fixes.rs).
#[test]
fn a_single_actors_field_in_a_copied_templates_hole_is_not_constant() {
    for hole in ["P.hp", "P"] {
        assert_eq!(
            errors(&copied(ACTOR, &format!("P {{{hole}}}"))),
            [
                "15:15 D-LET-NOT-CONSTANT: let T is evaluated at compile time, so it cannot read actor slots (f())"
            ],
            "{hole}"
        );
    }
}

#[test]
fn a_run_time_builtin_in_a_copied_templates_hole_is_not_constant() {
    for (hole, state) in [("ticks", "ticks"), ("held.a", "held")] {
        assert_eq!(
            errors(&copied("", &format!("{{{hole}}}"))),
            [format!(
                "11:15 D-LET-NOT-CONSTANT: let T is evaluated at compile time, so it cannot read {state} (f())"
            )],
            "{hole}"
        );
    }
}

/// A hole in a record's text field, copied by the field's read; a read of
/// a part that holds no text shows no template (03 ▸ Naming a scene's
/// field, Revision 213), so `RR.n` stays clean.
#[test]
fn a_hole_in_a_records_text_field_is_read_where_the_field_is_copied() {
    let rec = "record R { s: text, n: u8 }\nlet RR: R = R(s: \"{hp}\", n: 1)\n";
    let src = format!(
        "{HP}{rec}fn f() -> text {{\n  let s: text = RR.s\n  return \"{{s}}\"\n}}\nlet T: text = f()\n"
    );
    assert_eq!(
        errors(&src),
        [
            "13:15 D-LET-NOT-CONSTANT: let T is evaluated at compile time, so it cannot read var hp (f())"
        ]
    );
    let src = format!("{HP}{rec}fn g() -> u8 {{\n  return RR.n\n}}\nlet K: u8 = g()\n");
    assert_eq!(errors(&src), Vec::<String>::new());
}

/// A field default's template, held by a `let`'s construction that
/// leaves the field out, is that `let`'s stored template.
#[test]
fn a_hole_in_a_left_out_defaults_template_is_read_where_it_is_copied() {
    let src = format!(
        "{HP}record Q {{ s: text = \"{{hp}}\" }}\nlet R: Q = Q()\nfn f() -> text {{\n  let s: text = R.s\n  return \"{{s}}\"\n}}\nlet T: text = f()\n"
    );
    assert_eq!(
        errors(&src),
        [
            "13:15 D-LET-NOT-CONSTANT: let T is evaluated at compile time, so it cannot read var hp (f())"
        ]
    );
}

/// A table row's template, through the row's label.
#[test]
fn a_hole_in_a_table_rows_template_is_read_where_it_is_copied() {
    let src = format!(
        "{HP}record L {{ t: text }}\ntable ls: L (t) {{\n  A: \"{{hp}}\"\n}}\nfn f() -> text {{\n  let s: text = ls.A.t\n  return \"{{s}}\"\n}}\nlet T: text = f()\n"
    );
    assert_eq!(
        errors(&src),
        [
            "15:15 D-LET-NOT-CONSTANT: let T is evaluated at compile time, so it cannot read var hp (f())"
        ]
    );
}

#[test]
fn the_copy_through_a_nested_fn_is_not_constant() {
    let src = format!(
        "{HP}let V: text = \"{{hp}}\"\nfn inner() -> text {{\n  let s: text = V\n  return \"{{s}}\"\n}}\nfn outer() -> text {{\n  return inner()\n}}\nlet T: text = outer()\n"
    );
    assert_eq!(
        errors(&src),
        [
            "15:15 D-LET-NOT-CONSTANT: let T is evaluated at compile time, so it cannot read var hp (outer())"
        ]
    );
}

/// A read that only copies the template counts too, since the checker
/// does not follow the copy to where it is shown (as Revision 208 has it
/// for a scene's field).
#[test]
fn a_fn_that_only_copies_the_template_is_not_constant() {
    let src = format!(
        "{HP}let V: text = \"{{hp}}\"\nfn f() -> u8 {{\n  let s: text = V\n  return 1\n}}\nlet K: u8 = f()\n"
    );
    assert_eq!(
        errors(&src),
        [
            "12:13 D-LET-NOT-CONSTANT: let K is evaluated at compile time, so it cannot read var hp (f())"
        ]
    );
}

/// A `fn`'s own template shown in its result reads its holes there, as a
/// `var` in one already did through the effect facts.
#[test]
fn a_run_time_builtin_in_a_fns_own_hole_is_not_constant() {
    let src = "fn f() -> text {\n  return \"{ticks}\"\n}\nlet T: text = f()\n";
    assert_eq!(
        errors(src),
        [
            "9:15 D-LET-NOT-CONSTANT: let T is evaluated at compile time, so it cannot read ticks (f())"
        ]
    );
}

/// Two copied templates, each reading run-time state: once per `let`, at
/// the first.
#[test]
fn a_let_copying_two_such_templates_is_reported_once() {
    let src = format!(
        "{HP}let V: text = \"{{hp}}\"\nlet W: text = \"{{ticks}}\"\nfn f() -> text {{\n  let s: text = V\n  let w: text = W\n  return \"{{s}}{{w}}\"\n}}\nlet T: text = f()\n"
    );
    assert_eq!(
        errors(&src),
        [
            "14:15 D-LET-NOT-CONSTANT: let T is evaluated at compile time, so it cannot read var hp (f())"
        ]
    );
}

/// Beside an unrelated error the refusal stands.
#[test]
fn the_refusal_stands_beside_another_error() {
    let src = format!("{}var bad: u8 = true\n", copied(HP, "{hp}"));
    let got = errors(&src);
    assert!(
        got.iter()
            .any(|e| e.starts_with("12:15 D-LET-NOT-CONSTANT")),
        "{got:#?}"
    );
    assert_eq!(got.len(), 2, "{got:#?}");
}

#[test]
fn a_hole_naming_only_a_constant_stays_clean() {
    assert_eq!(
        errors(&copied("let N: u8 = 3\n", "{N}")),
        Vec::<String>::new()
    );
}

#[test]
fn the_plain_stored_template_and_its_copy_by_a_let_stay_clean() {
    let src = format!("{HP}let V: text = \"HP {{hp}}\"\nlet W: text = V\n");
    assert_eq!(errors(&src), Vec::<String>::new());
}

/// A scene's field in the hole stays D-SCENE-NOT-CURRENT's alone.
#[test]
fn a_scene_field_in_the_hole_is_d_scene_not_current_alone() {
    let got = errors(&copied("", "{S.level}"));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("D-SCENE-NOT-CURRENT"), "{got:#?}");
}

/// A `fn` that names the stored template in a hole of its own reads it
/// too, as it reads a `var` named there.
#[test]
fn a_stored_template_in_a_fns_own_hole_is_not_constant() {
    let src = format!(
        "{HP}let V: text = \"{{hp}}\"\nfn f() -> text {{\n  return \"<{{V}}>\"\n}}\nlet T: text = f()\n"
    );
    assert_eq!(
        errors(&src),
        [
            "11:15 D-LET-NOT-CONSTANT: let T is evaluated at compile time, so it cannot read var hp (f())"
        ]
    );
}

/// The `let`'s own holes are still not searched, a single kind's field
/// included.
#[test]
fn a_single_actors_field_in_the_lets_own_hole_stays_clean() {
    let src = format!("{ACTOR}let V: text = \"P {{P.hp}}\"\n");
    assert_eq!(errors(&src), Vec::<String>::new());
}

/// A default a construction leaves out runs with it: one reading a single
/// kind's field is refused at a `let` and at a table, as one reading a
/// `var` is.
#[test]
fn a_left_out_default_reading_a_single_actors_field_is_not_constant() {
    let src = format!("{ACTOR}record Q {{ a: u8 = P.hp }}\nlet K: Q = Q()\n");
    assert_eq!(
        errors(&src),
        [
            "11:12 D-LET-NOT-CONSTANT: let K is evaluated at compile time, so it cannot read actor slots (Q())"
        ]
    );
    let src =
        format!("{ACTOR}record L {{ t: u8, a: u8 = P.hp }}\ntable ls: L (t) {{\n  A: 1\n}}\n");
    let got = errors(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].contains("D-TABLE-NOT-CONSTANT") && got[0].contains("cannot read actor slots"),
        "{got:#?}"
    );
}

/// A `let` naming a single kind's field itself reads actor slots too.
#[test]
fn a_let_naming_a_single_actors_field_is_not_constant() {
    let src = format!("{ACTOR}let K: u8 = P.hp\n");
    assert_eq!(
        errors(&src),
        [
            "10:13 D-LET-NOT-CONSTANT: let K is evaluated at compile time, so it cannot read actor slots (P)"
        ]
    );
}
