//! Review rv226's probes of leaf RRtGwB ("Builds a `saved` var holding text
//! on both executors"; commit 72654186), fixed by leaf FnC6NN, and F5's by
//! leaf glyph77: a host hands the characters the program's texts show, so
//! a restored scalar past the BMP draws itself (`sav::save_glyphs`).
//!
//! The oracle's `must_agree` shares work folders by program name across
//! modules, so every name here begins `rv226-`.

use std::path::PathBuf;

use gbcli_protocol::{Op, SavArgs};
use ldh_interp::{Control, Interp, RunOptions, TraceShape};
use ldh_ir::sav::{self, Image};
use ldh_ir::{Input, Layout, TraceRecord};
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::support::{coded_game, gbcli, workdir};

struct Built {
    bin: PathBuf,
    work: PathBuf,
    rom: PathBuf,
    plan: Plan,
    layout: Layout,
}

fn built(name: &str, source: &str) -> Option<Built> {
    let bin = gbcli()?;
    let parses = vec![ldh_syntax::check("rv226.ldh", source)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("lowering: {e}"));
    let lir = crate::built_roms::optimized(lir);
    let asm = ldh_gb::emit(&lir).unwrap_or_else(|e| panic!("emitting: {e}"));
    let layout = ldh_lower::layout_map(&lir);
    let work = workdir("rv226", name);
    let rom = build(&bin, &work, name, &asm)?;
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    Some(Built {
        bin,
        work,
        rom,
        plan,
        layout,
    })
}

/// The interpreter's records of `input` from power-on with `battery`, and
/// its battery after.
fn interpret(
    source: &str,
    layout: &Layout,
    input: &Input,
    battery: Option<Vec<u8>>,
) -> (Vec<TraceRecord>, Option<Vec<u8>>) {
    let parses = vec![ldh_syntax::check("rv226.ldh", source)];
    let checked = ldh_check::check(&parses);
    let options = RunOptions {
        battery,
        ..RunOptions::default()
    };
    let mut i = Interp::start(&checked, &options).expect("power-on");
    let mut shape = TraceShape::from_layout(layout);
    shape.lines = shape.display;
    i.set_shape(shape);
    let mut out = Vec::new();
    ldh_interp::drive(&mut i, input, &mut |i| {
        out.push(i.record());
        Control::Go
    })
    .expect("the interpreter runs it");
    (out, i.battery().map(<[u8]>::to_vec))
}

fn rom_sav(serve: &mut Serve, at: &std::path::Path) -> Vec<u8> {
    serve
        .call(Op::Sav(SavArgs {
            path: at.display().to_string(),
        }))
        .expect("gbcli's sav");
    std::fs::read(at).expect("the .sav gbcli wrote")
}

/// A font of `chars` whose glyph for `c` has `c`'s low byte in its top
/// row and a full second row, so a written cell never reads as empty (as
/// the oracle's `text_cells` does).
fn coded_font(chars: &[char]) -> gbcli_protocol::FontAsset {
    use gbcli_protocol::{FontAsset, FontGlyph, GlyphOrigin};
    FontAsset {
        source: "coded".into(),
        label: "Coded".into(),
        fixed: true,
        glyphs: chars
            .iter()
            .map(|&c| FontGlyph {
                key: c.to_string(),
                width: 8,
                rows: [c as u8, 0xFF, 0, 0, 0, 0, 0, 0],
                origin: GlyphOrigin::Drawn,
            })
            .collect(),
    }
}

/// Each visible cell of a frame as the glyph's low byte, None when empty.
fn cells(shades: &[u8], width: usize, cols: usize, rows: usize) -> Vec<Option<u8>> {
    let mut out = Vec::new();
    for r in 0..rows {
        for c in 0..cols {
            let px = |x: usize, y: usize| shades[(r * 8 + y) * width + c * 8 + x];
            let byte = (0..8).fold(0u8, |acc, x| (acc << 1) | u8::from(px(x, 0) == 3));
            let marked = (0..8).all(|x| px(x, 1) == 3);
            out.push(marked.then_some(byte));
        }
    }
    out
}

