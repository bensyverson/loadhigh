//! `game { save_slots: N }` (rulings ▸ Hundred-ninth round 1; question 770
//! (b); 05 ▸ Save/SRAM): the save RAM's slot count, each slot the first
//! bank past the header divided by N. A count outside 1 to 255, and a
//! saved set whose records pass the stride, are D-SAVE-SLOTS at the
//! setting's value.

use super::core_elab_stmts::typed;

fn parse(name: &str, src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check(name, src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn shown(src: &str) -> Vec<String> {
    ldh_check::check(&[parse("t.ldh", src)])
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{}:{} {} {} | {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// A game of `slots` over `vars`, and the column of the count's value.
fn game(slots: &str, vars: &str) -> (String, usize) {
    let head = "game G { target: dmg, edition: 1, sram: 8192, save_slots: ";
    let src = format!("{head}{slots} }}\n{vars}scene S {{\n  save(0)\n  wait 1\n}}\nstart S\n");
    (src, head.len() + 1)
}

#[test]
fn the_count_is_a_typed_setting() {
    let (src, _) = game("4", "var best: u8 = 1 saved\n");
    assert!(shown(&src).is_empty(), "{:#?}", shown(&src));
    let t = typed(&src);
    assert!(
        t.contains("game G { target: dmg, edition: 1, sram: 8192, save_slots: 4 }"),
        "{t}"
    );
}

#[test]
fn a_saved_set_past_the_stride_is_refused_at_the_count() {
    // 255 slots of (8192 − 8 − 510) / 255 = 30 bytes; the record takes
    // 4 + 40 and the end tag 2; (8192 − 8) / (46 + 2) = 170 slots hold it.
    let (src, col) = game("255", "var big: u8[40] saved\n");
    assert_eq!(
        shown(&src),
        [format!(
            "1:{col} D-SAVE-SLOTS save_slots: 255 leaves each slot 30 bytes, fewer than the 46 the saved vars take | write save_slots as 1 to 170, or save fewer or smaller vars"
        )]
    );
}

#[test]
fn a_saved_set_that_fits_the_stride_exactly_is_not_refused() {
    // 255 slots of 30 bytes: 4 + 24 + 2.
    let (src, _) = game("255", "var fits: u8[24] saved\n");
    assert!(shown(&src).is_empty(), "{:#?}", shown(&src));
    let (src, col) = game("255", "var over: u8[25] saved\n");
    let got = shown(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with(&format!("1:{col} D-SAVE-SLOTS")),
        "{got:#?}"
    );
}

#[test]
fn every_saved_var_counts_its_record_head() {
    // Two vars of 12 bytes: 2 × (4 + 12) + 2 = 34 past 30; one of 24
    // fits, as above.
    let (src, _) = game("255", "var a: u8[12] saved\nvar b: u8[12] saved\n");
    let got = shown(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].contains("fewer than the 34 the saved vars take"),
        "{got:#?}"
    );
}

#[test]
fn a_count_outside_1_to_255_is_refused() {
    for n in ["0", "256", "1000"] {
        let (src, col) = game(n, "var best: u8 = 1 saved\n");
        assert_eq!(
            shown(&src),
            [format!(
                "1:{col} D-SAVE-SLOTS save_slots: {n} is no slot count from 1 to 255 | write save_slots as 1 to 255, or save fewer or smaller vars"
            )],
            "save_slots: {n}"
        );
    }
}

#[test]
fn no_count_derives_the_layout_as_before() {
    let src = "game G { target: dmg, edition: 1, sram: 8192 }\nvar big: u8[4000] saved\n\
               scene S {\n  save(0)\n  wait 1\n}\nstart S\n";
    assert!(shown(src).is_empty(), "{:#?}", shown(src));
}

#[test]
fn the_count_is_judged_against_the_whole_save_ram() {
    // Four slots of (32,768 − 16) / 4 = 8,188 bytes: 4 + 8,000 + 2 fits.
    let src = "game G { target: dmg, edition: 1, sram: 32768, save_slots: 4 }\n\
               var big: u8[8000] saved\nscene S {\n  save(0)\n  wait 1\n}\nstart S\n";
    assert!(shown(src).is_empty(), "{:#?}", shown(src));
    // The same set in 8 KiB: 2,044 a slot.
    let src = "game G { target: dmg, edition: 1, sram: 8192, save_slots: 4 }\n\
               var big: u8[8000] saved\nscene S {\n  save(0)\n  wait 1\n}\nstart S\n";
    let got = shown(src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].contains("leaves each slot 2044 bytes, fewer than the 8006 the saved vars take"),
        "{got:#?}"
    );
}

/// A 16-pattern song's four slots fit a 32 KiB save RAM and not an 8 KiB
/// one: 1,248 + 564 + 564 + 1 of records, 2,391 with the heads and end tag.
#[test]
fn a_16_pattern_songs_four_slots_fit_only_a_32k_save_ram() {
    let vars = "var piece: u8[1248] saved\nvar later: u8[564] saved\n\
                var more: u8[564] saved\nvar slot: u8 = 0 saved\n";
    let big = format!(
        "game G {{ target: dmg, edition: 1, sram: 32768, save_slots: 4 }}\n{vars}\
         scene S {{\n  save(0)\n  wait 1\n}}\nstart S\n"
    );
    assert!(shown(&big).is_empty(), "{:#?}", shown(&big));
    let small = format!(
        "game G {{ target: dmg, edition: 1, sram: 8192, save_slots: 4 }}\n{vars}\
         scene S {{\n  save(0)\n  wait 1\n}}\nstart S\n"
    );
    assert_eq!(
        shown(&small),
        ["1:59 D-SAVE-SLOTS save_slots: 4 leaves each slot 2044 bytes, fewer than the 2395 the saved vars take | write save_slots as 1 to 3, or save fewer or smaller vars".to_string()]
    );
}

// ---- a saved canvas's record is part of the saved set (04 Revision 1710) ----

/// The probe of review rv263 F5: 4 slots of 2,044 bytes; the canvas takes
/// 4 + 1,984, the var 4 + 200, and the end tag 2: 2,194, which the canvas
/// alone (D-CANVAS-SIZE) and the vars alone (D-SAVE-SLOTS) both fit.
#[test]
fn a_saved_canvas_beside_saved_vars_past_the_stride_is_refused_at_the_count() {
    let (src, col) = game("4", "canvas pad 248x32 saved\nvar big: u8[200] saved\n");
    assert_eq!(
        shown(&src),
        [format!(
            "1:{col} D-SAVE-SLOTS save_slots: 4 leaves each slot 2044 bytes, fewer than the 2194 the saved vars and canvases take | write save_slots as 1 to 3, or save fewer or smaller vars or canvases"
        )]
    );
}

/// A canvas whose bytes fit a slot but whose record head and end tag do
/// not: 5 slots of 1,634; 48x136 is 102 tiles, 1,632 bytes, and its record
/// with the end tag 1,638.
#[test]
fn a_saved_canvas_alone_is_counted_with_its_record_head() {
    let (src, col) = game("5", "canvas pad 48x136 saved\n");
    assert_eq!(
        shown(&src),
        [format!(
            "1:{col} D-SAVE-SLOTS save_slots: 5 leaves each slot 1634 bytes, fewer than the 1638 the saved vars and canvases take | write save_slots as 1 to 4, or save fewer or smaller vars or canvases"
        )]
    );
}

#[test]
fn a_saved_set_with_a_canvas_that_fits_the_stride_exactly_is_not_refused() {
    // 1,988 + (4 + 50) + 2 = 2,044.
    let (src, _) = game("4", "canvas pad 248x32 saved\nvar a: u8[50] saved\n");
    assert!(shown(&src).is_empty(), "{:#?}", shown(&src));
    let (src, col) = game("4", "canvas pad 248x32 saved\nvar a: u8[51] saved\n");
    let got = shown(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with(&format!("1:{col} D-SAVE-SLOTS")),
        "{got:#?}"
    );
}

#[test]
fn every_saved_canvas_counts() {
    // Two canvases of 1,988: 3,978 past 2,044 though each fits alone.
    let (src, col) = game("4", "canvas a 248x32 saved\ncanvas b 248x32 saved\n");
    let got = shown(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with(&format!("1:{col} D-SAVE-SLOTS")),
        "{got:#?}"
    );
    assert!(got[0].contains("fewer than the 3978 the"), "{got:#?}");
}

#[test]
fn a_canvas_that_is_not_saved_takes_no_slot() {
    let (src, _) = game("4", "canvas pad 248x32\nvar big: u8[200] saved\n");
    assert!(shown(&src).is_empty(), "{:#?}", shown(&src));
}

/// The remedy names the most slots the whole set holds, or says no count
/// helps where not one slot does.
#[test]
fn a_set_past_the_first_bank_is_refused_with_no_slot_count_to_write() {
    let (src, col) = game("1", "canvas pad 128x128 saved\nvar big: u8[4200] saved\n");
    assert_eq!(
        shown(&src),
        [format!(
            "1:{col} D-SAVE-SLOTS save_slots: 1 leaves each slot 8182 bytes, fewer than the 8306 the saved vars and canvases take | save fewer or smaller vars or canvases"
        )]
    );
}

/// With no `save_slots` the build derives the slot count from the whole
/// set (ldh-ir `Layout::new`, which both executors lay out), so the set
/// must fit one slot of the first bank; refused at the game's name, where
/// the count would be written.
#[test]
fn no_count_refuses_a_set_that_fits_no_slot() {
    let src = "game G { target: dmg, edition: 1, sram: 8192 }\ncanvas pad 128x128 saved\nvar big: u8[4200] saved\n\
               scene S {\n  save(0)\n  wait 1\n}\nstart S\n";
    assert_eq!(
        shown(src),
        ["1:6 D-SAVE-SLOTS the saved vars and canvases take 8306 bytes; with no save_slots, one slot of the first bank holds 8182 | save fewer or smaller vars or canvases".to_string()]
    );
}

#[test]
fn no_count_derives_its_slots_from_a_set_that_fits_one() {
    // 4,100 + 4,004 + 2 = 8,106: one slot, as the build derives.
    let src = "game G { target: dmg, edition: 1, sram: 8192 }\ncanvas pad 128x128 saved\nvar big: u8[4000] saved\n\
               scene S {\n  save(0)\n  wait 1\n}\nstart S\n";
    assert!(shown(src).is_empty(), "{:#?}", shown(src));
}

/// A canvas past a slot alone is D-CANVAS-SIZE's, not also this one's.
#[test]
fn a_canvas_past_a_slot_alone_is_only_d_canvas_size() {
    let (src, _) = game("4", "canvas pad 128x96 saved\nvar big: u8[200] saved\n");
    assert_eq!(
        shown(&src),
        ["2:12 D-CANVAS-SIZE saved canvas pad takes 3,072 bytes; a save slot holds 2,044 | declare each side a multiple of 8 from 8 to 248, and few enough tiles to fit".to_string()]
    );
}

/// A canvas of a size D-CANVAS-SIZE refuses has no record to count.
#[test]
fn a_canvas_of_an_impossible_size_counts_nothing_here() {
    let (src, _) = game("4", "canvas pad 100x96 saved\nvar big: u8[200] saved\n");
    let got = shown(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("D-CANVAS-SIZE"), "{got:#?}");
}

#[test]
fn a_rom_32k_cartridge_is_judged_by_d_no_save_ram_alone() {
    let src = "game G { target: dmg, edition: 1, rom: 32k, save_slots: 4 }\ncanvas pad 248x32 saved\nvar big: u8[200] saved\n\
               scene S {\n  wait 1\n}\nstart S\n";
    let got = shown(src);
    assert!(!got.iter().any(|d| d.contains("D-SAVE-SLOTS")), "{got:#?}");
}

#[test]
fn a_bad_count_names_the_most_slots_the_whole_set_holds() {
    // 1,988 + 54 + 2 = 2,044 a slot: (8,192 − 8) / 2,046 = 4 slots.
    let (src, col) = game("0", "canvas pad 248x32 saved\nvar a: u8[50] saved\n");
    assert_eq!(
        shown(&src),
        [format!(
            "1:{col} D-SAVE-SLOTS save_slots: 0 is no slot count from 1 to 255 | write save_slots as 1 to 4, or save fewer or smaller vars or canvases"
        )]
    );
}

/// A saved record that holds itself has no size to count: D-TYPE-HOLDS-ITSELF
/// is the one report, with or without a `save_slots`, and the count's
/// reading of the types terminates (`sav::image_len`).
#[test]
fn a_saved_record_that_holds_itself_has_no_size_to_count() {
    for (slots, vars) in [
        ("4", "record Q { r: Q }\nvar q: Q saved\n"),
        (
            "4",
            "record Q { r: R }\nrecord R { q: Q }\nvar q: Q saved\n",
        ),
        (
            "4",
            "union U { A, B(r: R) }\nrecord R { u: U }\nvar u: U saved\n",
        ),
    ] {
        let (src, _) = game(slots, vars);
        let got = shown(&src);
        assert!(got.iter().all(|d| !d.contains("D-SAVE-SLOTS")), "{got:#?}");
        let src = format!(
            "game G {{ target: dmg, edition: 1, sram: 8192 }}\n{vars}scene S {{\n  save(0)\n  wait 1\n}}\nstart S\n"
        );
        let got = shown(&src);
        assert!(got.iter().all(|d| !d.contains("D-SAVE-SLOTS")), "{got:#?}");
    }
}
