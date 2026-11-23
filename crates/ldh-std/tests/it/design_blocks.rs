//! The modules whose design part prints them whole are those blocks, byte
//! for byte: `std/sound.ldh` is the `ldh` blocks under 05-kernel-sequencer.md
//! ▸ The module, `std.sound`, `std/sequencer.ldh` those under ▸ The kernel,
//! `std.sequencer`, and `std/grid.ldh` those under 05-runtime-kernels.md ▸
//! `std.grid` ▸ The bodies, and `std/racer.ldh` those under
//! 05-kernel-racer.md ▸ The kernel before its `std.bands` paragraph,
//! `std/bands.ldh` those after it, and `std/reg.ldh` the one under
//! 05-runtime-kernels.md ▸ The services, hardware layer and `std` side by
//! side, `std/shmup.ldh` those under 05-kernel-shmup.md ▸ The kernel, and
//! `std/draw.ldh` those under 05-kernel-draw.md ▸ The kernel, and
//! `std/wipes.ldh` and `std/bigsprite.ldh` those under 05-kernel-rogue.md ▸
//! `std.wipes` and `std.bigsprite`,
//! each joined by one blank line. Editing either
//! side alone fails here, so the part and the embedded source cannot drift.
//!
//! The parts are read with `include_str!`, at compile time, so the test does
//! no I/O, as the crate's lints require.

use ldh_std::Module;

const SEQUENCER: &str = include_str!("../../../../project/design/05-kernel-sequencer.md");
const KERNELS: &str = include_str!("../../../../project/design/05-runtime-kernels.md");
const RACER: &str = include_str!("../../../../project/design/05-kernel-racer.md");
const SHMUP: &str = include_str!("../../../../project/design/05-kernel-shmup.md");
const ROGUE: &str = include_str!("../../../../project/design/05-kernel-rogue.md");
const DRAW: &str = include_str!("../../../../project/design/05-kernel-draw.md");

/// A Markdown heading's level, its count of leading `#`s; 0 for a line
/// that is not a heading.
fn level(line: &str) -> usize {
    let hashes = line.bytes().take_while(|b| *b == b'#').count();
    if hashes > 0 && line[hashes..].starts_with(' ') {
        hashes
    } else {
        0
    }
}

/// The `ldh` blocks of `part` under the last of `headings`, each heading
/// found after the one before it, up to the next heading of the same level
/// or higher, joined by one blank line.
fn blocks_under(part: &str, headings: &[&str]) -> String {
    blocks_until(part, headings, None)
}

/// [`blocks_under`]'s blocks after the first line outside a block that
/// starts with `from`.
fn blocks_from(part: &str, headings: &[&str], from: &str) -> String {
    let at = part
        .find(&format!("\n{}\n", headings[headings.len() - 1]))
        .expect("the heading");
    let start = part[at..]
        .lines()
        .scan(at, |pos, line| {
            let here = *pos;
            *pos += line.len() + 1;
            Some((here, line))
        })
        .find(|(_, l)| l.starts_with(from))
        .map(|(p, _)| p)
        .unwrap_or_else(|| panic!("no line starting {from:?}"));
    let heading = headings[headings.len() - 1];
    blocks_under(&format!("\n{heading}\n{}", &part[start..]), &[heading])
}

/// [`blocks_under`]'s blocks, ending also at the first line outside a block
/// that starts with `until`, when one is given.
fn blocks_until(part: &str, headings: &[&str], until: Option<&str>) -> String {
    let mut at = 0;
    for heading in headings {
        let found = part[at..]
            .find(&format!("\n{heading}\n"))
            .unwrap_or_else(|| panic!("the part has no heading {heading:?} after {at}"));
        at += found + heading.len() + 2;
    }
    let last = level(headings.last().expect("a heading"));
    let mut blocks = Vec::new();
    let mut current: Option<String> = None;
    for line in part[at..].lines() {
        match current.as_mut() {
            None if (1..=last).contains(&level(line)) => break,
            None if until.is_some_and(|u| line.starts_with(u)) => break,
            None if line == "```ldh" => current = Some(String::new()),
            None => {}
            Some(_) if line == "```" => blocks.push(current.take().unwrap()),
            Some(body) => {
                body.push_str(line);
                body.push('\n');
            }
        }
    }
    assert!(!blocks.is_empty(), "no ldh block under {headings:?}");
    blocks.join("\n")
}

