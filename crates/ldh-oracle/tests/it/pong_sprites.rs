//! Leaf FMJucd: Pong's ROM draws its sprites. Lowered with the art gbcli
//! converts from fixtures/programs/assets/sprites/ (`ldh build`'s path:
//! ldh-assets, then `ldh_lower::lower_with_art`), the ROM builds its
//! shadow OAM in phase 6 and copies it by DMA when the frame publishes
//! (patterns.md Errata 14; 06 ▸ Interrupts step 2). The emitter's tables
//! are held here without gbcli; with gbcli, in the pre-release suite (each
//! builds and runs a ROM for seconds), the ROM's screen equals the
//! interpreter's framebuffer pixel for pixel at chosen ticks of pong-rally,
//! and the ROM with its art still agrees with the interpreter on every
//! frozen Pong case. The trace carries no OAM (06 ▸ Trace format: only
//! `budget.oam_lines_over`, which is not compared), so the screen is how
//! the object table is compared.

use std::path::Path;

use gbcli_protocol::{Op, PixelsArgs, RunArgs, ShotArgs, ShotReadArgs};
use ldh_ir::lir::{ArtObject, SheetArt};
use ldh_ir::{Button, Input};
use ldh_oracle::compare;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::support::{case, gbcli, interpret, program_source, repo, workdir};

fn checked_of(source: &str) -> ldh_check::Checked<'static> {
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("pong.ldh", source)]));
    ldh_check::check(parses)
}

fn object(dx: u16, dy: u16, tile: u16) -> ArtObject {
    ArtObject {
        dx,
        dy,
        tile,
        flip_x: false,
        flip_y: false,
    }
}

/// Pong's sheets as gbcli converts them, without gbcli: the paddle two
/// columns wide here, so a flipped actor's mirrored columns show.
fn art() -> Vec<SheetArt> {
    vec![
        SheetArt {
            name: "paddle".into(),
            tiles: vec![0; 8 * 16],
            width: 16,
            height: 32,
            frames: vec![vec![
                object(0, 0, 0),
                object(8, 0, 2),
                object(0, 16, 4),
                ArtObject {
                    flip_x: true,
                    ..object(8, 16, 6)
                },
            ]],
        },
        SheetArt {
            name: "ball".into(),
            tiles: vec![0; 2 * 16],
            width: 8,
            height: 16,
            frames: vec![vec![object(0, 0, 0)]],
        },
    ]
}