/// F1: a `saved` var of text alone has no glyphs descriptor.
///
/// The ruling (question 996 (a)) and 05 ▸ Save/SRAM say a restored text's
/// place is the glyphs descriptor (number 1) with its run after it, which
/// `savs.asm` ▸ `SavTextOut` writes as `SAV_TEXT_DESC EQU 1`
/// (crates/ldh-gb/src/saves.rs). The glyphs descriptor itself is
/// registered by `text_statics.rs ▸ register_statics` only when
/// `composite::any_wide()` holds, and `set_wide`/`mark` mark a record or
/// a union a `saved` var reaches, never a `saved` var of text alone. So in
/// a program whose saved set holds a bare `text`, descriptor 1 is the
/// program's *first static text*, not the glyphs descriptor: the save
/// code's `SavTextIn` reads that place through the glyphs-descriptor
/// branch and saves its first copy byte as a count — 0 for a literal —
/// and `SavTextOut` writes descriptor 1, which draws as that other text.
///
/// The ROM's save of `name` is then the empty text where the interpreter's
/// is `HERO`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_text_alone_saves_its_start_value() {
    const ALONE: &str = r#"game Rv226Alone { target: dmg, edition: 1, sram: 8192 }
var name: text = "HERO" saved
var gold: u8 = 5 saved
actor K 8x8 {
  on press a {
    gold = 9
    save(0)
  }
}
scene S {
  spawn K
  loop { yield }
}
start S
"#;
    let Some(b) = built("rv226-alonetext", ALONE) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    let before =
        Input::from_json(r#"{"ticks": 8, "keys": [[2, ["a"]], [3, []]], "pokes": []}"#).unwrap();
    let (_, battery) = interpret(ALONE, &b.layout, &before, None);
    let battery = battery.expect("the interpreter saved");
    let mut serve =
        Serve::start(&b.bin, &b.work, Some(("rv226-alonetext", &b.rom))).expect("serve");
    run_rom(&mut serve, &b.plan, &before).expect("the ROM runs");
    let sav = rom_sav(&mut serve, &b.work.join("rom.sav"));
    let name = sav::tag("name", "text128");
    let got = Image::from_bytes(sav.clone()).restore(0).expect("a save");
    let want = Image::from_bytes(battery.clone())
        .restore(0)
        .expect("a save");
    let rom_name = got.iter().find(|(t, _)| *t == name).map(|(_, b)| b.clone());
    let int_name = want
        .iter()
        .find(|(t, _)| *t == name)
        .map(|(_, b)| b.clone());
    assert_eq!(
        rom_name.as_deref().map(|b| &b[..9]),
        int_name.as_deref().map(|b| &b[..9]),
        "the ROM's name record is the interpreter's (count then HERO's codes); \
         the whole save RAMs are equal: {}",
        sav == battery
    );
}

/// F2: the same missing glyphs descriptor writes past the 257-byte record.
///
/// With no static text in the program, the first text a script stores is
/// descriptor 1 (`text.rs ▸ Literals::desc` numbers from 1 when
/// `register_statics` pushed nothing), which `SavTextIn` takes for the
/// glyphs descriptor: it reads the place's first copy byte as the record's
/// count and writes `1 + 2 * count` bytes into a 257-byte record. A
/// `{n}` hole with `n = 200` makes that 401 bytes, 144 past the record's
/// end — over `gold`'s record, the slot's end tag and into the next slot.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_text_alone_never_writes_past_its_record() {
    const OVER: &str = r#"game Rv226Over { target: dmg, edition: 1, sram: 8192 }
var name: text saved
var gold: u8 = 5 saved
actor K 8x8 {
  on press a {
    let n: u16 = 200
    name = "{n}"
    save(0)
  }
}
scene S {
  spawn K
  loop { yield }
}
start S
"#;
    let Some(b) = built("rv226-overrun", OVER) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    let before =
        Input::from_json(r#"{"ticks": 8, "keys": [[2, ["a"]], [3, []]], "pokes": []}"#).unwrap();
    let (_, battery) = interpret(OVER, &b.layout, &before, None);
    let battery = battery.expect("the interpreter saved");
    let mut serve = Serve::start(&b.bin, &b.work, Some(("rv226-overrun", &b.rom))).expect("serve");
    run_rom(&mut serve, &b.plan, &before).expect("the ROM runs");
    let sav = rom_sav(&mut serve, &b.work.join("rom.sav"));
    // The interpreter's record holds "200": a count of 3 and its codes.
    let want = Image::from_bytes(battery.clone())
        .restore(0)
        .expect("a save");
    let name = sav::tag("name", "text128");
    assert_eq!(
        want.iter()
            .find(|(t, _)| *t == name)
            .map(|(_, b)| b[..7].to_vec()),
        Some(vec![3, b'2', 0, b'0', 0, b'0', 0]),
        "the interpreter records the three glyphs"
    );
    assert!(
        sav == battery,
        "the ROM's save RAM is the interpreter's, not a run past the record"
    );
}

