//! Leaf nKrsTG: the edges of Sokoban's forms (patterns.md Errata 36 to
//! 43) that the backend refuses by name rather than lowering wrongly.
//! Written after the forms were built, each was green on its first run.

use ldh_lower::LowerError;

use crate::support::lower_text;

fn refused(text: &str, why: &str) {
    match lower_text("p", text) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(why), "{what}"),
        other => panic!("not refused for {why}: {other:?}"),
    }
}

const HEAD: &str = "game P { target: dmg, edition: 1 }\n";

/// A reference in a task's frame has no generation check (Errata 39); the
/// checker refuses a plain one held across a wait where a `kill` can end
/// it, and an optional one, read by `if let` after the wait, reaches here.
#[test]
fn a_task_holding_a_reference_in_a_program_that_kills_is_refused() {
    refused(
        &format!(
            "{HEAD}actor M 8x8 {{\n  on press b {{ kill }}\n}}\nactor R 8x8 {{\n  on press a {{ await ride(none) }}\n}}\ntask ride(m: M?) {{\n  wait 3\n  if let x = m {{ x.pos.x += 1 }}\n}}\nscene S {{\n  spawn M()\n  spawn R()\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        "K5's generation check",
    );
}

/// A static frame per call site holds one activation (Errata 38).
#[test]
fn an_await_in_a_pooled_kinds_code_is_refused() {
    refused(
        &format!(
            "{HEAD}var n: u8 = 0\nactor M 8x8 {{\n  on press a {{ await bump() }}\n}}\npool ms: M[2]\ntask bump() {{\n  wait 1\n  n += 1\n}}\nscene S {{\n  spawn M() in ms\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        "an `await` in a pooled kind's code",
    );
}

/// 06's per-kind offset table is not built (Errata 39): a protocol's
/// field through a reference of no one kind must sit at one offset. (A
/// walk over the protocol knows each group's kind, so needs none.)
#[test]
fn a_protocol_field_at_two_offsets_is_refused() {
    refused(
        &format!(
            "{HEAD}protocol Hot {{ heat: u8 }}\nvar t: u8 = 0\nactor A: Hot 8x8 {{\n  heat: u8 = 1\n}}\nactor B: Hot 8x8 {{\n  pad: u8 = 0\n  heat: u8 = 2\n}}\nfn heat_of(h: Hot) -> u8 {{ return h.heat }}\nscene S {{\n  spawn A()\n  spawn B()\n  every frame {{ t = heat_of(B) }}\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        "at two offsets",
    );
}

/// Only a width format is built (Errata 41).
#[test]
fn a_zero_padded_hole_is_refused() {
    refused(
        &format!(
            "{HEAD}var n: u16 = 7\nscene S {{\n  text \"{{n:05}}\" at (0, 0)\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        "a text hole with a format other than a width",
    );
}

/// A scene map's index read at its start is a `var` or a constant
/// (Errata 36).
#[test]
fn a_scene_map_chosen_by_a_computed_index_is_refused() {
    refused(
        &format!(
            "{HEAD}tiles tt (a, b)\nmap m1 cell 8 legend {{ '.': a }} \"\"\"\n..\n\"\"\"\nmap m2 cell 8 legend {{ '.': b }} \"\"\"\n..\n\"\"\"\nlet MS: map[2] = [m1, m2]\nvar k: u8 = 0\nscene S {{\n  map MS[k + 1]\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        "chosen by an index other than a `var` or a constant",
    );
}
