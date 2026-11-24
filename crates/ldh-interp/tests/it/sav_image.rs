//! The interpreter's save memory is the `.sav` image (05 ▸ Save/SRAM,
//! Revision 690; leaf YIZDr7): `save(slot)` writes the slot's records in
//! ldh-ir's format, each `saved` var's value as its layout image (the
//! bytes its WRAM copy holds on the ROM), so the interpreter's slot bytes
//! can be compared with the ROM's SRAM. A battery given at power-on is
//! what `restore` reads.

use ldh_interp::{Interp, RunError, RunOptions, TraceShape};
use ldh_ir::ast::{Glyph, Program};
use ldh_ir::sav::{self, Image, Layout};

use crate::support::{check, parse_clean};

pub(crate) const GAME: &str = "game G { target: dmg, edition: 1, sram: 8192 }\n";

pub(crate) fn typed<'c>(c: &'c ldh_check::Checked<'_>) -> &'c Program {
    c.runnable().expect("a typed AST")
}

pub(crate) fn tag_of(p: &Program, name: &str) -> u16 {
    let g = p.globals.iter().find(|g| g.name == name).unwrap();
    sav::tag(name, &sav::type_form(p, &g.ty))
}

/// The battery after `ticks` ticks from `options`.
pub(crate) fn battery_after(src: &str, options: &RunOptions, ticks: u32) -> Option<Vec<u8>> {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    let mut i = Interp::start(&checked, options).unwrap();
    for _ in 0..ticks {
        i.tick(&[]).unwrap();
    }
    i.battery().map(<[u8]>::to_vec)
}

pub(crate) fn vars_after(
    src: &str,
    options: &RunOptions,
    ticks: u32,
) -> std::collections::BTreeMap<String, i64> {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    let mut i = Interp::start(&checked, options).unwrap();
    for _ in 0..ticks {
        i.tick(&[]).unwrap();
    }
    i.record().vars
}

const SAVER: &str = "var a: u8 = 7 saved\nvar b: i16 = -2 saved\nvar plain: u8 = 1\n\
     record P { x: u8 = 1, y: fx = 1.5 }\nvar p: P = P() saved\nvar v: v2 = (3, 4) saved\n\
     var xs: u8[3] = [1, 2, 3] saved\n\
     scene S {\n  save(2)\n  wait 10\n}\nstart S\n";

#[test]
fn a_save_writes_each_saved_var_as_its_layout_image_in_the_format() {
    let src = format!("{GAME}{SAVER}");
    let files = parse_clean("t.ldh", &src);
    let checked = check(&files);
    let p = typed(&checked);
    let records = vec![
        (tag_of(p, "a"), vec![7]),
        (tag_of(p, "b"), vec![0xFE, 0xFF]),
        (tag_of(p, "p"), vec![1, 0x80, 0x01]),
        (tag_of(p, "v"), vec![0, 3, 0, 0, 4, 0]),
        (tag_of(p, "xs"), vec![1, 2, 3]),
    ];
    let lens: Vec<u16> = records.iter().map(|(_, b)| b.len() as u16).collect();
    let mut want = Image::blank(8192);
    assert!(want.save(Layout::new(8192, &lens).unwrap(), 2, &records));
    let got = battery_after(&src, &RunOptions::default(), 1).expect("a battery after a save");
    same_bytes(&got, want.bytes());
}

/// `got` and `want` equal, else the first byte where they part.
pub(crate) fn same_bytes(got: &[u8], want: &[u8]) {
    assert_eq!(got.len(), want.len());
    if let Some(i) = (0..got.len()).find(|&i| got[i] != want[i]) {
        let to = (i + 24).min(got.len());
        panic!(
            "byte {i} differs:\n got {:?}\nwant {:?}",
            &got[i..to],
            &want[i..to]
        );
    }
}

#[test]
fn no_battery_before_any_save() {
    let src = format!("{GAME}var a: u8 = 7 saved\nscene S {{\n  wait 10\n}}\nstart S\n");
    assert_eq!(battery_after(&src, &RunOptions::default(), 1), None);
}

