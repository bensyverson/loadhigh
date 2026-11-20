//! D-HOLE-FORMAT on a hole of a table's row (rulings ▸ Hundred-fourteenth
//! round 1, question 890 (b)): a row shows its name, so a format that takes
//! a number is refused as an enum's `{e:3}` is, and the remedy casts to the
//! row's integer inside the hole. Whether the table has unnamed rows is
//! D-HOLE-ROW-UNNAMED's (hole_row_unnamed.rs), not this code's.

fn all(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| {
            let at = src.get(d.primary.start..d.primary.end).unwrap_or("?");
            format!(
                "{} [{at}] {} | {}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

fn formats(src: &str) -> Vec<String> {
    all(src)
        .into_iter()
        .filter(|d| d.starts_with("D-HOLE-FORMAT"))
        .collect()
}

/// Every row of `cs` is named, so only the format is in question.
const CS: &str = "record R { hp: u8 }
table cs: R (hp) {
  BAT: 3
  RAT: 4
}
";

fn scene(body: &str) -> String {
    format!("{CS}scene S {{\n{body}  wait 100\n}}\nstart S\n")
}

#[test]
fn a_width_on_a_row_is_refused() {
    let src = scene("  let r = cs.BAT\n  text \"{r:3}\" at (0, 0)\n");
    assert_eq!(
        formats(&src),
        [
            "D-HOLE-FORMAT [3] {r:3} formats a cs.Row value with 3, which takes a number | write {r as u8:3}, {r as u8:03}, {r as u8:+} or {r}"
        ]
    );
}

#[test]
fn a_zero_padded_width_and_a_sign_are_refused() {
    for f in ["03", "+"] {
        let src = scene(&format!(
            "  let r = cs.BAT\n  text \"{{r:{f}}}\" at (0, 0)\n"
        ));
        assert_eq!(formats(&src).len(), 1, "{f}: {:#?}", all(&src));
    }
}

#[test]
fn places_on_a_row_are_refused_as_on_an_enum() {
    let src = scene("  let r = cs.BAT\n  text \"{r:.1}\" at (0, 0)\n");
    let got = formats(&src);
    assert_eq!(got.len(), 1, "{:#?}", all(&src));
    assert!(got[0].contains("which takes an fx or px value"), "{got:#?}");
}

#[test]
fn the_remedys_cast_and_a_bare_hole_are_clean() {
    let src =
        scene("  let r = cs.BAT\n  text \"{r as u8:3} {r as u8:03} {r as u8:+} {r}\" at (0, 0)\n");
    assert_eq!(all(&src), Vec::<String>::new());
}

/// An index type still takes a width: only a row shows a name.
#[test]
fn an_index_still_takes_a_width() {
    let src = scene("  let i: u8 = 1\n  text \"{i:3}\" at (0, 0)\n");
    assert_eq!(all(&src), Vec::<String>::new());
}

/// A field path to a row, in a `say`; the remedy names the whole path.
#[test]
fn a_field_path_to_a_row_is_refused() {
    let src = scene("  await say \"{f.kind:3}\"\n").replacen(
        CS,
        &format!("{CS}record F {{ kind: cs.Row = cs.BAT }}\nvar f: F\n"),
        1,
    );
    let got = formats(&src);
    assert_eq!(got.len(), 1, "{:#?}", all(&src));
    assert!(
        got[0]
            .ends_with("| write {f.kind as u8:3}, {f.kind as u8:03}, {f.kind as u8:+} or {f.kind}"),
        "{got:#?}"
    );
}

/// A stored template's hole is judged where it is written.
#[test]
fn a_stored_templates_hole_is_refused() {
    let src = format!(
        "{CS}var g: cs.Row = cs.BAT\nlet MSG: text = \"{{g:3}}\"\nscene S {{\n  text MSG at (0, 0)\n  wait 100\n}}\nstart S\n"
    );
    assert_eq!(formats(&src).len(), 1, "{:#?}", all(&src));
}

/// A template in a table cell is checked as a stored one (08, Revision 214).
#[test]
fn a_table_cells_template_is_refused() {
    let src = format!(
        "{CS}record L {{ msg: text }}\ntable lines: L (msg) {{\n  A: \"{{g:3}}\"\n}}\nvar g: cs.Row = cs.BAT\nscene S {{\n  wait 100\n}}\nstart S\n"
    );
    assert_eq!(formats(&src).len(), 1, "{:#?}", all(&src));
}

/// A table of more than 256 rows has a 16-bit row, so the remedy casts to
/// `u16`.
#[test]
fn the_remedy_casts_to_the_rows_width() {
    let mut rows = String::from("  A: 1\n");
    for i in 0..300 {
        rows.push_str(&format!("  R{i}: 2\n"));
    }
    let src = format!(
        "record R {{ hp: u8 }}\ntable big: R (hp) {{\n{rows}}}\nscene S {{\n  let r = big.A\n  text \"{{r:3}}\" at (0, 0)\n  wait 100\n}}\nstart S\n"
    );
    let got = formats(&src);
    assert_eq!(got.len(), 1, "{:#?}", all(&src));
    assert!(
        got[0].ends_with("| write {r as u16:3}, {r as u16:03}, {r as u16:+} or {r}"),
        "{got:#?}"
    );
}

/// An unnamed row with a format: the format's refusal, and not
/// D-HOLE-ROW-UNNAMED's (the hole has a format, which the cast removes).
#[test]
fn an_unnamed_rows_formatted_hole_is_the_formats_alone() {
    let src = "record R { hp: u8 }
table cs: R (hp) {
  BAT: 3
  4
}
scene S {
  let r = 1 as cs.Row
  text \"{r:3}\" at (0, 0)
  wait 100
}
start S
";
    let got = all(src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("D-HOLE-FORMAT"), "{got:#?}");
}
