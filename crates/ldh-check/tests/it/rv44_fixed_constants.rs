//! Review rv44's live finding: a fixed-point constant is judged against
//! its place's range by its value, as a fixed-point literal written in
//! place is (D-LITERAL-RANGE), whether it is one literal (`let B = 200.0`)
//! or folded from a fixed-point zero (`let C = A + 1000` with `A = 0.0`).

fn checker(src: &str) -> Vec<String> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} {} | {}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// `var r: fx = 200.0`'s diagnostic, with `200.0` worded as `name`.
fn in_place(literal: &str, ty: &str, name: &str) -> String {
    let src = format!("var r: {ty} = {literal}\n");
    let today = checker(&src);
    assert_eq!(today.len(), 1, "{today:?}");
    today[0].replace(literal, name)
}

/// Before 854136f, `let C = A + 1000` with `A = 0.0` folded to the integer
/// literal 1000, and `var r: fx = C` was D-LITERAL-RANGE; since, C is a
/// fixed-point constant, judged by its value, 1000.0.
#[test]
fn rv44_red_a_fixed_constant_out_of_fx_range_is_accepted() {
    let src = "let A = 0.0\nlet C = A + 1000\nvar r: fx = C\n";
    assert_eq!(checker(src), [in_place("1000.0", "fx", "C")]);
}

/// The same for a one-literal fixed `let`, which predates 854136f.
#[test]
fn rv44_red_a_one_literal_fixed_constant_out_of_fx_range_is_accepted() {
    let src = "let B = 200.0\nvar r: fx = B\n";
    assert_eq!(checker(src), [in_place("200.0", "fx", "B")]);
}

#[test]
fn a_negative_one_literal_fixed_constant_out_of_fx_range_is_refused() {
    let src = "let B = -200.0\nvar r: fx = B\n";
    assert_eq!(checker(src), [in_place("-200.0", "fx", "B")]);
}

#[test]
fn a_fixed_constant_out_of_px_range_is_refused() {
    let src = "let B = 40000.0\nvar r: px = B\n";
    assert_eq!(checker(src), [in_place("40000.0", "px", "B")]);
}

#[test]
fn a_fixed_constant_argument_out_of_fx_range_is_refused() {
    let call = |arg: &str| {
        format!(
            "let A = 0.0\nlet C = A + 1000\nproc take(k: fx) {{\n}}\nproc g() {{\n  take({arg})\n}}\n"
        )
    };
    let literal = checker(&call("1000.0"));
    assert_eq!(literal.len(), 1, "{literal:?}");
    assert!(literal[0].starts_with("D-LITERAL-RANGE"), "{literal:?}");
    assert_eq!(checker(&call("C")), [literal[0].replace("1000.0", "C")]);
}

#[test]
fn fixed_constants_in_range_are_accepted() {
    for src in [
        "let A = 0.0\nlet C = A + 1000\nproc take(k: px) {\n}\nproc g() {\n  take(C)\n}\n",
        "let A = 0.0\nlet C = A + 1000\nvar r: px = C\n",
        "let B = 200.0\nvar r: px = B\n",
        "let B = 127.5\nvar r: fx = B\n",
        "let B = -128.0\nvar r: fx = B\n",
    ] {
        assert_eq!(checker(src), Vec::<String>::new(), "{src:?}");
    }
}