#[test]
fn a_battery_given_at_power_on_is_what_restore_reads() {
    let saver = format!("{GAME}{SAVER}");
    let battery = battery_after(&saver, &RunOptions::default(), 1).unwrap();
    let src = format!(
        "{GAME}var a: u8 = 0 saved\nvar b: i16 = 0 saved\nrecord P {{ x: u8 = 0, y: fx = 0 }}\n\
         var p: P = P() saved\nvar v: v2 = (0, 0) saved\nvar xs: u8[3] = [0, 0, 0] saved\n\
         var ok: bool = false\nvar had: bool = false\nvar other: bool = true\n\
         scene S {{\n  had = has_save(2)\n  other = has_save(0)\n  ok = restore(2)\n  wait 10\n}}\nstart S\n"
    );
    let options = RunOptions {
        battery: Some(battery),
        ..RunOptions::default()
    };
    let v = vars_after(&src, &options, 1);
    assert_eq!(v["had"], 1);
    assert_eq!(v["other"], 0);
    assert_eq!(v["ok"], 1);
    assert_eq!(v["a"], 7);
    assert_eq!(v["b"], -2);
    assert_eq!(v["p.x"], 1);
    assert_eq!(v["p.y"], 384, "1.5 in 256ths");
    assert_eq!(v["v.x"], 3 << 8, "px in 256ths");
    assert_eq!(v["v.y"], 4 << 8);
}

/// A rebuild that adds a saved var, drops one and changes another's type
/// keeps the save of the rest: the new var keeps its initializer, the
/// retyped one is skipped.
#[test]
fn restore_copies_known_tags_and_skips_the_rest() {
    let saver = format!(
        "{GAME}var a: u8 = 7 saved\nvar gone: u8 = 5 saved\nvar t: u8 = 9 saved\n\
         scene S {{\n  save(0)\n  wait 10\n}}\nstart S\n"
    );
    let battery = battery_after(&saver, &RunOptions::default(), 1).unwrap();
    let src = format!(
        "{GAME}var new: u8 = 3 saved\nvar a: u8 = 0 saved\nvar t: u16 = 1 saved\nvar ok: bool = false\n\
         scene S {{\n  ok = restore(0)\n  wait 10\n}}\nstart S\n"
    );
    let options = RunOptions {
        battery: Some(battery),
        ..RunOptions::default()
    };
    let v = vars_after(&src, &options, 1);
    assert_eq!(v["ok"], 1);
    assert_eq!(v["a"], 7);
    assert_eq!(v["new"], 3);
    assert_eq!(v["t"], 1, "a var whose type changed is skipped");
}

/// A slot past the layout's count is never saved, as on the ROM.
#[test]
fn a_slot_past_the_count_saves_nothing() {
    let src = format!(
        "{GAME}var big: u8[4000] saved\nvar ok: bool = true\nvar has: bool = true\n\
         scene S {{\n  save(2)\n  has = has_save(2)\n  ok = restore(2)\n  wait 10\n}}\nstart S\n"
    );
    let v = vars_after(&src, &RunOptions::default(), 1);
    assert_eq!(v["has"], 0);
    assert_eq!(v["ok"], 0);
}

const UNIONS: &str = "union Shape { Dot, Box(w: u8, h: u8), Tone(f: u16) }\n\
     record Slot { hp: u8 = 3, shape: Shape = .Dot }\n\
     var s: Shape = .Tone(f: 4660) saved\nvar r: Slot = Slot(shape: .Box(w: 7, h: 9)) saved\n\
     var cells: Slot[2] saved\n";

