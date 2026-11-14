//! The walk's checks moved by deleting its report, where the elaborator or
//! the Core resolver already gave every one word for word (question 428
//! (c), leaf `n3OK3g`; owners.rs ▸ elaborator_only): D-SHADOWS-FIELD,
//! D-OPTIONAL-VALUE, D-NOT-SINGLE-KIND, D-UNWRAP-NOT-LOCAL and
//! D-TEST-ONLY. What the move newly reaches is a report beside another
//! error, which the elaborator's own refusals were not before (one fault,
//! one error; two faults, two), and it must not report one twice or
//! through an Unknown.

use ldh_diag::Diagnostic;

/// A refused statement put beside each case, an error the walk's checks
/// still give.
const OTHER: &str = "proc other() {\n  let x: u8 = true\n}\n";

fn check(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

fn codes(ds: &[Diagnostic]) -> Vec<String> {
    ds.iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

/// `src` beside [`OTHER`] gives `code` once, and the other error.
fn once_beside_another(src: &str, code: &str) {
    let ds = check(&format!("{OTHER}{src}"));
    let n = ds.iter().filter(|d| d.code.name() == code).count();
    assert_eq!(n, 1, "{code}: {:?}", codes(&ds));
    assert!(
        ds.iter().any(|d| d.code.name() == "D-TYPE-MISMATCH"),
        "{:?}",
        codes(&ds)
    );
}

#[test]
fn a_local_shadowing_a_field_is_reported_beside_another_error() {
    once_beside_another(
        "actor K 8x8 {\n  cpu: bool = false\n  every frame {\n    let cpu = true\n  }\n}\n",
        "D-SHADOWS-FIELD",
    );
}

#[test]
fn an_optional_value_type_is_reported_beside_another_error() {
    once_beside_another("proc f() {\n  let n: u8? = none\n}\n", "D-OPTIONAL-VALUE");
}

#[test]
fn an_optional_value_parameter_is_reported_beside_another_error() {
    once_beside_another("proc f(n: u8?) {\n}\n", "D-OPTIONAL-VALUE");
}

#[test]
fn a_pooled_kinds_field_is_reported_beside_another_error() {
    once_beside_another(
        "actor P 8x8 {\n  hp: u8 = 0\n}\npool ps: P[2]\nscene S {\n  let h = P.hp\n}\n",
        "D-NOT-SINGLE-KIND",
    );
}

#[test]
fn an_unwrapped_field_is_reported_beside_another_error() {
    once_beside_another(
        "actor B 8x8 {\n  hp: u8 = 1\n}\nactor K 8x8 {\n  prey: B? = none\n  every frame {\n    if let prey {\n      prey.hp = 2\n    }\n  }\n}\n",
        "D-UNWRAP-NOT-LOCAL",
    );
}

#[test]
fn a_test_observer_outside_a_test_is_reported_beside_another_error() {
    once_beside_another(
        "var n: u8 = 0\nproc f() {\n  n = scroll_x_at(3)\n}\n",
        "D-TEST-ONLY",
    );
}

/// A test's observer called with an argument that names nothing: the
/// call is still D-TEST-ONLY, and the argument D-UNKNOWN-NAME.
#[test]
fn a_test_observer_with_an_unknown_argument_is_still_test_only() {
    let ds = check("var n: u8 = 0\nproc f() {\n  n = scroll_y_at(nosuch)\n}\n");
    let got: Vec<&str> = ds.iter().map(|d| d.code.name()).collect();
    assert!(got.contains(&"D-TEST-ONLY"), "{:?}", codes(&ds));
    assert!(got.contains(&"D-UNKNOWN-NAME"), "{:?}", codes(&ds));
}
