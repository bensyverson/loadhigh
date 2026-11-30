//! A starved part stream on the ROM against the interpreter (04 §7 ▸ Sprite
//! parts, Revision 2000; issue Sioh0s; the interpreter's twin is ldh-interp's
//! rv_stream_probes.rs). Each program dresses a parted sprite and then keeps
//! its stream from running for a long run. Every boundary's record (the
//! `display` counts, and `pending` through a var) and the tiles left in the
//! sprite's look word must agree, with no unallowed tear, every part must
//! land, and the sprite on screen at the end must be the interpreter's.

use std::path::Path;

use ldh_ir::{Input, TraceRecord};
use ldh_oracle::compare;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, read_memory, run_rom_observed};

use crate::built_roms::build;
use crate::rv114_probes::{must_agree, ticks};
use crate::rv168_probes::shot;
use crate::sprite_parts_rom::{hat, lead};
use crate::support::{gbcli, workdir};

/// Two tiles, a blank and a striped wall.
fn tiles() -> String {
    let row = "........3.3.3.3.\n";
    format!(
        "format gbcli-pixels 1\ncolor . #ffffff\ncolor 3 #000000\nsize 16 8\nrows 0 0\n{}",
        row.repeat(8)
    )
}

const SPRITE: &str = "sprite lead 8x32 from \"lead.pixels\" (rest, sing)\n  \
     part who (a, b)\n  part hat from \"hat.pixels\" (cap, bare)\n\
     actor Singer 8x32 sprite lead { }\n\
     var waiting: bool = false\nvar n: u8 = 0\n";

/// A program whose scene spawns a Singer, dresses both of `lead`'s parts at
/// tick 2 and then runs `each` every tick; `waiting` copies `lead.pending`
/// as each tick reads it. `scene` is the scene's heading.
fn program(head: &str, scene: &str, before: &str, each: &str) -> String {
    format!(
        "game P {{ target: dmg, edition: 1 }}\n{head}{SPRITE}\
         scene {scene} {{\n{before}  spawn Singer(pos: (16, 24))\n  \
         every frame {{ waiting = lead.pending }}\n  wait 2\n  \
         lead.who = .b\n  lead.hat = .bare\n  \
         loop {{\n{each}    n +%= 1\n    yield\n  }}\n}}\nstart S\n"
    )
}

/// A program whose scene B, entered seamlessly and newly holding `lead`,
/// assigns its hat in its first tick and then runs `each` every tick.
fn entering(head: &str, before: &str, each: &str) -> String {
    format!(
        "game P {{ target: dmg, edition: 1 }}\n{head}{SPRITE}\
         scene A {{\n  wait 2\n  goto B seamless\n}}\n\
         scene B {{\n{before}  spawn Singer(pos: (16, 24))\n  \
         every frame {{ waiting = lead.pending }}\n  lead.hat = .bare\n  \
         loop {{\n{each}    n +%= 1\n    yield\n  }}\n}}\nstart A\n"
    )
}

/// What a run gave: the records both executors agreed on, and the ROM's
/// object tile data at each boundary.
struct Agreed {
    records: Vec<TraceRecord>,
    objects: Vec<Vec<u8>>,
}

impl Agreed {
    /// The first record from which `waiting` stays false.
    fn landed_at(&self) -> usize {
        let last = self
            .records
            .iter()
            .rposition(|r| r.vars["waiting"] != 0)
            .expect("something waited");
        last + 1
    }

    fn blocked(&self) -> u32 {
        self.records
            .last()
            .unwrap()
            .display
            .as_ref()
            .unwrap()
            .blocked
    }

    fn tear(&self) -> u32 {
        self.records.last().unwrap().display.as_ref().unwrap().tear
    }
}

/// The pixels of the Singer's 8 x 32 at (16, 24).
fn singer(shades: &[u8]) -> Vec<u8> {
    (24..56)
        .flat_map(|y| shades[y * 160 + 16..y * 160 + 24].to_vec())
        .collect()
}

