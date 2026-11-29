//! Review rv99's probes of a41fecdd ("Queues a parted sprite's unit as a
//! ROM-reference entry").
//!
//! F1: a unit record's source and destination are the *slot's*, but
//! parts.asm's `PartsUnit` passes the part's own pair index to `PartsSrc`
//! and `PartsDest` without `PartsSlotOf`, which the commit deleted from the
//! tile path it replaced. A later part whose slots do not begin at the
//! sprite's slot 0 then streams the wrong units: its own slots never change
//! on screen while the interpreter changes them.
//!
//! F1b/F1c ask the same of the music app's own art: its bass's `hat` draws
//! in slots 1 and 2, not 0 and 1, and the app assigns `bass.hat` in its
//! screens, so the app streams the wrong units on the ROM.
//!
//! F2 and F4b were leaf vqszqA's red probes: a unit's charge (32 + E) did
//! not cover its handler, so a banked drain overran VBlank and the last
//! unit of a full drain lost a few tail bytes, while the interpreter landed
//! it whole. Revision 1964 prices the unit at 78 and caps a tick at one, so
//! both pass; F4 (the same program unbanked) is their control.
//!
//! F2 also found, on the way, that `PartsDescs` was indexed by the sheet
//! order while a call names the sprite's position among the parted sprites:
//! with two sprites whose orders differ, the ROM streamed one and the
//! interpreter the other. ldh-gb's `parts::data` now writes the index in
//! the sprite order, keeping the stores' emitted order so no bank moves.

use std::path::Path;

use gbcli_protocol::{Op, PixelsArgs, RunArgs, ShotArgs, ShotReadArgs};
use ldh_ir::Input;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::rv121_probes::shades_of;
use crate::sprite_parts_rom::lead;
use crate::support::{gbcli, workdir};

/// `lead`'s own sheet: slot 0 is the top unit both frames share, slots 1
/// and 2 the bottom unit of each frame.
/// `hat`: `cap` and `bare` across, `who` a and b down; the cap paints the
/// **bottom** unit's first rows, so part 1 (`hat`) draws in slots 1 and 2
/// and not slot 0.
fn low_hat() -> String {
    let mut rows = String::new();
    for who in 0..2 {
        for y in 0..32 {
            let cap = match (who, y) {
                (_, 16..=17) => "22222222",
                (_, 18) => "3.1111.3",
                _ => "........",
            };
            rows.push_str(cap);
            rows.push_str("........\n");
        }
    }
    format!(
        "format gbcli-pixels 1\nsize 16 64\ncolor . clear\ncolor 1 #aaaaaa\ncolor 2 #555555\ncolor 3 #000000\nrows 0 0\n{rows}"
    )
}

/// Two Singers, one showing each frame, so one draws slot 2; the hat sits
/// over the bottom unit and is taken off at tick 3.
const SOURCE: &str = "game P { target: dmg, edition: 1 }
sprite lead 8x32 from \"lead.pixels\" (rest, sing)
  part who (a, b)
  part hat from \"hat.pixels\" (cap, bare)
actor Singer 8x32 sprite lead { }
pool band: Singer[2]
scene S {
  spawn Singer(pos: (16, 24)) in band
  spawn Singer(pos: (60, 24), frame: lead.sing) in band
  wait 2
  lead.hat = .bare
  loop { yield }
}
start S
";

/// The pixels where the ROM's frame differs from the interpreter's,
/// `(x, y, interpreter, rom)`.
fn diff(got: &[u8], want: &ldh_interp::Framebuffer) -> Vec<(u32, u32, u8, u8)> {
    let w = u32::from(want.width);
    got.iter()
        .zip(&want.shades)
        .enumerate()
        .filter(|(_, (g, i))| g != i)
        .map(|(n, (g, i))| (n as u32 % w, n as u32 / w, *i, *g))
        .collect()
}

/// The ROM's screen after one more frame, as shades.
fn shot(serve: &mut Serve, work: &std::path::Path, tag: &str) -> Vec<u8> {
    serve
        .call(Op::Run(RunArgs {
            frames: Some(1),
            ..RunArgs::default()
        }))
        .unwrap();
    let png = work.join(format!("rom-{tag}.png"));
    let text = work.join(format!("rom-{tag}.pixels"));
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
    shades_of(&std::fs::read_to_string(&text).unwrap()).2
}