/// F2's defense in depth: a foreign record's count past the capacity
/// restores as [`ldh_ir::sav::TEXT_CAP`], as `SavTextOut` has it, not as
/// the record claims — a count of 200 would write 401 bytes into a
/// 257-byte record and past the leaf. The interpreter clamps the same way
/// (`from_image`), so both re-save 128 glyphs.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_foreign_text_count_clamps_to_the_capacity() {
    const CLAMP: &str = r#"game Rv226Clamp { target: dmg, edition: 1, sram: 8192 }
var name: text = "A" saved
var ok: bool = false
scene S {
  ok = restore(0)
  save(1)
  wait 1
}
start S
"#;
    let Some(b) = built("rv226-clamp", CLAMP) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    // A record claiming 200 glyphs, with the 128 the record holds.
    let mut value = vec![200u8];
    for _ in 0..usize::from(ldh_ir::sav::TEXT_CAP) {
        value.extend([b'A', 0]);
    }
    let mut image = Image::blank(8192);
    assert!(image.save(
        ldh_ir::sav::Layout::new(8192, &[ldh_ir::sav::TEXT_RECORD]).unwrap(),
        0,
        &[(sav::tag("name", "text128"), value)]
    ));
    let battery = image.bytes().to_vec();
    let input = Input::from_json(r#"{"ticks": 4, "keys": [], "pokes": []}"#).unwrap();
    let (_, want) = interpret(CLAMP, &b.layout, &input, Some(battery.clone()));
    let want = want.expect("the interpreter saved");
    let file = b.work.join("foreign.sav");
    std::fs::write(&file, &battery).expect("the crafted .sav");
    let mut serve = Serve::start(&b.bin, &b.work, Some(("rv226-clamp", &b.rom))).expect("serve");
    serve
        .call(Op::PowerCycle(gbcli_protocol::PowerCycleArgs {
            sav: Some(file.display().to_string()),
            ..gbcli_protocol::PowerCycleArgs::default()
        }))
        .expect("gbcli's power_cycle with the crafted .sav");
    run_rom(&mut serve, &b.plan, &input).expect("the ROM runs");
    let got = rom_sav(&mut serve, &b.work.join("rom.sav"));
    assert!(
        got == want,
        "the ROM's save RAM is the interpreter's after a foreign count of 200"
    );
}

/// F3: the glyph table is in bank 1, which a banked program does not map.
///
/// `saves.rs ▸ data` puts `SavGlyphs` in `rom0::BANK1` unconditionally,
/// and `savs.asm` ▸ `SavTextIn`/`SavTextOut` read it with a plain address
/// from ROM0 code. A banked program switches a scene's bank in at its
/// start and keeps it mapped while it is current (banks.rs), so a save
/// from a scene in bank 2 reads bank 2's bytes at that address as glyph
/// codes. `var_waits.rs ▸ var_fonts` shows the rule for the same shape:
/// bank 1 when unbanked, ROM0 when banked, "which every scene's bank
/// sees". The ROM's saved codes are then not the interpreter's.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_banked_scene_saves_the_glyphs_codes() {
    use std::collections::BTreeMap;

    use ldh_gb::{BankPlan, Place, Unit};

    const BANKED: &str = r#"game Rv226Banked { target: dmg, edition: 1, sram: 8192 }
var name: text = "HERO" saved
var gold: u8 = 5 saved
scene S {
  name = "XY"
  gold = 9
  save(0)
  loop { yield }
}
start S
"#;
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    let parses = vec![ldh_syntax::check("rv226.ldh", BANKED)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).expect("lowers");
    let mut places = BTreeMap::new();
    for (s, _) in lir.scripts.iter().enumerate() {
        places.insert(Unit::Script(s), Place::Bank(2));
    }
    let plan = BankPlan {
        scene_banks: vec![2],
        places,
        used: Vec::new(),
    };
    let asm = ldh_gb::emit_banked(&lir, &plan).expect("banked assembly");
    let work = workdir("rv226", "rv226-banked");
    let name = "rv226-banked";
    let Some(rom) = build(&bin, &work, name, &asm) else {
        eprintln!("skipped: no RGBDS");
        return;
    };
    let layout = ldh_lower::layout_map(&lir);
    let input = Input::from_json(r#"{"ticks": 8, "keys": [], "pokes": []}"#).unwrap();
    let (_, battery) = interpret(BANKED, &layout, &input, None);
    let battery = battery.expect("the interpreter saved");
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).expect("serve");
    run_rom(&mut serve, &plan, &input).expect("the ROM runs");
    let sav = rom_sav(&mut serve, &work.join("rom.sav"));
    let tag = sav::tag("name", "text128");
    let get = |bytes: &[u8]| {
        Image::from_bytes(bytes.to_vec())
            .restore(0)
            .expect("a save")
            .into_iter()
            .find(|(t, _)| *t == tag)
            .map(|(_, b)| b[..5].to_vec())
    };
    assert_eq!(
        get(&sav),
        get(&battery),
        "the banked ROM's name record is the interpreter's (count then X, Y)"
    );
}

