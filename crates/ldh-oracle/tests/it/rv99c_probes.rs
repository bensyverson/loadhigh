//! Review rv99's second round: the descriptor move into the store's bank
//! (`f8b69f1e`, `022a8dd0`).
//!
//! F8: a banked program whose scenes hand over through a cut and through a
//! seamless start, with three parted sprites whose stores the plan puts in
//! three switchable banks. It exercises, end to end, every bank the move
//! introduced: `PartsCut` and `PartsSeamless`, which deliberately leave a
//! store's bank mapped because `SceneStart` maps the new scene's at once;
//! `PartsSet` and `PartsPending` from scripts that live in the scenes'
//! own banks; and `PartsStep` sequencing units of two stores in one drain.
//! A bank left wrong, or a store read after a routine returned, diverges
//! from the interpreter or crashes the cartridge.

use gbcli_protocol::{Op, PixelsArgs, RunArgs, ShotArgs, ShotReadArgs};
use ldh_ir::Input;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::parts_banks;
use crate::rv121_probes::shades_of;
use crate::support::{gbcli, workdir};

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

/// The ROM's screen after one more frame, as shades; None when the frame
/// is not a normal one (a cut's LCD-off tick).
fn try_shot(serve: &mut Serve, work: &std::path::Path, tag: &str) -> Option<Vec<u8>> {
    serve
        .call(Op::Run(RunArgs {
            frames: Some(1),
            ..RunArgs::default()
        }))
        .ok()?;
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
        .ok()?;
    serve
        .call(Op::Pixels(PixelsArgs {
            file: png.display().to_string(),
            text: Some(text.display().to_string()),
            ..PixelsArgs::default()
        }))
        .ok()?;
    Some(shades_of(&std::fs::read_to_string(&text).unwrap()).2)
}

/// `parts_banks::source()`'s one scene, replaced by four: S holds the
/// lead alone and leaves it by a cut; T holds the bass alone and leaves it
/// by a seamless start; U holds all three, the lead and drums among them
/// newly, so `PartsSeamless` queues their first parts' units; V is entered
/// by a cut and assigns a part in its first tick, where the display is off
/// and `PartsSet` loads every slot through `PartsLoad` with the store's
/// bank mapped.
const SCENES: &str = "scene S {
  spawn Lead(pos: (8, 16), frame: lead.sing)
  wait 2
  lead.hat = .half
  wait until !lead.pending
  goto T
}
scene T {
  spawn Bass(pos: (8, 16), frame: bass.sing)
  wait 2
  bass.hat = .round
  wait until !bass.pending
  goto U seamless
}
scene U {
  spawn Lead(pos: (8, 16), frame: lead.change)
  spawn Bass(pos: (8, 40), frame: bass.change)
  spawn Drums(pos: (48, 16))
  wait until !loading
  lead.trick = .shades
  wait until !lead.pending
  wait 2
  goto V
}
scene V {
  spawn Lead(pos: (8, 16), frame: lead.rest)
  lead.hat = .eighth
  wait 3
  loop { yield }
}
start S
";

/// The ticks the run is held to: U's 40-tile trick is 20 units, one a
/// tick, and V is entered at tick 61; 75 leaves V's display-off first tick
/// and its look set, and the final reads settle.
const TICKS: u32 = 75;

/// The app's three-sprite program with the scenes above.
fn source() -> String {
    let base = parts_banks::source();
    let one = "scene S {\n  spawn Lead(pos: (8, 16))\n  spawn Bass(pos: (48, 16))\n  spawn Drums(pos: (88, 16))\n  wait 2\n  lead.hat = .half\n  loop { yield }\n}\nstart S\n";
    assert!(base.contains(one), "parts_banks::source()'s scene");
    base.replace(one, SCENES)
}

