//! Review rv220 probes of `bg.pal = NAME`'s timing on both executors
//! (c6eee6b1): a write beside a full write queue — the write itself
//! queues nothing (it stores `wBgPal` inline), so the tick's frame must
//! still take it while the queue's own records block mid-tick — and a
//! write and a `goto` in one tick, the scene start's identity racing the
//! write. BGP is read per tick as bg_pal_rom.rs reads it: tick t's frame
//! is record t + 1's BGP, beside the trace's own compare.

use ldh_ir::lir::Program;
use ldh_ir::{Address, FieldSpec, FieldType, Input, LayoutItem};
use ldh_oracle::compare;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};
use ldh_tables::Scalar;

use crate::built_roms::{build, optimized};
use crate::cuts::RBGP;
use crate::support::{Case, gbcli, interpret, workdir};

fn input(ticks: u32, keys: &str) -> String {
    format!(r#"{{"ticks": {ticks}, "keys": [{keys}], "pokes": []}}"#)
}

/// `source` built and run on `input` on both executors: the trace
/// compare's verdict, and each tick's BGP, the ROM's and the
/// interpreter's. None without gbcli.
fn both(name: &str, source: &str, input: &str) -> Option<(String, Vec<i64>, Vec<i64>)> {
    let bin = gbcli()?;
    let work = workdir("rv220", name);
    let parses = Box::leak(Box::new(vec![ldh_syntax::check(
        Box::leak(format!("{name}.ldh").into_boxed_str()),
        source,
    )]));
    let checked = Box::leak(Box::new(ldh_check::check(parses)));
    let typed = checked.runnable().expect("checks");
    let plan = ldh_assets::plan(typed, &work);
    let art = ldh_assets::convert(&bin, &plan, &work.join("art")).expect("gbcli converts");
    let palettes = ldh_assets::palettes(&art);
    let host = ldh_lower::HostArt {
        palettes: &palettes,
        ..Default::default()
    };
    let lir: Program = optimized(ldh_lower::lower_with_host(checked, &host).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let rom = build(&bin, &work, name, &asm)?;
    let symbols = Symbols::parse(&std::fs::read_to_string(rom.with_extension("sym")).unwrap());
    let layout = ldh_lower::layout_map(&lir);
    let mut with_bgp = layout.clone();
    with_bgp.items.insert(
        1,
        LayoutItem::Field {
            path: "vars.reg".into(),
            spec: FieldSpec {
                address: Address::absolute(RBGP),
                ty: FieldType::Scalar(Scalar::U8),
                when: None,
            },
        },
    );
    let compared = Plan::new(&layout, &symbols).unwrap();
    let read = Plan::new(&with_bgp, &symbols).unwrap();
    let input = Input::from_json(input).unwrap();
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
    let mut records = run_rom(&mut serve, &read, &input).expect("the ROM runs");
    let rom_bgp: Vec<i64> = records.iter().map(|r| r.vars["reg"]).collect();
    for r in &mut records {
        r.vars.remove("reg");
    }
    let c = Case {
        name: name.into(),
        program: name.into(),
        input: input.clone(),
        layout,
    };
    let v = compare(&interpret(&c, source), &records, &compared.scope(), "rom");
    assert!(v.fields > 0, "{name}: nothing compared");
    let mut interp_bgp = Vec::new();
    ldh_interp::play(checked, &Default::default(), &input, &mut |i| {
        interp_bgp.push(i64::from(i.bgp(&art).expect("each palette has its byte")));
        ldh_interp::Control::Go
    })
    .expect("the interpreter starts");
    let verdict = if v.agrees() {
        String::new()
    } else {
        v.to_string()
    };
    Some((verdict, rom_bgp, interp_bgp))
}

fn assert_bgp_agrees(rom: &[i64], interp: &[i64]) {
    let n = interp.len().min(rom.len().saturating_sub(1));
    let rom_frames = &rom[1..=n];
    assert_eq!(
        rom_frames,
        &interp[..n],
        "BGP, tick by tick: ROM {rom_frames:x?}, interpreter {:x?}",
        &interp[..n]
    );
}

/// Ticks that fill the write queue — two batches of 30 texts, the second
/// past the ring's 1,024 bytes beside the first's undrained backlog, the
/// tick stalling in QBlock mid-tick (`ldh measure`: tick 2 at 150.5% of a
/// frame) — with writes before, between and after them: each lands with
/// its tick's frame on both executors, the queue's own stall
/// notwithstanding, for `bg.pal`'s write queues nothing.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_full_queue_beside_the_writes_agrees() {
    let mut first = String::new();
    let mut second = String::new();
    for i in 0..30u32 {
        first.push_str(&format!(
            "  text \"ABCDEFGHIJKLMNOPQ{}\" at (0, {})\n",
            i % 10,
            i % 18
        ));
        second.push_str(&format!(
            "  text \"ABCDEFGHIJKLMNOPR{}\" at (0, {})\n",
            i % 10,
            i % 18
        ));
    }
    let src = format!(
        "game Flood {{ target: dmg, edition: 1 }}\npalette normal (white, lightgray, darkgray, black)\npalette inverted (black, darkgray, lightgray, white)\nscene S allow tear {{\n  bg.pal = inverted\n  wait 1\n{first}  bg.pal = normal\n  wait 1\n{second}  bg.pal = inverted\n  wait 3\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let Some((verdict, rom, interp)) = both("rv220flood", &src, &input(8, "")) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    assert!(verdict.is_empty(), "the trace diverges:\n{verdict}");
    assert_bgp_agrees(&rom, &interp);
    assert!(
        interp.contains(&0x1B) && interp.contains(&0xE4),
        "the stall's writes must show: {interp:x?}"
    );
}

/// rv220's finding, resolved: a `bg.pal` write inside a `cut` body —
/// legal on both executors, `ldh check` clean, `ldh build` built —
/// reaches the ROM's BGP register during the cut's display-off window,
/// where the window's FlushPublished stands in for the armed tick's
/// frame-take, so the register takes it with no VBlank of lag: record
/// armed+2 (the first stop after the window) already shows it, where a
/// write in a tick shows one record later (bg_pal_rom.rs: tick t's
/// frame is record t+1's BGP). The interpreter takes the write in the
/// same gap — its body runs before the resume tick's phases, so
/// `Interp::bgp` first shows it after the resume tick — and at the
/// stop after the armed tick the ROM's own register still holds the
/// identity, as the interpreter's boundary there does. Both executors
/// moved the register in the gap after the armed tick; the drawn frames
/// agree (the window draws nothing, and from the landing on both show
/// the write), and the trace agrees record for record. The one-VBlank
/// lag `assert_bgp_agrees` pairs with models a write in a tick; across
/// a cut's window it would compare the interpreter's pre-window
/// boundary with the ROM's post-window record and read a divergence
/// that no executor draws.
#[test]
fn a_write_inside_a_cut_body_agrees() {
    let src = "game Cutpal { target: dmg, edition: 1 }
palette inverted (black, darkgray, lightgray, white)
var n: u8 = 0
scene S {
  every frame { n += 1 }
  wait 1
  cut {
    bg.pal = inverted
    camera.x = 8
  }
  wait 3
  loop { yield }
}
start S
";
    let Some((verdict, rom, interp)) = both("rv220cut", src, &input(8, "")) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    assert!(verdict.is_empty(), "the trace diverges:\n{verdict}");
    // The cut is armed in tick 1. Tick 0's frame, before the cut, pairs
    // as a tick write does.
    assert_eq!(rom[1], interp[0], "tick 0's frame: {rom:x?} vs {interp:x?}");
    // The window's record: the register took the body's write with no
    // lag, and the interpreter's boundaries first show it after the
    // resume tick — tick 2 writes no palette of its own here, so the
    // landing's palette is the window's write on both.
    assert_eq!(
        rom[2], interp[2],
        "the window's refresh: {rom:x?} vs {interp:x?}"
    );
    // From the landing on, the steady pairing holds again.
    for k in 3..interp.len().min(rom.len()) {
        assert_eq!(rom[k], interp[k - 1], "record {k}: {rom:x?} vs {interp:x?}");
    }
    assert!(
        interp.contains(&0x1B),
        "the cut body's write must show: {interp:x?}"
    );
}

/// A write and a `goto` in one tick: the scene start's identity wins on
/// both executors, and the next scene's own writes land with theirs.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_write_then_a_goto_in_one_tick_agrees() {
    let src = "game Race { target: dmg, edition: 1 }
palette normal (white, lightgray, darkgray, black)
palette inverted (black, darkgray, lightgray, white)
scene A {
  bg.pal = inverted
  goto B
}
scene B {
  center(\"B\", 8)
  wait 2
  bg.pal = inverted
  loop { yield }
}
start A
";
    let Some((verdict, rom, interp)) = both("rv220race", src, &input(6, "")) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    assert!(verdict.is_empty(), "the trace diverges:\n{verdict}");
    assert_bgp_agrees(&rom, &interp);
    // The goto's own tick shows the identity: the write lost to the scene
    // start, not carried into B.
    assert_eq!(interp.first(), Some(&0xE4), "{interp:x?}");
    assert!(interp.contains(&0x1B), "{interp:x?}");
}