fn emitted(art: &[SheetArt]) -> String {
    let checked = checked_of(&program_source(&case("pong-idle")));
    let lir =
        crate::built_roms::optimized(ldh_lower::lower_with_art(&checked, art).expect("lowers"));
    ldh_gb::emit(&lir).expect("emits")
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_pong_with_art_links_phase_6_and_the_dma() {
    let asm = emitted(&art());
    for want in [
        "DEF SPRITES EQU 1",
        "DEF OBJ_POSX EQU 2",
        "DEF OBJ_POSY EQU 5",
        "DEF OBJ_FRAME EQU 8",
        "DEF OBJ_FLIP EQU 9",
        "DEF OBJ_VISIBLE EQU 11",
        "DEF OAM_BYTES EQU 160",
        // The sheets start at the objects' tile 0: $8000.
        "DEF SPRITE_VRAM EQU $8000",
        "Phase6:",
        "P6_0:",
        "SpritesInit:",
        "ObjActor:",
    ] {
        assert!(asm.contains(want), "no `{want}`");
    }
    // Play's paddles (two slots) and its ball draw; Title and Result hold
    // no actors.
    let p6 = asm
        .split("P6_0:")
        .nth(1)
        .unwrap()
        .split("P6_1:")
        .next()
        .unwrap();
    assert_eq!(p6.matches("call ObjActor").count(), 3, "{p6}");
    assert_eq!(p6.matches("ld de, Sheet0").count(), 2, "{p6}");
    assert_eq!(p6.matches("ld de, Sheet1").count(), 1, "{p6}");
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_flipped_frame_mirrors_its_columns_and_x_flips() {
    let asm = emitted(&art());
    let table = |label: &str| {
        asm.split(&format!("{label}:\n"))
            .nth(1)
            .unwrap()
            .lines()
            .take_while(|l| l.starts_with('\t'))
            .collect::<Vec<_>>()
            .join("\n")
    };
    // db 4 × count, then dy + 16, dx + 8, tile, attributes. The paddle's
    // tiles are the objects' own block's 0 on: $00, $02, $04, $06.
    assert_eq!(
        table("Sheet0_F0"),
        "\tdb $10, $10, $08, $00, $00, $10, $10, $02, $00, $20, $08, $04, $00, $20, $10, $06\n\tdb $20"
    );
    assert_eq!(
        table("Sheet0_X0"),
        "\tdb $10, $10, $10, $00, $20, $10, $08, $02, $20, $20, $10, $04, $20, $20, $08, $06\n\tdb $00"
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_pong_without_art_emits_no_sprites() {
    let asm = emitted(&[]);
    assert!(!asm.contains("DEF SPRITES"));
    assert!(!asm.contains("Phase6:"));
    assert!(!asm.contains("SECTION \"sprites.asm"));
}

#[test]
fn sprites_without_a_write_queue_are_a_lowering_defect() {
    let checked = checked_of(&program_source(&case("pong-idle")));
    let mut lir = ldh_lower::lower_with_art(&checked, &art()).unwrap();
    lir.queue = None;
    let e = ldh_gb::emit(&lir).unwrap_err();
    assert!(matches!(e, ldh_gb::EmitError::Lir(_)), "{e}");
}

/// Pong lowered with its own art, converted by `bin`, and emitted.
fn pong_rom_asm(bin: &Path, work: &Path) -> (ldh_ir::Layout, String, ldh_interp::Art) {
    let file = repo().join("fixtures/programs/pong.ldh");
    let source = std::fs::read_to_string(&file).unwrap();
    let checked = checked_of(&source);
    let plan = ldh_assets::plan(
        checked.runnable().unwrap(),
        &repo().join("fixtures/programs"),
    );
    let art = ldh_assets::convert(bin, &plan, &work.join("art")).expect("Pong's art converts");
    let lir = crate::built_roms::optimized(
        ldh_lower::lower_with_art(
            &checked,
            &ldh_assets::sheets(checked.runnable().unwrap(), &art, &[]),
        )
        .expect("lowers"),
    );
    assert!(lir.sprites.is_some(), "Pong draws its sheets");
    let asm = ldh_gb::emit(&lir).expect("emits");
    (ldh_lower::layout_map(&lir), asm, art)
}

/// The buttons held at each tick, from the input's changes.
fn held_at(input: &Input, tick: u32) -> Vec<Button> {
    input
        .keys
        .iter()
        .rfind(|k| k.tick <= tick)
        .map(|k| k.held.clone())
        .unwrap_or_default()
}

/// A gbcli canonical pixel text as shades, by gbcli's DMG shot colors.
fn shades_of(text: &str) -> (u32, u32, Vec<u8>) {
    let mut legend = std::collections::HashMap::new();
    let (mut w, mut h) = (0, 0);
    let mut out = Vec::new();
    let (mut ox, mut oy, mut row) = (0u32, 0u32, None::<u32>);
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            ["size", a, b] => {
                w = a.parse().unwrap();
                h = b.parse().unwrap();
                out = vec![9u8; (w * h) as usize];
            }
            ["color", c, v] => {
                let shade = match *v {
                    "#ffffff" => 0,
                    "#aaaaaa" => 1,
                    "#555555" => 2,
                    "#000000" => 3,
                    other => panic!("a shot color {other}"),
                };
                legend.insert(c.chars().next().unwrap(), shade);
            }
            ["rows", x, y] => {
                ox = x.parse().unwrap();
                oy = y.parse().unwrap();
                row = Some(0);
            }
            [] => row = None,
            [pixels] if row.is_some() => {
                let r = row.unwrap();
                for (i, c) in pixels.chars().enumerate() {
                    out[((oy + r) * w + ox + i as u32) as usize] = legend[&c];
                }
                row = Some(r + 1);
            }
            _ => {}
        }
    }
    assert!(!out.contains(&9), "a pixel the text left unpainted");
    (w, h, out)
}

#[test]
#[ignore = "pre-release: builds Pong and runs pong-rally on its ROM three times (seconds)"]
fn prerelease_pong_rom_shows_the_interpreters_sprites() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let work = workdir("pong-sprites", "shots");
    let (layout, asm, art) = pong_rom_asm(&bin, &work);
    let Some(rom) = build(&bin, &work, "pong-sprites", &asm) else {
        return;
    };
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let source = program_source(&case("pong-rally"));
    let checked = checked_of(&source);
    let rally = case("pong-rally").input;
    let mut differ = Vec::new();
    // Tick 28: Title; 60: the serve's wait, all at rest; 150, 151 and
    // 300: the ball and the CPU's paddle moving, the player's pressing
    // down every other tick.
    for ticks in [28u32, 60, 150, 151, 300] {
        let mut interp = ldh_interp::Interp::new(&checked).unwrap();
        for t in 0..ticks {
            interp.tick(&held_at(&rally, t)).unwrap();
        }
        let want = interp.frame(&art);
        let input = Input {
            ticks,
            keys: rally.keys.clone(),
            pokes: Vec::new(),
        };
        // A session a sample, each from power-on.
        let session = format!("pong-sprites-{ticks}");
        let mut serve = Serve::start(&bin, &work, Some((&session, &rom))).unwrap();
        run_rom(&mut serve, &plan, &input).unwrap();
        // run_rom stops as its last boundary's tick writes wTicks, before
        // it publishes (one boundary past the input's ticks, where the
        // display is read after the drain): the frame drawn until the
        // next VBlank is the one the tick before published, the
        // interpreter's after `ticks` ticks.
        serve
            .call(Op::Run(RunArgs {
                frames: Some(1),
                ..RunArgs::default()
            }))
            .unwrap();
        let png = work.join(format!("rom-{ticks}.png"));
        let text = work.join(format!("rom-{ticks}.pixels"));
        serve
            .call(Op::Shot(ShotReadArgs {
                shot: ShotArgs {
                    path: png.display().to_string(),
                    scale: Some(1),
                    crop: None,
                    live: false,
                    any_frame: false,
                    screen: false,
                },
                since: None,
            }))
            .unwrap();
        serve
            .call(Op::Pixels(PixelsArgs {
                file: png.display().to_string(),
                text: Some(text.display().to_string()),
                ..PixelsArgs::default()
            }))
            .unwrap();
        let (w, h, got) = shades_of(&std::fs::read_to_string(&text).unwrap());
        assert_eq!((w, h), (u32::from(want.width), u32::from(want.height)));
        // Title draws only text, in the built-in font; Play draws sprites.
        assert!(
            ticks < 40 || got.iter().any(|&s| s != 0),
            "tick {ticks}: the ROM's screen is blank"
        );
        if got != want.shades {
            let first = got
                .iter()
                .zip(&want.shades)
                .position(|(a, b)| a != b)
                .unwrap();
            differ.push(format!(
                "tick {ticks}: first at ({}, {}): ROM {} interpreter {}",
                first as u32 % w,
                first as u32 / w,
                got[first],
                want.shades[first]
            ));
        }
    }
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}

#[test]
#[ignore = "pre-release: builds Pong with its art and runs every frozen Pong case on it (seconds)"]
fn prerelease_pong_with_its_art_agrees_on_every_frozen_case() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let work = workdir("pong-sprites", "cases");
    let (layout, asm, _) = pong_rom_asm(&bin, &work);
    let Some(rom) = build(&bin, &work, "pong-art", &asm) else {
        return;
    };
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let mut disagree = Vec::new();
    for name in [
        "pong-idle",
        "pong-mash",
        "pong-rally",
        "pong-score",
        "pong-track",
    ] {
        let c = case(name);
        let mut serve = Serve::start(&bin, &work, Some((&format!("art-{name}"), &rom))).unwrap();
        let records = run_rom(&mut serve, &plan, &c.input).unwrap();
        let shaped = crate::support::Case {
            name: c.name.clone(),
            program: c.program.clone(),
            input: c.input.clone(),
            layout: layout.clone(),
        };
        let v = compare(
            &interpret(&shaped, &program_source(&c)),
            &records,
            &plan.scope(),
            "rom",
        );
        if !v.agrees() || v.interpreter_records != v.other_records {
            disagree.push(format!("{name}:\n{v}"));
        }
    }
    assert!(disagree.is_empty(), "{}", disagree.join("\n"));
}