/// The pixels where the ROM's frame differs from the interpreter's:
/// `(x, y, interpreter, rom)`.
type Diff = (u32, u32, u8, u8);
/// A tick that differs: its number, how many pixels, and the first.
type Differ = (u32, usize, Diff);

/// `source` on both executors, tick 1 to `ticks`: the interpreter's frame
/// changes at least once, and every tick's ROM frame equals it. Returns the
/// ticks that differ, and how many ticks the interpreter's frame changed in.
fn agrees(
    name: &str,
    source: &str,
    art: &[(&str, String)],
    ticks: u32,
) -> Option<(Vec<Differ>, usize)> {
    let bin = gbcli()?;
    let work = workdir("parts", name);
    for (file, body) in art {
        std::fs::write(work.join(file), body).unwrap();
    }
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("p.ldh", source)]));
    let checked = ldh_check::check(parses);
    let typed = checked.runnable().expect("checks");
    let plan = ldh_assets::plan(typed, &work);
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
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();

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

    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
    run_rom(
        &mut serve,
        &plan,
        &Input {
            ticks: 1,
            keys: Vec::new(),
            pokes: Vec::new(),
        },
    )
    .unwrap();
    let mut differ = Vec::new();
    let mut changed = 0;
    let mut before: Option<Vec<u8>> = None;
    for tick in 1..=ticks {
        interp.tick(&[]).unwrap();
        let want = interp.frame(&art);
        if let Some(b) = &before
            && *b != want.shades
        {
            changed += 1;
        }
        before = Some(want.shades.clone());
        let got = shot(&mut serve, &work, &tick.to_string());
        let d = diff(&got, &want);
        if let Some(&first) = d.first() {
            differ.push((tick, d.len(), first));
        }
    }
    Some((differ, changed))
}

/// Tick by tick from 1 to 8: the hat's removal shows on both Singers, the
/// one showing the `sing` frame included, and the ROM's screen is the
/// interpreter's after every tick.
#[test]
fn rv99_f1_a_later_parts_units_reach_the_slots_it_draws_in() {
    let Some((differ, changed)) = agrees(
        "rv99-lowhat",
        SOURCE,
        &[("lead.pixels", lead()), ("hat.pixels", low_hat())],
        8,
    ) else {
        eprintln!("skipped: no gbcli or no RGBDS");
        return;
    };
    assert!(changed >= 1, "the interpreter's look changes on screen");
    assert!(
        differ.is_empty(),
        "ticks where the ROM differs from the interpreter, as (tick, pixels, first (x, y, interp, rom)): {differ:?}"
    );
}

/// The art directory the music app's own sheets live in.
fn app_art() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../ldh-interp/tests/it/music_app/art")
}

/// A parted sprite's declaration, the app's (`parts_banks.rs ▸ family`).
fn family(sprite: &str, sheet: &str, who: &str, hats: &str, art: &Path) -> String {
    format!(
        "sprite {sprite} 32x32 from \"{}\" (rest, sing, change)\n  part who ({who})\n  part hat from \"{}\" ({hats})\n  part trick from \"{}\" (plain, shades, phones, bowtie, feather, patch)\n",
        art.join(format!("{sheet}.png")).display(),
        art.join(format!("{sheet}-hats.png")).display(),
        art.join(format!("{sheet}-tricks.png")).display(),
    )
}

/// The app's `bass` sprite, word for word from its `music.ldh`, with a pool
/// so all three frames show.
fn bass_source(art: &Path) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\n\
         sprite bass 32x32 from \"{}\" (rest, sing, change)\n\
         part who (floppy, cinnamon, snowy, sunny, beijo)\n\
         part hat from \"{}\" (triangle, saw, round, square)\n\
         part trick from \"{}\" (plain, shades, phones, bowtie, feather, patch)\n\
         actor Bass 32x32 sprite bass {{ }}\n\
         pool band: Bass[3]\n\
         scene S {{\n\
         spawn Bass(pos: (8, 16), frame: bass.rest) in band\n\
         spawn Bass(pos: (48, 16), frame: bass.sing) in band\n\
         spawn Bass(pos: (88, 16), frame: bass.change) in band\n\
         wait 2\n\
         bass.hat = .round\n\
         loop {{ yield }}\n\
         }}\nstart S\n",
        art.join("wave.png").display(),
        art.join("wave-hats.png").display(),
        art.join("wave-tricks.png").display(),
    )
}

