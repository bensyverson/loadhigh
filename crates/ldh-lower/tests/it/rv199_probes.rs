//! Review rv199 of 0c480e61 (declared fixed fonts): probes of the
//! lowering's numbering and remaps.

use ldh_ir::lir::{self, Op, TextPiece, TextWaitRun};

use crate::support::lower_text;

const HEAD: &str = "game P { target: dmg, edition: 1 }
font talk fixed from \"assets/fonts/talk.yaff\"
font big fixed from \"assets/fonts/big.yaff\"
var n: u8 = 7
";

fn lowered(body: &str) -> lir::Program {
    lower_text("f", &format!("{HEAD}{body}")).unwrap_or_else(|e| panic!("{e}"))
}

/// Every say's page literals, in the order the text waits were met.
fn say_pages(p: &lir::Program) -> Vec<Vec<usize>> {
    p.text_waits
        .iter()
        .filter_map(|w| match &w.run {
            TextWaitRun::Say(s) => Some(s.pages.iter().flatten().map(|&(_, l)| l).collect()),
            _ => None,
        })
        .collect()
}

/// An actor kind whose scenes' boxes are in two declared fonts: the
/// interpreter types its say in each scene's box font, the ROM must refuse
/// it by name (text_waits.rs ▸ box_font) rather than pick one.
#[test]
fn rv199_a_kind_say_in_scenes_whose_box_fonts_differ_is_refused() {
    let r = lower_text(
        "f",
        &format!(
            "{HEAD}actor A 8x8 {{
  await say \"HI\" speed max
  loop {{ yield }}
}}
scene S {{
  messages rows 2 at row 16 font talk
  spawn A
  loop {{ yield }}
}}
scene T {{
  messages rows 2 at row 16 font big
  spawn A
  loop {{ yield }}
}}
start S
"
        ),
    );
    match r {
        Err(ldh_lower::LowerError::Unsupported { what, .. }) => {
            assert!(what.contains("fonts differ"), "{what}")
        }
        other => panic!("not refused: {:?}", other.map(|p| say_pages(&p))),
    }
}

/// Two declared fonts and the game font, each with a hole: each text's
/// remap names its own run, and the game font's run holds the digits.
#[test]
fn rv199_two_declared_fonts_with_holes_each_remap_into_their_own_run() {
    let p = lowered(
        "scene S {
  text \"A{n}\" at (0, 0)
  text \"B{n}\" at (0, 1) font talk
  text \"C{n}\" at (0, 2) font big
  loop { yield }
}
start S
",
    );
    let texts: Vec<Vec<TextPiece>> = p
        .scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .flat_map(|b| &b.ops)
        .filter_map(|op| match op {
            Op::Text { pieces, .. } => Some(pieces.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(texts.len(), 3);
    assert!(
        !texts[0]
            .iter()
            .any(|x| matches!(x, TextPiece::Remap { .. }))
    );
    let r1 = texts[1].last().cloned();
    let r2 = texts[2].last().cloned();
    let talk_i = p
        .fonts
        .iter()
        .position(|r| r.font.as_deref() == Some("talk"))
        .unwrap();
    let big_i = p
        .fonts
        .iter()
        .position(|r| r.font.as_deref() == Some("big"))
        .unwrap();
    assert_eq!(r1, Some(TextPiece::Remap { run: talk_i as u8 }));
    assert_eq!(r2, Some(TextPiece::Remap { run: big_i as u8 }));
    for i in [talk_i, big_i] {
        assert_eq!(p.fonts[i].remap.len(), 10, "{:?}", p.fonts[i]);
        let (a, b) = (p.fonts[i].first, p.fonts[i].first + p.fonts[i].len);
        for &(from, to) in &p.fonts[i].remap {
            let (g0, g1) = (p.fonts[0].first, p.fonts[0].first + p.fonts[0].len);
            assert!((g0..g1).contains(&u16::from(from)));
            assert!((a..b).contains(&u16::from(to)));
            assert_eq!(
                p.font[usize::from(from) - 1],
                p.font[usize::from(to) - 1],
                "a pair maps a character to itself"
            );
        }
    }
}

/// More than 253 glyphs across the fonts is refused by name, never a
/// wrapped u8: the game font's 200 and a declared font's 60.
#[test]
fn rv199_more_than_253_glyphs_across_fonts_is_refused_by_name() {
    let g1: String = (0..100u32)
        .map(|i| char::from_u32(0x4E00 + i).unwrap())
        .collect();
    let g2: String = (100..200u32)
        .map(|i| char::from_u32(0x4E00 + i).unwrap())
        .collect();
    let talk: String = (0..60u32)
        .map(|i| char::from_u32(0x5000 + i).unwrap())
        .collect();
    let r = lower_text(
        "f",
        &format!(
            "{HEAD}scene S {{\n  text \"{g1}\" at (0, 0)\n  text \"{g2}\" at (0, 2)\n  text \"{talk}\" at (0, 1) font talk\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    );
    match r {
        Err(ldh_lower::LowerError::Unsupported { what, .. }) => {
            assert!(what.contains("253 glyphs"), "{what}")
        }
        other => panic!("not refused: {:?}", other.map(|p| p.font.len())),
    }
}
