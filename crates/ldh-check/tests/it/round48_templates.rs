//! Rulings ▸ Forty-eighth round 5 (question 221): one rule for stored
//! templates. A template is stored wherever it is not the operand of
//! `say`, `text … at` or a menu item, and a stored template's hole must be
//! a name, a field path, a table cell with an address for its index, a
//! constant or a member (D-TEMPLATE-HOLE-NOT-ADDRESSABLE otherwise).

fn all(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    ldh_check::check(&[parse])
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{}:{} {}: {} | {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// Lines 1 to 9.
const DECLS: &str = "var atk: u8 = 3
var flag: bool = false
var said: text = \"\"
var xs: u8[4]
record Line { t: text, n: u8 = 0 }
enum Mood { calm, cross }
proc set(t: text) { said = t }
fn same(t: text) -> text { return t }
actor Sign 8x8 { msg: text = \"\" }
";

fn with(body: &str) -> String {
    format!("{DECLS}{body}")
}

fn refused(at: &str, place: &str, expr: &str) -> String {
    format!(
        "{at} D-TEMPLATE-HOLE-NOT-ADDRESSABLE: template stored in {place} has hole {{{expr}}}, which has no address | let d = {expr} first"
    )
}

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

#[test]
fn the_ledger_probes_a_proc_argument_and_a_record_field_are_stored() {
    assert_eq!(
        all(&with(
            "proc p() {\n  set(\"{atk + 1}\")\n  let l = Line(t: \"{atk + 2}\")\n  said = l.t\n}\n"
        )),
        [
            refused("11:9", "parameter t of proc set", "atk + 1"),
            refused("12:21", "field t of Line", "atk + 2"),
        ]
    );
}

#[test]
fn a_fn_argument_and_a_fn_result_are_stored() {
    assert_eq!(
        all(&with(
            "fn label() -> text {\n  return \"{atk * 2}\"\n}\nproc p() {\n  said = same(\"{atk + 1}\")\n}\n"
        )),
        [
            refused("11:12", "the result of fn label", "atk * 2"),
            refused("14:17", "parameter t of fn same", "atk + 1"),
        ]
    );
}

#[test]
fn a_spawns_field_and_a_built_ins_argument_are_stored() {
    assert_eq!(
        all(&with(
            "scene Main {\n  spawn Sign(pos: (8, 8), msg: \"{atk + 1}\")\n  center(\"{atk + 2}\", 8)\n}\n"
        )),
        [
            refused("11:34", "field msg of Sign", "atk + 1"),
            refused("12:12", "parameter t of center", "atk + 2"),
        ]
    );
}

#[test]
fn an_array_element_and_a_template_chosen_by_an_if_are_stored_in_their_local() {
    assert_eq!(
        all(&with(
            "proc p() {\n  let ls = [\"{atk + 1}\", \"x\"]\n  let m = if flag { \"{atk + 2}\" } else { \"y\" }\n  said = ls[0]\n  said = m\n}\n"
        )),
        [
            refused("11:15", "ls", "atk + 1"),
            refused("12:23", "m", "atk + 2"),
        ]
    );
}

#[test]
fn every_hole_that_is_no_place_constant_or_member_has_no_address() {
    assert_eq!(
        all(&with(
            "proc p() {\n  let a = \"{atk as u16} {atk == 3} {flag && flag} {atk & 1} {!flag} {flag || flag}\"\n  said = a\n}\n"
        )),
        [
            refused("11:13", "a", "atk as u16"),
            refused("11:26", "a", "atk == 3"),
            refused("11:37", "a", "flag && flag"),
            refused("11:52", "a", "atk & 1"),
            refused("11:62", "a", "!flag"),
            refused("11:70", "a", "flag || flag"),
        ]
    );
}

#[test]
fn an_if_expression_in_a_stored_hole_has_no_address() {
    assert_eq!(
        all(&with(
            "proc p() {\n  let a = \"{if flag { atk } else { 0 }}\"\n  said = a\n}\n"
        )),
        [refused("11:13", "a", "if flag { atk } else { 0 }")]
    );
}

#[test]
fn a_top_level_array_of_templates_takes_the_fixed_remedy() {
    assert_eq!(
        all(&with("let T = [\"hp {atk - 1}\"]\n")),
        [
            "10:15 D-TEMPLATE-HOLE-NOT-ADDRESSABLE: template stored in T has hole {atk - 1}, which has no address | keep the value in a var, update it where atk changes, and name the var in the hole"
        ]
    );
}

#[test]
fn pin_say_text_at_menu_items_and_dialog_show_at_once() {
    // The scene has no message box: its menu draws at 32 columns and its
    // dialog stops the run before drawing, so neither's width is judged.
    clean(&with(
        "scene Main {\n  await say if flag { \"{atk + 1}\" } else { \"no\" }\n  text \"{atk + 3}\" at (1, 1)\n  let c = await menu [\"A {atk + 4}\", \"B\"]\n  let d = await dialog \"Go {atk + 5}?\" choice [\"YES {atk + 6}\", \"NO\"]\n}\n",
    ));
}

#[test]
fn pin_addressable_holes_check_clean_wherever_stored() {
    clean(&with(
        "let T = \"{atk} {xs[2]} {Mood.calm} {-1} {flag}\"\nproc p(i: u8) {\n  set(\"{atk} {xs[i]} {(atk)}\")\n  let l = Line(t: \"{said}\")\n  said = same(\"{l.t}\")\n}\n",
    ));
}

#[test]
fn pin_a_fn_with_no_result_in_a_stored_hole_is_d_no_result_alone() {
    let got = all(&with(
        "fn nothing() { }\nproc p() {\n  let a = \"{nothing()}\"\n  said = a\n}\n",
    ));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("12:13 D-NO-RESULT"), "{got:#?}");
}