/// Which slots each part of the app's bass draws in: its `hat` is in slots 1
/// and 2, so the ROM's pair-index-as-slot guesses write slots 0 and 1.
#[test]
fn rv99_f1b_the_music_apps_bass_hat_draws_in_slots_1_and_2() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli or no RGBDS");
        return;
    };
    let art = app_art();
    let src = bass_source(&art);
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("m.ldh", &src)]));
    let checked = ldh_check::check(parses);
    let typed = checked.runnable().expect("checks");
    let work = workdir("parts", "rv99-app-slots");
    let plan = ldh_assets::plan(typed, Path::new("."));
    let converted = ldh_assets::convert(&bin, &plan, &work.join("art")).expect("art converts");
    let parts = ldh_assets::parts::parts(typed, &converted).expect("composes");
    let bass = &parts[0];
    let names: Vec<String> = typed.assets[0]
        .parts
        .iter()
        .map(|p| p.name.clone())
        .collect();
    for (i, part) in names.iter().enumerate() {
        let slots: Vec<usize> = (0..bass.slots.len())
            .filter(|&s| bass.slots[s].mask & (1 << i) != 0)
            .collect();
        eprintln!("{part}: {slots:?} ({} tiles)", bass.part_tiles(i));
    }
    let hat: Vec<usize> = (0..bass.slots.len())
        .filter(|&s| bass.slots[s].mask & 0b10 != 0)
        .collect();
    assert_eq!(hat, vec![1, 2], "the bass's hat draws in slots 1 and 2");
}

/// The same change on the app's own art: `bass.hat` at tick 3, every tick's
/// screen compared.
#[test]
fn rv99_f1c_the_music_apps_bass_hat_change_agrees() {
    let art = app_art();
    let Some((differ, changed)) = agrees("rv99-basshat", &bass_source(&art), &[], 12) else {
        eprintln!("skipped: no gbcli or no RGBDS");
        return;
    };
    assert!(changed >= 1, "the interpreter's look changes on screen");
    assert!(
        differ.is_empty(),
        "ticks where the ROM differs from the interpreter, as (tick, pixels, first (x, y, interp, rom)): {differ:?}"
    );
}

/// `cap` paints the **top** unit's first rows and the **bottom** unit's, so
/// part 1 draws in slots 0 and 1 and not slot 2: contiguous from 0, which
/// keeps F3 clear of F1.
fn two_low_hat() -> String {
    let mut rows = String::new();
    for who in 0..2 {
        for y in 0..32 {
            let cap = match (who, y) {
                (_, 0..=1) | (_, 16..=17) => "22222222",
                (_, 2) | (_, 18) => "3.1111.3",
                _ => "........",
            };
            rows.push_str(cap);
            rows.push_str("........\n");
        }
    }
    format!(
        "format gbcli-pixels 1\nsize 16 64\ncolor . clear\ncolor 1 #aaaaaa\ncolor 2 #555555\ncolor 3 #000000\nrows 0 0\n{rows}"
    )
}

/// F4: F2's lead alone, its `trick` assigned: 20 units, five ticks at the
/// room. Unbanked (`rv99_f4`) and banked (`rv99_f4b`), to tell a bank fault
/// from a stream fault.
fn lead_trick_source(art: &Path) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\n\
         sprite lead 32x32 from \"{}\" (rest, sing, change)\n\
         part who (froggy, amelia, sophia, huggy, zoey)\n\
         part hat from \"{}\" (eighth, quarter, half)\n\
         part trick from \"{}\" (plain, shades, phones, bowtie, feather, patch)\n\
         actor Lead 32x32 sprite lead {{ }}\n\
         pool band: Lead[2]\n\
         scene S {{\n\
         spawn Lead(pos: (8, 16), frame: lead.rest) in band\n\
         spawn Lead(pos: (48, 16), frame: lead.sing) in band\n\
         wait 2\n\
         lead.trick = .shades\n\
         loop {{ yield }}\n\
         }}\nstart S\n",
        art.join("pulse.png").display(),
        art.join("pulse-hats.png").display(),
        art.join("pulse-tricks.png").display(),
    )
}

