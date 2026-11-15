//! D-TEMPLATE-HOLE-NOT-ADDRESSABLE (03 ▸ Templates; 08; checker gap audit
//! unit 6, leaf `6rUrBq`; rulings ▸ Forty-eighth round 5): a template that
//! is stored (anywhere but the operand of `say`, `text … at` or a menu
//! item) keeps its holes' sources, so a hole that is no name, field path,
//! cell, constant or member is refused there; a template shown at once may
//! hold any expression. More in round48_templates.rs.

fn all(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses)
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

const DECLS: &str = "var atk: u8 = 3
var flag: bool = false
var xs: u8[4]
record Foe { name: text, hp: u8 }
var foes: Foe[4]
enum Mood { calm, cross }
fn twice(n: u8) -> u8 { return n * 2 }
";

fn with(body: &str) -> String {
    format!("{DECLS}{body}")
}

fn refused(at: &str, place: &str, expr: &str) -> String {
    format!(
        "{at} D-TEMPLATE-HOLE-NOT-ADDRESSABLE: template stored in {place} has hole {{{expr}}}, which has no address | let d = {expr} first"
    )
}

/// As [`refused`], for a template stored where no `let` can stand before
/// it, a top-level `var` or `let` or a field default (rulings ▸
/// Forty-seventh round 6), whose hole reads `name`.
fn refused_fixed(at: &str, place: &str, expr: &str, name: &str) -> String {
    format!(
        "{at} D-TEMPLATE-HOLE-NOT-ADDRESSABLE: template stored in {place} has hole {{{expr}}}, which has no address | keep the value in a var, update it where {name} changes, and name the var in the hole"
    )
}

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

#[test]
fn the_audit_probe_a_local_holding_arithmetic_is_refused() {
    let src = with("scene Main {\n  let msg = \"Hit for {atk * 2}!\"\n  await say msg\n}\n");
    assert_eq!(all(&src), vec![refused("9:23", "msg", "atk * 2")]);
}

#[test]
fn a_var_local_holding_a_call_is_refused() {
    let src = with("scene Main {\n  var said = \"x {twice(atk)}\"\n  await say said\n}\n");
    assert_eq!(all(&src), vec![refused("9:18", "said", "twice(atk)")]);
}

#[test]
fn an_assignment_to_a_var_is_refused() {
    let src = with("var said: text = \"\"\nproc p() {\n  said = \"x {atk + 1}\"\n}\n");
    assert_eq!(all(&src), vec![refused("10:14", "said", "atk + 1")]);
}

#[test]
fn a_fields_default_is_refused() {
    let src = with("actor Tag 8x8 {\n  tag: text = \"{atk * 2}\"\n}\n");
    // The remedy changed with the Forty-seventh round 6 (leaf `UdWh4z`).
    assert_eq!(
        all(&src),
        vec![refused_fixed("9:17", "tag", "atk * 2", "atk")]
    );
}

#[test]
fn a_top_level_let_is_refused() {
    let src = with("let T = \"hp {atk - 1}\"\n");
    // The remedy changed with the Forty-seventh round 6 (leaf `UdWh4z`).
    assert_eq!(
        all(&src),
        vec![refused_fixed("8:14", "T", "atk - 1", "atk")]
    );
}

#[test]
fn a_template_passed_to_a_task_is_refused() {
    let src = with(
        "task tell(t: text) {\n  await say t\n}\nscene Main {\n  await tell(\"hit {atk * 2}\")\n}\n",
    );
    assert_eq!(
        all(&src),
        vec![refused("12:20", "parameter t of task tell", "atk * 2")]
    );
}

#[test]
fn arithmetic_inside_an_index_or_a_negation_is_refused() {
    let src = with("proc p(i: u8, dx: i8) {\n  let a = \"{xs[i + 1]}\"\n  let b = \"{-dx}\"\n}\n");
    assert_eq!(
        all(&src),
        vec![
            refused("9:13", "a", "xs[i + 1]"),
            refused("10:13", "b", "-dx"),
        ]
    );
}

#[test]
fn each_hole_without_an_address_is_reported_once() {
    let src = with("proc p() {\n  let a = \"{atk} {atk * 2} {atk + 1}\"\n}\n");
    assert_eq!(
        all(&src),
        vec![
            refused("9:19", "a", "atk * 2"),
            refused("9:29", "a", "atk + 1")
        ]
    );
}

#[test]
fn pin_a_template_shown_at_once_may_hold_any_expression() {
    clean(&with(
        "scene Main {\n  await say \"Hit for {atk * 2}, {twice(atk)}!\"\n}\n",
    ));
}

#[test]
fn pin_a_stored_template_of_places_and_constants_checks_clean() {
    clean(&with(
        "let T = \"hp {atk}\"\nproc p(i: u8) {\n  let a = \"{atk} {foes[i].hp} {foes[i].name} {xs[i]} {xs[2]} {Mood.calm} {i} {(atk)}\"\n}\n",
    ));
}

#[test]
fn a_template_passed_to_a_proc_or_fn_is_stored() {
    // It was a pin of the opposite until rulings ▸ Forty-eighth round 5
    // (question 221): a template is stored wherever it is not shown at
    // once, so a proc's or fn's parameter stores it as a task's does.
    let src = with(
        "proc show(t: text) { }\nfn same(t: text) -> text { return t }\nproc p() {\n  show(\"{atk * 2}\")\n  let s = same(\"{atk + 1}\")\n}\n",
    );
    assert_eq!(
        all(&src),
        vec![
            refused("11:10", "parameter t of proc show", "atk * 2"),
            refused("12:18", "parameter t of fn same", "atk + 1"),
        ]
    );
}

#[test]
fn casts_comparisons_logic_and_bit_operations_have_no_address() {
    // A pin of the opposite until rulings ▸ Forty-eighth round 5 (question
    // 221): a hole has an address only as a name, a field path, a cell, a
    // constant or a member.
    let src = with(
        "proc p() {\n  let a = \"{atk as u16} {atk == 3} {flag && flag} {atk & 1} {!flag}\"\n}\n",
    );
    assert_eq!(
        all(&src),
        vec![
            refused("9:13", "a", "atk as u16"),
            refused("9:26", "a", "atk == 3"),
            refused("9:37", "a", "flag && flag"),
            refused("9:52", "a", "atk & 1"),
            refused("9:62", "a", "!flag"),
        ]
    );
}

#[test]
fn pin_a_proc_call_in_a_stored_hole_is_reported_as_a_proc_call_only() {
    let src = with("proc p() {\n  let a = \"{rand(0, 3)}\"\n}\n");
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("9:13 D-PROC-IN-EXPRESSION"), "{got:#?}");
}