/// Leaf deEv0H: a saved union's record is its layout image, as the ROM's
/// WRAM copy holds it (patterns.md Errata 126, 173): the tag, the variant's
/// index, then the largest payload's bytes, zero past the variant's fields;
/// a record and an array holding one the same within theirs. The image
/// holds it, not a store beside it, so a `.sav` carries it.
#[test]
fn a_saved_union_is_its_layout_image_in_the_sav() {
    let src = format!("{GAME}{UNIONS}scene S {{\n  save(0)\n  wait 10\n}}\nstart S\n");
    let files = parse_clean("t.ldh", &src);
    let checked = check(&files);
    let p = typed(&checked);
    let image = |name: &str| match name {
        "s" => vec![2, 0x34, 0x12],
        "r" => vec![3, 1, 7, 9],
        _ => vec![3, 0, 0, 0, 3, 0, 0, 0],
    };
    // In the typed AST's order, which save.rs follows.
    let records: Vec<(u16, Vec<u8>)> = (p.globals.iter())
        .filter(|g| g.saved)
        .map(|g| (tag_of(p, &g.name), image(&g.name)))
        .collect();
    assert_eq!(records.len(), 3);
    let lens: Vec<u16> = records.iter().map(|(_, b)| b.len() as u16).collect();
    let mut want = Image::blank(8192);
    assert!(want.save(Layout::new(8192, &lens).unwrap(), 0, &records));
    let got = battery_after(&src, &RunOptions::default(), 1).expect("a battery after a save");
    same_bytes(&got, want.bytes());
}

/// A saved union restores from a `.sav` given at power-on: the image is
/// what carries it across runs.
#[test]
fn a_saved_union_restores_from_a_given_battery() {
    let saver = format!("{GAME}{UNIONS}scene S {{\n  save(0)\n  wait 10\n}}\nstart S\n");
    let battery = battery_after(&saver, &RunOptions::default(), 1).unwrap();
    let src = format!(
        "{GAME}{}var kind: u8 = 9\nvar f: u16 = 0\nvar w: u8 = 0\n\
         scene S {{\n  s = .Dot\n  r = Slot()\n  restore(0)\n  match s {{\n    .Tone(tf) => {{ f = tf }}\n    _ => {{ f = 1 }}\n  }}\n  match r.shape {{\n    .Box(bw, bh) => {{ w = bw + bh }}\n    _ => {{ w = 1 }}\n  }}\n  wait 10\n}}\nstart S\n",
        UNIONS
            .replace(".Tone(f: 4660)", ".Dot")
            .replace("Slot(shape: .Box(w: 7, h: 9))", "Slot()")
    );
    let options = RunOptions {
        battery: Some(battery),
        ..RunOptions::default()
    };
    let v = vars_after(&src, &options, 1);
    assert_eq!(v["f"], 4660);
    assert_eq!(v["w"], 16);
}

/// A union's tag form spells its variants and their payloads, so a change
/// to either gives the var another tag (05 ▸ Save/SRAM, Revision 751).
#[test]
fn a_unions_type_form_spells_its_variants_and_payloads() {
    let src = format!("{GAME}{UNIONS}scene S {{\n  wait 10\n}}\nstart S\n");
    let files = parse_clean("t.ldh", &src);
    let checked = check(&files);
    let p = typed(&checked);
    let ty = |name: &str| &p.globals.iter().find(|g| g.name == name).unwrap().ty;
    assert_eq!(
        sav::type_form(p, ty("s")),
        "Shape(Dot,Box{w:u8,h:u8},Tone{f:u16})"
    );
    assert_eq!(
        sav::type_form(p, ty("cells")),
        "Slot{hp:u8,shape:Shape(Dot,Box{w:u8,h:u8},Tone{f:u16})}[2]"
    );
}

// ---- a saved text (question 996 (a)) ------------------------------------

/// A saved text's record value: a count, then each glyph's two bytes
/// ([`sav::glyph_code`]), zero-padded to [`sav::TEXT_RECORD`].
fn glyph_value(glyphs: &[Glyph]) -> Vec<u8> {
    let cap = usize::from(sav::TEXT_CAP);
    let mut out = vec![glyphs.len().min(cap) as u8];
    for g in glyphs.iter().take(cap) {
        out.extend(sav::glyph_code(g).to_le_bytes());
    }
    out.resize(usize::from(sav::TEXT_RECORD), 0);
    out
}

