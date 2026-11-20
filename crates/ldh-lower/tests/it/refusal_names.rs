//! Leaf KNZLgX: a refusal names its construct (crates/ldh-lower/src
//! naming.rs): the expression's kind, the built-in, the name's
//! resolution, the callee, and for a type with no layout the part inside
//! it that has none, never the author's identifier, so
//! scripts/build_survey.py groups one construct into one row.

use ldh_lower::LowerError;

use crate::support::lower_text;

const HEAD: &str = "game P { target: dmg, edition: 1 }\n";

fn refused_as(body: &str, want: &str) {
    let text = format!("{HEAD}{body}");
    match lower_text("p", &text) {
        Err(LowerError::Unsupported { what, .. }) => assert_eq!(what, want),
        other => panic!("not refused as {want}: {other:?}"),
    }
}

// Leaf lIr5KS: a `var` of stored text, an array of texts and a record
// holding one lower now; these name a part with no layout still (a ring
// of more than 256 bytes of items).
#[test]
fn a_var_of_stored_text_lowers() {
    let text = format!("{HEAD}var t: text = \"HI\"\nscene S {{ loop {{ yield }} }}\nstart S\n");
    assert!(lower_text("p", &text).is_ok());
}

#[test]
fn a_var_of_a_record_names_the_field_type_with_no_layout() {
    refused_as(
        "record Line { who: u8, says: ring<u16, 200> }\nvar l: Line\nscene S { loop { yield } }\nstart S\n",
        "a `var` holding a record holding a ring of `u16`s",
    );
}

#[test]
fn a_var_of_an_array_of_rings_names_its_elements() {
    refused_as(
        "var ts: ring<u16, 200>[2]\nscene S { loop { yield } }\nstart S\n",
        "a `var` holding an array of rings of `u16`s",
    );
}

#[test]
fn a_var_of_a_ring_names_its_items() {
    // A ring of up to 256 bytes of items lowers (leaf lIr5KS); a larger
    // one has no layout.
    refused_as(
        "var q: ring<u16, 200> = []\nscene S { loop { yield } }\nstart S\n",
        "a `var` holding a ring of `u16`s",
    );
}

/// `clear` lowers now (patterns.md Errata 230), so `blit` stands for the
/// built-in statements the backend refuses.
#[test]
fn a_built_in_statement_names_the_built_in() {
    refused_as(
        "picture small 16x16 from \"small.png\"\nscene S {\n  blit(small, 0, 0)\n  loop { yield }\n}\nstart S\n",
        "a call of the built-in `blit` as a statement (ldh-assets converts no picture, so the ROM holds no picture's tiles)",
    );
}

#[test]
fn a_built_in_value_names_the_built_in() {
    refused_as(
        "var a: fx = 1.5\nvar n: fx = 0\nscene S {\n  every frame { n = round(a) }\n  loop { yield }\n}\nstart S\n",
        "the built-in `round` as a value",
    );
}

#[test]
fn a_name_names_its_resolution_not_its_spelling() {
    refused_as(
        "palette inverted (black, darkgray, lightgray, white)\nscene S {\n  bg.pal = inverted\n  loop { yield }\n}\nstart S\n",
        "a use of the built-in name `bg.pal`",
    );
}
