//! A table read by its name alone (`ls[i].t`) reaches every row through
//! one body for the table, in each of the three rules that follow a
//! stored template to where its holes are read (review rv133 F2); a read
//! through a row's label reaches that row alone.

use ldh_diag::Severity;

use super::rv101_probes::diags_files;

const BASE: &str = "scene S {\n  level: u8 = 1\n  loop { yield }\n}\nstart S\n";

/// Each error's code.
fn codes(decls: &str) -> Vec<String> {
    diags_files(&[("t.ldh", &format!("{BASE}{decls}"))])
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.code.name().to_owned())
        .collect()
}

/// A table whose second row shows `hole`, and a `fn` that shows the text
/// of row `i` (`[1]`) or of a labeled row (`.B`).
fn table(hole: &str, read: &str) -> String {
    format!(
        "record L {{ t: text }}\ntable ls: L (t) {{\n  A: \"a\"\n  B: \"<{{{hole}}}>\"\n}}\nfn g() -> text {{\n  return \"{{ls{read}.t}}\"\n}}\n"
    )
}

#[test]
fn an_indexed_read_reaches_a_row_reading_a_later_var() {
    let c = codes(&format!(
        "{}var W: text = g()\nvar later: u8 = 3\n",
        table("later", "[1]")
    ));
    assert_eq!(c, ["D-VAR-NOT-STARTED"]);
}

#[test]
fn an_indexed_read_reaches_a_row_naming_a_scene_field() {
    let c = codes(&format!("{}var W: text = g()\n", table("S.level", "[1]")));
    assert_eq!(c, ["D-SCENE-NOT-CURRENT"]);
}

#[test]
fn an_indexed_read_reaches_a_row_reading_a_var_at_compile_time() {
    let c = codes(&format!(
        "var hp: u8 = 3\n{}let W: text = g()\n",
        table("hp", "[1]")
    ));
    assert_eq!(c, ["D-LET-NOT-CONSTANT"]);
}

#[test]
fn a_labeled_read_reaches_its_row_alone() {
    let later = "var W: text = g()\nvar later: u8 = 3\n";
    assert_eq!(
        codes(&format!("{}{later}", table("later", ".B"))),
        ["D-VAR-NOT-STARTED"]
    );
    assert_eq!(
        codes(&format!("{}{later}", table("later", ".A"))),
        Vec::<String>::new()
    );
}
