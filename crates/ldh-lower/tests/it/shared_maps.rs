//! Leaf maiLfa: a `ram` map several scenes show has one shadow, placed
//! with the `var`s outside every scene's memory (06 ▸ Memory layout,
//! review F14), which every showing scene's start loads again (04 §7 ▸ A
//! scene resets itself at every start). The oracle's shared_ram_maps.rs
//! runs them. Leaves cPfWXB and p6hTlR: a map named and chosen, and what a
//! power-on start can read.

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

/// A choosing scene, `Pick`, beside `LEVELS` and `body`.
fn choosing(levels: &str, body: &str) -> String {
    format!(
        "{HEAD}map rom cell 8 legend {{ '.': empty, 'o': coin }} \"\"\"
oo
\"\"\"
let LEVELS: map[2] = {levels}
var n: u8 = 0
var k: t.Tile = t.empty
scene Title {{
  map lv
  goto Play
}}
scene Play {{
  map solo
  goto Pick
}}
scene Pick {{
  map LEVELS[n]
{body}
  loop {{ yield }}
}}
start Title
"
    )
}

/// A map one scene names and another chooses has its shadow with the
/// `var`s, though one scene names it; one only chosen has none.
#[test]
fn a_ram_map_named_and_chosen_has_its_shadow_with_the_vars() {
    let p = lower_text("p", &choosing("[lv, rom]", "")).expect("lowers");
    let of = |name: &str| {
        p.maps
            .iter()
            .find(|m| m.name == name)
            .expect("a map")
            .shadow
    };
    let shadow = of("lv").expect("a shadow");
    assert!(shadow < p.memory.union_start, "outside the scenes' union");
    assert!(p.memory.symbol("wMapShadow_lv").is_some());
    assert!(
        of("solo").expect("a shadow") >= p.memory.union_start,
        "`solo`, which nothing chooses, stays in its scene's arm"
    );
    assert_eq!(of("rom"), None);
}

/// A choosing scene loads every option, but the interpreter's record lists
/// only the one it chose, so a shadow is compared in the naming scenes.
#[test]
fn a_chosen_ram_maps_cells_are_compared_in_the_scenes_naming_it() {
    let p = lower_text("p", &choosing("[lv, solo]", "")).expect("lowers");
    let layout = ldh_lower::layout_map(&p);
    let scoped = |key: &str| {
        let found = layout.items.iter().find_map(|i| match i {
            ldh_ir::LayoutItem::Scoped(s) => s.get(key),
            _ => None,
        });
        found.expect("scoped").clone()
    };
    assert_eq!(scoped("maps.lv."), ScopedScenes::One("Title".into()));
    assert_eq!(scoped("maps.solo."), ScopedScenes::One("Play".into()));
    let pick = p
        .scenes
        .iter()
        .position(|s| s.name == "Pick")
        .expect("Pick");
    assert!(
        ldh_lower::path_in_scene(&p, "maps.lv.r0c0", pick),
        "loaded there, so a test may read it"
    );
}

/// A choosing scene reads any of its options, and writes the one it chose.
#[test]
fn a_choosing_scene_reads_its_options_and_writes_its_map() {
    let body = "  k = tile_at(lv, 0, 0)
  k = tile_at(solo, 1, 0)
  k = tile_at(map, 0, 0)
  settile(map, 0, 0, t.coin)
  repaint(Pick.map, 1, 0)";
    lower_text("p", &choosing("[lv, solo]", body)).expect("lowers");
    let body = "  poke(map)";
    let src = choosing("[lv, solo]", body).replace(
        "var n: u8 = 0",
        "var n: u8 = 0
proc poke(m: map) {
  var x: i16 = 0
  repeat 1 {
    settile(m, x, 0, t.coin)
    x += 1
  }
}",
    );
    lower_text("p", &src).expect("lowers");
}

/// A write that may name an option the scene did not choose would reach
/// the screen on the ROM, so it is refused: by name, or through a handle
/// not known to be the scene's `map`.
#[test]
fn a_choosing_scenes_write_of_another_option_is_refused() {
    for body in [
        "  settile(lv, 0, 0, t.coin)",
        "  settile(LEVELS[1], 0, 0, t.coin)",
    ] {
        let e = lower_text("p", &choosing("[lv, solo]", body))
            .expect_err("refused")
            .to_string();
        assert!(e.contains("a `settile` of `ram` map `lv`"), "{body}: {e}");
        assert!(e.contains("scene `Pick`"), "{body}: {e}");
    }
}

/// A map the choosing scene cannot choose is no more readable there than
/// from any scene not showing it.
#[test]
fn a_choosing_scenes_read_of_a_map_it_cannot_choose_is_refused() {
    let e = lower_text("p", &choosing("[lv, rom]", "  k = tile_at(solo, 0, 0)"))
        .expect_err("refused")
        .to_string();
    assert!(e.contains("a `tile_at` of `ram` map `solo`"), "{e}");
}

/// An option no scene names has no shadow, so a write through `map`, which
/// may be it, is refused as before.
#[test]
fn a_write_through_a_choice_holding_an_unnamed_ram_map_is_refused() {
    let src = choosing("[lv, other]", "  settile(map, 0, 0, t.coin)").replace(
        "let LEVELS",
        "map other cell 8 ram legend { '.': empty } \"\"\"
..
\"\"\"
let LEVELS",
    );
    let e = lower_text("p", &src).expect_err("refused").to_string();
    assert!(e.contains("`ram` map `other`"), "{e}");
    assert!(e.contains("no scene names"), "{e}");
}

