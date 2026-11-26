//! Leaf 2vvuni: `edits N` maps in the lowering. The log is placed with the
//! `var`s, outside every scene's memory (it outlives its scene), and the
//! forms the ROM's routines do not build are refused by name. The
//! oracle's edits_maps.rs runs the built ones.

use ldh_lower::LowerError;

use crate::support::lower_text;

const HEAD: &str = "game P { target: dmg, edition: 1 }\ntiles t (empty, coin)\n";

fn refused(text: &str, why: &str) {
    match lower_text("p", text) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(why), "{what}"),
        other => panic!("not refused for {why}: {other:?}"),
    }
}

fn map(name: &str, storage: &str) -> String {
    format!("map {name} cell 8 {storage} legend {{ '.': empty, 'o': coin }} \"\"\"\no.\n\"\"\"\n")
}

#[test]
fn an_edits_log_is_placed_with_the_vars() {
    let src = format!(
        "{HEAD}{}scene S {{\n  map lv\n  settile(lv, 0, 0, t.empty)\n  loop {{ yield }}\n}}\nstart S\n",
        map("lv", "edits 5")
    );
    let p = lower_text("p", &src).expect("lowers");
    let log = p.maps[0].edits.expect("a log");
    assert_eq!(log.capacity, 5);
    let word = p.memory.symbol("wEdits_lv").expect("the log's word");
    assert_eq!((word.address, word.bytes), (log.at, 16));
    assert!(
        log.at + 16 <= p.memory.union_start,
        "outside the scenes' union"
    );
    assert!(p.memory.symbol("wMapShown").is_some());
}

#[test]
fn a_map_with_no_log_keeps_none() {
    let src = format!(
        "{HEAD}{}scene S {{\n  map lv\n  loop {{ yield }}\n}}\nstart S\n",
        map("lv", "ram")
    );
    let p = lower_text("p", &src).expect("lowers");
    assert_eq!(p.maps[0].edits, None);
    assert!(p.memory.symbol("wMapShown").is_none());
}

/// The interpreter stops it (ldh-interp edits.rs ▸ CLEAR_NO_LOG).
#[test]
fn clear_edits_of_a_map_with_no_log_is_refused() {
    let src = format!(
        "{HEAD}{}{}scene S {{\n  map lv\n  clear_edits(rm)\n  loop {{ yield }}\n}}\nstart S\n",
        map("lv", "edits 2"),
        map("rm", "")
    );
    refused(&src, "no `edits N` log");
}

/// A handle beside a `ram` map the scene shows goes through the ROM's
/// routine that looks a map's storage up (ldh-gb map_settile.rs ▸
/// settile_table), `settile` and `clear_edits` both (leaf DDhKVq).
#[test]
fn a_handle_beside_a_ram_map_the_scene_shows_lowers() {
    for call in [
        "settile(pick(), 0, 0, t.empty)",
        "repaint(pick(), 0, 0)",
        "clear_edits(pick())",
    ] {
        let src = format!(
            "{HEAD}{}{}let MS: map[2] = [a, b]\nvar k: u8 = 0\nfn pick() -> map {{ return MS[k] }}\nscene S {{\n  map a\n  {call}\n  loop {{ yield }}\n}}\nstart S\n",
            map("a", "ram"),
            map("b", "edits 2")
        );
        lower_text("p", &src).unwrap_or_else(|e| panic!("{call}: {e:?}"));
    }
}

/// The ROM has no shadow for a `ram` map no scene shows, so a handle that
/// can name one is refused where it is written through.
#[test]
fn a_settile_through_a_handle_that_can_name_an_unshown_ram_map_is_refused() {
    for call in ["settile(pick(), 0, 0, t.empty)", "repaint(pick(), 0, 0)"] {
        let src = format!(
            "{HEAD}{}{}{}let MS: map[2] = [a, c]\nvar k: u8 = 0\nfn pick() -> map {{ return MS[k] }}\nscene S {{\n  map a\n  {call}\n  loop {{ yield }}\n}}\nstart S\n",
            map("a", "ram"),
            map("b", "edits 2"),
            map("c", "ram")
        );
        refused(&src, "can name `ram` map `c`, which no scene shows");
    }
}

/// A handle in a program with neither an `edits` map nor a shown `ram`
/// one has no storage to write.
#[test]
fn a_settile_through_a_handle_with_no_map_storage_is_refused() {
    let src = format!(
        "{HEAD}{}{}let MS: map[2] = [a, b]\nvar k: u8 = 0\nfn pick() -> map {{ return MS[k] }}\nscene S {{\n  map a\n  settile(pick(), 0, 0, t.empty)\n  loop {{ yield }}\n}}\nstart S\n",
        map("a", ""),
        map("b", "")
    );
    refused(&src, "a `settile` on a map not named");
}

#[test]
fn a_cell_16_edits_map_past_the_hardware_map_is_refused() {
    let wide = ".".repeat(20);
    let src = format!(
        "{HEAD}map lv cell 16 edits 2 legend {{ '.': empty }} \"\"\"\n{wide}\n\"\"\"\nscene S {{\n  map lv\n  loop {{ yield }}\n}}\nstart S\n"
    );
    refused(&src, "a `cell 16` `edits` map past the hardware map");
}

#[test]
fn a_cell_16_edits_map_within_the_hardware_map_lowers() {
    let src = format!(
        "{HEAD}map lv cell 16 edits 2 legend {{ '.': empty }} \"\"\"\n..\n\"\"\"\nscene S {{\n  map lv\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let parses = vec![ldh_syntax::check("p.ldh", &src)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).expect("lowers");
    assert_eq!(lir.maps[0].tiles, 2);
}

#[test]
fn a_log_past_255_cells_is_refused() {
    let src = format!(
        "{HEAD}{}scene S {{\n  map lv\n  loop {{ yield }}\n}}\nstart S\n",
        map("lv", "edits 256")
    );
    refused(&src, "past 255 cells");
}

/// A map the scene does not show still logs: no scene need show it.
#[test]
fn a_settile_on_an_edits_map_no_scene_shows_lowers() {
    let src = format!(
        "{HEAD}{}scene S {{\n  settile(lv, 1, 0, t.coin)\n  clear_edits(lv)\n  loop {{ yield }}\n}}\nstart S\n",
        map("lv", "edits 2")
    );
    lower_text("p", &src).expect("lowers");
}