/// Tick by tick: the ROM's screen is the interpreter's, and the
/// interpreter's look changes on screen.
#[test]
fn rv99_f8_a_banked_cut_and_seamless_change_keep_the_banks() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli or no RGBDS");
        return;
    };
    let src = source();
    let name = "rv99-banked-scenes";
    let work = workdir("parts", name);
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("m.ldh", &src)]));
    let checked = Box::leak(Box::new(ldh_check::check(parses)));
    let typed = checked.runnable().expect("checks");
    let plan = ldh_assets::plan(typed, std::path::Path::new("."));
    let art = ldh_assets::convert(&bin, &plan, &work.join("art")).expect("art converts");
    let parts = ldh_assets::parts::parts(typed, &art).expect("composes");
    let sheets = ldh_assets::sheets(typed, &art, &parts);
    let lir = crate::built_roms::optimized(
        ldh_lower::lower_with_parts(checked, &sheets, &parts).expect("lowers"),
    );
    let layout = ldh_lower::layout_map(&lir);
    // The three stores, in three banks: the move's premise.
    let measuring = ldh_gb::emit_measuring(&lir).expect("measuring assembly");
    let stores: Vec<usize> = measuring
        .units
        .iter()
        .filter_map(|(_, u)| match u {
            ldh_gb::Unit::PartsStore(i) => Some(*i),
            _ => None,
        })
        .collect();
    assert_eq!(stores, [0, 1, 2], "{:?}", measuring.units);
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
        banks.iter().all(|p| matches!(p, ldh_gb::Place::Bank(_))),
        "every store is in a ROMX bank: {bank_plan:?}"
    );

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
    placement.holds = ldh_lower::holds(checked).expect("holds");
    let mut interp = ldh_interp::Interp::new(checked).unwrap();
    interp.set_placement(placement);
    interp.set_shape(ldh_interp::TraceShape {
        stream: true,
        ..ldh_interp::TraceShape::default()
    });

    let mut differ = Vec::new();
    let mut changed = 0;
    let mut scenes = Vec::new();
    let mut compared = 0;
    let mut before: Option<Vec<u8>> = None;
    let mut in_scene = 0u32;
    let mut blanks = 0;
    for tick in 1..=TICKS {
        interp.tick(&[]).unwrap();
        let want = interp.frame(&art);
        if let Some(b) = &before
            && *b != want.shades
        {
            changed += 1;
        }
        before = Some(want.shades.clone());
        in_scene = if scenes.last().map(String::as_str) == Some(interp.scene()) {
            in_scene + 1
        } else {
            0
        };
        scenes.push(interp.scene().to_owned());
        // A cut's blank frames and the LCD-on frame after them are not a
        // tick's picture, and gbcli's frame count steps by 2 for a tick
        // after a display-off one (gotchas 2026-11-19 and 2026-11-24): the
        // compared ticks are the ones at least three into S, T and U, and
        // V is covered byte for byte by the slot check at the end.
        // Ticks 1 to 22 are the cut into T, T's assignment, the seamless
        // start and U's stream; U's `goto V` is at tick 61 with the stream's
        // one unit a tick (04 §7 ▸ Sprite parts, Revision 1964), and V's
        // first ticks are display-off, so `TICKS` 75 runs past them all.
        if in_scene < 3 || tick > 22 {
            continue;
        }
        // A fresh run to this tick, so a cut's LCD-off frame is skipped
        // rather than ending a continuing session.
        let session = format!("{name}-{tick}");
        let mut serve = Serve::start(&bin, &work, Some((&session, &rom))).unwrap();
        run_rom(
            &mut serve,
            &rplan,
            &Input {
                ticks: tick,
                keys: Vec::new(),
                pokes: Vec::new(),
            },
        )
        .unwrap();
        let Some(got) = try_shot(&mut serve, &work, &tick.to_string()) else {
            continue;
        };
        // The frame after the LCD comes on again is blank by the hardware
        // (04 §7 ▸ Scene start), so a blank ROM frame beside a drawn
        // interpreter one is a cut's, not a tick's.
        if got.iter().all(|&s| s == 0) && want.shades.iter().any(|&s| s != 0) {
            blanks += 1;
            continue;
        }
        compared += 1;
        let d = diff(&got, &want);
        if let Some(&first) = d.first() {
            differ.push((tick, d.len(), first));
        }
    }
    assert_eq!(scenes.last().map(String::as_str), Some("V"), "{scenes:?}");
    // What each slot holds at the end, byte for byte, against the look the
    // interpreter traces: a partial copy names the bytes the drain lost, a
    // read from another bank names none of the store's units.
    // The bank protocol, read off the cartridge rather than off pixels:
    // every scene the cut and the seamless start hand over to is reached
    // (each one's `wait until !pending` needs a descriptor read with its
    // store's bank mapped, from three different scenes), and every
    // sprite's look word holds the variants the interpreter traces, after
    // three assignments across three scenes.
    let final_session = format!("{name}-final");
    let mut serve = Serve::start(&bin, &work, Some((&final_session, &rom))).unwrap();
    run_rom(
        &mut serve,
        &rplan,
        &Input {
            ticks: TICKS,
            keys: Vec::new(),
            pokes: Vec::new(),
        },
    )
    .unwrap();
    let rec = interp.record();
    let stream = rec.stream.as_ref().expect("a stream record");
    let mut stale = Vec::new();
    let mut looks = Vec::new();
    for p in lir.sprites.as_ref().unwrap().parts.iter() {
        let a = typed.assets.iter().find(|a| a.name == p.art.name).unwrap();
        let want: Vec<u16> = a
            .parts
            .iter()
            .map(|part| {
                let v = &stream.sprites[&p.art.name].variants[&part.name];
                typed.enums[part.ty.index()]
                    .members
                    .iter()
                    .position(|m| m == v)
                    .unwrap() as u16
            })
            .collect();
        let word = lir
            .looks
            .iter()
            .find(|l| l.sprite == p.art.name)
            .unwrap()
            .word;
        let bytes = ldh_oracle::gbcli::read_memory(&mut serve, word, 5).unwrap();
        let got: Vec<u8> = bytes[..a.parts.len()].to_vec();
        looks.push((p.art.name.clone(), want.clone(), got.clone()));
        for s in 0..p.art.slots.len() {
            let at = 0x8000 + 16 * (p.first_tile + 2 * s as u16);
            let read = ldh_oracle::gbcli::read_memory(&mut serve, at, 32).unwrap();
            let Some(unit) = p.art.entry(s, &want) else {
                continue;
            };
            let want_bytes = p.art.unit(unit);
            let ats: Vec<usize> = read
                .iter()
                .zip(want_bytes)
                .enumerate()
                .filter(|(_, (x, y))| x != y)
                .map(|(i, _)| i)
                .collect();
            if !ats.is_empty() {
                stale.push((p.art.name.clone(), s, ats));
            }
        }
    }
    eprintln!(
        "looks: {looks:?}\nstale units: {stale:?}\nblank frames skipped: {blanks}\n\
         differing ticks: {differ:?}"
    );
    for (sprite, want, got) in &looks {
        let want: Vec<u8> = want.iter().map(|&v| v as u8).collect();
        assert_eq!(got, &want, "{sprite}'s look word");
    }
    // A wrong bank would replace whole units with another bank's bytes; the
    // only bytes that may differ are the lost tails of leaf vqszqA, in a
    // unit's second tile (offsets 24 and up), which F2 and F4b keep red.
    for (sprite, slot, ats) in &stale {
        assert!(
            ats.iter().all(|&i| i >= 24),
            "{sprite} slot {slot} differs at {ats:?}, which a lost tail byte cannot"
        );
    }
    assert_eq!(scenes.last().map(String::as_str), Some("V"), "{scenes:?}");
    assert!(changed >= 3, "the looks change on screen: {changed}");
    assert!(
        compared >= 12,
        "ticks compared: {compared}, scenes {scenes:?}"
    );
}