#[test]
fn std_sound_is_the_parts_module_blocks() {
    assert_eq!(
        Module::Sound.source(),
        blocks_under(SEQUENCER, &["## The module, `std.sound`"])
    );
}

#[test]
fn std_sequencer_is_the_parts_kernel_blocks() {
    assert_eq!(
        Module::Sequencer.source(),
        blocks_under(SEQUENCER, &["## The kernel, `std.sequencer`"])
    );
}

#[test]
fn std_grid_is_05s_bodies_blocks() {
    assert_eq!(
        Module::Grid.source(),
        blocks_under(
            KERNELS,
            &["### `std.grid` (edition 1)", "#### The bodies (edition 1)"]
        )
    );
}

#[test]
fn a_section_ends_at_the_next_heading_of_its_level_or_higher() {
    let part = "\n## A\n```ldh\na\n```\n### A1\n```ldh\nb\n```\n## B\n```ldh\nc\n```\n";
    assert_eq!(blocks_under(part, &["## A"]), "a\n\nb\n");
    assert_eq!(blocks_under(part, &["## A", "### A1"]), "b\n");
    assert_eq!(blocks_under(part, &["## B"]), "c\n");
}

#[test]
fn std_racer_is_the_kernels_blocks_before_std_bands() {
    assert_eq!(
        Module::Racer.source(),
        blocks_until(RACER, &["## The kernel"], Some("**`std.bands`**"))
    );
}

#[test]
fn a_section_may_end_at_a_line_that_starts_a_given_text() {
    let part = "\n## A\n```ldh\na\n```\nStop here.\n```ldh\nb\n```\n## B\n";
    assert_eq!(blocks_until(part, &["## A"], Some("Stop")), "a\n");
    assert_eq!(blocks_until(part, &["## A"], None), "a\n\nb\n");
}

#[test]
fn std_bands_is_the_kernels_blocks_after_its_paragraph() {
    assert_eq!(
        Module::Bands.source(),
        blocks_from(RACER, &["## The kernel"], "**`std.bands`**")
    );
}

#[test]
fn std_hw_gb_reg_is_05s_hardware_block() {
    assert_eq!(
        Module::Reg.source(),
        blocks_under(
            KERNELS,
            &["## The services, hardware layer and `std` side by side"]
        )
    );
}

#[test]
fn std_shmup_is_the_kernels_blocks() {
    assert_eq!(
        Module::Shmup.source(),
        blocks_under(SHMUP, &["## The kernel"])
    );
}

#[test]
fn std_draw_is_the_kernels_blocks() {
    assert_eq!(
        Module::Draw.source(),
        blocks_under(DRAW, &["## The kernel"])
    );
}

#[test]
fn std_wipes_is_the_roguelike_parts_blocks() {
    assert_eq!(
        Module::Wipes.source(),
        blocks_under(ROGUE, &["### `std.wipes`"])
    );
}

#[test]
fn std_bigsprite_is_the_roguelike_parts_blocks() {
    assert_eq!(
        Module::Bigsprite.source(),
        blocks_under(ROGUE, &["### `std.bigsprite`"])
    );
}

#[test]
fn std_platformer_is_05s_bodies_blocks() {
    assert_eq!(
        Module::Platformer.source(),
        blocks_under(
            KERNELS,
            &[
                "### `std.platformer` (edition 1)",
                "#### The bodies (edition 1)"
            ]
        )
    );
}

#[test]
fn std_framing_is_05s_bodies_block() {
    assert_eq!(
        Module::Framing.source(),
        blocks_under(
            KERNELS,
            &[
                "### `std.framing` (edition 1)",
                "#### The bodies (edition 1)"
            ]
        )
    );
}