/// `source` run `ticks` ticks on both executors, which must agree. None
/// without gbcli or RGBDS.
fn agree(name: &str, source: &str, ticks: u32) -> Option<Agreed> {
    let bin = gbcli()?;
    let work = workdir("parts_starve", name);
    std::fs::write(work.join("lead.pixels"), lead()).unwrap();
    std::fs::write(work.join("hat.pixels"), hat()).unwrap();
    std::fs::write(work.join("ts.pixels"), tiles()).unwrap();
    let parses = vec![ldh_syntax::check("p.ldh", source)];
    let checked = ldh_check::check(&parses);
    let typed = checked
        .runnable()
        .unwrap_or_else(|| panic!("{name}: {:?}\n{source}", checked.diagnostics));
    let plan = ldh_assets::plan(typed, Path::new(&work));
    let art = ldh_assets::convert(&bin, &plan, &work.join("art")).expect("art converts");
    let parts = ldh_assets::parts::parts(typed, &art).expect("composes");
    let sheets = ldh_assets::sheets(typed, &art, &parts);
    let lir = crate::built_roms::optimized(
        ldh_lower::lower_with_parts(&checked, &sheets, &parts).expect("lowers"),
    );
    let layout = ldh_lower::layout_map(&lir);
    let asm = ldh_gb::emit(&lir).expect("emits");
    let rom = build(&bin, &work, name, &asm)?;
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let rplan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let word = lir
        .looks
        .iter()
        .find(|l| l.sprite == "lead")
        .expect("the look word")
        .word;

    let mut placement = ldh_interp::Placement::default();
    let a = typed.assets.iter().find(|a| a.name == "lead").unwrap();
    for (i, part) in a.parts.iter().enumerate() {
        placement
            .part_tiles
            .insert(("lead".into(), part.name.clone()), parts[0].part_tiles(i));
    }
    placement.parts.insert("lead".into(), parts[0].clone());
    placement.holds = ldh_lower::holds(&checked).expect("holds");

    let input = Input {
        ticks,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
    // The look word's two bytes of tiles left, a part each, and the
    // sprite's tiles.
    let mut left = Vec::new();
    let mut objects = Vec::new();
    let records = run_rom_observed(&mut serve, &rplan, &input, &mut |_, serve| {
        let bytes = read_memory(serve, word, 4)?;
        left.push(u32::from(bytes[2]) + u32::from(bytes[3]));
        objects.push(read_memory(serve, 0x8000, 256)?);
        Ok(())
    })
    .unwrap_or_else(|e| panic!("{name}: the ROM did not run: {e}"));

    let mut i = ldh_interp::Interp::new(&checked).unwrap();
    i.set_placement(placement);
    let mut shape = ldh_interp::TraceShape::from_layout(&layout);
    shape.stream = true;
    i.set_shape(shape);
    let mut ours = Vec::new();
    let mut ours_left = Vec::new();
    for _ in 0..records.len() {
        i.tick(&[]).unwrap_or_else(|e| panic!("{name}: {e}"));
        let r = i.record();
        ours_left.push(r.stream.as_ref().unwrap().tiles);
        ours.push(r);
    }
    let verdict = compare(&ours, &records, &rplan.scope(), "rom");
    assert!(verdict.agrees(), "{name} diverges:\n{verdict}");
    for path in ["vars.waiting", "display.blocked", "display.tear"] {
        assert!(
            rplan.scope().fields.contains(path),
            "{name}: {path} is not compared"
        );
    }
    // The ROM's run has one boundary past the records, the last drain's.
    assert_eq!(
        left[..ours_left.len()],
        ours_left,
        "{name}: tiles left by tick"
    );
    assert_eq!(ours_left.last(), Some(&0), "{name}: everything landed");

    // The picture is still by now, so which frame the shot takes is no
    // matter.
    let got = shot(&mut serve, &work, "end");
    assert!(
        singer(&got) == singer(&i.frame(&art).shades),
        "{name}: the sprite at the end"
    );
    Some(Agreed {
        records: ours,
        objects,
    })
}

fn skipped() {
    eprintln!("skipped: no gbcli or no RGBDS");
}

const SOUND: &str = "use std.sound\n";
const STRIKE: &str = "    sound.pulse(.one, sound.Tone(), sound.pitch(24))\n";

/// A note struck every tick: a unit goes in a frame of its own at every
/// fourth starved tick.
#[test]
fn a_note_every_tick_lands_the_parts_on_both() {
    let src = program(SOUND, "S", "  voices all\n", STRIKE);
    let Some(run) = agree("starve-strike", &src, 90) else {
        return skipped();
    };
    assert!(run.blocked() > 1, "forced frames ran");
    assert!(run.landed_at() < 60, "landed at {}", run.landed_at());
    assert_eq!(run.tear(), 0);
}

/// A map to write cells of.
const MAP: &str = "tiles ts from \"ts.pixels\" (empty, wall)\n\
     map m cell 8 ram legend { '.': empty } \"\"\"\n\
     ....................\n....................\n....................\n\
     ....................\n....................\n....................\n\
     ....................\n....................\n....................\n\
     ....................\n....................\n....................\n\
     ....................\n....................\n....................\n\
     ....................\n....................\n....................\n\
     \"\"\"\n";

/// `rows` one-cell writes a tick down column 19.
fn cells(rows: u8) -> String {
    format!(
        "    for r in 0..{rows} {{\n      \
         if n & 1 == 0 {{ settile(m, 19, r, ts.wall) }} else {{ settile(m, 19, r, ts.empty) }}\n    }}\n"
    )
}

/// Fifteen cells leave no room under B.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_writes_that_leave_no_room_land_the_parts_on_both() {
    let src = program(MAP, "S", "  map m\n", &cells(15));
    let Some(run) = agree("starve-room", &src, 150) else {
        return skipped();
    };
    assert!(run.blocked() > 1, "forced frames ran");
    assert!(run.landed_at() < 60, "landed at {}", run.landed_at());
    assert_eq!(run.tear(), 0);
}

