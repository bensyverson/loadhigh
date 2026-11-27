//! Review probes of the typed SM83 backend (reviewer-typed, 2026-11-27).
//!
//! The table's `a_use`/`f_use` answers feed `live` (which decides whether
//! A1's and the pointer prologue's shortcuts may drop a flag-setting `add`
//! or an A load). Where the table says an instruction kills or passes
//! what flow.rs, main's reading, said it reads, a shortcut can fire that
//! did not before. This enumerates every mnemonic over a pool of
//! operands (valid and not) and compares the liveness `live` answers with
//! flow.rs's, so forms outside the corpus are held to the same bar.

use ldh_gb::sm83::{Item, live, parse_line};

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
enum U {
    Kills,
    Passes,
    Reads,
}

fn of_flow(u: ldh_gb::sm83::Use) -> U {
    match u {
        ldh_gb::sm83::Use::Kills => U::Kills,
        ldh_gb::sm83::Use::Passes => U::Passes,
        ldh_gb::sm83::Use::Reads => U::Reads,
    }
}

/// How `live` meets `insn`: after it, a block label (neither live) and
/// then a reader of the thing asked about.
fn of_live(line: &str, a: bool) -> U {
    let insn = parse_line(line);
    let to_label = live(&[insn.clone(), parse_line("S1_B1:")], a);
    let reader = if a { "\tld b, a" } else { "\tadc 1" };
    let to_reader = live(&[insn, parse_line(reader)], a);
    match (to_label, to_reader) {
        (true, _) => U::Reads,
        (false, true) => U::Passes,
        (false, false) => U::Kills,
    }
}

const MNEMONICS: &[&str] = &[
    "ld", "ldh", "push", "pop", "add", "adc", "sub", "sbc", "and", "or", "xor", "cp", "inc", "dec",
    "rlca", "rrca", "rla", "rra", "rlc", "rrc", "rl", "rr", "sla", "sra", "swap", "srl", "bit",
    "res", "set", "jp", "jr", "call", "ret", "reti", "rst", "nop", "halt", "stop", "di", "ei",
    "daa", "cpl", "scf", "ccf",
];

const OPERANDS: &[&str] = &[
    "a",
    "b",
    "c",
    "d",
    "e",
    "h",
    "l",
    "bc",
    "de",
    "hl",
    "sp",
    "af",
    "[hl]",
    "[hl+]",
    "[hl-]",
    "[bc]",
    "[de]",
    "[c]",
    "[$C123]",
    "[$FF80]",
    "[hT0 + 1]",
    "5",
    "$1234",
    "L_1",
    "sp + 2",
    "nz",
    "z",
    "nc",
    "@+3",
    "@",
];

#[test]
fn live_is_never_less_conservative_than_flow_rs_on_any_operand_form() {
    let mut worse = Vec::new();
    let mut seen = 0;
    for m in MNEMONICS {
        let mut lines = vec![format!("\t{m}")];
        for x in OPERANDS {
            lines.push(format!("\t{m} {x}"));
            for y in OPERANDS {
                lines.push(format!("\t{m} {x}, {y}"));
            }
        }
        for line in lines {
            let Item::Insn(_) = parse_line(&line) else {
                continue;
            };
            let Some((fa, ff, _)) = ldh_gb::flow_probe(&line) else {
                continue;
            };
            seen += 1;
            for (a, flow) in [(true, fa), (false, ff)] {
                let (new, old) = (of_live(&line, a), of_flow(flow));
                if new < old {
                    worse.push(format!(
                        "{line:?} {}: live says {new:?}, flow.rs {old:?}",
                        if a { "A" } else { "flags" }
                    ));
                }
            }
        }
    }
    assert!(seen > 5000, "only {seen} forms");
    assert!(
        worse.is_empty(),
        "{} forms:\n{}",
        worse.len(),
        worse.join("\n")
    );
}

/// F1: an exported label is entered from anywhere (`call`, a table, the
/// runtime), so the tracker forgets at it. main read `raw.ends_with("::")`
/// off the trimmed line; the typed `exported` flag is set only for a line
/// that parses as exactly `name::`, so `Ex:: ` (a trailing space, which
/// stays Opaque) is a plain, visible label and the store after it, which a
/// caller may reach with a different A, is dropped.
#[test]
fn an_exported_label_with_trailing_space_still_forgets() {
    let code = "SECTION \"g.ldh:1:s\", ROMX, BANK[1]\n\tld a, 5\n\tld [$C123], a\nEx:: \n\tld [$C123], a\n";
    let out = ldh_gb::track_code(code);
    assert_eq!(out, code, "the store after an exported label must stay");
}

/// F3: a relative jump spelled so it stays Opaque (`jr  z, @+6`, two
/// spaces) has no typed offset, so nothing marked the labels in its reach:
/// `S0_B1` met its one visible way in and dropped the load the jump's way
/// needs. A section with such a line is left as written.
#[test]
fn an_opaque_relative_jump_still_taints_the_labels_it_may_reach() {
    let code = "\nSECTION \"t\", ROMX, BANK[1]\nS0_B0:\n\tld hl, $C100\n\tjr  z, @+6\n\tld hl, $C200\n\tld a, [hl]\nS0_B1:\n\tld a, [$C200]\n\tld [$C300], a\n\tret\n";
    let out = ldh_gb::track_code(code);
    assert!(out.contains("S0_B1:\n\tld a, [$C200]\n"), "{out}");
}