/// A map parameter passed the scene's `map` keeps that fact, so a write
/// through it is allowed; one a caller passes another map is not.
#[test]
fn a_maps_parameter_written_in_a_choosing_scene_must_be_passed_its_map() {
    let with = |body: &str| {
        choosing("[lv, solo]", body).replace(
            "var n: u8 = 0",
            "var n: u8 = 0
proc poke(m: map) {
  var x: i16 = 0
  repeat 1 {
    settile(m, x, 0, t.coin)
    x += 1
  }
}
proc through(m: map) {
  poke(m)
}",
        )
    };
    lower_text("p", &with("  through(map)")).expect("lowers");
    let e = lower_text("p", &with("  through(map)\n  through(solo)"))
        .expect_err("refused")
        .to_string();
    assert!(e.contains("a `settile` of `ram` map `solo`"), "{e}");
    assert!(e.contains("writes only through its `map`"), "{e}");
}

/// A naming scene's `map` is the map it names, so a second `ram` map of
/// its tileset does not stop a read or write through it.
#[test]
fn a_naming_scenes_map_value_reads_and_writes_beside_other_ram_maps() {
    let src = format!(
        "{HEAD}var k: t.Tile = t.empty
scene Title {{
  map lv
  k = tile_at(map, 0, 0)
  settile(map, 1, 0, t.coin)
  goto Play
}}
scene Play {{
  map solo
  k = tile_at(map, 0, 0)
  loop {{ yield }}
}}
start Title
"
    );
    lower_text("p", &src).expect("lowers");
}

/// Maps a start cannot read stay in their scenes' arms, which overlay one
/// another, so several large ones still fit WRAM.
#[test]
fn large_ram_maps_a_start_does_not_read_keep_their_scenes_arms() {
    let row = ".".repeat(100);
    let rows = vec![row; 20].join("\n");
    let mut src = String::from("game P { target: dmg, edition: 1 }\ntiles t (empty, coin)\n");
    for i in 0..5 {
        src += &format!("map m{i} cell 8 ram legend {{ '.': empty }} \"\"\"\n{rows}\n\"\"\"\n");
        src += &format!("scene S{i} {{\n  map m{i}\n  loop {{ yield }}\n}}\n");
    }
    src += "fn peek(m: map) -> t.Tile {\n  return tile_at(m, 0, 0)\n}\nvar k: t.Tile = peek(m0)\nstart S0\n";
    let p = lower_text("p", &src).expect("lowers");
    let outside = (p.maps.iter())
        .filter(|m| m.shadow.expect("a shadow") < p.memory.union_start)
        .count();
    assert_eq!(outside, 1);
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
    assert_eq!(outside("peek(lv)"), [true, false], "the map passed");
    assert_eq!(outside("t.coin"), [false, false]);
}

/// Which of `lv` and `solo` a power-on start `read` (beside `fns`) can
/// read, by whether each shadow is outside the scenes' union.
fn read_at_power_on(fns: &str, read: &str) -> [bool; 2] {
    let src = format!(
        "{HEAD}fn peek(m: map) -> t.Tile {{
  return tile_at(m, 0, 0)
}}
{fns}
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
}

/// A `map` parameter is followed to what its callers pass: through a
/// chain, from each call site, and from a default left out.
#[test]
fn a_power_on_reads_map_parameter_is_what_its_callers_pass() {
    let via = "fn via(a: u8, m: map) -> t.Tile {
  if a > 0 { return peek(m) }
  return t.empty
}";
    assert_eq!(read_at_power_on(via, "via(1, solo)"), [false, true]);
    let both = "fn both(m: map, n: map) -> t.Tile {
  if peek(m) == t.coin { return peek(n) }
  return peek(m)
}";
    assert_eq!(read_at_power_on(both, "both(lv, lv)"), [true, false]);
    assert_eq!(read_at_power_on(both, "both(solo, lv)"), [true, true]);
    let twice = "fn twice() -> t.Tile {
  if peek(lv) == t.coin { return t.coin }
  return peek(solo)
}";
    assert_eq!(read_at_power_on(twice, "twice()"), [true, true]);
    let left_out = "fn other(m: map = solo) -> t.Tile {
  return peek(m)
}";
    assert_eq!(read_at_power_on(left_out, "other()"), [false, true]);
    // A callee no start reaches passes nothing.
    let unread = "fn unread() -> t.Tile {
  return peek(solo)
}";
    assert_eq!(read_at_power_on(unread, "peek(lv)"), [true, false]);
}

/// A map value the lowering does not follow (a local, an array's element,
/// a `let`, a computed one) can be any of its tileset, through a
/// parameter too.
#[test]
fn a_power_on_reads_other_map_value_can_be_any_of_its_tileset() {
    let local = "fn local() -> t.Tile {
  let m = lv
  return peek(m)
}";
    assert_eq!(read_at_power_on(local, "local()"), [true, true]);
    let array = "let MAPS: map[2] = [lv, solo]";
    assert_eq!(read_at_power_on(array, "peek(MAPS[0])"), [true, true]);
    let named = "let ONE = lv";
    assert_eq!(read_at_power_on(named, "peek(ONE)"), [true, true]);
    let either = "fn either(a: u8) -> t.Tile {
  return peek(if a > 0 { lv } else { solo })
}";
    assert_eq!(read_at_power_on(either, "either(1)"), [true, true]);
}
