//! Leaf hvUY9C: `camera` on the ROM (04 §7 ▸ Camera; 06 ▸ Interrupts
//! step 2): a `v2` of `px` in work RAM, read and written like any global,
//! held to the shown map after each write (to the hardware background
//! map less the screen in a scene with no map), back at (0, 0) at every
//! scene start, published with the frame as SCX and SCY, and taken off
//! each sprite's position in phase 6. Built through gbcli and compared
//! with the interpreter, which traces `camera.x` and `camera.y`; a
//! program that never names `camera` emits none of it.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

fn emitted(source: &str) -> String {
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("cam.ldh", source)]));
    let checked = ldh_check::check(parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    ldh_gb::emit(&lir).expect("emits")
}

fn lowered(source: &str) -> ldh_ir::lir::Program {
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("cam.ldh", source)]));
    let checked = ldh_check::check(parses);
    ldh_lower::lower(&checked).expect("lowers")
}

/// A map one screen in size: the camera is held at (0, 0) on both axes.
const ONE_SCREEN: &str = r#"game Cam { target: dmg, edition: 1 }
tiles t (empty, wall)
map room cell 8 legend { '.': empty, '#': wall } """
####################
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
####################
"""
var seen: px = 0
scene Room {
  map room
  loop {
    camera.x += 3
    camera.y -= 1
    seen = camera.x
    yield
  }
}
start Room
"#;

#[test]
fn a_camera_over_a_one_screen_map_agrees_with_the_interpreter() {
    must_agree("cam-one-screen", ONE_SCREEN, &ticks(20));
}

/// A map wider and taller than the screen but within the hardware map
/// (24 by 20 cells: the camera holds between (0, 0) and (32, 16)), which
/// the streamer does not run: moved by fractions, past both ends on both
/// axes, assigned whole, read back into a `var`; then a scene with no
/// map (held to (96, 112)) under a one-row HUD, and back, where the
/// camera starts at (0, 0) again.
const WIDE: &str = r#"game Cam { target: dmg, edition: 1 }
tiles t (empty, wall)
map wide cell 8 legend { '.': empty, '#': wall } """
########################
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
########################
"""
var seen: px = 0
var rounds: u8 = 0
scene Wide {
  map wide
  n: u8 = 0
  loop {
    n += 1
    if n < 30 {
      camera.x += 1.5
      camera.y += 0.75
    } else if n < 60 {
      camera.x -= 2.25
      camera.y -= 1
    } else if n == 60 {
      camera = (100, -5)
    } else if n == 61 {
      camera = (-3, 7.5)
    } else {
      rounds += 1
      goto Bare
    }
    seen = camera.x + camera.y
    yield
  }
}
scene Bare {
  hud top 1
  n: u8 = 0
  text "HUD" at (0, 0) on fixed
  loop {
    n += 1
    camera.x += 7
    camera.y += 9
    if n == 20 { camera = (-1, -1) }
    if n == 25 {
      if rounds < 2 { goto Wide }
    }
    yield
  }
}
start Wide
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_camera_over_a_wider_map_and_a_bare_scene_agrees_with_the_interpreter() {
    must_agree("cam-wide", WIDE, &ticks(200));
}

