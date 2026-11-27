//! The first reading of what an emitted instruction does to `A` and the
//! flags, hand-written over the instruction's text: kept as the reference
//! the typed table (sm83) is checked against (ldh's tests/it/sm83_table.rs
//! and sm83_corpus.rs). Nothing in the backend calls it; the register
//! tracker and the peephole pass read typed instructions (sm83).

use crate::sm83::Use;

/// One line of the scripts' code.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Line<'a> {
    /// A label: a jump may arrive with any register contents.
    Label(&'a str),
    /// A line that emits no code: a comment, a blank, an `ASSERT`.
    Quiet,
    /// An instruction: its mnemonic and its operands as written.
    Insn(&'a str, Args<'a>),
}

/// Up to two operands, as written.
type Args<'a> = (Option<&'a str>, Option<&'a str>);

fn parse(line: &str) -> Line<'_> {
    let t = line.trim();
    if t.is_empty() || t.starts_with(';') || t.starts_with("ASSERT ") {
        return Line::Quiet;
    }
    if !line.starts_with(['\t', ' ']) {
        return Line::Label(t.trim_end_matches(':'));
    }
    let (op, rest) = t.split_once(' ').unwrap_or((t, ""));
    let rest = rest.trim();
    let args = if rest.is_empty() {
        (None, None)
    } else {
        match rest.split_once(", ") {
            Some((x, y)) => (Some(x), Some(y)),
            None => (Some(rest), None),
        }
    };
    Line::Insn(op, args)
}

/// Whether control may go elsewhere than the next line: a jump, a call,
/// a return or a restart, conditional or not.
fn branches(op: &str) -> bool {
    matches!(op, "jp" | "jr" | "call" | "ret" | "reti" | "rst")
}

/// The ALU operations on `A` with one operand.
fn alu(op: &str) -> bool {
    matches!(
        op,
        "add" | "adc" | "sub" | "sbc" | "and" | "or" | "xor" | "cp"
    )
}

/// The CB-prefixed rotates and shifts.
fn rotate(op: &str) -> bool {
    matches!(
        op,
        "rl" | "rr" | "rlc" | "rrc" | "sla" | "sra" | "srl" | "swap"
    )
}

/// How the instruction meets `A`.
fn a_use(op: &str, (x, y): Args<'_>) -> Use {
    if branches(op) {
        return Use::Reads;
    }
    match (op, x, y) {
        ("xor" | "sub", Some("a"), None) => Use::Kills,
        (o, Some(_), None) if alu(o) => Use::Reads,
        // `add a, n`, `adc a, n` and the like, when written with A.
        (o, Some("a"), Some(_)) if alu(o) => Use::Reads,
        ("ld" | "ldh", Some(d), Some(s)) => {
            if s == "a" {
                Use::Reads
            } else if d == "a" {
                Use::Kills
            } else {
                Use::Passes
            }
        }
        ("inc" | "dec", Some("a"), None) => Use::Reads,
        (o, Some("a"), None) if rotate(o) => Use::Reads,
        ("rlca" | "rla" | "rrca" | "rra" | "cpl" | "daa", None, None) => Use::Reads,
        ("bit" | "set" | "res", Some(_), Some("a")) => Use::Reads,
        ("push", Some("af"), None) => Use::Reads,
        ("pop", Some("af"), None) => Use::Kills,
        ("nop" | "di" | "ei" | "scf" | "ccf", None, None) => Use::Passes,
        ("inc" | "dec" | "push" | "pop" | "add", Some(_), _) => Use::Passes,
        (o, Some(_), _) if rotate(o) => Use::Passes,
        ("bit" | "set" | "res", Some(_), Some(_)) => Use::Passes,
        _ => Use::Reads,
    }
}

/// How the instruction meets the flags, taken whole: only an instruction
/// that sets every flag kills them.
fn f_use(op: &str, (x, y): Args<'_>) -> Use {
    if branches(op) {
        return Use::Reads;
    }
    match (op, x, y) {
        ("adc" | "sbc", _, _) => Use::Reads,
        (o, Some(_), _) if alu(o) && !(o == "add" && y.is_some() && x != Some("a")) => Use::Kills,
        ("rl" | "rr" | "rla" | "rra" | "ccf" | "daa", _, _) => Use::Reads,
        ("push", Some("af"), None) => Use::Reads,
        ("pop", Some("af"), None) => Use::Kills,
        (o, Some(_), None) if rotate(o) => Use::Kills,
        ("rlca" | "rrca", None, None) => Use::Kills,
        ("ld" | "ldh", Some(d), Some(s)) if !d.starts_with("hl") || !s.starts_with("sp") => {
            Use::Passes
        }
        ("push" | "pop" | "nop" | "di" | "ei" | "set" | "res", _, _) => Use::Passes,
        // `inc`, `dec`, `bit`, `scf`, `cpl` and `add hl, rr` set some flags
        // and keep others; their effect is left unknown.
        ("inc" | "dec" | "bit" | "scf" | "cpl", _, _) => Use::Passes,
        ("add", Some("hl"), Some(_)) => Use::Passes,
        _ => Use::Reads,
    }
}

/// This reading's answers for the instruction on `line`, for the test that
/// holds the typed table (sm83) to them: how it meets `A` and the flags,
/// and whether it branches. None for a line that is no instruction.
pub fn probe(line: &str) -> Option<(Use, Use, bool)> {
    match parse(line) {
        Line::Insn(op, args) => Some((a_use(op, args), f_use(op, args), branches(op))),
        Line::Label(_) | Line::Quiet => None,
    }
}
