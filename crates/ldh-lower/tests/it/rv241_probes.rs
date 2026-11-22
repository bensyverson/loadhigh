//! Review rv241's probes of commit 30ec1ac8: `ldh_ir::sav::save_glyphs`
//! walks the typed AST for the characters the program's texts show, and
//! the ROM's save table is the lowered game font's run (05 ▸ Save/SRAM,
//! Revision 1365; `crates/ldh-lower/tests/it/save_glyphs.rs` is the drift
//! test). The commit added kinds' and scenes' field defaults to the walk,
//! so these probes take the neighbouring declaration kinds and expression
//! positions a text can sit in and hold the table to the walk again: a
//! glyph the table numbers and the walk misses restores as the blank on
//! the host while the ROM draws it.

use ldh_ir::sav;

/// The lowered game font's glyphs — the save table's, in number order — and
/// the hosts' list, for `text` as `name.ldh`.
fn lists(name: &str, text: &str) -> (Vec<char>, Vec<ldh_ir::ast::Glyph>) {
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), text)];
    let checked = ldh_check::check(&parses);
    assert!(
        checked.runnable().is_some(),
        "{name} does not check: {:?} {:?}",
        parses[0]
            .errors()
            .iter()
            .map(|d| d.message.clone())
            .collect::<Vec<_>>(),
        checked
            .diagnostics
            .iter()
            .map(|d| (d.code.name(), d.message.clone()))
            .collect::<Vec<_>>()
    );
    let lir = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{name}: {e}"));
    (
        sav::game_glyphs(&lir.font, &lir.fonts).to_vec(),
        sav::save_glyphs(&checked.typed),
    )
}

/// The table's every glyph is one the hosts hand.
#[track_caller]
fn holds(name: &str, text: &str) -> (Vec<char>, Vec<ldh_ir::ast::Glyph>) {
    let (table, host) = lists(name, text);
    let have: std::collections::HashSet<char> = host
        .iter()
        .filter_map(|g| match g {
            ldh_ir::ast::Glyph::Char(c) => Some(*c),
            ldh_ir::ast::Glyph::Named(_) => None,
        })
        .collect();
    let missing: Vec<char> = table
        .iter()
        .copied()
        .filter(|c| !have.contains(c))
        .collect();
    assert!(
        missing.is_empty(),
        "{name}: the save table numbers {missing:?}, which no host hands"
    );
    (table, host)
}

/// A game with a `menu`: the cursor's glyph beside the items.
const MENU: &str = r#"game Rv241Menu { target: dmg, edition: 1, sram: 8192 }
var t: text = "" saved
scene S {
  clear(bg)
  messages rows 2 at row 16
  save(0)
  let c = await menu ["QUIT", "STAY"]
  wait 1
}
start S
"#;

/// rv241 F1: `save_glyphs`'s doc says "A character the build numbers is
/// always one of these", and the drift test holds the build's table to it
/// (`save_glyphs.rs ▸ holds`: the table's every glyph is one the hosts
/// hand). A `menu` breaks it: the build numbers the cursor's `▶`
/// (`lir::MenuWait::cursor`, drawn beside the items) and no text shows it,
/// so `save_glyphs` hands no `▶`. No corpus program has a menu, which is
/// why the drift test passes; a saved text cannot hold the cursor, so the
/// divergence is unreachable today, but the contract the test states is
/// false and a menu in the corpus would fail it for the wrong reason.
#[test]
#[ignore = "red probe: rv241 F1 (a menu's cursor glyph is numbered and no host hands it)"]
fn a_menus_cursor_glyph_is_a_hosts_glyph() {
    let (table, host) = holds("rv241-menu", MENU);
    for c in ['Q', 'T'] {
        assert!(
            table.contains(&c),
            "the menu's {c:?} is numbered: {table:?}"
        );
        assert!(
            host.contains(&ldh_ir::ast::Glyph::Char(c)),
            "and every host hands it: {host:?}"
        );
    }
}

/// The menu above, with the finding's own shape: the table numbers `▶` and
/// the hosts hand no `▶` — green while the gap stands, so the polarity of
/// the ignored probe above is visible.
#[test]
fn a_menus_cursor_glyph_is_numbered_and_no_host_hands_it() {
    let (table, host) = lists("rv241-menu", MENU);
    assert!(
        table.contains(&'\u{25b6}'),
        "the menu's cursor is numbered: {table:?}"
    );
    assert!(
        !host.contains(&ldh_ir::ast::Glyph::Char('\u{25b6}')),
        "and no host hands it: {host:?}"
    );
}