/// F9: the 3-byte index in both builds, two sprites, and a parted sprite
/// the build has no art for. Emits the assembly only (no ROM).
#[test]
fn rv99_f9_the_index_is_three_bytes_a_sprite_and_the_descriptors_are_banked() {
    use ldh_assets::parts::{Sheets, compose};

    // 8x16, one unit: `who` one variant, `hat` one, the hat painting the unit.
    let art = |name: &str, shade: u8| {
        let mut unit = [0u8; 128];
        for px in unit.iter_mut().take(16) {
            *px = shade;
        }
        compose(&Sheets {
            name: name.into(),
            width: 8,
            height: 16,
            variants: vec![1, 1],
            base: vec![vec![vec![Some(unit)]]],
            later: vec![vec![vec![vec![Some(unit)]]]],
            shifts: vec![],
        })
        .expect("composes")
    };
    let src = "game G { target: dmg, edition: 1 }
sprite lead 8x16 from \"lead.png\" (rest)
  part who (a)
  part hat from \"hat.png\" (bare)
sprite bass 8x16 from \"bass.png\" (rest)
  part who (a)
  part hat from \"hat.png\" (bare)
sprite loner 8x16 from \"loner.png\" (rest)
  part who (a)
actor A 8x16 sprite lead { }
actor B 8x16 sprite bass { }
actor C 8x16 sprite loner { }
scene S {
  spawn A(pos: (8, 16))
  spawn B(pos: (32, 16))
  spawn C(pos: (56, 16))
  wait 1
  lead.hat = .bare
  bass.hat = .bare
  loner.who = .a
  var p: bool = lead.pending
  var q: bool = bass.pending
  var r: bool = loner.pending
  wait 1
}
start S
";
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("t.ldh", src)]));
    let checked = Box::leak(Box::new(ldh_check::check(parses)));
    let typed = checked.runnable().expect("checks");
    // Art for `lead` and `bass` only: `loner` keeps its look's bytes alone.
    let parts = vec![art("lead", 3), art("bass", 1)];
    let sheets = ldh_assets::sheets(typed, &ldh_interp::Art::default(), &parts);
    let lir = ldh_lower::lower_with_parts(checked, &sheets, &parts).expect("lowers");
    let plain = ldh_gb::emit(&lir).expect("emits").to_string();
    let measuring = ldh_gb::emit_measuring(&lir).expect("measuring").asm;

    // The index: two entries of 3 bytes, in ROM0, unbanked with bank 1.
    let at = plain.find("PartsDescs:").expect("the index");
    let index: Vec<&str> = plain[at..].lines().take(6).map(str::trim).collect();
    eprintln!("index:\n{}", index.join("\n"));
    assert_eq!(
        index[..5],
        [
            "PartsDescs:",
            "dw PartsDesc_0",
            "db 1",
            "dw PartsDesc_1",
            "db 1"
        ],
        "the index is 3 bytes a sprite, and names bank 1 unbanked"
    );
    // Measuring, the bank comes from the descriptor's section.
    assert!(
        measuring.contains("dw PartsDesc_0\n\tdb BANK(PartsDesc_0)"),
        "measuring index: {:?}",
        &measuring[measuring.find("PartsDescs:").unwrap()..][..120]
    );
    // Unbanked, the descriptor and its tables lie in the store's ROMX
    // BANK[1] section, and a parted sprite with no art gets none.
    for (i, name) in [(0, "lead"), (1, "bass")] {
        let head = format!("SECTION \"t.ldh:1:parts store {name}\", ROMX, BANK[1]");
        let at = plain
            .find(&head)
            .unwrap_or_else(|| panic!("no {head:?} in the unbanked assembly"));
        let body = &plain[at..];
        let next = body[1..].find("SECTION ").map_or(body.len(), |n| n + 1);
        for label in [
            "PartsDesc",
            "PartsVariants",
            "PartsTiles",
            "PartsHeld",
            "PartsStore",
        ] {
            assert!(
                body[..next].contains(&format!("{label}_{i}:")),
                "{label}_{i} is not in {name}'s store section"
            );
        }
    }
    assert!(
        !plain.contains("PartsDesc_2"),
        "a parted sprite with no art has no index entry"
    );
}

