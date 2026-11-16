//! What one emitted SM83 instruction reads and writes, for the register
//! tracker (track.rs): its parse, whether it reads or overwrites `A` and
//! the flags, and whether control may leave the straight line there.

/// One line of the scripts' code.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Line<'a> {
    /// A label: a jump may arrive with any register contents.
    Label(&'a str),
    /// A line that emits no code: a comment, a blank, an `ASSERT`.
    Quiet,
    /// An instruction: its mnemonic and its operands as written.
    Insn(&'a str, Args<'a>),
}

/// Up to two operands, as written.
pub(crate) type Args<'a> = (Option<&'a str>, Option<&'a str>);

pub(crate) fn parse(line: &str) -> Line<'_> {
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

/// How an instruction meets a register or the flags further on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Use {
    /// Reads it (or may: control leaves the line here).
    Reads,
    /// Overwrites it whole without reading it.
    Kills,
    /// Neither.
    Passes,
}

/// Whether control may go elsewhere than the next line: a jump, a call,
/// a return or a restart, conditional or not.
pub(crate) fn branches(op: &str) -> bool {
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
pub(crate) fn a_use(op: &str, (x, y): Args<'_>) -> Use {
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
pub(crate) fn f_use(op: &str, (x, y): Args<'_>) -> Use {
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

/// Whether `name` is an LIR block's label (lib.rs ▸ label): no row reads
/// `A` or a flag it has not set itself, so neither is live where a block
/// begins.
fn block(name: &str) -> bool {
    name.strip_prefix('S')
        .and_then(|r| r.split_once("_B"))
        .is_some_and(|(s, b)| {
            !s.is_empty()
                && !b.is_empty()
                && s.bytes().all(|c| c.is_ascii_digit())
                && b.bytes().all(|c| c.is_ascii_digit())
        })
}

/// How `lines` from the start meet `A` (`a`) or the flags: the first
/// instruction that reads or kills it decides. Where a block begins,
/// neither is live; any other label, a branch other than a jump to a
/// block, the end of the code or anything not understood counts as a
/// read.
pub(crate) fn live(lines: &[&str], a: bool) -> bool {
    for line in lines {
        match parse(line) {
            Line::Quiet => {}
            Line::Label(name) => return !block(name),
            Line::Insn("jp" | "jr", (Some(to), None)) if block(to) => return false,
            Line::Insn("jp" | "jr", (Some(_), Some(to))) if block(to) => {
                if !a {
                    return true;
                }
            }
            Line::Insn(op, args) => match if a { a_use(op, args) } else { f_use(op, args) } {
                Use::Reads => return true,
                Use::Kills => return false,
                Use::Passes => {}
            },
        }
    }
    true
}