/// A camera move in a `proc` (one K1 routine) holds as one in a script.
const IN_PROC: &str = r#"game Cam { target: dmg, edition: 1 }
proc pan(dx: px, dy: px) {
  camera.x += dx
  camera.y += dy
}
scene S {
  n: u8 = 0
  loop {
    n += 1
    if n < 40 { pan(5, 6) } else { pan(-9, -11) }
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_camera_moved_in_a_proc_agrees_with_the_interpreter() {
    must_agree("cam-proc", IN_PROC, &ticks(70));
}

/// An `&camera` argument writes through a pointer, which no clamp
/// follows: refused, so the ROM never holds a camera off the map.
const INOUT: &str = r#"game Cam { target: dmg, edition: 1 }
proc push(inout v: v2) { v.x = v.x + 300 }
scene S {
  push(&camera)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_inout_camera_agrees_or_is_refused() {
    agrees_or_is_refused("cam-inout", INOUT, &ticks(5), "`&camera`");
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_program_naming_camera_keeps_it_and_traces_it() {
    let lir = lowered(WIDE);
    let cam = lir
        .memory
        .symbol("wCamera")
        .expect("the camera is kept in work RAM");
    assert_eq!(cam.bytes, 6, "x then y, each a 3-byte px");
    let layout = serde_json::to_string(&ldh_lower::layout_map(&lir)).unwrap();
    assert!(layout.contains("\"camera.x\""), "{layout}");
    assert!(layout.contains("\"camera.y\""), "{layout}");
    assert!(!layout.contains("camera.*"), "{layout}");
    let asm = emitted(WIDE);
    for want in ["DEF CAMERA EQU 1", "CameraClamp:", "call CameraClamp"] {
        assert!(asm.contains(want), "no `{want}`");
    }
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_program_not_naming_camera_emits_none_of_it() {
    let source = r#"game NoCam { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  text "HI" at (1, 1)
  loop { n += 1
    yield }
}
start S
"#;
    let lir = lowered(source);
    assert!(lir.memory.symbol("wCamera").is_none());
    let layout = serde_json::to_string(&ldh_lower::layout_map(&lir)).unwrap();
    assert!(layout.contains("camera.*"), "{layout}");
    let asm = emitted(source);
    // The hardware layer's camera lines are behind `IF DEF(CAMERA)`.
    for not in [
        "DEF CAMERA",
        "DEF rSCX",
        "CameraClamp:",
        "call CameraClamp",
        "SECTION \"camera.asm",
        "CamMaxByMap",
    ] {
        assert!(!asm.contains(not), "`{not}` in a program with no camera");
    }
}

/// A camera over a `cell 8` map larger than the hardware map is the camera
/// streamer's, which the backend builds now (leaf PScoJV; streamer.rs), and
/// so is a `cell 16` one (Revision 1368): its own grid is 16 cells a side in
/// the 32-tile ring, its due list 16 lines, and its state 135 bytes (23 of
/// header, 48 of due list, 64 of line buffer).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_camera_over_a_cell_16_map_past_the_hardware_map_lowers_the_streamer() {
    let row = format!("#{}#", ".".repeat(18));
    let mut rows = vec!["#".repeat(20)];
    rows.extend(std::iter::repeat_n(row, 7));
    rows.push("#".repeat(20));
    let source = format!(
        "game Cam {{ target: dmg, edition: 1 }}\ntiles t (empty, wall)\nmap big cell 16 legend {{ '.': empty, '#': wall }} \"\"\"\n{}\n\"\"\"\nscene S {{\n  map big\n  loop {{\n    camera.x += 1\n    yield\n  }}\n}}\nstart S\n",
        rows.join("\n")
    );
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("cam.ldh", &source)]));
    let checked = ldh_check::check(parses);
    let lir = ldh_lower::lower(&checked).expect("the streamer lowers");
    let stream = lir
        .camera
        .as_ref()
        .and_then(|c| c.stream.as_ref())
        .expect("a streamer");
    assert_eq!(stream.ring, 32);
    assert_eq!(stream.due, 16, "16 cells on x");
    assert_eq!(
        stream.maps,
        vec![Some(ldh_ir::lir::StreamMap {
            last: [Some(4), None],
            cell: 2,
        })]
    );
    let state = lir.memory.symbol("wStream").expect("wStream");
    assert_eq!(state.bytes, 135);
}

