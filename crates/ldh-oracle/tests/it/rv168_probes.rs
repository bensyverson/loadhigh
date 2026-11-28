//! Review rv168's probes: sprite parts across a seamless change, and race
//! `finally` agreement cases the committed tests leave out.

use gbcli_protocol::{Op, PixelsArgs, RunArgs, ShotArgs, ShotReadArgs};
use ldh_ir::Input;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::rv121_probes::shades_of;
use crate::sprite_parts_rom::{hat, lead};
use crate::support::{gbcli, workdir};

/// `source` on both executors with the parts placement ldh-lower gives;
/// for each of `at` (ticks from power-on), the pixels that differ.
pub(crate) fn parts_run(name: &str, source: &'static str, at: &[u32]) -> Option<Vec<(u32, usize)>> {
    let bin = gbcli()?;
    let work = workdir("rv168", name);
    std::fs::write(work.join("lead.pixels"), lead()).unwrap();
    std::fs::write(work.join("hat.pixels"), hat()).unwrap();
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("p.ldh", source)]));
    let checked = Box::leak(Box::new(ldh_check::check(parses)));
    let typed = checked.runnable().expect("checks");
    let plan = ldh_assets::plan(typed, &work);
    let art = ldh_assets::convert(&bin, &plan, &work.join("art")).expect("art converts");
    let parts = ldh_assets::parts::parts(typed, &art).expect("composes");
    let sheets = ldh_assets::sheets(typed, &art, &parts);
    let lir = crate::built_roms::optimized(
        ldh_lower::lower_with_parts(checked, &sheets, &parts).expect("lowers"),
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
    placement.holds = ldh_lower::holds(checked).expect("holds");
    eprintln!("holds: {:?}", placement.holds);
    let mut interp = ldh_interp::Interp::new(checked).unwrap();
    interp.set_placement(placement);

    let mut out = Vec::new();
    for &ticks in at {
        while interp.ticks() < ticks {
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
        assert_eq!(got.len(), want.shades.len());
        let n = got.iter().zip(&want.shades).filter(|(g, i)| g != i).count();
        out.push((ticks, n));
    }
    Some(out)
}

/// The ROM's screen after one more frame, as shades. After `run_rom` on a
/// layout with `$display`, this is the input's last tick: that run stops one
/// boundary later, past the requested tick's take, so the next frame drawn
/// is the requested tick's. Adding frames before this shot would run later
/// ticks and compare their pictures instead.
pub(crate) fn shot(serve: &mut Serve, work: &std::path::Path, tag: &str) -> Vec<u8> {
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

/// Scene S holds no actor showing `lead`, so its assignment sets the
/// look's byte alone; a seamless `goto T`, which holds it, then shows the
/// sprite. The interpreter's seamless start (parts.rs ▸ set_started)
/// takes the slots T newly holds as loaded under the look now (hat off);
/// the ROM's (PartsSeamless) loads nothing, so its slots still hold the
/// power-on look (hat on).
const SEAMLESS: &str = "game P { target: dmg, edition: 1 }
sprite lead 8x32 from \"lead.pixels\" (rest, sing)
  part who (a, b)
  part hat from \"hat.pixels\" (cap, bare)
actor Singer 8x32 sprite lead { }
scene S {
  wait 2
  lead.hat = .bare
  wait 2
  goto T seamless
}
scene T {
  spawn Singer(pos: (16, 24))
  loop { yield }
}
start S
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv168_a_seamless_change_into_a_scene_newly_holding_a_parted_sprite_agrees() {
    let Some(out) = parts_run("parts-seamless", SEAMLESS, &[8, 12]) else {
        eprintln!("skipped: no gbcli or no RGBDS");
        return;
    };
    assert!(
        out.iter().all(|&(_, n)| n == 0),
        "pixels differing: {out:?}"
    );
}

/// Two kinds in two groups, spawned in the order opposite to their
/// declaration, each killed by its own handler in one tick, then (B
/// again) aborted by a scene change: phase 5 runs their `finally` bodies
/// in group then slot order on both sides (ROM: the kill loop in the
/// scene's group order, scene_aborts sorted by group).
const FIN_ORDER: &str = r#"game FinOrder { target: dmg, edition: 1 }
var order: u16 = 0
actor A 8x8 {
  on press a { kill }
  race {
    wait 90
  } with {
    wait 99
  } finally {
    order = order * 4 + 1
  }
}
actor B 8x8 {
  id: u8 = 2
  on press a { kill }
  race {
    wait 90
  } with {
    wait 99
  } finally {
    order = order * 4 + id as u16
  }
}
scene S {
  spawn B()
  spawn A()
  spawn B(id: 3)
  on press b { goto S }
  loop { yield }
}
start S
"#;

#[test]
fn rv168_phase_5_finally_order_across_groups_agrees() {
    crate::rv114_probes::must_agree(
        "rv168-fin-order",
        FIN_ORDER,
        r#"{"ticks": 12, "keys": [[3, ["b"]], [4, []], [7, ["a"]], [8, []]], "pokes": []}"#,
    );
}

/// A `par` with a `finally` in a pooled kind: slot 1's first branch ends
/// first and its later one waits when a kill aborts it (the count byte
/// still set, so phase 5 runs the `finally`); slot 2's later branch ends
/// first and its first ends the `par` at the join, which then loops; a
/// race with a `finally` nested in the later branch reads its local.
const PAR_FIN: &str = r#"game ParFin { target: dmg, edition: 1 }
var f: u16 = 0
var j: u16 = 0
actor K 8x8 {
  id: u8 = 0
  on press a { if id == 1 { kill } }
  loop {
    par {
      wait id * 2
      j += 1
    } with {
      let q = id
      race {
        wait 5
      } with {
        wait 7
      } finally {
        f += q as u16 * 7
      }
      j += 10
    } finally {
      f = f * 2 + id as u16
    }
    yield
  }
}
pool ks: K[2]
scene S {
  spawn K(id: 1) in ks
  spawn K(id: 4) in ks
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv168_a_pars_finally_at_the_join_and_in_phase_5_agrees() {
    crate::rv114_probes::must_agree(
        "rv168-par-fin",
        PAR_FIN,
        r#"{"ticks": 30, "keys": [[4, ["a"]], [5, []]], "pokes": []}"#,
    );
}

/// A part's stream split across ticks by a tick's text leaving little
/// room (Errata 176: "Not exercised"), and an assignment of the other
/// part while the first still streams, so later tiles land under a new
/// look; and a re-assignment that restarts the waiting count.
const SPLIT: &str = "game P { target: dmg, edition: 1 }
sprite lead 8x32 from \"lead.pixels\" (rest, sing)
  part who (a, b)
  part hat from \"hat.pixels\" (cap, bare)
actor Singer 8x32 sprite lead { }
actor Boss 8x32 sprite lead { }
scene S {
  spawn Singer(pos: (16, 24))
  spawn Boss(pos: (61, 30), frame: lead.sing, flip: true)
  wait 2
  lead.who = .b
  text \"ABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJ\" at (0, 0)
  yield
  text \"ABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJ\" at (0, 6)
  lead.hat = .bare
  yield
  lead.who = .a
  text \"ABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJABCDEFGHIJ\" at (0, 12)
  loop { yield }
}
start S
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv168_a_parts_stream_split_across_ticks_agrees() {
    let Some(out) = parts_run("parts-split", SPLIT, &[3, 4, 5, 6, 7, 8, 9, 10]) else {
        eprintln!("skipped: no gbcli or no RGBDS");
        return;
    };
    assert!(
        out.iter().all(|&(_, n)| n == 0),
        "pixels differing: {out:?}"
    );
}

/// The control: the same change with no assignment in S agrees, so the
/// difference above is the look the seamless start takes as loaded.
const SEAMLESS_CONTROL: &str = "game P { target: dmg, edition: 1 }
sprite lead 8x32 from \"lead.pixels\" (rest, sing)
  part who (a, b)
  part hat from \"hat.pixels\" (cap, bare)
actor Singer 8x32 sprite lead { }
scene S {
  wait 2
  wait 2
  goto T seamless
}
scene T {
  spawn Singer(pos: (16, 24))
  loop { yield }
}
start S
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv168_control_a_seamless_change_with_the_power_on_look_agrees() {
    let Some(out) = parts_run("parts-seamless-control", SEAMLESS_CONTROL, &[8, 12]) else {
        eprintln!("skipped: no gbcli or no RGBDS");
        return;
    };
    assert!(
        out.iter().all(|&(_, n)| n == 0),
        "pixels differing: {out:?}"
    );
}
