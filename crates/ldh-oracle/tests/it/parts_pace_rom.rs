//! The part stream spends a tick's room and no more, the same on the ROM
//! and the interpreter (04 §7 ▸ Sprite parts, Revisions 1964 and 2000): a
//! tick that strikes a note queues no unit, a tick that only tunes one does,
//! and a free tick queues at most `parts_limit` (1). Both read std.sound's
//! marks in phase 6, before the tick's publish clears them. Read from the
//! ROM's look word: a part's byte holds its tiles left to stream, so a
//! tick's stream is the drop.

use std::path::Path;

use ldh_ir::Input;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom_observed};

use crate::built_roms::build;
use crate::support::{gbcli, workdir};

/// The music app's own sheets.
fn app_art() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../ldh-interp/tests/it/music_app/art")
}

/// Its `pulse` sprite, a trick assigned, then a strike two ticks later and
/// a tune two after that: the trick's 40 tiles are 20 units, so both land
/// mid-stream.
fn source(art: &Path) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\n\
         use std.sound\n\
         sprite lead 32x32 from \"{}\" (rest, sing, change)\n\
         part who (froggy, amelia, sophia, huggy, zoey)\n\
         part hat from \"{}\" (eighth, quarter, half)\n\
         part trick from \"{}\" (plain, shades, phones, bowtie, feather, patch)\n\
         actor Lead 32x32 sprite lead {{ }}\n\
         pool band: Lead[2]\n\
         scene S {{\n\
         voices all\n\
         spawn Lead(pos: (8, 16), frame: lead.rest) in band\n\
         spawn Lead(pos: (48, 16), frame: lead.sing) in band\n\
         wait 2\n\
         lead.trick = .shades\n\
         wait 2\n\
         sound.pulse(.one, sound.Tone(), sound.pitch(24))\n\
         wait 2\n\
         sound.tune(.pulse1, sound.pitch(31))\n\
         wait 8\n\
         }}\nstart S\n",
        art.join("pulse.png").display(),
        art.join("pulse-hats.png").display(),
        art.join("pulse-tricks.png").display(),
    )
}

#[test]
fn a_strike_tick_streams_no_unit_and_a_tune_or_free_tick_one() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli or no RGBDS");
        return;
    };
    let art_dir = app_art();
    let src = source(&art_dir);
    let name = "parts-pace";
    let work = workdir("parts", name);
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("p.ldh", &src)]));
    let checked = ldh_check::check(parses);
    let typed = checked.runnable().expect("checks");
    let plan = ldh_assets::plan(typed, Path::new("."));
    let art = ldh_assets::convert(&bin, &plan, &work.join("art")).expect("art converts");
    let parts = ldh_assets::parts::parts(typed, &art).expect("composes");
    let sheets = ldh_assets::sheets(typed, &art, &parts);
    let lir = crate::built_roms::optimized(
        ldh_lower::lower_with_parts(&checked, &sheets, &parts).expect("lowers"),
    );
    let layout = ldh_lower::layout_map(&lir);
    let asm = ldh_gb::emit(&lir).expect("emits");
    let rom = build(&bin, &work, name, &asm).expect("builds");
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let rplan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();

    let word = lir
        .looks
        .iter()
        .find(|l| l.sprite == "lead")
        .expect("the lead's look word")
        .word;

    let mut placement = ldh_interp::Placement::default();
    for p in &parts {
        let a = typed.assets.iter().find(|a| a.name == p.name).unwrap();
        for (i, part) in a.parts.iter().enumerate() {
            placement
                .part_tiles
                .insert((a.name.clone(), part.name.clone()), p.part_tiles(i));
        }
        placement.parts.insert(p.name.clone(), p.clone());
    }
    placement.holds = ldh_lower::holds(&checked).expect("holds");
    let mut interp = ldh_interp::Interp::new(&checked).unwrap();
    interp.set_placement(placement);
    interp.set_shape(ldh_interp::TraceShape {
        stream: true,
        ..ldh_interp::TraceShape::default()
    });

    // The ROM's trick tiles left at each boundary, by tick.
    let ticks = 14u32;
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
    let mut rom = Vec::new();
    run_rom_observed(
        &mut serve,
        &rplan,
        &Input {
            ticks,
            keys: Vec::new(),
            pokes: Vec::new(),
        },
        &mut |_tick, serve| {
            let bytes = ldh_oracle::gbcli::read_memory(serve, word, 7).unwrap();
            rom.push(u32::from(bytes[5]));
            Ok(())
        },
    )
    .unwrap();

    // The interpreter's, after each tick, and the ticks that sounded: the
    // strike's, then the tune's (and tick 0's, the scene start's stops).
    let mut interp_tiles = Vec::new();
    let mut sounded = Vec::new();
    for tick in 0..ticks + 1 {
        interp.tick(&[]).unwrap();
        let r = interp.record();
        interp_tiles.push(r.stream.as_ref().unwrap().tiles);
        if r.sound.is_some() && tick > 0 {
            sounded.push(tick as usize);
        }
    }
    let [strike, tune] = sounded[..] else {
        panic!("a strike and a tune: {sounded:?}")
    };

    // A boundary's state is the interpreter's after the same tick: tick
    // `k`'s record is the drain that applied it, so the two series align
    // one for one.
    assert_eq!(
        rom.len(),
        interp_tiles.len(),
        "a boundary a tick: {rom:?} against {interp_tiles:?}"
    );
    assert_eq!(
        rom, interp_tiles,
        "the ROM's tiles left and the interpreter's, by tick"
    );

    // The shape of it: the assignment's tick streams `parts_limit` units
    // (2 tiles), the strike's tick streams none, and the tune's and the
    // free ones stream 2 again.
    let mut drops: Vec<i64> = Vec::new();
    for k in 1..rom.len() {
        drops.push(i64::from(rom[k - 1]) - i64::from(rom[k]));
    }
    eprintln!("tiles by tick: {rom:?}\ndrops: {drops:?}\nsounded: {sounded:?}");
    // Tick `t`'s stream is `drops[t - 1]`.
    assert_eq!(
        (drops[strike - 1], drops[tune - 1]),
        (0, 2),
        "the strike's tick and the tune's: {drops:?}"
    );
    let stream_drops: Vec<i64> = drops.iter().copied().filter(|&d| d > 0).collect();
    assert!(
        !stream_drops.is_empty() && stream_drops.iter().all(|&d| d == 2),
        "every streaming tick is one unit: {drops:?}"
    );
    assert_eq!(
        rom.last(),
        Some(&16),
        "40 tiles at one unit a tick but the strike's, 24 streamed"
    );
}