/// A `cell 8` map past the hardware map keeps its streamer figures
/// through Revision 1368: 64 due lines for two rings of 32, 32 line-buffer
/// bytes, and 247 of state — the 245 it had before the header gained a
/// `cell 16` map's two bytes (`ST_CELL`, `ST_RING`).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cell_8_map_keeps_its_streamer_figures_but_for_two_state_bytes() {
    let row = ".".repeat(40);
    let rows: Vec<String> = std::iter::repeat_n(row, 40).collect();
    let source = format!(
        "game Cam {{ target: dmg, edition: 1 }}\ntiles t (empty)\nmap big cell 8 legend {{ '.': empty }} \"\"\"\n{}\n\"\"\"\nscene S {{\n  map big\n  loop {{\n    camera.x += 1\n    camera.y += 1\n    yield\n  }}\n}}\nstart S\n",
        rows.join("\n")
    );
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("cam8.ldh", &source)]));
    let checked = ldh_check::check(parses);
    let lir = ldh_lower::lower(&checked).expect("the streamer lowers");
    let stream = lir
        .camera
        .as_ref()
        .and_then(|c| c.stream.as_ref())
        .expect("a streamer");
    assert_eq!(stream.due, 64, "two rings of 32");
    assert_eq!(
        stream.maps,
        vec![Some(ldh_ir::lir::StreamMap {
            last: [Some(8), Some(8)],
            cell: 1,
        })]
    );
    let state = lir.memory.symbol("wStream").expect("wStream");
    assert_eq!(state.bytes, 247);
}

/// A sprite over a map wider than the screen, under a one-row HUD, the
/// camera trailing the hero and held at the map's right edge.
const SCROLLED: &str = r#"game Cam { target: dmg, edition: 1 }
tiles t (empty, wall)
map wide cell 8 legend { '.': empty, '#': wall } """
########################
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
#......................#
########################
"""
sprite dot 8x8 (one)
actor Hero 8x8 sprite dot {
  pos = (40, 40)
  loop {
    pos.x += 1.5
    pos.y += 0.5
    yield
  }
}
scene Play {
  hud top 1
  map wide
  spawn Hero()
  loop {
    camera.x = Hero.pos.x - 30
    camera.y = Hero.pos.y - 36.5
    yield
  }
}
start Play
"#;

fn dot_art() -> Vec<ldh_ir::lir::SheetArt> {
    vec![ldh_ir::lir::SheetArt {
        name: "dot".into(),
        tiles: vec![0xFF; 2 * 16],
        width: 8,
        height: 16,
        frames: vec![vec![ldh_ir::lir::ArtObject {
            dx: 0,
            dy: 0,
            tile: 0,
            flip_x: false,
            flip_y: false,
        }]],
    }]
}

/// The state agrees with the interpreter; and, read from the ROM at each
/// tick's boundary, SCX and SCY hold the whole pixels of the camera the
/// tick before published (the VBlank that started the tick took it), and
/// the hero's object in the shadow OAM, built in that tick's phase 6,
/// stands at floor(pos) − floor(camera), as the interpreter's oam.rs ▸
/// table places it (plus OAM's offsets, 8 and 16).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_scroll_registers_and_objects_follow_the_camera() {
    use ldh_ir::{Address, FieldSpec, FieldType, LayoutItem};
    use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};
    use ldh_tables::Scalar;

    let Some(bin) = crate::support::gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let parses = Box::leak(Box::new(vec![ldh_syntax::check(
        "cam-scroll.ldh",
        SCROLLED,
    )]));
    let checked = ldh_check::check(parses);
    let lir = crate::built_roms::optimized(
        ldh_lower::lower_with_art(&checked, &dot_art()).expect("lowers"),
    );
    assert!(lir.sprites.is_some(), "the hero draws");
    let oam = lir.memory.symbol("wOAM").expect("a shadow OAM").address;
    let asm = ldh_gb::emit(&lir).expect("emits");
    let layout = ldh_lower::layout_map(&lir);
    let work = crate::support::workdir("camera", "scroll");
    let Some(rom) = crate::built_roms::build(&bin, &work, "cam-scroll", &asm) else {
        return;
    };
    let symbols = Symbols::parse(&std::fs::read_to_string(rom.with_extension("sym")).unwrap());
    let mut seen = layout.clone();
    for (name, at) in [
        ("scy", 0xFF42),
        ("scx", 0xFF43),
        ("oam_y", oam),
        ("oam_x", oam + 1),
    ] {
        seen.items.insert(
            1,
            LayoutItem::Field {
                path: format!("vars.{name}"),
                spec: FieldSpec {
                    address: Address::absolute(at),
                    ty: FieldType::Scalar(Scalar::U8),
                    when: None,
                },
            },
        );
    }
    let plan = Plan::new(&layout, &symbols).unwrap();
    let wide = Plan::new(&seen, &symbols).unwrap();
    let input = ldh_ir::Input::from_json(&ticks(60)).unwrap();
    let mut serve = Serve::start(&bin, &work, Some(("cam-scroll", &rom))).unwrap();
    let records = run_rom(&mut serve, &wide, &input).unwrap();
    let c = crate::support::Case {
        name: "cam-scroll".into(),
        program: "cam-scroll".into(),
        input,
        layout: layout.clone(),
    };
    let v = ldh_oracle::compare(
        &crate::support::interpret(&c, SCROLLED),
        &records,
        &plan.scope(),
        "rom",
    );
    assert!(v.agrees(), "{v}");
    let whole = |raw: i64| raw >> 8;
    let mut held = false;
    for (k, r) in records.iter().enumerate().skip(2) {
        let prev = &records[k - 1].camera;
        let at = |name: &str| r.vars[name];
        assert_eq!(at("scx"), whole(prev.x) & 0xFF, "SCX at record {k}");
        assert_eq!(at("scy"), whole(prev.y) & 0xFF, "SCY at record {k}");
        let hero = &r
            .actors
            .iter()
            .find(|a| a.fields.contains_key("pos.x"))
            .expect("the hero")
            .fields;
        assert_eq!(
            at("oam_x"),
            whole(hero["pos.x"]) - whole(r.camera.x) + 8,
            "the object's X at record {k}"
        );
        assert_eq!(
            at("oam_y"),
            whole(hero["pos.y"]) - whole(r.camera.y) + 16,
            "the object's Y at record {k}"
        );
        held |= whole(r.camera.x) == 32;
    }
    assert!(held, "the camera never reached the map's right edge");
}

