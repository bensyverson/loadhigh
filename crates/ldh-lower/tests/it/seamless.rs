//! Leaf HHg8Nu: `goto X seamless [fade N]` in the lowering (04 §7 ▸ Tile
//! data under `seamless`). The goto carries its fade to the hardware
//! layer and `loading` reads a program word; what the ROM does not build
//! is refused by name: a draw the interpreter stops too (a map past the
//! hardware map, the camera streamer's), an `edits` map's draw, and a
//! seamless change in a program whose palettes a `cut` or an `await fade`
//! also steps. The oracle's seamless.rs runs the built ones.

use ldh_ir::lir::{Seamless, Term};
use ldh_lower::LowerError;

use crate::support::lower_text;

const HEAD: &str = "game P { target: dmg, edition: 1 }\ntiles t (empty, wall)\n";

fn refused(text: &str, why: &str) {
    match lower_text("p", text) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(why), "{what}"),
        other => panic!("not refused for {why}: {other:?}"),
    }
}

fn map(name: &str, storage: &str, cols: usize, rows: usize) -> String {
    let row = ".".repeat(cols);
    let rows = vec![row; rows].join("\n");
    format!(
        "map {name} cell 8 {storage} legend {{ '.': empty, '#': wall }} \"\"\"\n{rows}\n\"\"\"\n"
    )
}

/// Scene A goes to B with `goto`; B shows `b_map` if any and runs `body`.
fn to_b(decls: &str, goto: &str, b_map: &str, body: &str) -> String {
    format!(
        "{HEAD}{decls}var seen: bool = false\nscene A {{\n  wait 1\n  {goto}\n}}\n\
         scene B {{\n{b_map}  every frame {{ seen = loading }}\n{body}  loop {{ yield }}\n}}\nstart A\n"
    )
}

#[test]
fn a_seamless_goto_carries_its_fade_and_loading_reads_a_word() {
    for (goto, want) in [
        ("goto B seamless", Seamless { fade: None }),
        ("goto B seamless fade 6", Seamless { fade: Some(6) }),
    ] {
        let p = lower_text("p", &to_b("", goto, "", "")).expect("lowers");
        let terms: Vec<Option<Seamless>> = p
            .scripts
            .iter()
            .flat_map(|s| &s.blocks)
            .filter_map(|b| match b.term {
                Term::GotoScene { seamless, .. } => Some(seamless),
                _ => None,
            })
            .collect();
        assert_eq!(terms, [Some(want)], "{goto}");
        assert!(p.memory.symbol("wLoading").is_some(), "{goto}");
        assert!(p.queue.is_some(), "a seamless change needs the write queue");
    }
}

#[test]
fn a_program_with_no_seamless_goto_has_no_loading_word() {
    let p = lower_text(
        "p",
        &to_b("", "goto B", "", "").replace("seen = loading", "seen = true"),
    )
    .expect("lowers");
    assert!(p.memory.symbol("wLoading").is_none());
}

#[test]
fn a_seamless_draw_of_a_map_past_the_hardware_map_is_refused() {
    refused(
        &to_b(&map("m", "", 40, 4), "goto B seamless", "  map m\n", ""),
        "seamless start's draw of a map larger than the hardware's",
    );
}

#[test]
fn a_seamless_draw_of_an_edits_map_is_refused() {
    refused(
        &to_b(
            &map("m", "edits 4", 6, 4),
            "goto B seamless fade 2",
            "  map m\n",
            "",
        ),
        "seamless start's draw of an `edits` map",
    );
}

#[test]
fn a_seamless_change_beside_a_cut_is_refused() {
    refused(
        &to_b("", "goto B seamless", "", "  cut { seen = false }\n"),
        "a `goto … seamless` in a program with a `cut`",
    );
}

#[test]
fn a_seamless_change_beside_an_await_fade_is_refused() {
    refused(
        &to_b("", "goto B seamless fade 2", "", "  await fade out 4\n"),
        "a `goto … seamless` in a program with an `await fade`",
    );
}
