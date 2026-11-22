//! The hosts' save glyphs (05 ▸ Save/SRAM, Revision 1365): a host hands
//! `RunOptions::save_glyphs` from `ldh_ir::sav::save_glyphs`, a walk of the
//! typed AST, while the ROM's save table is the lowered game font's run
//! (ldh-gb saves.rs ▸ `game_glyphs`). A glyph the table numbers and the
//! walk misses is a record the ROM restores and `ldh run`, `ldh test` and
//! the oracle draw blank, so every program here pins the walk's list over
//! the table's, which only the lowering knows.

use ldh_ir::sav;

/// The lowered game font's glyphs — the save table's, in number order — and
/// the hosts' list, for `text` as `name.ldh`.
fn lists(name: &str, text: &str) -> (Vec<char>, Vec<char>) {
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
    let have: std::collections::HashSet<char> = host.into_iter().collect();
    let missing: Vec<char> = table
        .iter()
        .copied()
        .filter(|c| !have.contains(c))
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
        assert!(host.contains(&c), "and every host hands it, not {host:?}");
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
    assert!(host.contains(&'\u{10001}'), "and every host hands it");
    assert!(table.contains(&'0'), "a `u8` hole numbers the digits");
    for d in '0'..='9' {
        assert!(
            !table.contains(&d) || host.contains(&d),
            "the hole's digit {d:?} is numbered, so every host hands it"
        );
    }
    assert!(
        table.contains(&' '),
        "a `clear`'s space is numbered, so every host hands it"
    );
    assert!(host.contains(&' '), "and every host hands it");
}
