//! Leaves `3gw6qr` and `L9qshO`: a parameter's default is resolved and
//! typed against its parameter, a ring method's result is typed (03 ▸
//! ring: `pop` and `top` give `T?`, `push` and `clear` no value), the
//! integer places review rv37 found unjudged hold every type to theirs, and
//! `==` on two types with no row is refused (rulings ▸ Fifty-third round
//! 3).

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

fn codes(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{} :{}", d.code.name(), d.primary.line))
        .collect()
}

const DECLS: &str = "var n: u8 = 0
var w: u16 = 0
var b: bool = false
var f: fx = 1.5
var t: text = \"a\"
var g: ring<u8, 4>
var h: ring<u16, 4>
enum Mood { calm, mad }
var m: Mood = Mood.calm
var pos: v2 = (0, 0)
var vel: vel2 = (0, 0)
var d: Dir = .up
";

fn in_proc(body: &str) -> String {
    format!("{DECLS}proc go() {{\n{body}}}\n")
}

/// The line `body`'s first line has in [`in_proc`]'s program.
const BODY: usize = 14;

// ---- parameter defaults ----

#[test]
fn a_parameter_default_resolves_its_names() {
    assert_eq!(
        codes("proc f(k: u8 = nosuch) { }\nproc go() { f() }\n"),
        ["D-UNKNOWN-NAME :1"]
    );
}

#[test]
fn a_parameter_default_is_typed_against_its_parameter() {
    assert_eq!(
        codes("proc f(k: bool = 1) { }\nproc go() { f() }\n"),
        ["D-TYPE-MISMATCH :1"]
    );
    assert_eq!(
        codes("proc f(k: u8 = 300) { }\nproc go() { f() }\n"),
        ["D-LITERAL-RANGE :1"]
    );
}

/// A default is an argument of every call that leaves it out, so no
/// parameter is in scope there.
#[test]
fn a_parameter_default_sees_no_parameter() {
    assert_eq!(
        codes("proc f(a: u8, k: u8 = a) { }\nproc go() { f(1) }\n"),
        ["D-UNKNOWN-NAME :1"]
    );
}

#[test]
fn a_no_result_call_in_a_default_is_no_value() {
    assert_eq!(
        codes("proc z() { }\nfn f(k: u8 = z()) -> u8 { return k }\n"),
        ["D-NO-RESULT :2"]
    );
}

// ---- ring method results ----

#[test]
fn a_ring_top_is_its_elements_optional() {
    assert_eq!(
        codes(&in_proc("  n = 1 + g.top()\n")),
        [format!("D-OPTIONAL-RESULT :{BODY}")]
    );
}

#[test]
fn push_and_clear_in_an_expression_have_no_result() {
    assert_eq!(
        codes(&in_proc("  let x = g.push(3)\n")),
        [format!("D-NO-RESULT :{BODY}")]
    );
    assert_eq!(
        codes(&in_proc("  let x = g.clear()\n")),
        [format!("D-NO-RESULT :{BODY}")]
    );
}

#[test]
fn a_let_else_of_a_pop_binds_the_element_type() {
    assert_eq!(
        codes(&in_proc("  let v = h.pop() else { return }\n  n = v\n")),
        [format!("D-NARROWING :{}", BODY + 1)]
    );
}

#[test]
fn a_pushed_value_is_held_to_the_element_type() {
    assert_eq!(
        codes(&in_proc("  g.push(b)\n")),
        [format!("D-TYPE-MISMATCH :{BODY}")]
    );
    assert_eq!(
        codes(&in_proc("  g.push(300)\n")),
        [format!("D-LITERAL-RANGE :{BODY}")]
    );
    assert!(codes(&in_proc("  g.push(n)\n")).is_empty());
}

/// Review rv39 F5: no number has a method, through a field or element too.
#[test]
fn a_ring_method_on_a_number_field_is_unknown() {
    let src = format!("{DECLS}var xs: u8[2] = [0, 0]\nproc go() {{\n  n = xs[0].top() ?? 0\n}}\n");
    assert_eq!(codes(&src), [format!("D-UNKNOWN-NAME :{}", BODY + 1)]);
}

// ---- array elements, ranges, indexes, shifts and cells hold every type ----

#[test]
fn array_elements_are_held_to_the_element_type() {
    assert_eq!(
        codes(&in_proc("  let a: u8[2] = [b, 0]\n  n = a[0]\n")),
        [format!("D-TYPE-MISMATCH :{BODY}")]
    );
    assert_eq!(
        codes(&in_proc("  let a: u8[2] = [w, 0]\n  n = a[0]\n")),
        [format!("D-NARROWING :{BODY}")]
    );
}

#[test]
fn a_range_bound_index_and_shift_count_are_integers() {
    for body in [
        "  for i in 0..b {\n    n = i\n  }\n",
        "  let a: u8[2] = [0, 0]\n  n = a[t]\n",
        "  n = n << b\n",
        "  n <<= b\n",
    ] {
        let ds = codes(&in_proc(body));
        assert!(
            ds.iter().any(|c| c.starts_with("D-TYPE-MISMATCH")),
            "{body}\n{ds:?}"
        );
    }
}

#[test]
fn a_cell_of_another_type_is_refused() {
    let r = "record R { n: u8 }\n";
    assert_eq!(
        codes(&format!("table x: R (n) {{\n  A: true\n}}\n{r}")),
        ["D-TYPE-MISMATCH :2"]
    );
    assert_eq!(
        codes(&format!(
            "let B: bool = true\ntable x: R (n) {{\n  A: B\n}}\n{r}"
        )),
        ["D-TYPE-MISMATCH :3"]
    );
}

// ---- equality ----

#[test]
fn equality_of_one_type_is_legal() {
    for e in [
        "m == m",
        "t == \"b\"",
        "b != b",
        "pos == pos",
        "d == d",
        "n == w",
    ] {
        assert!(
            codes(&in_proc(&format!("  let r: bool = {e}\n  n = 0\n"))).is_empty(),
            "{e}"
        );
    }
}

#[test]
fn equality_of_two_types_names_both() {
    let ds = checked(&in_proc("  let r: bool = m == 1\n  n = 0\n"));
    assert_eq!(ds.len(), 1, "{ds:#?}");
    let remedy = ds[0].remedy.as_deref().unwrap_or_default();
    assert!(remedy.contains("Mood") && remedy.contains("u8"), "{ds:#?}");
}

// ---- remedies ----

#[test]
fn a_parenthesized_value_is_rounded_with_its_own_parentheses() {
    let ds = checked(&in_proc("  n = (f)\n"));
    assert_eq!(
        ds[0].suggestions[0].replacement, "round(f) as u8",
        "{ds:#?}"
    );
}

#[test]
fn a_number_over_a_direction_scales_the_direction() {
    let ds = checked(&in_proc("  let r: v2 = 2 / d\n  n = 0\n"));
    let remedy = ds[0].remedy.as_deref().unwrap_or_default();
    assert!(remedy.ends_with("d / 2"), "{ds:#?}");
}
