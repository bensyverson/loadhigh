//! A parted sprite wearing and changing parts on the ROM against the
//! interpreter, tick for tick (04 §7 ▸ Sprite parts; leaf 1gx7cK,
//! criterion Ds3): mid-scene assignments stream the part's slots through
//! the write queue at the stream's share, each tile under the look when it
//! is queued, `pending` true until they land, and the screen equals the
//! interpreter's frame after every tick. The interpreter's placement holds
//! the composed art, each part's tiles and the scenes that hold the
//! sprite, from ldh-lower's `holds`, the table the ROM reads (question 803
//! (a)).

use gbcli_protocol::{Op, PixelsArgs, RunArgs, ShotArgs, ShotReadArgs};
use ldh_ir::Input;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::rv121_probes::shades_of;
use crate::sprite_parts_rom::{hat, lead};
use crate::support::{gbcli, workdir};

/// A Singer whose hat comes off, whose creature changes, whose hat goes
/// back on once the change has landed (`pending`), and whose creature is
/// set back by a number turned into a variant; a Boss showing the same
/// sprite, so two actors show the one look.
const SOURCE: &str = "game P { target: dmg, edition: 1 }
sprite lead 8x32 from \"lead.pixels\" (rest, sing)
  part who (a, b)
  part hat from \"hat.pixels\" (cap, bare)
actor Singer 8x32 sprite lead { }
actor Boss 8x32 sprite lead { }
var n: u8 = 0
scene S {
  spawn Singer(pos: (16, 24))
  spawn Boss(pos: (61, 30), frame: lead.sing, flip: true)
  wait 2
  lead.hat = .bare
  wait 3
  lead.who = .b
  wait until !lead.pending
  lead.hat = .cap
  wait 1
  lead.hat = .bare
  lead.hat = .cap
  wait 4
  lead.who = n as lead.Who
  wait 2
  lead.hat = .bare
  wait 2
  lead.who = .b
  goto T
}
scene T {
  spawn Singer(pos: (30, 40))
  lead.who = .a
  wait 3
  lead.hat = .cap
  loop { yield }
}
start S
";

/// The ticks compared one after another, each from 1: scene S up to its
/// `goto`'s tick, 18 with the stream's one unit a tick (04 §7 ▸ Sprite
/// parts, Revision 1964).
const TICKS: u32 = 14;

/// Ticks past the `goto` compared from power-on each: T's look loaded
/// whole by the cut (`who` = b queued before the goto, the scene start
/// loading every slot), then `who` = a in T's first tick with the display
/// off, then the hat streamed in T (14 tiles, seven ticks at one unit).
const AFTER: [u32; 3] = [21, 24, 31];

/// What a run of `SOURCE` gives: per tick, the pixels that differ, as
/// `(tick, count, first (x, y, interpreter, ROM))`, and the interpreter's
/// frames' shades.
type Run = (Vec<(u32, usize, (u32, u32, u8, u8))>, Vec<Vec<u8>>);

/// `SOURCE` on both executors, the interpreter's placement holding
/// `holds` (the scenes that hold each sprite).
fn run(name: &str, mutate_holds: bool) -> Option<Run> {
    let bin = gbcli()?;
    let work = workdir("parts", name);
    std::fs::write(work.join("lead.pixels"), lead()).unwrap();
    std::fs::write(work.join("hat.pixels"), hat()).unwrap();
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("p.ldh", SOURCE)]));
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
    let rom = build(&bin, &work, name, &asm)?;
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();

    let mut placement = ldh_interp::Placement::default();
    let a = typed.assets.iter().find(|a| a.name == "lead").unwrap();
    for (i, part) in a.parts.iter().enumerate() {
        placement
            .part_tiles
            .insert(("lead".into(), part.name.clone()), parts[0].part_tiles(i));
    }
    placement.parts.insert("lead".into(), parts[0].clone());
    placement.holds = ldh_lower::holds(&checked).expect("holds");
    assert!(placement.holds.contains(&("S".into(), "lead".into())));
    if mutate_holds {
        placement.holds.clear();
    }
    let mut interp = ldh_interp::Interp::new(&checked).unwrap();
    interp.set_placement(placement);

    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
    let input = Input {
        ticks: 1,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    // run_rom stops as tick 1's boundary writes wTicks; each frame after
    // shows what the tick before it published (pong_sprites.rs).
    run_rom(&mut serve, &plan, &input).unwrap();
    let mut differ = Vec::new();
    let mut frames = Vec::new();
    for tick in 1..=TICKS {
        interp.tick(&[]).unwrap();
        let want = interp.frame(&art);
        let got = shot(&mut serve, &work, &tick.to_string());
        assert_eq!(got.len(), want.shades.len());
        let diffs = diff(&got, &want);
        if let Some(&first) = diffs.first() {
            differ.push((tick, diffs.len(), first));
        }
        frames.push(want.shades.clone());
    }
    for ticks in AFTER {
        while interp_ticks(&interp) < ticks {
            interp.tick(&[]).unwrap();
        }
        let want = interp.frame(&art);
        let session = format!("{name}-{ticks}");
        let mut serve = Serve::start(&bin, &work, Some((&session, &rom))).unwrap();
        let input = Input {
            ticks,
            keys: Vec::new(),
            pokes: Vec::new(),
        };
        run_rom(&mut serve, &plan, &input).unwrap();
        let got = shot(&mut serve, &work, &format!("after-{ticks}"));
        let diffs = diff(&got, &want);
        if let Some(&first) = diffs.first() {
            differ.push((ticks, diffs.len(), first));
        }
        frames.push(want.shades.clone());
    }
    Some((differ, frames))
}

