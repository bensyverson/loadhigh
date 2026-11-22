//! Review rv234's probes of commit 62a70bd2: `sav::save_glyphs` is the list
//! `ldh run` and `ldh test` hand a restore, and the ROM's save table
//! (`sav::game_glyphs`) is the game font's numbered run. A glyph the table
//! numbers and the walk misses restores as the blank on the host while the
//! ROM draws it (05 ▸ Save/SRAM, Revision 1365), so the walk must reach
//! every declaration the lowering numbers a text from.

use ldh_ir::sav;

/// The lowered game font's glyphs — the save table's, in number order — and
/// the hosts' list, for `text` as `name.ldh`.
fn lists(name: &str, text: &str) -> (Vec<char>, Vec<char>) {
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

/// A kind's field default is a text the lowering numbers: it does not fold
/// (`text_statics::fold_text` knows only `static_texts`' places, which hold
/// no kind's fields), so `field_defaults` assigns it as code, and the
/// assignment numbers its literal. `save_glyphs` walks a record's and a
/// union's field defaults but no kind's.
#[test]
fn a_kind_field_defaults_glyphs_are_the_hosts() {
    const TEXT: &str = r#"game Rv234Kind { target: dmg, edition: 1, sram: 8192 }
actor P 8x8 {
  label: text = "Q"
}
var t: text = "A" saved
scene S {
  clear(bg)
  text t at (0, 0)
  spawn P
  save(0)
  wait 1
}
start S
"#;
    holds("rv234-kind", TEXT);
}

/// A scene's field default is a text the lowering numbers the same way,
/// and `save_glyphs` walks no scene's fields.
#[test]
fn a_scene_field_defaults_glyphs_are_the_hosts() {
    const TEXT: &str = r#"game Rv234Scene { target: dmg, edition: 1, sram: 8192 }
var t: text = "A" saved
scene S {
  label: text = "Q"
  clear(bg)
  text t at (0, 0)
  text label at (0, 1)
  save(0)
  wait 1
}
start S
"#;
    holds("rv234-scene", TEXT);
}

/// 05 Revision 1365 and patterns.md Errata 412 leave a saved **named** glyph
/// as a divergence: "the interpreter still restores it as the blank while
/// the ROM's table draws it". No ROM draws one: the checker accepts a
/// program with a named glyph in a text, and every lowering path that
/// reaches a text refuses it by name, so no build has a named glyph to
/// number, and the divergence the docs leave open cannot occur. This pins
/// the fact (green at the reviewed commit) so a doc correction can cite it.
#[test]
fn a_saved_named_glyph_builds_no_rom() {
    const NAMED: &str = r#"game Rv234Named { target: dmg, edition: 1, sram: 8192 }
var t: text = "\g{btn_a}" saved
scene S {
  clear(bg)
  text t at (0, 0)
  save(0)
  wait 1
}
start S
"#;
    let parses = vec![ldh_syntax::check("rv234-named.ldh", NAMED)];
    let checked = ldh_check::check(&parses);
    assert!(
        checked.runnable().is_some(),
        "the checker accepts a named glyph: {:?}",
        checked
            .diagnostics
            .iter()
            .map(|d| d.message.clone())
            .collect::<Vec<_>>()
    );
    let e = ldh_lower::lower(&checked).expect_err("a named glyph lowers");
    let said = format!("{e}");
    assert!(
        said.contains("named glyph"),
        "the refusal names the named glyph: {said}"
    );
}

/// The control for the two probes above: a record's field default is a
/// text the walk does reach, so the table's Q is a host's glyph.
#[test]
fn a_records_field_defaults_glyphs_are_the_hosts() {
    const TEXT: &str = r#"game Rv234Rec { target: dmg, edition: 1, sram: 8192 }
record R {
  label: text = "Q"
}
var t: text = "A" saved
scene S {
  var r: R = R()
  clear(bg)
  text t at (0, 0)
  text r.label at (0, 1)
  save(0)
  wait 1
}
start S
"#;
    holds("rv234-rec", TEXT);
}
