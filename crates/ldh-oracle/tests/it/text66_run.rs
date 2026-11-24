//! Leaf Ka1lLz: a `text` or `center` at a column or a row known only when
//! it runs (04 §7; question 451): the cell is found on the ROM from the
//! values, and each stop the interpreter makes (a cell off the map, a
//! text past its last cell, a fixed-layer row the scene does not show) is
//! a stop on the ROM. The cells a ROM writes are compared with the
//! interpreter's frame (text_cells.rs for the background, text_waits.rs
//! for the window map). Names carry the `run66-` prefix: must_agree's work
//! folder is shared by name.

use gbcli_protocol::{Op, ReadArgs};
use ldh_ir::Input;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::rv114_probes::{must_agree, ticks};
use crate::support::{gbcli, workdir};
use crate::text_cells::cell_differences;
use crate::text_waits::box_differences;

/// A text at a column and a row from a `var`: each of the four forms (both
/// computed, a known row, a known column), a text that runs on from column
/// 28 into the next row, and one that runs to the map's end.
const BACKGROUND: &str = r#"game Run66 { target: dmg, edition: 1 }
var c: u8 = 2
var r: u8 = 1
scene S {
  text "HELLO" at (c, r)
  wait 1
  c += 5
  r += 3
  text "WORLD" at (c, r)
  wait 1
  c = 28
  r = 9
  text "ABCDEFGH" at (c, r)
  wait 1
  text "Z" at (c, 17)
  text "Y" at (3, r)
  c = 0
  r = 14
  text "ABCDEFGHIJKLMNOPQRST" at (c, r)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_text_at_a_computed_cell_agrees_with_the_interpreter() {
    must_agree("run66-bg", BACKGROUND, &ticks(6));
    if let Some(d) = cell_differences("run66-bgcells", BACKGROUND, 6) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// A computed position with holes in the text, a stored text, and two
/// texts of the same statement's `if` branches.
const HOLES: &str = r#"game Run66Holes { target: dmg, edition: 1 }
var a: u8 = 7
var c: u8 = 1
var r: u8 = 2
var msg: text = "STORED{a}"
scene S {
  text "A{a} B{a}" at (c, r)
  text msg at (c + 4, r + 3)
  wait 1
  a = 250
  c = 10
  r = 8
  text if a > 100 { "BIG{a}" } else { "SMALL" } at (c, r)
  text "{a}" at (c + 8, r + 1)
  text "LINE ONE {a}" at (0, r + 4)
  text "LINE TWO {a}" at (c - 9, r + 6)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_computed_position_with_holes_agrees() {
    must_agree("run66-holes", HOLES, &ticks(4));
    if let Some(d) = cell_differences("run66-holecells", HOLES, 4) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// `center` of a text whose width the holes decide: from 1 to 3 digits,
/// the width unknown to the lowering, a row computed, and a text wider
/// than the screen (which starts at column 0).
const CENTER: &str = r#"game Run66Center { target: dmg, edition: 1 }
var a: u8 = 7
var r: u8 = 1
scene S {
  center("N{a}", r)
  center("{a}", 4)
  wait 1
  a = 123
  r = 2
  center("VALUE {a} X", r)
  center("{a}", 5)
  wait 1
  a = 99
  center("ABCDEFGHIJKLMNOPQRSTUVWXYZ{a}", 8)
  center("ABCDEFGHIJKLMNOPQR{a}", 10)
  center("ABCDEFGHIJKLMNOPQ{a}", 11)
  center("ABCDEFGHIJKLMNOPQ{a}", r + 12)
  center("ABCDEFGHIJKLMNOPQR", r + 14)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_center_of_a_text_with_holes_agrees() {
    must_agree("run66-center", CENTER, &ticks(5));
    if let Some(d) = cell_differences("run66-centercells", CENTER, 5) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// A top HUD of two rows: a text on the fixed layer at a computed column
/// and row (by default).
const TOP_HUD: &str = r#"game Run66Top { target: dmg, edition: 1 }
var a: u8 = 7
var c: u8 = 3
var r: u8 = 0
scene S {
  hud top 2
  text "HP{a}" at (c, r)
  text "AB" at (c + 5, r + 1)
  wait 1
  r = 1
  c = 30
  text "WRAP" at (c, 0)
  center("C{a}", r)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_fixed_text_at_a_computed_cell_agrees() {
    must_agree("run66-top", TOP_HUD, &ticks(4));
    if let Some(d) = box_differences("run66-topcells", TOP_HUD, &[], 3, 0) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

///  in a scene with a fixed layer, at a computed cell.
const HUD_BG: &str = r#"game Run66HudBg { target: dmg, edition: 1 }
var c: u8 = 3
var r: u8 = 0
scene S {
  hud top 2
  text "FIXED" at (c, r)
  text "BG" at (c, 6 + r) on bg
  wait 1
  c = 9
  r = 4
  text "MORE" at (c, 6 + r) on bg
  loop { yield }
}
start S
"#;

#[test]
fn a_background_text_in_a_scene_with_a_fixed_layer_agrees() {
    must_agree("run66-hudbg", HUD_BG, &ticks(4));
}

/// A bottom HUD: screen rows 16 and 17 are the window map's rows 0 and 1.
const BOTTOM_HUD: &str = r#"game Run66Bottom { target: dmg, edition: 1 }
var a: u8 = 7
var c: u8 = 3
var r: u8 = 16
scene S {
  hud bottom 2
  text "HP{a}" at (c, r)
  wait 1
  r = 17
  c = 12
  text "SCORE{a}" at (c, r)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_text_on_a_bottom_hud_at_a_computed_row_agrees() {
    must_agree("run66-bottom", BOTTOM_HUD, &ticks(4));
    if let Some(d) = box_differences("run66-bottomcells", BOTTOM_HUD, &[], 3, 16) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// The program after `ticks` ticks on the interpreter: the error that
/// stopped it, if it did.
fn interpreter_stop(name: &str, source: &str, ticks: u32) -> Option<String> {
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    let mut interp = ldh_interp::Interp::new(&checked).unwrap();
    for _ in 0..ticks {
        if let Err(e) = interp.tick(&[]) {
            return Some(format!("{e:?}"));
        }
    }
    None
}

/// Whether the ROM of `source` fails to run `ticks` ticks (it stops at a
/// debug stop, which the oracle's tick boundary reads as a hang); None
/// when the test skips.
fn rom_stops(name: &str, source: &str, ticks: u32) -> Option<bool> {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return None;
    };
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let work = workdir("text-run", name);
    let rom = build(&bin, &work, name, &asm)?;
    let layout = ldh_lower::layout_map(&lir);
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
    let input = Input {
        ticks,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    Some(run_rom(&mut serve, &plan, &input).is_err())
}

/// A program of one `text` that runs after `wait 1`, so the stop is not
/// the first tick's (the LCD is off then); `setup` sets `c`, `r`, `a`.
fn lone(setup: &str, stmt: &str, layer: &str) -> String {
    format!(
        "game Run66Stop {{ target: dmg, edition: 1 }}\nvar a: u8 = 7\nvar c: u8 = 0\nvar r: u8 = 0\n\
         scene S {{\n{layer}  wait 1\n{setup}  {stmt}\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

/// Both executors stop where a text has no cell, and neither stops one
/// glyph short of it.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_text_off_the_map_stops_both_executors_and_one_inside_it_does_not() {
    let stops = [
        ("col32", "  c = 32\n", "text \"A\" at (c, 0)"),
        ("col255", "  c = 255\n", "text \"A\" at (c, 0)"),
        ("row32", "  r = 32\n", "text \"A\" at (0, r)"),
        ("last", "  c = 31\n  r = 31\n", "text \"AB\" at (c, r)"),
        (
            "holes",
            "  c = 31\n  r = 31\n  a = 10\n",
            "text \"A{a}\" at (c, r)",
        ),
        ("center", "  r = 40\n", "center(\"A{a}\", r)"),
    ];
    for (name, setup, stmt) in stops {
        let src = lone(setup, stmt, "");
        let stopped = interpreter_stop(&format!("run66-{name}"), &src, 3).expect(name);
        assert!(stopped.contains("TextOutsideMap"), "{name}: {stopped}");
        if let Some(rom) = rom_stops(&format!("run66-stop-{name}"), &src, 3) {
            assert!(rom, "{name}: the ROM runs on");
        }
    }
    let fits = [
        ("end", "  c = 31\n  r = 31\n", "text \"A\" at (c, r)"),
        ("end2", "  c = 30\n  r = 31\n", "text \"AB\" at (c, r)"),
        (
            "holes",
            "  c = 31\n  r = 31\n  a = 1\n",
            "text \"{a}\" at (c, r)",
        ),
        ("col31", "  c = 31\n", "text \"AB\" at (c, 3)"),
    ];
    for (name, setup, stmt) in fits {
        let src = lone(setup, stmt, "");
        assert_eq!(interpreter_stop(&format!("run66-{name}"), &src, 3), None);
        if let Some(rom) = rom_stops(&format!("run66-fit-{name}"), &src, 3) {
            assert!(!rom, "{name}: the ROM stops");
        }
    }
}

/// On the fixed layer a row the window does not show stops both, and a
/// text running on from the box's last row into one it does not show.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_fixed_text_past_the_windows_rows_stops_both_executors() {
    let hud = "  hud top 2\n";
    let stops = [
        ("row2", "  r = 2\n", "text \"A\" at (c, r)"),
        ("run", "  c = 30\n  r = 1\n", "text \"ABC\" at (c, r)"),
        ("far", "  r = 200\n", "text \"A\" at (c, r)"),
    ];
    for (name, setup, stmt) in stops {
        let src = lone(setup, stmt, hud);
        let stopped = interpreter_stop(&format!("run66-fx{name}"), &src, 3).expect(name);
        assert!(stopped.contains("FixedRowUndeclared"), "{name}: {stopped}");
        if let Some(rom) = rom_stops(&format!("run66-fxstop-{name}"), &src, 3) {
            assert!(rom, "{name}: the ROM runs on");
        }
    }
    let src = lone("  c = 30\n  r = 0\n", "text \"ABC\" at (c, r)", hud);
    assert_eq!(interpreter_stop("run66-fxok", &src, 3), None);
    if let Some(rom) = rom_stops("run66-fxfit", &src, 3) {
        assert!(!rom, "a run on into the box's next row stops");
    }
}

/// Read back, so a skipped build is not mistaken for a pass: the cells the
/// ROM wrote for `BACKGROUND` start at the first text's cell.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_roms_first_computed_text_is_at_its_cell() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let name = "run66-where";
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), BACKGROUND)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let work = workdir("text-run", name);
    let Some(rom) = build(&bin, &work, name, &asm) else {
        return;
    };
    let layout = ldh_lower::layout_map(&lir);
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
    let input = Input {
        ticks: 3,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    run_rom(&mut serve, &plan, &input).unwrap();
    // "HELLO" at (2, 1): $9800 + 32 + 2; "WORLD" at (7, 4); the run-on
    // "ABCDEFGH" from (28, 9) ends at (3, 10).
    let reads = vec![
        "u8[$9822]".into(),
        "u8[$9821]".into(),
        format!("u8[${:04X}]", 0x9800 + 4 * 32 + 7),
        format!("u8[${:04X}]", 0x9800 + 10 * 32 + 3),
    ];
    let body = serve
        .call(Op::Read(ReadArgs {
            reads,
            since: None,
            allow_uninit: false,
        }))
        .unwrap();
    let v: Vec<u8> = body
        .reads
        .unwrap()
        .into_iter()
        .map(|r| r.value.expect("a map byte") as u8)
        .collect();
    assert_ne!(v[0], ldh_ir::lir::BLANK_TILE, "HELLO's first glyph");
    assert_eq!(v[1], ldh_ir::lir::BLANK_TILE, "the cell before it");
    assert_ne!(v[2], ldh_ir::lir::BLANK_TILE, "WORLD's first glyph");
    assert_ne!(v[3], ldh_ir::lir::BLANK_TILE, "the run-on's last glyph");
}