/// F7 on both executors: a saved text's NUL is the blank tile — the build
/// numbers no NUL glyph — and its record spells the blank's own code, with
/// its neighbor's code after it. Both executors write the same bytes.
#[test]
fn a_saved_nul_glyph_saves_as_the_blank() {
    const NUL: &str = "game Rv226Nul { target: dmg, edition: 1, sram: 8192 }
var n: text = \"\\u{0}A\" saved
scene S {
  save(0)
  wait 1
}
start S
";
    let Some(b) = built("rv226-nul", NUL) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    let input = Input::from_json(r#"{"ticks": 3, "keys": [], "pokes": []}"#).unwrap();
    let (_, battery) = interpret(NUL, &b.layout, &input, None);
    let battery = battery.expect("the interpreter saved");
    let mut serve = Serve::start(&b.bin, &b.work, Some(("rv226-nul", &b.rom))).expect("serve");
    run_rom(&mut serve, &b.plan, &input).expect("the ROM runs");
    let sav = rom_sav(&mut serve, &b.work.join("rom.sav"));
    assert!(sav == battery, "the whole save RAM");
    let value = Image::from_bytes(sav)
        .restore(0)
        .expect("a save")
        .into_iter()
        .find(|(t, _)| *t == sav::tag("n", "text128"))
        .map(|(_, b)| b)
        .expect("the record");
    let mut want = vec![2u8];
    want.extend(sav::BLANK_CODE.to_le_bytes());
    want.extend([b'A', 0]);
    assert_eq!(&value[..5], &want[..], "NUL as the blank, then A");
}

/// F5: a restored scalar past the BMP needs the host's glyphs, and now every
/// host hands them.
///
/// `ldh-interp save.rs ▸ from_image` maps a record's scalar with
/// `glyphs: None` to `char::from_u32(code)`. For a char past U+FFFF the
/// record holds a Private Use code (`sav::glyph_code`), so a host that
/// hands none restores that PUA char, not the glyph, and draws a different
/// cell than the ROM, which maps the same code back through its table.
/// `ldh run` and `ldh test` now hand the characters the program's texts
/// show (`ldh-ir`'s `sav::save_glyphs`), the same walk the build's glyph
/// table is a subset of, so a same-build restore draws the character
/// (05 ▸ Save/SRAM, Revision 1365).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_restored_astral_glyph_draws_itself() {
    const ASTRAL: &str = r#"game Rv226Astral { target: dmg, edition: 1, sram: 8192 }
var name: text = "\u{10001}" saved
scene S {
  save(0)
  name = ""
  restore(0)
  text name at (0, 0)
  wait 1
  loop { yield }
}
start S
"#;
    let parses = vec![ldh_syntax::check("rv226.ldh", &coded_game(ASTRAL))];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let drawn = |glyphs: Option<Vec<ldh_ir::ast::Glyph>>| -> Option<u8> {
        let options = RunOptions {
            save_glyphs: glyphs,
            ..RunOptions::default()
        };
        let mut interp = ldh_interp::Interp::start(&checked, &options).expect("power-on");
        for _ in 0..3 {
            interp.tick(&[]).expect("a tick");
        }
        let mut art = ldh_interp::Art::default();
        art.fonts.insert("coded".into(), coded_font(&lir.font));
        let frame = interp.frame(&art);
        cells(&frame.shades, usize::from(frame.width), 20, 18)[0]
    };
    // The font's glyph for U+10001 has 1 in its top row; the coded font
    // marks every drawn cell, so a blank cell is None.
    // The control: the one glyph handed draws it.
    assert_eq!(
        drawn(Some(vec![ldh_ir::ast::Glyph::Char('\u{10001}')])),
        Some(1),
        "handed"
    );
    // The hosts' path: the glyphs the program's texts show, the walk
    // `ldh run` and `ldh test` hand (`sav::save_glyphs`).
    assert_eq!(
        drawn(Some(ldh_ir::sav::save_glyphs(&checked.typed))),
        Some(1),
        "the host's glyphs draw the restored glyph"
    );
    // A host that hands none has only the code: the PUA stand-in, a cell
    // the coded font does not draw.
    assert_eq!(drawn(None), None, "no glyphs: the Private Use stand-in");
}