#[test]
fn rv99_f4_the_leads_trick_unbanked_agrees() {
    let art = app_art();
    let Some((differ, changed)) = agrees("rv99-leadtrick", &lead_trick_source(&art), &[], 10)
    else {
        eprintln!("skipped: no gbcli or no RGBDS");
        return;
    };
    assert!(changed >= 1, "the interpreter's look changes on screen");
    assert!(
        differ.is_empty(),
        "ticks where the ROM differs from the interpreter, as (tick, pixels, first (x, y, interp, rom)): {differ:?}"
    );
}

/// F4b: F4's program built banked, its store in bank 1 (`emit_measuring`
/// defines `PARTS_BANKED`, so the handler's bank code runs).
#[test]
fn rv99_f4b_the_leads_trick_banked_agrees() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli or no RGBDS");
        return;
    };
    let art_dir = app_art();
    let src = lead_trick_source(&art_dir);
    let name = "rv99-leadtrick-banked";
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
    let measuring = ldh_gb::emit_measuring(&lir).expect("measuring assembly");
    assert!(
        measuring.asm.contains("PARTS_BANKED"),
        "the banked parts code is emitted"
    );
    let Some((rom, _)) = crate::banks_rom::build_banked(&bin, &work, name, &lir) else {
        eprintln!("skipped: no RGBDS");
        return;
    };
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let rplan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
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
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
    run_rom(
        &mut serve,
        &rplan,
        &Input {
            ticks: 1,
            keys: Vec::new(),
            pokes: Vec::new(),
        },
    )
    .unwrap();
    let mut differ = Vec::new();
    for tick in 1..=10u32 {
        interp.tick(&[]).unwrap();
        let want = interp.frame(&art);
        let got = shot(&mut serve, &work, &tick.to_string());
        let d = diff(&got, &want);
        if let Some(&first_px) = d.first() {
            differ.push((tick, d.len(), first_px));
        }
    }
    assert!(
        differ.is_empty(),
        "ticks where the ROM differs from the interpreter, as (tick, pixels, first (x, y, interp, rom)): {differ:?}"
    );
}

/// F3: two parted sprites, two stores in bank 1 (an unbanked build), both
/// assigned in one tick: the room splits across sprites as the ROM's
/// `PartsStep` does. If this agrees and F2 does not, F2's divergence is the
/// banked path's.
#[test]
fn rv99_f3_two_sprites_one_tick_unbanked_agrees() {
    const TWO: &str = "game P { target: dmg, edition: 1 }
sprite lead 8x32 from \"lead.pixels\" (rest, sing)
  part who (a, b)
  part hat from \"hat.pixels\" (cap, bare)
sprite lead2 8x32 from \"lead.pixels\" (rest, sing)
  part who (a, b)
  part hat from \"hat.pixels\" (cap, bare)
actor A 8x32 sprite lead { }
actor B 8x32 sprite lead2 { }
pool pa: A[1]
pool pb: B[1]
scene S {
  spawn A(pos: (16, 24), frame: lead.sing) in pa
  spawn B(pos: (60, 24), frame: lead2.sing) in pb
  wait 2
  lead.hat = .bare
  lead2.hat = .bare
  loop { yield }
}
start S
";
    let Some((differ, changed)) = agrees(
        "rv99-twosprites",
        TWO,
        &[("lead.pixels", lead()), ("hat.pixels", two_low_hat())],
        8,
    ) else {
        eprintln!("skipped: no gbcli or no RGBDS");
        return;
    };
    assert!(changed >= 1, "the interpreter's look changes on screen");
    assert!(
        differ.is_empty(),
        "ticks where the ROM differs from the interpreter, as (tick, pixels, first (x, y, interp, rom)): {differ:?}"
    );
}

/// F2's program: two stores, two banks, both tricks assigned in one tick.
fn two_bank_source() -> String {
    let art_dir = app_art();
    format!(
        "game G {{ target: dmg, edition: 1 }}\n{}{}\
         actor Lead 32x32 sprite lead {{ }}\nactor Bass 32x32 sprite bass {{ }}\n\
         pool band: Lead[2]\npool bassy: Bass[2]\n\
         scene S {{\n\
         spawn Lead(pos: (8, 16), frame: lead.rest) in band\n\
         spawn Lead(pos: (40, 16), frame: lead.sing) in band\n\
         spawn Bass(pos: (80, 16), frame: bass.rest) in bassy\n\
         spawn Bass(pos: (112, 16), frame: bass.sing) in bassy\n\
         wait 2\n\
         lead.trick = .shades\n\
         bass.trick = .shades\n\
         loop {{ yield }}\n\
         }}\nstart S\n",
        family(
            "lead",
            "pulse",
            "froggy, amelia, sophia, huggy, zoey",
            "eighth, quarter, half",
            &art_dir
        ),
        family(
            "bass",
            "wave",
            "floppy, cinnamon, snowy, sunny, beijo",
            "triangle, saw, round, square",
            &art_dir
        ),
    )
}

