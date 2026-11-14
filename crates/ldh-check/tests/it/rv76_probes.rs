//! Review rv76's probes of the checker after cbc5728a (Revision 69: a
//! failed global or field type is poison). Each is ignored with its
//! finding and is red when run with `--ignored`.

/// Every diagnostic of `src`, as `CODE :line message`, and whether it has
/// a runnable typed AST.
fn verdict(src: &str) -> (Vec<String>, bool) {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = [parse];
    let checked = ldh_check::check(&files);
    let ds = checked
        .diagnostics
        .iter()
        .map(|d| format!("{} :{} {}", d.code.name(), d.primary.line, d.message))
        .collect();
    (ds, checked.runnable().is_some())
}

/// F3: a global whose written type failed and whose value "types alone"
/// takes the value's type at its declaration and reports nothing there
/// (untyped_globals.rs ▸ note_failed_globals skips it; program.rs ▸
/// global types it by its value). Revision 69 says "its reads stay gaps",
/// but a global never read has none: the program checks clean and runs,
/// `a` a bool and `f` a u8, though `u8[5000000000]` is no type the
/// program can have and std.blocks is not embedded (Revision 65 refuses
/// such programs). `ldh run --state` prints `vars.a 1`, `vars.f 3`.
#[test]
#[ignore = "rv76 F3: a failed global type whose value types alone is accepted and runnable when never read"]
fn a_failed_global_type_typed_by_its_value_is_refused_unread() {
    let cases = [
        "var a: u8[5000000000] = true\n",
        "var a: u8[5000000000] = 7\n",
        "use std.blocks { Playfield }\nvar f: Playfield = 3\n",
    ];
    let mut wrong = Vec::new();
    for decl in cases {
        let src = format!(
            "game T {{ target: dmg, edition: 1 }}\n{decl}scene S {{\n  wait 1\n}}\nstart S\n"
        );
        let (ds, runs) = verdict(&src);
        if ds.is_empty() || runs {
            wrong.push(format!("{src}runnable {runs} {ds:#?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

/// F4: poison silences an error that does not depend on it. `arr[g] =
/// true` stores a bool into a `u8` element whatever the index is, and
/// `g + true` has a bool operand of `+` whatever `g` is, yet with `g` a
/// global whose written type failed neither is reported (nor `max(g,
/// true)`); only `Bogus`'s D-UNKNOWN-NAME is. A parameter whose type
/// failed does the same since Revision 65, which Revision 69 now extends
/// to every global and field.
#[test]
#[ignore = "rv76 F4: a failed global in an index or operand silences the statement's unrelated type errors"]
fn poison_in_an_index_or_operand_keeps_the_values_own_error() {
    let src = "game T { target: dmg, edition: 1 }
var g: Bogus = 0
var x: u8 = 0
var arr: u8[4] = [0, 0, 0, 0]
proc q() {
  arr[g] = true
  x = g + true
}
scene S {
  wait 1
}
start S
";
    let (ds, _) = verdict(src);
    let mismatches: Vec<_> = ds
        .iter()
        .filter(|d| d.starts_with("D-TYPE-MISMATCH"))
        .collect();
    assert!(
        ds.iter().any(|d| d.starts_with("D-TYPE-MISMATCH :6")),
        "bool into a u8 element: {ds:#?}"
    );
    assert!(
        ds.iter().any(|d| d.starts_with("D-TYPE-MISMATCH :7")),
        "bool operand of +: {mismatches:#?} {ds:#?}"
    );
}
