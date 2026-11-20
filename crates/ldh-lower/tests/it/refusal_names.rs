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

#[test]
fn a_var_of_stored_text_names_the_text() {
    refused_as(
        "var t: text = \"HI\"\nscene S { loop { yield } }\nstart S\n",
        "a `var` holding stored text (`text`)",
    );
}

#[test]
fn a_var_of_a_record_names_the_field_type_with_no_layout() {
    refused_as(
        "record Line { who: u8, says: text }\nvar l: Line = Line(who: 1, says: \"HI\")\nscene S { loop { yield } }\nstart S\n",
        "a `var` holding a record holding stored text (`text`)",
    );
}

#[test]
fn a_var_of_an_array_of_texts_names_its_elements() {
    refused_as(
        "var ts: text[2] = [\"A\", \"B\"]\nscene S { loop { yield } }\nstart S\n",
        "a `var` holding an array of texts",
    );
}

#[test]
fn a_var_of_a_ring_names_its_items() {
    refused_as(
        "var q: ring<u8, 4> = []\nscene S { loop { yield } }\nstart S\n",
        "a `var` holding a ring of `u8`s",
    );
}

#[test]
fn a_spawn_kept_as_a_value_names_the_spawn() {
    refused_as(
        "actor Bomb 8x8 { every frame { yield } }\nscene S {\n  let b = spawn Bomb(pos: (76, 40))\n  loop { yield }\n}\nstart S\n",
        "a spawn as a value",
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
        "actor Rock 8x8 { loop { yield } }\npool rocks: Rock[3]\nvar n: u8 = 0\nscene S {\n  every frame { n = rocks.count }\n  loop { yield }\n}\nstart S\n",
        "the built-in `count` as a value",
    );
}

#[test]
fn a_name_names_its_resolution_not_its_spelling() {
    refused_as(
        "palette inverted (black, darkgray, lightgray, white)\nscene S {\n  bg.pal = inverted\n  loop { yield }\n}\nstart S\n",
        "a use of the built-in name `bg.pal`",
    );
}