/// A text in a record literal is numbered by the lowering where it is
/// built, and the walk descends expressions through `reach::expr_children`;
/// both must reach the table's glyphs. (An `if` expression is no position
/// to test: the backend refuses to lower one into a text place, by name,
/// so no build numbers its arms.)
#[test]
fn a_records_text_is_a_hosts_glyph() {
    const EXPRS: &str = r#"game Rv241Exprs { target: dmg, edition: 1, sram: 8192 }
record R {
  label: text
}
var t: text = "" saved
scene S {
  clear(bg)
  let r: R = R(label: "X")
  t = r.label
  save(0)
  wait 1
}
start S
"#;
    let (table, host) = holds("rv241-exprs", EXPRS);
    assert!(table.contains(&'X'), "the literal is numbered: {table:?}");
    assert!(
        host.contains(&ldh_ir::ast::Glyph::Char('X')),
        "and every host hands it: {host:?}"
    );
}

/// A `spawn`'s argument is the one expression position a text may be
/// written in that the backend refuses by name, so no build numbers one
/// and the walk need not reach it: the refusal is the agreement, as it is
/// for any by-name refusal.
#[test]
fn a_spawn_arguments_text_is_refused_by_name() {
    const SPAWN: &str = r#"game Rv241Spawn { target: dmg, edition: 1, sram: 8192 }
actor P 8x8 {
  label: text = ""
}
var t: text = "" saved
scene S {
  clear(bg)
  spawn P(label: "Q")
  text t at (0, 0)
  save(0)
  wait 1
}
start S
"#;
    let parses = vec![ldh_syntax::check("rv241-spawn.ldh", SPAWN)];
    let checked = ldh_check::check(&parses);
    assert!(
        checked.runnable().is_some(),
        "the checker accepts the program: {:?}",
        checked
            .diagnostics
            .iter()
            .map(|d| d.message.clone())
            .collect::<Vec<_>>()
    );
    let e = ldh_lower::lower(&checked).expect_err("a text spawn argument lowers");
    assert!(
        format!("{e}").contains("does not lower a text spawn argument"),
        "the refusal names the text spawn argument: {e}"
    );
}

/// A protocol's field is the one `FieldDecl` list `save_glyphs` does not
/// walk (`Program::protocols`), and edition 1 writes no default there
/// (03-types ▸ Protocols: "no methods and no defaults"), so no protocol
/// default can be a glyph the walk misses: the declaration is D-SYNTAX at
/// the `=` rather than a default nothing numbers.
#[test]
fn a_protocols_field_takes_no_default() {
    const PROTO: &str = r#"game Rv241Proto { target: dmg, edition: 1, sram: 8192 }
protocol Labeled {
  label: text = "P"
}
actor P: Labeled 8x8 {
  label: text = "Q"
}
scene S {
  clear(bg)
  spawn P
  wait 1
}
start S
"#;
    let parsed = ldh_syntax::check("rv241-proto.ldh", PROTO);
    assert!(
        parsed
            .errors()
            .iter()
            .any(|d| d.code == ldh_diag::Code::Syntax),
        "a protocol's field default is D-SYNTAX: {:?}",
        parsed
            .errors()
            .iter()
            .map(|d| (d.code.name(), d.message.clone()))
            .collect::<Vec<_>>()
    );
}

/// The kind's and the scene's field defaults the commit added are numbers
/// in the table by the lowering's own `field_defaults.rs`; the drift test's
/// corpus is the check that the walk reaches them, and this is the control
/// that it has something to reach: a build where the defaults are numbered
/// and a walk that misses them differs.
#[test]
fn the_field_default_sites_are_numbered() {
    const DEFAULTS: &str = r#"game Rv241Defaults { target: dmg, edition: 1, sram: 8192 }
actor P 8x8 {
  label: text = "K"
}
var t: text = "" saved
scene S {
  tag: text = "S"
  clear(bg)
  text t at (0, 0)
  text tag at (0, 1)
  spawn P
  save(0)
  wait 1
}
start S
"#;
    let (table, host) = holds("rv241-defaults", DEFAULTS);
    for c in ['K', 'S'] {
        assert!(
            table.contains(&c),
            "the default {c:?} is numbered: {table:?}"
        );
        assert!(
            host.contains(&ldh_ir::ast::Glyph::Char(c)),
            "and every host hands it: {host:?}"
        );
    }
}
