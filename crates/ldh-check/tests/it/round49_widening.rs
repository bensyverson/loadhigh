//! Leaf `RZoSi3`, rulings ▸ Forty-ninth round 1: a literal-only local that
//! inference makes a type other than its literals' own draws W-WIDENED-
//! LOCAL at its declaration, naming the chosen type and the statement that
//! chose it, with a fix that writes the type. A step (`k = k - 1`), a typed
//! assignment (`k = w`) and `&k` against an `inout` all count, once per
//! local; the cases already D-ANNOTATION-NEEDED do not also warn.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    parse
}

/// `body` inside `proc p(w: u16, l: u32, f: px) { … }`; its first line is 2.
fn in_proc(body: &str) -> String {
    format!("proc p(w: u16, l: u32, f: px) {{\n{body}}}\n")
}

/// Each diagnostic as `CODE :line:col message | remedy`.
fn report(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} :{}:{} {} | {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

#[track_caller]
fn clean(body: &str) {
    let src = in_proc(body);
    assert_eq!(report(&src), Vec::<String>::new(), "{src}");
}

#[test]
fn a_step_that_widens_the_local_warns_at_its_declaration() {
    assert_eq!(
        report(&in_proc("  var k = 0\n  k = k - 1\n")),
        [
            "W-WIDENED-LOCAL :2:7 k is inferred as i8, not the u8 its literals give, because of k = k - 1 at :3 | write the type: var k: i8 = 0 (ldh fix writes it)"
        ]
    );
}

#[test]
fn the_fix_writes_the_chosen_type_on_the_declaration() {
    let src = in_proc("  var k = 0\n  k = k - 1\n");
    let d = ldh_check::check(&[parse_ok(&src)]).diagnostics;
    assert_eq!(d.len(), 1);
    let edits: Vec<String> = d[0]
        .fixes
        .iter()
        .map(|e| {
            format!(
                "{}:{} {:?} -> {:?}",
                e.span.line, e.span.col, e.old, e.replacement
            )
        })
        .collect();
    assert_eq!(edits, ["2:8 \"\" -> \": i8\""]);
}

#[test]
fn a_typed_assignment_that_widens_the_local_warns() {
    assert_eq!(
        report(&in_proc("  var c = 0\n  c = w\n")),
        [
            "W-WIDENED-LOCAL :2:7 c is inferred as u16, not the u8 its literals give, because of c = w at :3 | write the type: var c: u16 = 0 (ldh fix writes it)"
        ]
    );
}

#[test]
fn an_inout_argument_that_widens_the_local_warns() {
    let src = "proc twice(inout x: u16) {\n  x = 300\n}\nproc p() {\n  var c = 0\n  twice(&c)\n}\n";
    assert_eq!(
        report(src),
        [
            "W-WIDENED-LOCAL :5:7 c is inferred as u16, not the u8 its literals give, because of passing &c to twice at :6 | write the type: var c: u16 = 0 (ldh fix writes it)"
        ]
    );
}

/// Once per local: a second promotion replaces the first, naming the type
/// chosen at last and what chose it.
#[test]
fn a_local_widened_twice_warns_once_with_the_last_type() {
    assert_eq!(
        report(&in_proc("  var c = 0\n  c = w\n  c = l\n")),
        [
            "W-WIDENED-LOCAL :2:7 c is inferred as u32, not the u8 its literals give, because of c = l at :4 | write the type: var c: u32 = 0 (ldh fix writes it)"
        ]
    );
}

#[test]
fn a_fixed_point_local_made_px_warns() {
    assert_eq!(
        report(&in_proc("  var x = 0.5\n  x = f\n")),
        [
            "W-WIDENED-LOCAL :2:7 x is inferred as px, not the fx its literals give, because of x = f at :3 | write the type: var x: px = 0.5 (ldh fix writes it)"
        ]
    );
}

/// The type the literals alone give is no widening: `x = 300` makes a
/// `u16` by a literal, a step that fits keeps the type, and so does a
/// compound assignment.
#[test]
fn a_local_its_literals_type_does_not_warn() {
    clean("  var x = 0\n  x = 300\n");
    clean("  var k = 0\n  k = k + 1\n");
    clean("  var k = 0\n  k -= 1\n");
    clean("  var c: u16 = 0\n  c = w\n");
    clean("  var c = 0\n  let s: u8 = 3\n  c = s\n");
}

/// The cases already D-ANNOTATION-NEEDED stay errors and do not also warn.
#[test]
fn an_annotation_needed_local_does_not_also_warn() {
    let codes = |body: &str| -> Vec<String> {
        report(&in_proc(body))
            .into_iter()
            .map(|d| d.split(' ').next().unwrap_or("").to_owned())
            .collect()
    };
    assert_eq!(codes("  var k = 1\n  k = k * 2\n"), ["D-ANNOTATION-NEEDED"]);
    assert_eq!(
        codes("  var c = 0\n  let n: u16 = c\n  c = w\n"),
        ["D-ANNOTATION-NEEDED"]
    );
    // Widened silently first, then read, then widened again: the error
    // takes the warning's place.
    assert_eq!(
        codes("  var c = 0\n  c = w\n  let n: u16 = c\n  c = l\n"),
        ["D-ANNOTATION-NEEDED"]
    );
}