/// A scene's map chosen at its start from an array (`map LEVELS[lv]`):
/// the bound is the chosen map's, read through `wMapShown`. `small` is a
/// screen in size (held at (0, 0)); `big`, 28 by 22 cells (224 by 176
/// px), holds at (64, 32).
const CHOSEN: &str = r#"game Cam { target: dmg, edition: 1 }
tiles t (empty, wall)
map small cell 8 legend { '.': empty, '#': wall } """
####################
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
####################
"""
map big cell 8 legend { '.': empty, '#': wall } """
############################
#..........................#
#..........................#
#..........................#
#..........................#
#..........................#
#..........................#
#..........................#
#..........................#
#..........................#
#..........................#
#..........................#
#..........................#
#..........................#
#..........................#
#..........................#
#..........................#
#..........................#
#..........................#
#..........................#
#..........................#
############################
"""
let LEVELS: map[2] = [small, big]
var lv: u8 = 0
var rounds: u8 = 0
scene Level {
  map LEVELS[lv]
  n: u8 = 0
  loop {
    n += 1
    camera.x += 5
    camera.y += 3
    if n == 30 { camera = (-20, -20) }
    if n == 35 {
      lv = 1 - lv
      rounds += 1
      if rounds < 4 { goto Level }
    }
    yield
  }
}
start Level
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_camera_over_a_chosen_map_agrees_with_the_interpreter() {
    must_agree("cam-chosen", CHOSEN, &ticks(160));
}

/// The camera named only in a `race` branch, an actor's `every frame`
/// and a `wait until`: every place code reaches it keeps and clamps it.
const ELSEWHERE: &str = r#"game Cam { target: dmg, edition: 1 }
var laps: u8 = 0
actor Pan 8x8 {
  every frame { camera.y += 4 }
  loop { yield }
}
scene S {
  spawn Pan()
  loop {
    race {
      loop {
        camera.x += 6
        yield
      }
    } with {
      wait until camera.x >= 90
    }
    laps += 1
    camera.x = -1
    wait 3
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_camera_named_in_a_race_a_handler_and_a_wait_agrees_with_the_interpreter() {
    must_agree("cam-elsewhere", ELSEWHERE, &ticks(90));
}
