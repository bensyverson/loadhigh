//! The typed SM83 parse (ldh-gb sm83; leaf OOalPV) over the corpus: every
//! example game's and fixture program's emitted code, and the code lines
//! the oracle's programs emit (data/oracle-code-lines.txt, from
//! scripts/oracle_code_lines.py), read into typed items and printed back
//! unchanged, with nothing left opaque; the typed table has a row for every
//! instruction among them, and agrees with flow.rs on each (the allowlist
//! in the table says where it does not, and why).
//!
//! The typed parse is also what peep.rs and track.rs read now; the emitted
//! text is held byte for byte by emitted_asm_hashes.rs.

use std::collections::BTreeSet;

use ldh_gb::sm83::{Effects, Item, parse_line, parse_text, print_text};

use crate::asm_corpus::{example_games, fixture_programs, root};
use crate::sm83_table::{explained, flow_disagreements};

/// The code and data sections the compiler writes for the program's own
/// source (named `file.ldh:line:owner`), in ROM, as (header, body).
fn rom_sections(asm: &str) -> Vec<(&str, Vec<&str>)> {
    let mut out: Vec<(&str, Vec<&str>)> = Vec::new();
    let mut keep = false;
    for line in asm.lines() {
        if line.starts_with("SECTION") {
            keep = line.contains(".ldh:") && line.contains(", ROM");
            if keep {
                out.push((line, Vec::new()));
            }
        } else if keep && let Some((_, body)) = out.last_mut() {
            body.push(line);
        }
    }
    out
}

/// Parses `body` and checks the print is the text, with nothing opaque and
/// a table row for every instruction. Returns the instructions' lines.
fn check_lines(what: &str, lines: &[&str], instructions: &mut BTreeSet<String>) {
    for line in lines {
        let item = parse_line(line);
        assert_eq!(item.to_string(), *line, "{what}: round trip");
        match item {
            Item::Opaque(text) => panic!("{what}: opaque line {text:?}"),
            Item::Insn(insn) => {
                assert!(
                    Effects::of(&insn).is_some(),
                    "{what}: no table row for {line:?}"
                );
                instructions.insert((*line).to_owned());
            }
            _ => {}
        }
    }
}

fn check_program(name: &str, asm: &str, instructions: &mut BTreeSet<String>) -> usize {
    // The whole text, runtime included, comes back byte for byte.
    let (items, nl) = parse_text(asm);
    assert_eq!(print_text(&items, nl), asm, "{name}: whole text");
    let mut checked = 0;
    for (header, body) in rom_sections(asm) {
        check_lines(&format!("{name}: {header}"), &body, instructions);
        checked += body.len();
    }
    checked
}

/// The table and flow.rs agree on every instruction the corpus emits but
/// where the table allowlists the difference.
fn check_flow(instructions: &BTreeSet<String>) {
    for line in instructions {
        for which in flow_disagreements(line) {
            let Item::Insn(i) = parse_line(line) else {
                unreachable!()
            };
            assert!(explained(which, &i), "{which:?} disagreement on {line:?}");
        }
    }
}

#[test]
fn the_oracle_corpus_code_lines_read_back_unchanged_with_a_table_row_each() {
    let text =
        std::fs::read_to_string(root().join("crates/ldh/tests/it/data/oracle-code-lines.txt"))
            .expect("the oracle's code lines (scripts/oracle_code_lines.py)");
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines.len() > 1000, "only {} lines", lines.len());
    let mut instructions = BTreeSet::new();
    // Section headers are not in the fixture; everything else is.
    check_lines("oracle corpus", &lines, &mut instructions);
    assert!(
        instructions.len() > 300,
        "only {} forms",
        instructions.len()
    );
    check_flow(&instructions);
    // The corpus holds every kind of line the parse makes: labels (local
    // and exported too), data, asserts, comments, relative jumps and
    // symbol expressions.
    let kinds: Vec<Item> = lines.iter().map(|l| parse_line(l)).collect();
    assert!(
        kinds
            .iter()
            .any(|k| matches!(k, Item::Label { exported: true, .. }))
    );
    assert!(kinds.iter().any(|k| matches!(k, Item::Data(..))));
    assert!(kinds.iter().any(|k| matches!(k, Item::Assert(_))));
    assert!(kinds.iter().any(|k| matches!(k, Item::Comment(_))));
    assert!(text.contains(", @+"), "a relative jump");
    assert!(text.contains("LOW(") && text.contains("HIGH(") && text.contains("BANK("));
}

#[test]
fn every_fixture_programs_emitted_code_reads_back_unchanged() {
    let mut instructions = BTreeSet::new();
    let mut lines = 0;
    for (name, asm) in fixture_programs() {
        lines += check_program(name, asm, &mut instructions);
    }
    assert!(lines > 5000, "only {lines} lines");
    check_flow(&instructions);
}