/// [`glyph_value`] of a text of plain characters.
fn text_value(glyphs: &str) -> Vec<u8> {
    let gs: Vec<Glyph> = glyphs.chars().map(Glyph::Char).collect();
    glyph_value(&gs)
}

/// Question 996 (a): a saved text's record is its glyphs' codes, and its
/// type form spells the capacity, so a record holding one names it in its
/// fields' forms.
#[test]
fn a_saved_text_is_its_glyphs_codes_in_the_sav() {
    let src = format!(
        "{GAME}var name: text = \"AB\" saved\nrecord M {{ name: text, hp: u8 }}\n\
         var party: M[2] saved\nscene S {{\n  save(0)\n  wait 10\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    let checked = check(&files);
    let p = typed(&checked);
    let ty = |name: &str| &p.globals.iter().find(|g| g.name == name).unwrap().ty;
    assert_eq!(sav::type_form(p, ty("name")), "text128");
    assert_eq!(sav::type_form(p, ty("party")), "M{name:text128,hp:u8}[2]");
    let records = vec![
        (tag_of(p, "name"), text_value("AB")),
        // A record's text is its glyphs' codes within its image; each
        // element's, one after another.
        (
            tag_of(p, "party"),
            [text_value(""), vec![0], text_value(""), vec![0]].concat(),
        ),
    ];
    let lens: Vec<u16> = records.iter().map(|(_, b)| b.len() as u16).collect();
    let mut want = Image::blank(8192);
    assert!(want.save(Layout::new(8192, &lens).unwrap(), 0, &records));
    let got = battery_after(&src, &RunOptions::default(), 1).expect("a battery after a save");
    same_bytes(&got, want.bytes());
}

/// A template saved shows its glyphs: its holes were read when it was
/// saved, as question 772 (b) ruled, a live one's value taken then.
#[test]
fn a_saved_template_is_the_glyphs_it_shows_when_saved() {
    let src = format!(
        "{GAME}var gold: u16 = 20\nvar said: text = \"{{gold}}G\" saved\n\
         scene S {{\n  gold = 99\n  save(0)\n  wait 10\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    let checked = check(&files);
    let p = typed(&checked);
    let records = vec![(tag_of(p, "said"), text_value("99G"))];
    let lens: Vec<u16> = records.iter().map(|(_, b)| b.len() as u16).collect();
    let mut want = Image::blank(8192);
    assert!(want.save(Layout::new(8192, &lens).unwrap(), 0, &records));
    let got = battery_after(&src, &RunOptions::default(), 1).expect("a battery after a save");
    same_bytes(&got, want.bytes());
}

/// A text whose parts would pass the capacity saves the parts of it
/// that fit, as the ROM's showing writes them (textstore.asm ▸ TsFits
/// stops before a part that would pass the buffer's end): one literal
/// of 160 saves none of it, and a template's 70 glyphs then 70 more
/// saves the first part alone.
#[test]
fn a_saved_text_past_the_capacity_is_cut_by_whole_parts() {
    let long: String = "AB".repeat(80);
    let whole = format!(
        "{GAME}var name: text = \"{long}\" saved\nscene S {{\n  save(0)\n  wait 10\n}}\nstart S\n"
    );
    let parts = format!(
        "{GAME}var a: text = \"{}\"\nvar b: text = \"{}\"\nvar name: text = \"{{a}}{{b}}\" saved\n\
         scene S {{\n  save(0)\n  wait 10\n}}\nstart S\n",
        "AB".repeat(35),
        "AB".repeat(35)
    );
    for (src, glyphs) in [(whole, ""), (parts, &"AB".repeat(35))] {
        let src = src.as_str();
        let files = parse_clean("t.ldh", src);
        let checked = check(&files);
        let p = typed(&checked);
        let records = vec![(tag_of(p, "name"), text_value(glyphs))];
        let lens: Vec<u16> = records.iter().map(|(_, b)| b.len() as u16).collect();
        let mut want = Image::blank(8192);
        assert!(want.save(Layout::new(8192, &lens).unwrap(), 0, &records));
        let got = battery_after(src, &RunOptions::default(), 1).expect("a battery after a save");
        same_bytes(&got, want.bytes());
    }
}

/// A char past the BMP saves as its Private Use code and restores as
/// itself in the same build, the glyphs this build numbers handed by the
/// host that lowered it.
#[test]
fn a_scalar_past_the_bmp_saves_as_its_private_use_code() {
    let src = format!(
        "{GAME}var name: text = \"A\\u{{10001}}\" saved\nscene S {{\n  save(0)\n  wait 10\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    let checked = check(&files);
    let p = typed(&checked);
    let records = vec![(tag_of(p, "name"), text_value("A\u{10001}"))];
    let lens: Vec<u16> = records.iter().map(|(_, b)| b.len() as u16).collect();
    let mut want = Image::blank(8192);
    assert!(want.save(Layout::new(8192, &lens).unwrap(), 0, &records));
    let got = battery_after(&src, &RunOptions::default(), 1).expect("a battery after a save");
    same_bytes(&got, want.bytes());
    // The same build restores it: the run's glyphs name it.
    let round = format!(
        "{GAME}var name: text = \"\" saved\nvar ok: bool = false\n\
         scene S {{\n  ok = restore(0)\n  save(1)\n  wait 10\n}}\nstart S\n"
    );
    let options = RunOptions {
        battery: Some(got),
        save_glyphs: Some(vec![Glyph::Char('A'), Glyph::Char('\u{10001}')]),
        ..RunOptions::default()
    };
    let again = battery_after(&round, &options, 1).expect("a battery after a save");
    let image = Image::from_bytes(again);
    let restored = image.restore(1).unwrap();
    assert_eq!(
        restored[0].1,
        text_value("A\u{10001}"),
        "the PUA code came back"
    );
}

/// A scalar this build's glyphs lack restores as the blank, which saves
/// back as the blank's own code ([`sav::BLANK_CODE`]), as the ROM's glyph
/// 0 does; a host that hands no glyphs keeps every scalar, which no
/// same-build save can make differ.
#[test]
fn a_missing_glyph_restores_as_the_blank_and_saves_back_as_its_code() {
    let saver = format!(
        "{GAME}var name: text = \"HEROQ\" saved\nscene S {{\n  save(0)\n  wait 10\n}}\nstart S\n"
    );
    let battery = battery_after(&saver, &RunOptions::default(), 1).unwrap();
    let round = format!(
        "{GAME}var name: text = \"\" saved\nvar ok: bool = false\n\
         scene S {{\n  ok = restore(0)\n  save(1)\n  wait 10\n}}\nstart S\n"
    );
    let run = |glyphs: Option<Vec<Glyph>>| {
        let options = RunOptions {
            battery: Some(battery.clone()),
            save_glyphs: glyphs,
            ..RunOptions::default()
        };
        let again = battery_after(&round, &options, 1).expect("a battery after a save");
        Image::from_bytes(again).restore(1).unwrap()[0].1.clone()
    };
    // This build numbers HERO but not Q.
    assert_eq!(
        run(Some(vec![
            Glyph::Char('H'),
            Glyph::Char('E'),
            Glyph::Char('R'),
            Glyph::Char('O')
        ])),
        text_value("HERO\u{0}"),
        "Q restored as the blank and saved as the blank's own code"
    );
    // No glyphs handed: every scalar keeps, the record round-trips.
    assert_eq!(run(None), text_value("HEROQ"));
}

/// An old build saved the blank as 0x0000; the blank's code is its own now
/// (review rv226 F7), and a record still holding 0 restores as the blank,
/// which saves back as [`sav::BLANK_CODE`]. 0 is no glyph's code any more,
/// since NUL is never numbered.
#[test]
fn an_old_blank_record_still_restores_as_the_blank() {
    let round = format!(
        "{GAME}var name: text = \"\" saved\nvar ok: bool = false\n\
         scene S {{\n  ok = restore(0)\n  save(1)\n  wait 10\n}}\nstart S\n"
    );
    let mut value = vec![5u8];
    for c in ['H', 'E', 'R', 'O'] {
        value.extend(sav::glyph_code(&ldh_ir::ast::Glyph::Char(c)).to_le_bytes());
    }
    value.extend([0, 0]); // the old blank
    value.resize(usize::from(sav::TEXT_RECORD), 0);
    let tag = sav::tag("name", "text128");
    let mut image = Image::blank(8192);
    assert!(image.save(
        Layout::new(8192, &[sav::TEXT_RECORD]).unwrap(),
        0,
        &[(tag, value)]
    ));
    let options = RunOptions {
        battery: Some(image.bytes().to_vec()),
        ..RunOptions::default()
    };
    let again = battery_after(&round, &options, 1).expect("a battery after a save");
    let saved = Image::from_bytes(again).restore(1).unwrap()[0].1.clone();
    assert_eq!(
        saved,
        text_value("HERO\u{0}"),
        "the old blank restored as the blank, saved as its own code"
    );
    assert_eq!(
        u16::from_le_bytes([saved[9], saved[10]]),
        0xFFFF,
        "the blank's code is its own, not the old 0x0000"
    );
}

/// A named glyph (`\g{…}`) has no character, so only a list of glyphs can
/// spell its code back: the write side already agrees (the record holds
/// [`sav::glyph_code`]'s Private Use code whatever the glyph), and the
/// host's list — [`sav::save_glyphs`]' walk — holds the glyph too, so a
/// restored text saves the same code again instead of the blank's (leaf
/// gkIazN).
#[test]
fn a_saved_named_glyph_restores_as_itself() {
    let src = format!(
        "{GAME}var name: text = \"\\g{{btn_a}}Z\" saved\n\
         scene S {{\n  save(0)\n  name = \"\"\n  restore(0)\n  save(1)\n  wait 10\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    let checked = check(&files);
    let want = glyph_value(&[Glyph::Named("btn_a".to_owned()), Glyph::Char('Z')]);
    let options = RunOptions {
        save_glyphs: Some(sav::save_glyphs(&checked.typed)),
        ..RunOptions::default()
    };
    let battery = battery_after(&src, &options, 1).expect("a battery after a save");
    let image = Image::from_bytes(battery);
    for slot in [0, 1] {
        assert_eq!(
            image.restore(slot).unwrap()[0].1,
            want,
            "slot {slot}: the named glyph's codes, not the blank's"
        );
    }
}

/// The glyph a record's code maps back to is the named glyph, not a
/// character of the Private Use block holding its code: the interpreter's
/// cells hold characters only, so a run whose record carries `display`
/// stops at the restored named glyph (draw.rs) where the blank the code
/// restored as before drew.
#[test]
fn a_restored_named_glyph_stops_a_drawing_run_as_undrawn() {
    let src = format!(
        "{GAME}var name: text = \"\\g{{btn_a}}\" saved\n\
         scene S {{\n  clear(bg)\n  save(0)\n  name = \"\"\n  restore(0)\n  wait 1\n  text name at (0, 0)\n  wait 1\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    let checked = check(&files);
    let options = RunOptions {
        save_glyphs: Some(sav::save_glyphs(&checked.typed)),
        ..RunOptions::default()
    };
    let mut i = Interp::start(&checked, &options).expect("power-on");
    i.set_shape(TraceShape {
        display: true,
        ..TraceShape::default()
    });
    let mut stopped = None;
    for _ in 0..4 {
        if let Err(e) = i.tick(&[]) {
            stopped = Some(e);
            break;
        }
    }
    match stopped {
        Some(RunError::Unsupported(u)) => assert!(
            u.what.contains("named glyph"),
            "the restored glyph stops as itself, not as {u:?}"
        ),
        Some(other) => panic!("the run stopped with {other:?}, not the named glyph"),
        None => panic!("the restored glyph drew: the blank stood where the named glyph's code was"),
    }
}