/// Fourteen cells, a unit and the header charge exactly B: the fullest drain
/// a streaming tick makes, the unit's bytes the last it writes. A byte the
/// display refused would leave video memory unlike a quiet run's at the
/// same boundary.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_drain_of_exactly_b_with_a_unit_lands_every_byte() {
    let full = program(MAP, "S", "  map m\n", &cells(14));
    let quiet = program(MAP, "S", "  map m\n", "");
    let Some(full) = agree("starve-full", &full, 40) else {
        return skipped();
    };
    let quiet = agree("starve-quiet", &quiet, 40).expect("ran above");
    assert_eq!(full.blocked(), 0, "room for a unit every tick");
    assert_eq!(full.tear(), 0);
    let changes = quiet.objects.windows(2).filter(|w| w[0] != w[1]).count();
    assert!(changes >= 3, "the units show in video memory: {changes}");
    for (tick, (a, b)) in full.objects.iter().zip(&quiet.objects).enumerate() {
        assert!(a == b, "boundary {tick}: video memory differs");
    }
}

/// Both at once: a note every tick and no room.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_notes_over_full_writes_land_the_parts_on_both() {
    let each = format!("{STRIKE}{}", cells(15));
    let src = program(
        &format!("{SOUND}{MAP}"),
        "S",
        "  voices all\n  map m\n",
        &each,
    );
    let Some(run) = agree("starve-both", &src, 90) else {
        return skipped();
    };
    assert!(run.blocked() > 1, "forced frames ran");
    assert_eq!(run.tear(), 0);
}

/// A scene that tears on purpose, its backlog never empty by itself: the
/// forced frames drain it first, and the tears both sides count agree.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_lasting_backlog_still_lands_the_parts_on_both() {
    let each = "    for r in 0..15 {\n      settile(m, 0, r, ts.wall)\n      \
                settile(m, 19, r, ts.wall)\n    }\n";
    let src = program(MAP, "S allow tear", "  map m\n", each);
    let Some(run) = agree("starve-backlog", &src, 90) else {
        return skipped();
    };
    assert!(run.tear() > 0, "the scene tears");
    assert!(run.landed_at() < 60, "landed at {}", run.landed_at());
}

/// A seamless entry whose every tick stops a note and leaves no room: the
/// entry's part and the assignment's land through forced frames, which
/// follow the order of `SeamTick`'s moves.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_seamless_entry_that_starves_lands_the_parts_on_both() {
    let each = format!("    sound.stop(.pulse1)\n{}", cells(15));
    let src = entering(&format!("{SOUND}{MAP}"), "  voices all\n  map m\n", &each);
    let Some(run) = agree("starve-seam", &src, 90) else {
        return skipped();
    };
    assert!(run.blocked() > 1, "forced frames ran");
    assert!(run.landed_at() < 60, "landed at {}", run.landed_at());
    assert_eq!(run.tear(), 0);
}

/// A faded cut's armed tick lands with the display off but starts with it
/// on: the cartridge takes a due frame there, and so must the interpreter.
/// Four stops count to the limit, and the next tick is the cut's armed one.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_due_frame_in_a_faded_cuts_armed_tick_agrees() {
    let src = format!(
        "game P {{ target: dmg, edition: 1 }}\n{SOUND}{SPRITE}\
         scene S {{\n  voices all\n  spawn Singer(pos: (16, 24))\n  \
         every frame {{ waiting = lead.pending }}\n  wait 2\n  \
         lead.who = .b\n  lead.hat = .bare\n  \
         for i in 0..3 {{\n    sound.stop(.pulse1)\n    yield\n  }}\n  \
         sound.stop(.pulse1)\n  cut fade 1 {{ n = 1 }}\n  \
         loop {{ yield }}\n}}\nstart S\n"
    );
    let Some(run) = agree("starve-armed", &src, 30) else {
        return skipped();
    };
    assert_eq!(run.blocked(), 1, "the armed tick's frame");
}

