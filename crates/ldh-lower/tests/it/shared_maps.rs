//! Leaf maiLfa: a `ram` map several scenes show has one shadow, placed
//! with the `var`s outside every scene's memory (06 ▸ Memory layout,
//! review F14), which every showing scene's start loads again (04 §7 ▸ A
//! scene resets itself at every start). The oracle's shared_ram_maps.rs
//! runs them.

use ldh_ir::ScopedScenes;
use ldh_ir::lir::Program;

use crate::support::lower_text;

const HEAD: &str = "game P { target: dmg, edition: 1 }
tiles t (empty, coin)
map lv cell 8 ram legend { '.': empty, 'o': coin } \"\"\"
o.o
\"\"\"
map solo cell 8 ram legend { '.': empty, 'o': coin } \"\"\"
oo
\"\"\"
";

fn shared() -> Program {
    let src = format!(
        "{HEAD}var n: u8 = 0
scene Title {{
  map lv
  settile(lv, 0, 0, t.empty)
  every frame {{ n += 1 }}
  goto Play
}}
scene Play {{
  map lv
  settile(lv, 1, 0, t.coin)
  wait 3
  goto Alone
}}
scene Alone {{
  map solo
  settile(solo, 1, 0, t.empty)
  wait 3
  goto Title
}}
start Title
"
    );
    lower_text("p", &src).expect("lowers")
}

#[test]
fn a_shared_ram_maps_shadow_is_one_symbol_with_the_vars() {
    let p = shared();
    let word = p.memory.symbol("wMapShadow_lv").expect("the shadow");
    assert_eq!(word.bytes, 3);
    assert_eq!(p.maps[0].shadow, Some(word.address));
    assert!(
        word.address + word.bytes <= p.memory.union_start,
        "outside the scenes' union"
    );
    let shadows: Vec<&str> = p
        .memory
        .symbols
        .iter()
        .filter(|s| s.name.starts_with("wMapShadow"))
        .map(|s| s.name.as_str())
        .collect();
    // `solo`, one scene's, stays in its scene's arm of the union.
    assert_eq!(shadows, ["wMapShadow_lv", "wMapShadow_2"]);
    let solo = p.maps[1].shadow.expect("a shadow");
    assert!(solo >= p.memory.union_start, "in the union");
}

/// A shared shadow is read in every scene that shows the map, and no
/// other: out of them the ROM keeps what the last one wrote, the
/// interpreter the map's data.
#[test]
fn a_shared_ram_maps_cells_are_traced_in_every_scene_showing_it() {
    let layout = ldh_lower::layout_map(&shared());
    let scoped = layout
        .items
        .iter()
        .find_map(|i| match i {
            ldh_ir::LayoutItem::Scoped(s) => s.get("maps.lv."),
            _ => None,
        })
        .expect("scoped");
    assert_eq!(
        *scoped,
        ScopedScenes::Many(vec!["Title".into(), "Play".into()])
    );
    let p = shared();
    for (scene, here) in [(0, true), (1, true), (2, false)] {
        assert_eq!(
            ldh_lower::path_in_scene(&p, "maps.lv.r0c0", scene),
            here,
            "scene {scene}"
        );
    }
}

/// A scene that does not show it is still refused a read: the ROM's
/// shadow holds the last showing scene's cells there, the interpreter
/// reads the map's data.
#[test]
fn a_read_of_a_shared_ram_map_from_a_scene_not_showing_it_is_refused() {
    let src = format!(
        "{HEAD}var n: u8 = 0
scene Title {{
  map lv
  goto Play
}}
scene Play {{
  map lv
  goto Away
}}
scene Away {{
  if tile_at(lv, 0, 0) == t.coin {{ n += 1 }}
  loop {{ yield }}
}}
start Title
"
    );
    let e = lower_text("p", &src).expect_err("refused").to_string();
    assert!(e.contains("`ram` map `lv`"), "{e}");
    assert!(e.contains("scene `Away`"), "{e}");
    assert!(!e.contains("showing scene's memory"), "{e}");
}

/// A map chosen at a scene's start that another scene also names is not
/// built yet, shared or not.
#[test]
fn a_shared_ram_map_another_scene_chooses_is_refused() {
    let src = format!(
        "{HEAD}let LEVELS: map[2] = [lv, solo]
var n: u8 = 0
scene Title {{
  map lv
  goto Play
}}
scene Play {{
  map lv
  goto Pick
}}
scene Pick {{
  map LEVELS[n]
  loop {{ yield }}
}}
start Title
"
    );
    let e = lower_text("p", &src).expect_err("refused").to_string();
    assert!(e.contains("one scene names and another chooses"), "{e}");
}

/// A shared shadow too wide for either half of WRAM is refused, as a
/// scene's own is.
#[test]
fn a_shared_ram_maps_shadow_past_wram_is_refused() {
    let row = ".".repeat(200);
    let rows = vec![row; 30].join("\n");
    let src = format!(
        "game P {{ target: dmg, edition: 1 }}\ntiles t (empty, coin)\nmap big cell 8 ram legend {{ '.': empty }} \"\"\"\n{rows}\n\"\"\"\nscene A {{\n  map big\n  goto B\n}}\nscene B {{\n  map big\n  goto A\n}}\nstart A\n"
    );
    let e = lower_text("p", &src).expect_err("refused").to_string();
    assert!(e.contains("WRAM"), "{e}");
}

/// A computed `var` start reads a map before any scene has started, so a
/// `ram` map it can read has its shadow with the `var`s, which power-on
/// loads (ldh-gb); one it cannot stays in its scene's arm.
#[test]
fn a_ram_map_a_power_on_start_reads_has_its_shadow_with_the_vars() {
    let outside = |read: &str| {
        let src = format!(
            "{HEAD}fn peek(m: map) -> t.Tile {{
  return tile_at(m, 0, 0)
}}
var k: t.Tile = {read}
scene Title {{
  map lv
  goto Alone
}}
scene Alone {{
  map solo
  loop {{ yield }}
}}
start Title
"
        );
        let p = lower_text("p", &src).expect("lowers");
        [0, 1].map(|h| p.maps[h].shadow.expect("a shadow") < p.memory.union_start)
    };
    assert_eq!(outside("tile_at(solo, 0, 0)"), [false, true]);
    assert_eq!(
        outside("peek(lv)"),
        [true, true],
        "a handle can name either"
    );
    assert_eq!(outside("t.coin"), [false, false]);
}
