//! Leaf JyB5G2: `bg.pal = NAME` on both executors (04 §7 ▸ The
//! background's palette). `ldh help flash`'s recipe is built with each
//! palette's BGP byte from gbcli (ldh-assets), run through gbcli, and
//! compared with the interpreter tick for tick: its trace, and BGP. The
//! trace holds no palette (06 ▸ Trace format), so BGP is read from the
//! register beside it: tick t's frame, which a write in tick t lands with,
//! is record t + 1's BGP (cuts.rs ▸ register_trace), and the interpreter's
//! is `Interp::bgp` after tick t.

use ldh_ir::lir::Program;
use ldh_ir::{Address, FieldSpec, FieldType, Input, LayoutItem};
use ldh_oracle::compare;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};
use ldh_tables::Scalar;

use crate::built_roms::{build, optimized};
use crate::cuts::RBGP;
use crate::support::{Case, gbcli, interpret, workdir};

/// The recipe `ldh help flash` prints, its one `ldh` block.
fn recipe() -> String {
    let page = include_str!("../../../ldh-help/text/recipes/flash.md");
    let start = page.find("```ldh\n").expect("an ldh block") + "```ldh\n".len();
    let end = start + page[start..].find("```").expect("its end");
    page[start..end].to_owned()
}

fn input(ticks: u32, keys: &str) -> String {
    format!(r#"{{"ticks": {ticks}, "keys": [{keys}], "pokes": []}}"#)
}

/// `source` built with its palettes' bytes and run on `input` on both
/// executors: the trace compare's verdict (empty when they agree), and
/// each tick's BGP, the ROM's and the interpreter's. None without gbcli.
fn both(name: &str, source: &str, input: &str) -> Option<(String, Vec<i64>, Vec<i64>)> {
    let bin = gbcli()?;
    let work = workdir("bg-pal", name);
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

/// Tick t's frame on the ROM is record t + 1's BGP; each must be the
/// interpreter's after tick t.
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

/// The criterion: `ldh help flash` agrees on both executors. A at tick 5
/// starts the flash, three times inverted for 4 ticks and normal for 4;
/// START at tick 40 restarts the scene.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_flash_recipe_agrees_on_both_executors() {
    let keys = r#"[5, ["a"]], [7, []], [40, ["start"]], [42, []]"#;
    let Some((verdict, rom, interp)) = both("flash", &recipe(), &input(60, keys)) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    assert!(verdict.is_empty(), "the trace diverges:\n{verdict}");
    assert_bgp_agrees(&rom, &interp);
    let inverted = interp.iter().filter(|&&b| b == 0x1B).count();
    assert_eq!(inverted, 12, "three flashes of 4 ticks: {interp:x?}");
}

/// A `goto` in the middle of a flash: the next scene starts at the
/// identity on both sides, and the goto's own tick shows what each draws.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_goto_mid_flash_resets_the_palette_on_both_executors() {
    let src = "game Cut { target: dmg, edition: 1 }
palette normal (white, lightgray, darkgray, black)
palette inverted (black, darkgray, lightgray, white)
var n: u8 = 0
scene A {
  center(\"A\", 8)
  wait 2
  bg.pal = inverted
  wait 3
  goto B
}
scene B {
  center(\"B\", 8)
  every frame { n += 1 }
  wait 4
  bg.pal = inverted
  wait 2
  bg.pal = normal
  loop { yield }
}
start A
";
    let Some((verdict, rom, interp)) = both("cut", src, &input(20, "")) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    assert!(verdict.is_empty(), "the trace diverges:\n{verdict}");
    assert_bgp_agrees(&rom, &interp);
}

/// A seamless start resets the palette too, the screen on throughout.
#[test]
fn a_seamless_goto_resets_the_palette_on_both_executors() {
    let src = "game Seam { target: dmg, edition: 1 }
palette inverted (black, darkgray, lightgray, white)
var n: u8 = 0
scene A {
  center(\"A\", 8)
  every frame { n += 1 }
  bg.pal = inverted
  wait 3
  goto B seamless
}
scene B {
  center(\"B\", 8)
  every frame { n += 1 }
  wait 3
  bg.pal = inverted
  loop { yield }
}
start A
";
    let Some((verdict, rom, interp)) = both("seam", src, &input(14, "")) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    assert!(verdict.is_empty(), "the trace diverges:\n{verdict}");
    assert_bgp_agrees(&rom, &interp);
    assert!(
        interp.contains(&0xE4) && interp.contains(&0x1B),
        "{interp:x?}"
    );
}

/// A fade shifts the palette the program set, on both executors: BGP is
/// `wBgPal`'s shades through the fade's palette (bg_pal.asm), the
/// interpreter's `lightened` (frame.rs).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_fade_over_a_set_palette_agrees_on_both_executors() {
    let src = "game Faded { target: dmg, edition: 1 }
palette inverted (black, darkgray, lightgray, white)
var n: u8 = 0
scene S {
  center(\"HI\", 8)
  every frame { n += 1 }
  wait 2
  bg.pal = inverted
  wait 2
  await fade out 6
  await fade in 6
  loop { yield }
}
start S
";
    let Some((verdict, rom, interp)) = both("faded", src, &input(24, "")) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    assert!(verdict.is_empty(), "the trace diverges:\n{verdict}");
    assert_bgp_agrees(&rom, &interp);
    assert!(
        interp.contains(&0x06),
        "inverted lightened by 1: {interp:x?}"
    );
}

/// A write of a palette whose byte the host did not give is refused at
/// emission, by name: no byte is the right one to guess.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_palette_with_no_byte_from_the_host_is_refused_by_name() {
    let lir = crate::cuts::lowered("bgpal-nobyte", &recipe());
    let e = ldh_gb::emit(&lir).expect_err("refused");
    assert!(
        e.to_string().contains("no BGP byte for palette `inverted`"),
        "{e}"
    );
}

/// A program that never sets `bg.pal` emits none of it.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_program_that_never_sets_it_emits_none_of_it() {
    let src = recipe()
        .replace("bg.pal = inverted; ", "")
        .replace("bg.pal = normal; ", "");
    let asm = ldh_gb::emit(&crate::cuts::lowered("bgpal-none", &src)).expect("emits");
    for not in ["DEF BGPAL", "ld [wBgPal], a", "SECTION \"bg_pal.asm"] {
        assert!(
            !asm.contains(not),
            "`{not}` in a program that never sets bg.pal"
        );
    }
}