/// A part assigned in a cut's body is written at once on both, whether
/// what an earlier tick assigned has landed or still waits.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_part_assigned_in_a_cut_body_agrees() {
    for (name, wait, cut) in [
        ("cutbody", 3, "cut"),
        ("cutbody-fade", 3, "cut fade 1"),
        ("cutbody-waiting", 0, "cut"),
    ] {
        let wait = if wait > 0 {
            format!("  wait {wait}\n")
        } else {
            String::new()
        };
        let src = format!(
            "game P {{ target: dmg, edition: 1 }}\n{SPRITE}\
             scene S {{\n  spawn Singer(pos: (16, 24))\n  \
             every frame {{ waiting = lead.pending }}\n  wait 2\n  \
             lead.who = .b\n  lead.hat = .bare\n{wait}  \
             {cut} {{ lead.hat = .cap }}\n  loop {{ yield }}\n}}\nstart S\n"
        );
        if agree(name, &src, 30).is_none() {
            return skipped();
        }
    }
}

/// A cut's body that queues more than the ring holds lands it all with the
/// display off on both: no drain is counted.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cut_body_that_overfills_the_queue_agrees() {
    let rows = vec![".".repeat(20); 18].join("\n");
    let src = format!(
        "game P {{ target: dmg, edition: 1 }}\ntiles ts (empty, wall)\n\
         map m cell 8 ram legend {{ '.': empty }} \"\"\"\n{rows}\n\"\"\"\n\
         var n: u8 = 0\n\
         scene S {{\n  map m\n  wait 2\n  \
         cut {{\n    for r in 0..18 {{\n      for c in 0..20 {{ settile(m, c, r, ts.wall) }}\n    }}\n  }}\n  \
         n = 1\n  loop {{ yield }}\n}}\nstart S\n"
    );
    must_agree("cutbody-overfill", &src, &ticks(20));
}

/// A program whose scene A shows the Singer, dresses it and strikes twice,
/// then changes to B by `goto`, with `b` as B's body. Every tick of both
/// scenes after the dressing stops a note.
fn leaving(goto: &str, b: &str) -> String {
    format!(
        "game P {{ target: dmg, edition: 1 }}\n{SOUND}{SPRITE}\
         scene A {{\n  voices all\n  spawn Singer(pos: (16, 24))\n  \
         every frame {{ waiting = lead.pending }}\n  wait 2\n  \
         lead.who = .b\n  lead.hat = .bare\n  \
         sound.stop(.pulse1)\n  wait 1\n  sound.stop(.pulse1)\n  wait 1\n  \
         {goto}\n}}\n\
         scene B {{\n  voices all\n{b}  \
         loop {{\n    sound.stop(.pulse1)\n    yield\n  }}\n}}\nstart A\n"
    )
}

/// What waits for a sprite a seamless change keeps goes on waiting, and its
/// count with it: the ROM's `PartsSeamless` asks again whether anything
/// does.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_wait_a_seamless_change_keeps_still_lands_on_both() {
    let b = "  spawn Singer(pos: (16, 24))\n  every frame { waiting = lead.pending }\n";
    let src = leaving("goto B seamless", b);
    let Some(run) = agree("starve-keep", &src, 90) else {
        return skipped();
    };
    assert!(run.blocked() > 1, "forced frames ran");
    assert!(run.landed_at() < 60, "landed at {}", run.landed_at());
}

/// What waits for a sprite the new scene does not hold is dropped and its
/// count with it: no frame is forced for nothing.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_wait_a_change_drops_forces_no_frame_on_both() {
    let b = "  every frame { waiting = false }\n";
    for (name, goto) in [("starve-drop", "goto B seamless"), ("starve-cut", "goto B")] {
        let Some(run) = agree(name, &leaving(goto, b), 40) else {
            return skipped();
        };
        assert_eq!(run.blocked(), 0, "{name}: nothing waits in B");
    }
}

/// Suspected F4: a second part assigned while the entry's first still waits
/// is queued on top of it on both.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_second_part_over_a_seamless_entry_agrees() {
    let src = entering("", "", "");
    let Some(run) = agree("starve-f4", &src, 20) else {
        return skipped();
    };
    assert!(run.landed_at() < 20);
}