/// The capacity's boundary (question 996 (a)): a text of exactly 128 glyphs
/// is all 128 in its record, and one past it saves no part that would pass
/// the capacity, as the ROM's showing drops a literal run whole
/// (textstore.asm ▸ TsFits). Not a finding: this holds at the reviewed
/// commit and locks the boundary.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_text_of_128_glyphs_saves_whole_and_129_saves_none() {
    let name = sav::tag("name", "text128");
    let record = |glyphs: &str| -> Vec<u8> {
        let src = format!(
            "game Rv226Cap {{ target: dmg, edition: 1, sram: 8192 }}\n\
             var name: text = \"{glyphs}\" saved\n\
             scene S {{\n  save(0)\n  wait 10\n}}\nstart S\n"
        );
        let parses = vec![ldh_syntax::check("rv226.ldh", &src)];
        let checked = ldh_check::check(&parses);
        let lir = ldh_lower::lower(&checked).expect("lowers");
        let layout = ldh_lower::layout_map(&lir);
        let input = Input {
            ticks: 3,
            keys: Vec::new(),
            pokes: Vec::new(),
        };
        let (_, battery) = interpret(&src, &layout, &input, None);
        let battery = battery.expect("the interpreter saved");
        let mut records = Image::from_bytes(battery).restore(0).expect("a save");
        let (_, bytes) = records.remove(records.iter().position(|(t, _)| *t == name).unwrap());
        bytes
    };
    let at = record(&"A".repeat(128));
    assert_eq!(at[0], 128, "count 128");
    assert_eq!(&at[1..3], &[b'A', 0], "the first glyph's code");
    assert_eq!(
        &at[255..257],
        &[b'A', 0],
        "the last glyph's code, then no pad"
    );
    let over = record(&"A".repeat(129));
    assert_eq!(over[0], 0, "a literal past the capacity is dropped whole");
    assert!(over[1..].iter().all(|&b| b == 0), "and pads the record");
}

/// F9: a `saved` text passed to a `text` parameter is cut to its
/// descriptor.
///
/// `calls.rs ▸ store_args` (a value parameter's frame slot) and
/// `copy_into` (a routine's `let` and `return`) zip the destination's
/// leaves with the value's (`dst.into_iter().zip(src)`): a `text`
/// parameter's frame slot is a descriptor and `copy_bytes()` copies (2
/// bytes when the program has no stored template), while a `saved` text's
/// value is 130 leaves over 131 bytes (a restored run under the glyphs
/// descriptor), so the run is dropped and the parameter shows the glyphs
/// descriptor out of the bytes beside its slot — garbage, or nothing,
/// where the interpreter shows the saved text. `parts.rs ▸ store`'s guard
/// refuses the same copy to a *place*; the frame paths must refuse it too,
/// by name, not cut it.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_saved_text_passed_to_a_parameter_is_refused() {
    const PARAM: &str = r#"game Rv226Param { target: dmg, edition: 1, sram: 8192 }
record M { name: text }
var party: M saved
proc show(t: text) {
  text t at (0, 0)
}
scene S {
  party = M(name: "AB")
  save(0)
  party = M(name: "")
  restore(0)
  show(party.name)
  wait 1
  loop { yield }
}
start S
"#;
    // The control: a narrow text into the same parameter builds.
    const PLAIN: &str = r#"game Rv226Param { target: dmg, edition: 1 }
proc show(t: text) {
  text t at (0, 0)
}
scene S {
  show("AB")
  wait 1
  loop { yield }
}
start S
"#;
    let lower = |source: &str| {
        let parses = vec![ldh_syntax::check("rv226.ldh", source)];
        let checked = ldh_check::check(&parses);
        ldh_lower::lower(&checked)
    };
    match lower(PARAM) {
        Err(e) => assert!(
            e.to_string()
                .contains("a saved text's glyphs into a narrower text"),
            "{e}"
        ),
        Ok(_) => panic!("a saved text into a `text` parameter is cut"),
    }
    assert!(lower(PLAIN).is_ok(), "a narrow text still passes");
}
