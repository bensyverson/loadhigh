//! D-HOLE-ROW-UNNAMED (rulings ▸ Hundred-tenth round 1, question 837 (c)):
//! a bare hole of `t.Row` shows the row's name (03 ▸ Templates ▸ Formats),
//! so where table `t` has a row written with no name the hole is refused,
//! at its expression, wherever the template is: shown at once or stored.
//! `{k as u8}` shows its index; a hole with a format is D-HOLE-FORMAT's,
//! which refuses a number's format on a row (question 890 (b)).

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

fn refused(src: &str) -> Vec<String> {
    all(src)
        .into_iter()
        .filter(|d| d.starts_with("D-HOLE-ROW-UNNAMED"))
        .collect()
}

/// `cs`'s second row is written with no name.
const CS: &str = "record R { hp: u8 }
table cs: R (hp) {
  BAT: 3
  4
}
";

fn scene(body: &str) -> String {
    format!("{CS}scene S {{\n{body}  wait 100\n}}\nstart S\n")
}

/// Was ldh-interp hole_names.rs ▸ `a_row_written_with_no_name_still_stops`:
/// the run stopped at the unnamed row's hole; now no run meets it.
#[test]
fn a_hole_of_a_row_type_with_an_unnamed_row_is_refused_at_the_hole() {
    let src = scene("  let r = 1 as cs.Row\n  text \"{r}\" at (0, 0)\n");
    assert_eq!(
        all(&src),
        [
            "D-HOLE-ROW-UNNAMED [r] {r} shows a cs.Row by its name, but row 1 of cs has no name | write {r as u8}, or name every row of cs"
        ]
    );
}

/// Even a value that is a named row: the checker cannot tell which row a
/// value is, and the table decides.
#[test]
fn a_named_rows_value_is_refused_too() {
    let src = scene("  let r = cs.BAT\n  text \"{r}\" at (0, 0)\n");
    assert_eq!(refused(&src).len(), 1, "{:#?}", all(&src));
}

#[test]
fn a_table_whose_every_row_is_named_is_clean() {
    let src = "record R { hp: u8 }
table cs: R (hp) {
  BAT: 3
  RAT: 4
}
scene S {
  let r = 1 as cs.Row
  text \"{r}\" at (0, 0)
  wait 100
}
start S
";
    assert_eq!(all(src), Vec::<String>::new());
}

#[test]
fn the_remedys_cast_and_a_formatted_hole_are_not_this_codes() {
    // `{r:3}` was clean here until question 890 (b): it is D-HOLE-FORMAT's
    // now (hole_row_format.rs), so only the cast's holes stay.
    let src = scene("  let r = 1 as cs.Row\n  text \"{r as u8} {r as u8:3}\" at (0, 0)\n");
    assert_eq!(all(&src), Vec::<String>::new());
}

/// A field path to a row, in a `say`.
#[test]
fn a_field_path_to_a_row_is_refused() {
    let src = scene("  await say \"{f.kind}\"\n").replacen(
        CS,
        &format!("{CS}record F {{ kind: cs.Row = cs.BAT }}\nvar f: F\n"),
        1,
    );
    assert_eq!(refused(&src).len(), 1, "{:#?}", all(&src));
    assert!(
        refused(&src)[0].contains("[f.kind] {f.kind} shows"),
        "{:#?}",
        refused(&src)
    );
}

/// A stored template's hole is read where it is shown, and refused where
/// it is written.
#[test]
fn a_stored_templates_hole_is_refused() {
    let src = format!(
        "{CS}var g: cs.Row = cs.BAT\nlet MSG: text = \"{{g}}\"\nscene S {{\n  text MSG at (0, 0)\n  wait 100\n}}\nstart S\n"
    );
    assert_eq!(refused(&src).len(), 1, "{:#?}", all(&src));
}

/// A table of more than 256 rows has a 16-bit row, so the remedy casts to
/// `u16`.
#[test]
fn the_remedy_casts_to_the_rows_width() {
    let mut rows = String::from("  A: 1\n");
    for _ in 0..300 {
        rows.push_str("  2\n");
    }
    let src = format!(
        "record R {{ hp: u8 }}\ntable big: R (hp) {{\n{rows}}}\nscene S {{\n  let r = big.A\n  text \"{{r}}\" at (0, 0)\n  wait 100\n}}\nstart S\n"
    );
    let got = refused(&src);
    assert_eq!(got.len(), 1, "{:#?}", all(&src));
    assert!(
        got[0].ends_with("| write {r as u16}, or name every row of big"),
        "{got:#?}"
    );
}

/// Kept beside another error elsewhere (project/gotchas.md: an elaborator
/// code no judge owns could vanish there).
#[test]
fn it_is_reported_beside_another_error() {
    let src = format!(
        "var x: u8 = true\n{}",
        scene("  let r = 1 as cs.Row\n  text \"{r}\" at (0, 0)\n")
    );
    let got = all(&src);
    assert_eq!(refused(&src).len(), 1, "{got:#?}");
    assert!(got.len() >= 2, "{got:#?}");
}

/// A table cell's string is a stored template (03 ▸ Tables, Revision 196).
#[test]
fn a_table_cells_hole_is_refused() {
    let src = format!(
        "{CS}var g: cs.Row = cs.BAT\nrecord L {{ t: text }}\ntable ls: L (t) {{\n  A: \"{{g}}\"\n}}\nscene S {{\n  text ls.A.t at (0, 0)\n  wait 100\n}}\nstart S\n"
    );
    assert_eq!(refused(&src).len(), 1, "{:#?}", all(&src));
}