/// F2: two parted sprites whose stores land in two different banks, each
/// assigned in the same tick, so one drain's units name two banks (04 §7 ▸
/// Sprite parts, 06 ▸ Interrupts ▸ Bank-switch protocol, Revision 1948).
/// Their `trick`s draw in every slot, so this isolates the banks from F1.
#[test]
fn rv99_f2_two_stores_in_two_banks_stream_in_one_drain() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli or no RGBDS");
        return;
    };
    let src = two_bank_source();
    let name = "rv99-twobank";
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
    let measuring = ldh_gb::emit_measuring(&lir).expect("measuring assembly");
    let stores: Vec<usize> = measuring
        .units
        .iter()
        .filter_map(|(_, u)| match u {
            ldh_gb::Unit::PartsStore(i) => Some(*i),
            _ => None,
        })
        .collect();
    assert_eq!(
        stores.len(),
        2,
        "both stores are movable units: {:?}",
        measuring.units
    );
    assert!(
        stores.contains(&0) && stores.contains(&1),
        "both stores are movable units: {:?}",
        measuring.units
    );
    let Some((rom, bank_plan)) = crate::banks_rom::build_banked(&bin, &work, name, &lir) else {
        eprintln!("skipped: no RGBDS");
        return;
    };
    let banks: Vec<ldh_gb::Place> = stores
        .iter()
        .map(|&i| bank_plan.place(ldh_gb::Unit::PartsStore(i)))
        .collect();
    eprintln!("store banks: {banks:?}");
    assert!(
        matches!(banks[0], ldh_gb::Place::Bank(_)) && matches!(banks[1], ldh_gb::Place::Bank(_)),
        "both stores are in ROMX banks: {bank_plan:?}"
    );

    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let rplan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let words: Vec<(String, u16)> = lir
        .looks
        .iter()
        .map(|l| (l.sprite.clone(), l.word))
        .collect();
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

    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
    run_rom(
        &mut serve,
        &rplan,
        &Input {
            ticks: 1,
            keys: Vec::new(),
            pokes: Vec::new(),
        },
    )
    .unwrap();
    let mut differ = Vec::new();
    let mut changed = 0;
    let mut before: Option<Vec<u8>> = None;
    for tick in 1..=12u32 {
        interp.tick(&[]).unwrap();
        let want = interp.frame(&art);
        if let Some(b) = &before
            && *b != want.shades
        {
            changed += 1;
        }
        before = Some(want.shades.clone());
        let got = shot(&mut serve, &work, &tick.to_string());
        let d = diff(&got, &want);
        if let Some(&first) = d.first() {
            differ.push((tick, d.len(), first));
        }
        let mut line = format!("tick {tick}:");
        for (sprite, word) in &words {
            let bytes = ldh_oracle::gbcli::read_memory(&mut serve, *word, 7).unwrap();
            line.push_str(&format!(
                " rom {sprite} left who={} hat={} trick={}",
                bytes[3], bytes[4], bytes[5]
            ));
        }
        let rec = interp.record();
        if let Some(s) = &rec.stream {
            line.push_str(&format!(" | interp waiting {}", s.tiles));
            for (name, look) in &s.sprites {
                line.push_str(&format!(" {name} pending={}", look.pending));
            }
        }
        eprintln!("{line}");
        if tick == 12 {
            let w = usize::from(want.width);
            for (who, px) in [("interp", &want.shades), ("rom", &got)] {
                eprintln!("--- tick 12 {who}, x 8..40, y 16..48");
                for y in 16..48usize {
                    let row: String = (8..40).map(|x| char::from(b'0' + px[y * w + x])).collect();
                    eprintln!("{y:>3} {row}");
                }
            }
        }
    }
    assert!(changed >= 1, "the interpreter's look changes on screen");
    assert!(
        differ.is_empty(),
        "ticks where the ROM differs from the interpreter, as (tick, pixels, first (x, y, interp, rom)): {differ:?}"
    );
}
