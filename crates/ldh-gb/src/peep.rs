//! An SM83 peephole pass over the emitted scripts' and routines' code,
//! one of the research's compiler-only candidates (rulings ▸
//! Ninety-second round 9; project/2026-11-15-gb-optimizations-research.md,
//! item 4): the rows each load their operands, so one row's store is often
//! the next row's load of the same byte. With no label between them,
//! nothing else can run between the two instructions but an interrupt,
//! and the interrupt handlers touch neither LIR's temporaries nor the
//! game's state, so the second needs not run:
//!
//! - `ld [X], a` then `ld a, [X]` (and `ldh`): A already holds it;
//! - `ld a, [X]` twice: the second loads what A holds;
//! - `jp L` straight before `L:`: the jump goes where the code falls.
//!
//! `X` is only a temporary (`hT0 + n`), the wide scratch (`hWide + n`) or a
//! work RAM address: never an I/O register, whose read may differ.

/// `code` with the rewrites made.
pub(crate) fn run(code: &str) -> String {
    let lines: Vec<&str> = code.lines().collect();
    let mut out: Vec<&str> = Vec::with_capacity(lines.len());
    for (i, line) in lines.iter().enumerate() {
        if let Some(prev) = out.last()
            && (reloads(prev, line) || (line == prev && load(line).is_some()))
        {
            continue;
        }
        if let Some(target) = line.strip_prefix("\tjp ")
            && !target.contains(',')
            && lines
                .get(i + 1)
                .is_some_and(|next| label(next) == Some(target))
        {
            continue;
        }
        out.push(line);
    }
    let mut s = out.join("\n");
    if code.ends_with('\n') {
        s.push('\n');
    }
    s
}

/// The place `line` loads A from (`ld a, [X]` or `ldh a, [X]`), and which
/// of the two it is.
fn load(line: &str) -> Option<(&str, &str)> {
    let (op, rest) = line.strip_prefix('\t')?.split_once(' ')?;
    let place = rest.strip_prefix("a, [")?.strip_suffix(']')?;
    ((op == "ld" || op == "ldh") && plain(place)).then_some((op, place))
}

/// Whether `line` loads A from the place `prev` just stored A to.
fn reloads(prev: &str, line: &str) -> bool {
    let Some((op, place)) = load(line) else {
        return false;
    };
    prev.strip_prefix('\t')
        .and_then(|p| p.strip_prefix(op))
        .and_then(|p| p.strip_prefix(" ["))
        .and_then(|p| p.strip_suffix("], a"))
        == Some(place)
}

/// A place no interrupt handler writes and whose read has no effect.
fn plain(place: &str) -> bool {
    if let Some(n) = place
        .strip_prefix("hT0 + ")
        .or_else(|| place.strip_prefix("hWide + "))
    {
        return n.bytes().all(|b| b.is_ascii_digit());
    }
    place
        .strip_prefix('$')
        .filter(|h| h.len() == 4)
        .and_then(|h| u16::from_str_radix(h, 16).ok())
        .is_some_and(|a| (0xC000..0xE000).contains(&a))
}

/// The label `line` defines, when it is a label.
fn label(line: &str) -> Option<&str> {
    let name = line.trim_end_matches(':');
    (line.ends_with(':') && !line.starts_with(['\t', ';', ' ']) && !name.is_empty()).then_some(name)
}