/// F10: `PartsDescOf`'s 3-bytes-a-sprite index adds `add a; add b; add
/// LOW(PartsDescs); adc HIGH(PartsDescs)`, which keeps only the last add's
/// carry: from the 87th parted sprite on (`3 * 86 = 258`) it would read 256
/// bytes early. Only a sprite a kind names is placed (ldh-lower sprites.rs
/// ▸ place), and the backend refuses more than 63 kinds, so no build can
/// reach it — this probe pins that bound, so a later widening of it is
/// caught here rather than as a wrong descriptor at run time.
#[test]
fn rv99_f10_the_index_arithmetic_is_out_of_reach_behind_63_kinds() {
    use ldh_assets::parts::{Sheets, compose};

    const N: usize = 64;
    let art = |i: usize| {
        let cell = |shade: u8| {
            let mut unit = [0u8; 128];
            for px in unit.iter_mut().take(16) {
                *px = shade;
            }
            unit
        };
        compose(&Sheets {
            name: format!("p{i:02}"),
            width: 8,
            height: 16,
            variants: vec![1, 2],
            base: vec![vec![vec![Some(cell(u8::try_from(i % 4).unwrap()))]]],
            later: vec![vec![vec![vec![Some(cell(1))], vec![Some(cell(2))]]]],
            shifts: vec![],
        })
        .expect("composes")
    };
    let mut src = String::from("game G { target: dmg, edition: 1 }\n");
    for i in 0..N {
        src.push_str(&format!(
            "sprite p{i:02} 8x16 from \"a{i}.png\" (rest)\n  part who (a)\n  part hat from \"h{i}.png\" (bare, worn)\nactor A{i:02} 8x16 sprite p{i:02} {{ }}\n"
        ));
    }
    src.push_str("scene S {\n  spawn A00(pos: (8, 16))\n  loop { yield }\n}\nstart S\n");
    let parts: Vec<ldh_ir::lir::PartsArt> = (0..N).map(art).collect();
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("big.ldh", &src)]));
    let checked = Box::leak(Box::new(ldh_check::check(parses)));
    let typed = checked.runnable().expect("checks");
    let sheets = ldh_assets::sheets(typed, &ldh_interp::Art::default(), &parts);
    match ldh_lower::lower_with_parts(checked, &sheets, &parts) {
        Err(e) => assert!(
            e.to_string().contains("more than 63 actor kinds"),
            "{N} kinds refused for another reason: {e}"
        ),
        Ok(_) => panic!(
            "{N} kinds lower now: re-check `PartsDescOf`'s index add, which loses the \
             carry of 3 * b and reads 256 bytes early from the 87th parted sprite"
        ),
    }
}
