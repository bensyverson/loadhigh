//! Leaf yQCnCW (1): table data on the ROM (03 ▸ Tables; patterns.md
//! Errata 240). A table's rows are a constant array of its row record in
//! ROM; a cell read at a constant row folds, at a computed one it is read
//! through the value cursor, which `TableAddr` points at the table. Names
//! carry the `tbl66-` prefix: must_agree's work folder is shared by name.

use crate::rv114_probes::{must_agree, ticks};
use crate::text_cells::cell_differences;

/// Every reach of a table's cells: a subscript by a computed index and by
/// a row value, a row's field (`r.hp`, `foes.GHOST.hp`), a field no column
/// names (its default), a whole row copied into a record, a row standing
/// for its record, a row through a `fn`'s parameter, and a `v2` cell.
const READS: &str = r#"game TblReads { target: dmg, edition: 1 }
enum Elem { fire, ice }
record Foe { hp: u8, atk: i8, el: Elem, speed: u16 = 300, at: v2 = (1, 2) }
table foes: Foe (hp, atk, el, at) {
  SLIME: 12 -5 .fire (3, -4)
  BAT: 3 2 .ice (8, 9)
  GHOST: 7 1 Elem.fire (0, 1)
}
var i: u8 = 0
var hp: u8 = 0
var atk: i8 = 0
var el: Elem = .fire
var sp: u16 = 0
var ax: px = 0.0
var r: foes.Row = foes.BAT
var rhp: u8 = 0
var named: u8 = 0
var via: i8 = 0
var whole: Foe = Foe(hp: 0, atk: 0, el: .fire)
var stood: Foe = Foe(hp: 0, atk: 0, el: .fire)
fn atk_of(k: foes.Row) -> i8 {
  return foes[k].atk
}
scene S {
  every frame {
    hp = foes[i].hp
    atk = foes[i].atk
    el = foes[i].el
    sp = foes[i].speed + foes[r].speed
    ax = foes[i].at.x + foes[r].at.y
    rhp = r.hp
    named = foes.GHOST.hp + foes[1].hp
    via = atk_of(r)
    whole = foes[i]
    stood = r
    i = (i + 1) % 3
    r = foes.SLIME
    if i == 2 { r = foes.GHOST }
  }
}
start S
"#;

#[test]
fn table_cells_read_on_the_rom_agree() {
    must_agree("tbl66-reads", READS, &ticks(8));
}

/// A table of texts (std.sequencer's `keys`, the music app's stop at
/// music.ldh:475): a text cell shown in a template's hole, at a computed
/// row, and stored into a `text` var.
const TEXTS: &str = r#"game TblTexts { target: dmg, edition: 1 }
record Name { name: text }
table keys: Name (name) {
  "C"
  "C#"
  "D"
}
var k: u8 = 0
var kept: text
scene S {
  kept = keys[2].name
  text kept at (1, 1)
  text "THE KEYS OF A SONG, READ FROM A TABLE" at (0, 8)
  every frame {
    text "KEY {keys[k].name}  " at (2, 4)
    k = (k + 1) % 3
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_table_of_texts_shows_on_the_rom_as_on_the_interpreter() {
    must_agree("tbl66-texts", TEXTS, &ticks(6));
    for n in [2, 3, 4, 5] {
        if let Some(d) = cell_differences("tbl66-textcells", TEXTS, n) {
            assert!(d.is_empty(), "after {n} ticks:\n{}", d.join("\n"));
        }
    }
}

/// A banked game reads a table through the cursor as a ROM0 one does: the
/// table a cursor reads is kept in ROM0, which any bank sees.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_banked_game_reads_a_table_through_the_cursor() {
    banked_agrees("tbl66-banked", READS, 8);
}

/// `source` built through `ldh build`'s banked pipeline agrees with the
/// interpreter for `ticks` ticks.
pub(crate) fn banked_agrees(name: &str, source: &str, ticks: u32) {
    let Some(bin) = crate::support::gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let lir = crate::banks_rom::lowered(name, source, true);
    let work = crate::support::workdir("tbl66", name);
    let Some((rom, _plan)) = crate::banks_rom::build_banked(&bin, &work, name, &lir) else {
        return;
    };
    crate::banks_rom::agrees(&bin, &work, name, source, &lir, &rom, ticks);
}
