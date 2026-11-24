//! Review rv172's probes: the drawn look across a seamless start into a
//! scene newly holding a parted sprite, every tick of its stream, and a
//! part change behind it.

use crate::rv168_probes::parts_run;

/// S holds no `lead`; it changes both parts, then a seamless `goto T`,
/// which spawns three singers and changes the hat again in its second
/// tick, while the slots still stream.
const SEAM: &str = "game P { target: dmg, edition: 1 }
sprite lead 8x32 from \"lead.pixels\" (rest, sing)
  part who (a, b)
  part hat from \"hat.pixels\" (cap, bare)
actor Singer 8x32 sprite lead { }
pool band: Singer[3]
scene S {
  wait 2
  lead.who = .b
  lead.hat = .bare
  wait 2
  goto T seamless
}
scene T {
  spawn Singer(pos: (16, 24)) in band
  spawn Singer(pos: (40, 24), frame: lead.sing) in band
  spawn Singer(pos: (61, 30), frame: lead.sing, flip: true) in band
  yield
  lead.hat = .cap
  loop { yield }
}
start S
";

/// The music app's three parted sprites built banked (parts_banks.rs),
/// each store in a switchable bank: the screens of both executors, every
/// tick from power-on past the hat change's stream, as differing pixels.
#[test]
fn rv172_a_banked_parts_stream_draws_alike() {
    use ldh_ir::Input;
    use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};
    let Some(bin) = crate::support::gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let src = crate::parts_banks::source();
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("m.ldh", &src)]));
    let checked = Box::leak(Box::new(ldh_check::check(parses)));
    let typed = checked.runnable().expect("checks");
    let work = crate::support::workdir("rv172", "banked");
    let plan = ldh_assets::plan(typed, std::path::Path::new("."));
    let art = ldh_assets::convert(&bin, &plan, &work.join("art")).expect("art converts");
    let parts = ldh_assets::parts::parts(typed, &art).expect("composes");
    let sheets = ldh_assets::sheets(typed, &art, &parts);
    let lir = crate::built_roms::optimized(
        ldh_lower::lower_with_parts(checked, &sheets, &parts).expect("lowers"),
    );
    let layout = ldh_lower::layout_map(&lir);
    let Some((rom, _)) = crate::banks_rom::build_banked(&bin, &work, "music", &lir) else {
        return;
    };
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let rplan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let mut placement = ldh_interp::Placement {
        holds: ldh_lower::holds(checked).expect("holds"),
        ..Default::default()
    };
    for p in &parts {
        let a = typed.assets.iter().find(|a| a.name == p.name).unwrap();
        for (i, part) in a.parts.iter().enumerate() {
            placement
                .part_tiles
                .insert((a.name.clone(), part.name.clone()), p.part_tiles(i));
        }
        placement.parts.insert(p.name.clone(), p.clone());
    }
    let mut interp = ldh_interp::Interp::new(checked).unwrap();
    interp.set_placement(placement);
    let mut out = Vec::new();
    for ticks in [1u32, 3, 4, 5, 6, 8, 12] {
        while interp.ticks() < ticks {
            interp.tick(&[]).unwrap();
        }
        let want = interp.frame(&art);
        let mut serve =
            Serve::start(&bin, &work, Some((&format!("banked-{ticks}"), &rom))).unwrap();
        let input = Input {
            ticks,
            keys: Vec::new(),
            pokes: Vec::new(),
        };
        run_rom(&mut serve, &rplan, &input).unwrap();
        let got = crate::rv168_probes::shot(&mut serve, &work, &format!("b-{ticks}"));
        let n = got.iter().zip(&want.shades).filter(|(g, i)| g != i).count();
        let ink = want.shades.iter().filter(|&&s| s != 0).count();
        out.push((ticks, n, ink));
    }
    eprintln!("banked: {out:?}");
    assert!(
        out.iter().all(|&(_, n, _)| n == 0),
        "(tick, differing, ink): {out:?}"
    );
    assert!(
        out.iter().all(|&(_, _, ink)| ink > 0),
        "something drawn: {out:?}"
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv172_seamless_start_draws_alike_every_tick_of_the_stream() {
    let at: Vec<u32> = (4..=14).collect();
    let Some(out) = parts_run("rv172-seam-every", SEAM, &at) else {
        eprintln!("skipped: no gbcli or no RGBDS");
        return;
    };
    assert!(
        out.iter().all(|&(_, n)| n == 0),
        "pixels differing: {out:?}"
    );
}
