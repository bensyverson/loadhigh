//! Review rv238's probes of 417bf7fa ("Refuses a wide text's run at every
//! narrower place…"). Each asserts what the language requires, so a red
//! probe is a finding. (F1's, the guard `else` that cannot fall through,
//! are leaf `IbMoI8`'s and live in its own worktree.)
//!
//! F2: 417bf7fa makes every *copy site* compare leaf counts, but a wide
//! record's text field is built by `text_store.rs ▸ text_parts_wide`, whose
//! zip drops a text value's leaves past the wide run's 129 copy bytes before
//! any copy site sees them. The same value stored straight into the field is
//! refused (F2's own net); built inside the record it lowers, truncated. A
//! `saved` text's own start is a copy site's, and refuses by name.
//!
//! F3: the new spawn-argument arm is keyed on the field's slot being one
//! leaf, which depends on whether the program stores any template at all.

use ldh_ir::lir;

use crate::support::lower_text;

const NARROW: &str = "a saved text's glyphs into a narrower text place (05 ▸ Save/SRAM)";

/// The program lowers, or the probe says why not.
fn lowered(name: &str, text: &str) -> lir::Program {
    match lower_text(name, text) {
        Ok(p) => p,
        Err(e) => panic!("{name}: a legal program is refused: {e}"),
    }
}

/// A program with `n` holes of type `u16`, each naming a local (so a stored
/// template copies it): `n * 2` copy bytes.
fn template(n: usize) -> String {
    "{x:1}".repeat(n)
}

/// A saved record's text field is a wide text place: descriptor, count and
/// 128 glyph numbers, 130 leaves. 64 `u16` holes are 128 copy bytes, which
/// fit its 129; 65 are 130, which do not. The direct store of 65 refuses by
/// name (417bf7fa's net). The construction of the same record must refuse
/// too: `text_parts_wide` zips the narrow value (131 leaves) into the wide
/// staging (130) and drops the 65th hole's high byte, and the copy site then
/// sees 130 into 130 and copies the truncated value.
#[test]
fn a_template_wider_than_a_wide_texts_run_is_refused_inside_a_record_too() {
    const HEAD: &str = "game P { target: dmg, edition: 1, sram: 8192 }\nrecord N { name: text, hp: u8 }\nvar party: N[2] saved\n";
    // The direct store is refused by name: the value's 131 leaves do not fit
    // the place's 130.
    let direct = lower_text(
        "rv238-field-65",
        &format!(
            "{HEAD}scene S {{\n  let x: u16 = 300\n  party[0].name = \"{}\"\n  loop {{ yield }}\n}}\nstart S\n",
            template(65)
        ),
    )
    .expect_err("a template past the wide run is refused at the field");
    assert!(
        direct.to_string().contains(NARROW),
        "the direct store's refusal: {direct}"
    );
    // The construction must refuse by the same name.
    match lower_text(
        "rv238-cons-65",
        &format!(
            "{HEAD}scene S {{\n  let x: u16 = 300\n  party[0] = N(name: \"{}\", hp: 1)\n  loop {{ yield }}\n}}\nstart S\n",
            template(65)
        ),
    ) {
        Err(e) => assert!(
            e.to_string().contains(NARROW),
            "the construction's refusal: {e}"
        ),
        Ok(p) => {
            let last = p
                .text_descs
                .iter()
                .flatten()
                .filter_map(|d| match d {
                    ldh_ir::lir::DescPiece::CopyU16 { offset, .. } => Some(*offset),
                    _ => None,
                })
                .max();
            panic!(
                "a record built with a template wider than the wide run lowered; \
                 its last copy starts at offset {last:?} and is 2 bytes wide, so \
                 its second byte is never copied into the wide staging"
            );
        }
    }
}

/// The control: 64 holes fit (128 copy bytes), so both stores lower.
#[test]
fn a_template_that_fits_a_wide_texts_run_lowers_through_both() {
    const HEAD: &str = "game P { target: dmg, edition: 1, sram: 8192 }\nrecord N { name: text, hp: u8 }\nvar party: N[2] saved\n";
    lowered(
        "rv238-field-64",
        &format!(
            "{HEAD}scene S {{\n  let x: u16 = 300\n  party[0].name = \"{}\"\n  loop {{ yield }}\n}}\nstart S\n",
            template(64)
        ),
    );
    lowered(
        "rv238-cons-64",
        &format!(
            "{HEAD}scene S {{\n  let x: u16 = 300\n  party[0] = N(name: \"{}\", hp: 1)\n  loop {{ yield }}\n}}\nstart S\n",
            template(64)
        ),
    );
}