/// The ticks the interpreter has run.
fn interp_ticks(i: &ldh_interp::Interp<'_>) -> u32 {
    i.ticks()
}

/// The pixels where the ROM's `got` differs from the interpreter's frame.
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

/// Every tick's screen agrees, and the look changes on screen: the hat's
/// removal, the creature's change and the hat's return each show.
#[test]
fn a_parted_sprite_wearing_and_changing_parts_agrees_tick_for_tick() {
    let Some((differ, frames)) = run("parts-stream", false) else {
        eprintln!("skipped: no gbcli or no RGBDS");
        return;
    };
    let changes = frames.windows(2).filter(|w| w[0] != w[1]).count();
    assert!(
        changes >= 4,
        "the look changes on screen: {changes} changes"
    );
    assert!(differ.is_empty(), "ticks that differ: {differ:?}");
}

/// Leaf dxb8Ne: a tick with no tile waiting to stream does not scan the
/// sprites' parts (parts.asm ▸ PartsStep's `PT_BUSY`). `PartsStep`'s cost
/// in tick 40, long after the last tile landed, is a few M-cycles (the
/// flag's test and return); it was the scan of every part (517 M for
/// this one sprite, and four parted sprites
/// of fifteen parts cost the music app 2,586 M a tick).
#[test]
fn a_tick_with_no_tile_waiting_does_not_scan_the_parts() {
    use gbcli_protocol::ProfileArgs;
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli or no RGBDS");
        return;
    };
    let name = "parts-idle";
    let work = workdir("parts", name);
    std::fs::write(work.join("lead.pixels"), lead()).unwrap();
    std::fs::write(work.join("hat.pixels"), hat()).unwrap();
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("p.ldh", SOURCE)]));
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
    let Some(rom) = build(&bin, &work, name, &asm) else {
        return;
    };
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
    serve.call(Op::Run(plan.ready())).unwrap();
    let mut cost = None;
    for tick in 0..=40 {
        let mut args = plan.boundary(tick, Vec::new(), &[]).unwrap();
        args.read = Vec::new();
        if tick == 40 {
            args.profile = Some(ProfileArgs { top: None });
        }
        let made = serve.call(Op::Run(args)).unwrap();
        if tick == 40 {
            cost = made
                .profile
                .expect("a profile")
                .routines
                .into_iter()
                .find(|r| r.name.as_deref() == Some("PartsStep"))
                .map(|r| r.inclusive_t / 4);
        }
    }
    let cost = cost.expect("PartsStep ran in the tick");
    assert!(cost < 40, "PartsStep took {cost} M in an idle tick");
}

/// The mutation: an interpreter told no scene holds the sprite streams
/// nothing, its slots unchanged until a cut, and the ROM, which streams,
/// then differs, so the comparison above sees the stream.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_interpreter_that_streams_nothing_differs_from_the_rom() {
    let Some((differ, _)) = run("parts-stream-mutant", true) else {
        eprintln!("skipped: no gbcli or no RGBDS");
        return;
    };
    assert!(!differ.is_empty(), "the ROM's stream shows on screen");
}
