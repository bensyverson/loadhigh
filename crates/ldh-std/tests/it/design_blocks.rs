//! The modules whose design part prints them whole are those blocks, byte
//! for byte: `std/sound.ldh` is the `ldh` blocks under 05-kernel-sequencer.md
//! ▸ The module, `std.sound`, and `std/sequencer.ldh` those under ▸ The
//! kernel, `std.sequencer`, each joined by one blank line. Editing either
//! side alone fails here, so the part and the embedded source cannot drift.
//!
//! The part is read with `include_str!`, at compile time, so the test does
//! no I/O, as the crate's lints require.

use ldh_std::Module;

const PART: &str = include_str!("../../../../project/design/05-kernel-sequencer.md");

/// The `ldh` blocks between the heading `heading` and the next `## `
/// heading, joined by one blank line.
fn blocks_under(heading: &str) -> String {
    let start = PART
        .find(&format!("\n{heading}\n"))
        .unwrap_or_else(|| panic!("the part has no heading {heading:?}"));
    let rest = &PART[start + heading.len() + 2..];
    let section = rest.find("\n## ").map_or(rest, |end| &rest[..end]);
    let mut blocks = Vec::new();
    let mut current: Option<String> = None;
    for line in section.lines() {
        match current.as_mut() {
            None if line == "```ldh" => current = Some(String::new()),
            None => {}
            Some(_) if line == "```" => blocks.push(current.take().unwrap()),
            Some(body) => {
                body.push_str(line);
                body.push('\n');
            }
        }
    }
    assert!(!blocks.is_empty(), "no ldh block under {heading:?}");
    blocks.join("\n")
}

#[test]
fn std_sound_is_the_parts_module_blocks() {
    assert_eq!(
        Module::Sound.source(),
        blocks_under("## The module, `std.sound`")
    );
}

#[test]
fn std_sequencer_is_the_parts_kernel_blocks() {
    assert_eq!(
        Module::Sequencer.source(),
        blocks_under("## The kernel, `std.sequencer`")
    );
}
