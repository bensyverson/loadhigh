//! Review rv226's probes of leaf RRtGwB ("Builds a `saved` var holding text
//! on both executors"; commit 72654186). Each red probe names its finding
//! in its `#[ignore]` reason and is kept until the fix turns it green.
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
use crate::support::{gbcli, workdir};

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
#[ignore = "red probe: rv226 F1 a saved text alone's start value is saved as empty (no glyphs descriptor at 1)"]
fn a_text_alone_saves_its_start_value() {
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
#[ignore = "red probe: rv226 F2 a saved text alone's record overflows when its descriptor is 1"]
fn a_text_alone_never_writes_past_its_record() {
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
#[ignore = "red probe: rv226 F3 the save glyph table lives in bank 1, which a banked scene does not map"]
fn a_banked_scene_saves_the_glyphs_codes() {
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

/// F5: a restored scalar past the BMP needs the host's glyphs, and no host
/// hands them.
///
/// `ldh-interp save.rs ▸ from_image` maps a record's scalar with
/// `glyphs: None` to `char::from_u32(code)`. For a char past U+FFFF the
/// record holds a Private Use code (`sav::glyph_code`), so the restored
/// value is that PUA char, not the glyph: the ROM maps the same code back
/// through its table and draws the character. Every host leaves
/// `RunOptions::save_glyphs` None (`play.rs`, `test_run.rs`, `RunOptions`'s
/// default), so a same-build `ldh run` of a game that saves an astral
/// glyph shows the wrong glyph. 05's claim that "a host that hands none
/// keeps every scalar, which no same-build save can make differ" holds for
/// the record's bytes, not for the value drawn.
#[test]
#[ignore = "red probe: rv226 F5 a restored astral glyph draws its Private Use stand-in, not itself"]
fn a_restored_astral_glyph_draws_itself() {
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
    let parses = vec![ldh_syntax::check("rv226.ldh", ASTRAL)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let drawn = |glyphs: Option<Vec<char>>| -> Option<u8> {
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
    // The control: glyphs handed, as a lowering host knows them, draws it.
    assert_eq!(drawn(Some(vec!['\u{10001}'])), Some(1), "handed");
    // The path every host takes: no glyphs, the PUA stand-in drawn blank.
    assert_eq!(
        drawn(None),
        Some(1),
        "the restored glyph is the one saved; the Private Use code is a stand-in"
    );
}

/// The capacity's boundary (question 996 (a)): a text of exactly 128 glyphs
/// is all 128 in its record, and one past it saves no part that would pass
/// the capacity, as the ROM's showing drops a literal run whole
/// (textstore.asm ▸ TsFits). Not a finding: this holds at the reviewed
/// commit and locks the boundary.
#[test]
fn a_text_of_128_glyphs_saves_whole_and_129_saves_none() {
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
/// `calls.rs ▸ copy_into` zips the destination's leaves with the value's
/// (`dst.into_iter().zip(src)`): a `text` parameter's frame slot is a
/// descriptor and `copy_bytes()` copies (2 bytes when the program has no
/// stored template), while a `saved` text's value has 131 leaves (a
/// restored run under the glyphs descriptor), so the run is dropped and
/// the parameter shows the glyphs descriptor out of the bytes beside its
/// slot — garbage, or nothing, where the interpreter shows the saved
/// text. `parts.rs ▸ store`'s guard refuses the same copy to a *place*,
/// so only the frame paths (`copy_into`, `let_in_frame`) slip through.
#[test]
#[ignore = "red probe: rv226 F9 a saved text passed to a text parameter draws garbage"]
fn a_saved_text_passed_to_a_parameter_draws() {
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
    let Some(b) = built("rv226-param", PARAM) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    let input = Input::from_json(r#"{"ticks": 6, "keys": [], "pokes": []}"#).unwrap();
    let (_, _) = interpret(PARAM, &b.layout, &input, None);
    let mut serve = Serve::start(&b.bin, &b.work, Some(("rv226-param", &b.rom))).expect("serve");
    run_rom(&mut serve, &b.plan, &input).expect("the ROM runs");
    let reads = (0..20)
        .map(|c| format!("u8[${:04X}]", 0x9800 + c))
        .collect();
    let body = serve
        .call(Op::Read(gbcli_protocol::ReadArgs {
            reads,
            since: None,
            allow_uninit: false,
        }))
        .expect("a read of the map");
    let rom: Vec<u8> = body
        .reads
        .unwrap()
        .into_iter()
        .map(|r| r.value.expect("a map byte") as u8)
        .collect();
    // The interpreter's screen after the same ticks, in the same font.
    let parses = vec![ldh_syntax::check("rv226.ldh", PARAM)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let mut interp = ldh_interp::Interp::new(&checked).expect("power-on");
    let mut shape = TraceShape::from_layout(&b.layout);
    shape.lines = shape.display;
    interp.set_shape(shape);
    for _ in 0..6 {
        interp.tick(&[]).expect("a tick");
    }
    let mut art = ldh_interp::Art::default();
    art.fonts.insert("coded".into(), coded_font(&lir.font));
    let frame = interp.frame(&art);
    let shown = cells(&frame.shades, usize::from(frame.width), 20, 18);
    let want: Vec<u8> = shown[..20]
        .iter()
        .map(|c| match c {
            Some(c) => {
                let ch = *c as char;
                ldh_ir::lir::FIRST_GLYPH
                    + lir
                        .font
                        .iter()
                        .position(|&f| f == ch)
                        .expect("a font glyph") as u8
            }
            None => ldh_ir::lir::BLANK_TILE,
        })
        .collect();
    assert_eq!(rom, want, "the ROM's first row is the interpreter's");
}
