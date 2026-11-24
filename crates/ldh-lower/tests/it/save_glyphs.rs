//! The hosts' save glyphs (05 ▸ Save/SRAM, Revision 1365): a host hands
//! `RunOptions::save_glyphs` from `ldh_ir::sav::save_glyphs`, a walk of the
//! typed AST, while the ROM's save table is the lowered game font's run
//! (ldh-gb saves.rs ▸ `game_glyphs`). A glyph the table numbers and the
//! walk misses is a record the ROM restores and `ldh run`, `ldh test` and
//! the oracle draw blank, so every program here pins the walk's list over
//! the table's, which only the lowering knows.

use ldh_ir::ast::Glyph;
use ldh_ir::sav;

/// The lowered game font's glyphs — the save table's, in number order — and
/// the hosts' list — every glyph the program's texts show, a named glyph
/// included, which has no character — for `text` as `name.ldh`.
fn lists(name: &str, text: &str) -> (Vec<char>, Vec<Glyph>) {
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), text)];
    let checked = ldh_check::check(&parses);
    assert!(
        checked.runnable().is_some(),
        "{name} does not check: {:?}",
        checked
            .diagnostics
            .iter()
            .map(|d| d.message.clone())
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
fn holds(name: &str, text: &str) {
    let (table, host) = lists(name, text);
    let missing: Vec<char> = table
        .into_iter()
        .filter(|c| !host.contains(&Glyph::Char(*c)))
        .collect();
    assert!(
        missing.is_empty(),
        "{name}: the save table numbers {missing:?}, which no host hands"
    );
}

#[test]
fn the_save_tables_glyphs_are_every_hosts() {
    for name in crate::support::ORDER {
        holds(name, &crate::support::source(name));
    }
    for game in ["pong", "platformer", "sokoban", "scroller"] {
        let path = crate::support::repo().join(format!("examples/{game}/{game}.ldh"));
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        holds(game, &text);
    }
}

/// A kind's and a scene's field default are texts the lowering numbers and
/// does not fold (`field_defaults.rs`), so the table holds their glyphs and
/// every host must hand them (review rv234 F1). The kind must be spawned
/// for its defaults to be lowered at all.
#[test]
fn a_field_defaults_glyphs_are_hosts_glyphs() {
    const DEFAULTS: &str = r#"game SaveDefaults { target: dmg, edition: 1, sram: 8192 }
actor P 8x8 {
  label: text = "K"
}
var t: text = "A" saved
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
    holds("save-defaults", DEFAULTS);
    let (table, host) = lists("save-defaults", DEFAULTS);
    for c in ['K', 'S'] {
        assert!(
            table.contains(&c),
            "the table numbers the field default's {c:?}: {table:?}"
        );
        assert!(
            host.contains(&Glyph::Char(c)),
            "and every host hands it, not {host:?}"
        );
    }
}

/// The glyphs no literal spells: a `u8` hole's digits, a `clear`'s space,
/// and a saved astral glyph, whose code is a Private Use one. The walk must
/// find every one the lowering numbers.
#[test]
fn a_holes_glyphs_and_an_astral_one_are_hosts_glyphs() {
    const HOLES: &str = r#"game SaveGlyphs { target: dmg, edition: 1, sram: 8192 }
var n: u8 = 3
var t: text = "Hi \u{10001}" saved
var counted: text = "n = {n}" saved
scene S {
  clear(bg)
  text t at (0, 0)
  text counted at (0, 1)
  save(0)
  wait 1
}
start S
"#;
    holds("save-glyphs", HOLES);
    let (table, host) = lists("save-glyphs", HOLES);
    assert!(table.contains(&'\u{10001}'), "the astral glyph is numbered");
    assert!(
        host.contains(&Glyph::Char('\u{10001}')),
        "and every host hands it"
    );
    assert!(table.contains(&'0'), "a `u8` hole numbers the digits");
    for d in '0'..='9' {
        assert!(
            !table.contains(&d) || host.contains(&Glyph::Char(d)),
            "the hole's digit {d:?} is numbered, so every host hands it"
        );
    }
    assert!(
        table.contains(&' '),
        "a `clear`'s space is numbered, so every host hands it"
    );
    assert!(host.contains(&Glyph::Char(' ')), "and every host hands it");
}

/// A named glyph (`\g{…}`) has no character, so the walk is the only list
/// that can hold it: a saved text writes its Private Use code
/// ([`sav::glyph_code`]) and a restore needs the glyph the code spells.
/// No build numbers one — every text path's lowering refuses it by name
/// (`rv234_probes.rs`) — so no table holds it; the interpreter still saves
/// and restores such a text, which is what the list is for (leaf gkIazN).
#[test]
fn a_named_glyph_is_a_hosts_glyph() {
    const NAMED: &str = r#"game SaveNamed { target: dmg, edition: 1, sram: 8192 }
var t: text = "\g{btn_a}" saved
scene S {
  clear(bg)
  text t at (0, 0)
  save(0)
  wait 1
}
start S
"#;
    let parses = vec![ldh_syntax::check("save-named.ldh", NAMED)];
    let checked = ldh_check::check(&parses);
    assert!(
        checked.runnable().is_some(),
        "save-named does not check: {:?}",
        checked
            .diagnostics
            .iter()
            .map(|d| d.message.clone())
            .collect::<Vec<_>>()
    );
    let host = sav::save_glyphs(&checked.typed);
    assert!(
        host.contains(&Glyph::Named("btn_a".to_owned())),
        "the walk misses the named glyph: {host:?}"
    );
}

/// A `menu` draws its cursor `▶` and blank cells beside the items, and the
/// lowering numbers both though no text value shows them (review rv241
/// F1), so the table holds them and every host must hand them.
#[test]
fn a_menus_cursor_glyphs_are_hosts_glyphs() {
    const MENU: &str = r#"game SaveMenu { target: dmg, edition: 1, sram: 8192 }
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
    holds("save-menu", MENU);
    let (table, host) = lists("save-menu", MENU);
    assert!(
        table.contains(&'\u{25b6}'),
        "the menu's cursor is numbered: {table:?}"
    );
    assert!(
        host.contains(&Glyph::Char('\u{25b6}')),
        "and every host hands it: {host:?}"
    );
}

/// A `say` draws its more arrow `▼` on the box's last row, and the lowering
/// numbers it though no text value shows it, so the table holds it and
/// every host must hand it, as for a menu's cursor (review rv241 F1).
#[test]
fn a_says_more_glyph_is_a_hosts_glyph() {
    const SAY: &str = r#"game SaveSay { target: dmg, edition: 1, sram: 8192 }
var t: text = "" saved
scene S {
  messages rows 2 at row 16
  await say "Hello"
  save(0)
  wait 1
}
start S
"#;
    holds("save-say", SAY);
    let (table, host) = lists("save-say", SAY);
    assert!(
        table.contains(&'\u{25bc}'),
        "the say's more arrow is numbered: {table:?}"
    );
    assert!(
        host.contains(&Glyph::Char('\u{25bc}')),
        "and every host hands it: {host:?}"
    );
}

/// A `test` block's `set` stores a text the host saves and restores, though
/// no scene code shows it: the table has no glyph for it, so the walk is
/// the only list that can hold one (leaf esb4Vs).
#[test]
fn a_test_blocks_text_is_a_hosts_glyph() {
    const TEST: &str = r#"game SaveTestText { target: dmg, edition: 1, sram: 8192 }
var t: text = "" saved
scene S {
  clear(bg)
  text t at (0, 0)
  wait 1
}
start S
test stores "a text only the test stores" in S {
  set t = "Hi"
  save(0)
  set t = ""
  restore(0)
}
"#;
    let (table, host) = lists("save-test-text", TEST);
    for c in ['H', 'i'] {
        assert!(
            !table.contains(&c),
            "no scene code shows {c:?}, so the table numbers no glyph for it: {table:?}"
        );
        assert!(
            host.contains(&Glyph::Char(c)),
            "but the test's `set` stores it, so every host hands {c:?}: {host:?}"
        );
    }
}

/// Every name kind and number shape a hole shows: the table numbers the
/// letters of a `dir`'s and a row's names, a `bool`'s and an enum's, and
/// the signs a signed or formatted number shows, and every host hands
/// each (review rv243 F1; the one classification is
/// `ldh_ir::lir::hole_shape`).
#[test]
fn every_hole_shapes_glyphs_are_hosts_glyphs() {
    const SHAPES: &str = r#"game SaveShapes { target: dmg, edition: 1, sram: 8192 }
enum Mood { calm, wild }
record G { hp: u8 }
table cs: G (hp) {
  SLIME: 3
  BAT: 4
}
var m: Mood = .wild
var d: Dir = .left
var r: cs.Row = .BAT
var b: bool = true
var s: i8 = -3
var w: u16 = 7
var t: text = "{m}{d}{r}{b}{s}{w:4}" saved
scene S {
  clear(bg)
  text t at (0, 0)
  save(0)
  wait 1
}
start S
"#;
    holds("save-shapes", SHAPES);
    let (table, _) = lists("save-shapes", SHAPES);
    for c in ['w', 'l', 'f', 't', 'S', 'B', 'T', 'u', '-', '.', '+'] {
        assert!(table.contains(&c), "{c:?} is numbered: {table:?}");
    }
}