/// A `saved` text's own start is a copy site's: its value is laid out at the
/// program's widest template's copies (130 with 65 holes), which is one more
/// leaf than the wide place's 130, so the store refuses by name as a record
/// field's does (05 ▸ Save/SRAM, Revision 1364: the guard's reach is the
/// value's and the place's leaf counts). It never lowers truncated.
#[test]
fn a_saved_texts_own_start_past_the_wide_run_is_refused_by_name() {
    const HEAD: &str = "game P { target: dmg, edition: 1, sram: 8192 }\nvar s: text = \"HI\" saved\nvar t: text = \"\"\n";
    let e = lower_text(
        "rv238-saved-65",
        &format!(
            "{HEAD}scene S {{\n  let x: u16 = 300\n  t = \"{}\"\n  loop {{ yield }}\n}}\nstart S\n",
            template(65)
        ),
    )
    .expect_err("a saved text's start past the wide run is refused");
    assert!(e.to_string().contains(NARROW), "the start's refusal: {e}");
    // 64 holes are 128 copy bytes: the start's 129 leaves fit the wide 130,
    // and its head is copied as any narrow value's is.
    lowered(
        "rv238-saved-64",
        &format!(
            "{HEAD}scene S {{\n  let x: u16 = 300\n  t = \"{}\"\n  loop {{ yield }}\n}}\nstart S\n",
            template(64)
        ),
    );
}

/// A wide text passed as a spawn argument is refused by the width's name —
/// 417bf7fa's new arm says so when the field's slot is one leaf. With any
/// stored template in the program the field's slot is 1 + copies leaves
/// (`text_store.rs ▸ copy_bytes`), the new arm's `Some` no longer matches, and
/// the value falls to `(_, None)`'s "this spawn argument", which does not say
/// why. The refusal's wording is the design's (05 ▸ Save/SRAM, Revision
/// 1364: "with the wording a narrow text field's store already gave").
#[test]
fn a_wide_text_spawn_argument_with_a_template_in_the_program_says_why() {
    let e = lower_text(
        "rv238-spawn-templated",
        "game P { target: dmg, edition: 1, sram: 8192 }\nvar saved_name: text = \"HERO\" saved\nvar n: u8 = 0\nvar t: text = \"\"\nactor P 8x8 {\n  name: text = \"\"\n}\nscene S {\n  let m: u8 = n\n  t = \"{m}\"\n  spawn P(name: saved_name)\n  loop { yield }\n}\nstart S\n",
    )
    .expect_err("a wide text spawn argument is refused");
    assert!(
        e.to_string().contains(NARROW),
        "the refusal names the width: {e}"
    );
}

/// The control: without a stored template the field's slot is one leaf, and
/// the arm names the width already.
#[test]
fn a_wide_text_spawn_argument_with_no_template_says_why() {
    let e = lower_text(
        "rv238-spawn-plain",
        "game P { target: dmg, edition: 1, sram: 8192 }\nvar saved_name: text = \"HERO\" saved\nactor P 8x8 {\n  name: text = \"\"\n}\nscene S {\n  spawn P(name: saved_name)\n  loop { yield }\n}\nstart S\n",
    )
    .expect_err("a wide text spawn argument is refused");
    assert!(
        e.to_string().contains(NARROW),
        "the refusal names the width: {e}"
    );
}

/// The arm's other side: a text spawn argument is not built at either width
/// (patterns.md Errata 415), so with a stored template a *narrow* argument
/// must refuse by name too — before, the field's slot grew past one leaf, the
/// arm did not match, and the record arm copied it.
#[test]
fn a_narrow_text_spawn_argument_with_a_template_in_the_program_refuses_by_name() {
    let e = lower_text(
        "rv238-spawn-narrow-templated",
        "game P { target: dmg, edition: 1, sram: 8192 }\nvar n: u8 = 0\nvar t: text = \"\"\nactor P 8x8 {\n  name: text = \"\"\n}\nscene S {\n  let m: u8 = n\n  t = \"{m}\"\n  spawn P(name: \"HI\")\n  loop { yield }\n}\nstart S\n",
    )
    .expect_err("a narrow text spawn argument is not built");
    assert!(
        e.to_string().contains("a text spawn argument"),
        "the refusal names the argument: {e}"
    );
}
