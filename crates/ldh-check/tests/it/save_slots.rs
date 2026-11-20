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
fn the_count_is_judged_against_a_32k_save_rams_first_bank() {
    let src = "game G { target: dmg, edition: 1, sram: 32768, save_slots: 255 }\n\
               var big: u8[40] saved\nscene S {\n  save(0)\n  wait 1\n}\nstart S\n";
    let got = shown(src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("leaves each slot 30 bytes"), "{got:#?}");
}