#[test]
fn every_example_games_emitted_code_reads_back_unchanged() {
    let mut instructions = BTreeSet::new();
    let games = example_games();
    for (name, asm) in games {
        check_program(name, asm, &mut instructions);
    }
    if !games.is_empty() {
        assert!(games.len() >= 10, "only {} games", games.len());
        check_flow(&instructions);
    }
}

/// A line of a kind each of the parse's items has, printed as it was
/// written: the forms the emitter makes in code, one by one.
#[test]
fn each_line_form_the_emitter_makes_is_its_own_item() {
    type Is = fn(&Item) -> bool;
    let cases: &[(&str, Is)] = &[
        ("S0_B0:", |i| {
            matches!(
                i,
                Item::Label {
                    exported: false,
                    ..
                }
            )
        }),
        ("TwSel0::", |i| {
            matches!(i, Item::Label { exported: true, .. })
        }),
        (".local:", |i| {
            matches!(
                i,
                Item::Label {
                    exported: false,
                    ..
                }
            )
        }),
        ("\tld a, [hl+]", |i| matches!(i, Item::Insn(_))),
        ("\tld [hl], HIGH(S0_B0)", |i| matches!(i, Item::Insn(_))),
        ("\tld a, BANK(FontTiles0)", |i| matches!(i, Item::Insn(_))),
        ("\tld hl, hT0 + 3", |i| matches!(i, Item::Insn(_))),
        ("\tld [wPoints + PT_PREV + 0], a", |i| {
            matches!(i, Item::Insn(_))
        }),
        ("\tjr nc, @+3", |i| matches!(i, Item::Insn(_))),
        ("\tjr @", |i| matches!(i, Item::Insn(_))),
        ("\tjr @-2", |i| matches!(i, Item::Insn(_))),
        ("\tjp z, L_10", |i| matches!(i, Item::Insn(_))),
        ("\tjp hl", |i| matches!(i, Item::Insn(_))),
        ("\tldh a, [c]", |i| matches!(i, Item::Insn(_))),
        ("\tld hl, sp + 2", |i| matches!(i, Item::Insn(_))),
        ("\trst RST_JPHL", |i| matches!(i, Item::Insn(_))),
        ("\tadd a, 5", |i| matches!(i, Item::Insn(_))),
        ("\tdb 1, 2, $03", |i| matches!(i, Item::Data(..))),
        ("\tdb", |i| matches!(i, Item::Data(..))),
        ("\tdw Glyphs1, 0", |i| matches!(i, Item::Data(..))),
        ("\tds 4", |i| matches!(i, Item::Data(..))),
        ("\tASSERT S0_B0 >= $0100, \"resume label\"", |i| {
            matches!(i, Item::Assert(_))
        }),
        ("; a comment", |i| matches!(i, Item::Comment(_))),
        ("\t; indented", |i| matches!(i, Item::Comment(_))),
        ("", |i| matches!(i, Item::Blank)),
        ("SECTION \"a:1:b\", ROMX, BANK[1]", |i| {
            matches!(i, Item::Section(_))
        }),
        ("DEF X EQU 1", |i| matches!(i, Item::Define(_))),
        // Not read: kept as written.
        ("\tMyMacro 1, 2", |i| matches!(i, Item::Opaque(_))),
        ("\tld hl, sp+2", |i| matches!(i, Item::Opaque(_))),
        ("\tld a, [hli]", |i| matches!(i, Item::Opaque(_))),
        ("\tld a, 5 ; why", |i| matches!(i, Item::Opaque(_))),
        ("    ld a, b", |i| matches!(i, Item::Opaque(_))),
        ("\tld  a, b", |i| matches!(i, Item::Opaque(_))),
        ("\tjr @ + 3", |i| matches!(i, Item::Insn(_))),
        ("\tld a, \\@", |i| matches!(i, Item::Insn(_))),
        ("\\@:", |i| matches!(i, Item::Label { .. })),
    ];
    for (line, is) in cases {
        let item = parse_line(line);
        assert!(is(&item), "{line:?} parsed as {item:?}");
        assert_eq!(item.to_string(), *line);
    }
}

/// An `@`-relative jump's offset is typed, which step 2's edges need.
#[test]
fn a_relative_jump_carries_its_offset() {
    use ldh_gb::sm83::Operand;
    let Item::Insn(i) = parse_line("\tjr nc, @+3") else {
        panic!()
    };
    assert_eq!(i.y, Some(Operand::Here(3)));
    assert!(i.target().is_none());
    let Item::Insn(i) = parse_line("\tjr @") else {
        panic!()
    };
    assert_eq!(i.x, Some(Operand::Here(0)));
    let Item::Insn(i) = parse_line("\tjp nz, L_4") else {
        panic!()
    };
    assert_eq!(i.target().map(|e| e.0.as_str()), Some("L_4"));
}
