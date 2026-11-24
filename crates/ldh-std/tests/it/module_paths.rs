//! The module table: paths, names, files and the embedded sources.

use ldh_std::{Module, UNEMBEDDED};

#[test]
fn a_use_path_finds_its_module_and_no_other() {
    assert_eq!(
        Module::from_path("std.platformer"),
        Some(Module::Platformer)
    );
    assert_eq!(Module::from_path("std.sound"), Some(Module::Sound));
    assert_eq!(Module::from_path("std.sequencer"), Some(Module::Sequencer));
    assert_eq!(Module::from_path("std.grid"), Some(Module::Grid));
    assert_eq!(Module::from_path("std.racer"), Some(Module::Racer));
    assert_eq!(Module::from_path("std.bands"), Some(Module::Bands));
    assert_eq!(Module::from_path("std.hw.gb.reg"), Some(Module::Reg));
    assert_eq!(Module::Reg.name(), "reg");
    assert_eq!(Module::from_path("std.shmup"), Some(Module::Shmup));
    assert_eq!(Module::from_path("std.framing"), Some(Module::Framing));
    assert_eq!(Module::from_path("std.draw"), Some(Module::Draw));
    assert_eq!(Module::Draw.name(), "draw");
    assert_eq!(Module::from_path("std.wipes"), Some(Module::Wipes));
    assert_eq!(Module::Wipes.name(), "wipes");
    assert_eq!(Module::from_path("std.bigsprite"), Some(Module::Bigsprite));
    assert_eq!(Module::Bigsprite.name(), "bigsprite");
    assert_eq!(Module::from_path("std.battle"), None);
    assert_eq!(Module::from_path("std.topdown"), None);
    assert_eq!(Module::from_path("platformer"), None);
    assert_eq!(Module::from_path("grid"), None);
    assert_eq!(Module::from_path("sound"), None);
}

#[test]
fn a_path_05_names_but_this_crate_does_not_embed_is_listed_and_no_module() {
    assert!(UNEMBEDDED.contains(&"std.topdown"));
    assert!(UNEMBEDDED.contains(&"std.ui"));
    // Retired by the kernel audit (B1 (b)): the RPG's own code is the reference.
    assert!(!UNEMBEDDED.contains(&"std.battle"));
    for path in UNEMBEDDED {
        assert_eq!(Module::from_path(path), None, "{path}");
    }
}

#[test]
fn an_embedded_module_is_not_also_listed_unembedded() {
    for m in Module::ALL {
        assert!(!UNEMBEDDED.contains(&m.path()), "{}", m.path());
    }
}

#[test]
fn the_grid_source_declares_its_protocols_and_cell() {
    let src = Module::Grid.source();
    assert!(src.starts_with("// std.grid, edition 1."));
    for item in [
        "protocol Gridded {",
        "protocol Pushable {",
        "protocol Blocking {",
        "record Cell {",
        "proc push(",
        "proc place(",
        "proc face(",
        "task slide(",
        "fn at(",
    ] {
        assert!(src.contains(item), "no `{item}`");
    }
}

#[test]
fn the_racer_source_declares_its_tables_records_and_steps() {
    let src = Module::Racer.source();
    for item in [
        "let SWAY: i8[1296]",
        "let ROLL: u8[5256]",
        "record Segment {",
        "record Tune {",
        "record View {",
        "protocol Rival {",
        "proc drive(",
        "proc travel(",
        "proc show(cars: pool Rival",
        "fn place(",
        "fn row_at(",
    ] {
        assert!(src.contains(item), "no `{item}`");
    }
    // std.bands' entries are a module of their own (05-kernel-racer ▸ The
    // kernel, after the racer's blocks), not racer's.
    assert!(!src.contains("fn wave_at("));
}

#[test]
fn the_shmup_source_declares_its_protocol_records_and_patterns() {
    let src = Module::Shmup.source();
    assert!(src.starts_with("// std.shmup."));
    for item in [
        "protocol Projectile { vel: vel2 }",
        "record Gun {",
        "record ShieldSpec {",
        "record Shield {",
        "record Rank {",
        "proc advance(into: pool Projectile)",
        "fn offscreen(",
        "proc aimed(",
        "proc fan(",
        "task stream(into: pool Actor,",
        "proc auto(",
        "fn nearest(of: pool Actor,",
        "proc absorb(",
        "fn heading(",
    ] {
        assert!(src.contains(item), "no `{item}`");
    }
}

#[test]
fn every_module_names_itself_by_its_path_and_file() {
    for m in Module::ALL {
        let last = m.path().rsplit('.').next().unwrap();
        assert_eq!(m.name(), last);
        assert_eq!(m.file(), format!("std/{last}.ldh"));
    }
}

#[test]
fn the_platformer_source_is_05s_bodies() {
    let src = Module::Platformer.source();
    assert!(src.starts_with("// std.platformer, edition 1."));
    for item in [
        "record Body {",
        "record State {",
        "record TileCell {",
        "record Hit {",
        "proc control(",
        "proc step(",
        "fn solid_at(",
        "fn span_cells(",
    ] {
        assert!(src.contains(item), "no `{item}`");
    }
}
