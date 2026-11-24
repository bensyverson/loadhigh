//! Where one script's emitted bytes go: by source line (each LIR block's
//! line) and by LIR op kind, in SM83 bytes, not op counts. Written for
//! the RPG's Battle.main, a scene script past one 16 KB bank (leaf
//! frERfm).
//!
//! Usage: `LDH_GBCLI=… cargo run -q -p ldh --example script_bytes --
//! PATH SCRIPT [PASSES] [--top N]`, SCRIPT a LIR script or routine name
//! (`Battle.main`), PASSES as `ldh build --passes` takes it (default
//! all).
//!
//! The by-line figures size the assembly `ldh build` emits, split at its
//! block labels; their total is the script's section, which rgbasm's
//! "grew too big … reached" gives too (check one against the other). The
//! by-op figures size [`ldh_gb::emit_marked`]'s assembly, which marks each
//! op with a comment: the marks stand between lines the peephole pass
//! would join (the register tracker reads past them), so its total may be
//! a few bytes bigger, and is printed beside the real one (equal for
//! Battle.main on 2026-11-22). A `copy` or `cast` is also
//! counted by its width in bytes. A run of copies ldh-gb emits as one loop
//! (copy_runs.rs; patterns.md Errata 430) is marked once, at its first op,
//! so it counts as one copy of its first op's width.

use std::collections::BTreeMap;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut top = 20usize;
    if let Some(i) = args.iter().position(|a| a == "--top") {
        top = args
            .get(i + 1)
            .and_then(|n| n.parse().ok())
            .unwrap_or_else(|| fail("--top takes a count"));
        args.drain(i..=i + 1);
    }
    let (Some(path), Some(name)) = (args.first(), args.get(1)) else {
        fail("usage: script_bytes PATH SCRIPT [PASSES] [--top N]")
    };
    let passes = match args.get(2) {
        Some(list) => ldh_opt::Passes::parse(list).unwrap_or_else(|e| fail(&e.to_string())),
        None => ldh_opt::Passes::all(),
    };
    let (lir, asm) = ldh::game::load(path, None)
        .and_then(|g| {
            let checked = ldh::game::check(path, &g)?;
            ldh::build::lower_and_emit(&ldh::build::gbcli(), path, &checked, &passes)
        })
        .unwrap_or_else(|e| fail(&format!("{e:?}")));
    let (sid, blocks) = lir
        .scripts
        .iter()
        .map(|s| (&s.name, &s.blocks))
        .chain(lir.routines.iter().map(|r| (&r.name, &r.blocks)))
        .enumerate()
        .find(|(_, (n, _))| *n == name)
        .map(|(sid, (_, b))| (sid, b))
        .unwrap_or_else(|| fail(&format!("no script or routine named {name}")));
    let marked = ldh_gb::emit_marked(&lir).unwrap_or_else(|e| fail(&format!("{e:?}")));

    // By line: the real assembly, split at the block labels `S<sid>_B<n>`.
    let by_block = block_bytes(&asm, sid);
    let real: u32 = by_block.values().sum();
    let mut by_line: BTreeMap<u32, u32> = BTreeMap::new();
    for (bid, bytes) in &by_block {
        *by_line.entry(blocks[*bid].line).or_default() += bytes;
    }

    // By op: the marked assembly, split at the marks.
    let mut by_kind: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    let mut by_width: BTreeMap<u16, (u32, u32)> = BTreeMap::new();
    let mut by_line_kind: BTreeMap<(u32, String), u32> = BTreeMap::new();
    let mut by_class: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    let mut marked_total = 0;
    for (mark, bytes) in op_bytes(&marked, sid) {
        marked_total += bytes;
        let (bid, kind, width) = match mark {
            Mark::Op(bid, i) => {
                let op = &blocks[bid].ops[i];
                (bid, kind_of(op), copy_width(op))
            }
            Mark::Term(bid) => (bid, "(terminator)".to_owned(), None),
            Mark::Other(bid) => (bid, "(block data)".to_owned(), None),
        };
        let e = by_kind.entry(kind.clone()).or_default();
        e.0 += 1;
        e.1 += bytes;
        if let Some(w) = width {
            let e = by_width.entry(w).or_default();
            e.0 += 1;
            e.1 += bytes;
        }
        if let Mark::Op(bid, i) = mark
            && let Some(classes) = copy_classes(&blocks[bid].ops[i])
        {
            let e = by_class.entry(classes).or_default();
            e.0 += 1;
            e.1 += bytes;
        }
        *by_line_kind.entry((blocks[bid].line, kind)).or_default() += bytes;
    }

    println!("{name} (script {sid}): {} blocks", blocks.len());
    println!("section bytes, as emitted: {real}");
    println!("section bytes, marked by op: {marked_total}");
    println!("\nby source line (as emitted), top {top}:");
    let mut lines: Vec<_> = by_line.into_iter().collect();
    lines.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    for (line, bytes) in lines.iter().take(top) {
        println!("  {line:>5}  {bytes:>6}  {:>5.1}%", pct(*bytes, real));
    }
    println!("\nby op kind (marked): count, bytes");
    let mut kinds: Vec<_> = by_kind.into_iter().collect();
    kinds.sort_by_key(|k| std::cmp::Reverse((k.1).1));
    for (kind, (n, bytes)) in &kinds {
        println!(
            "  {kind:<22} {n:>5}  {bytes:>6}  {:>5.1}%",
            pct(*bytes, marked_total)
        );
    }
    println!("\ncopies and same-width casts by width in bytes (marked): count, bytes");
    for (w, (n, bytes)) in by_width.iter().rev() {
        println!("  {w:>4}  {n:>5}  {bytes:>6}");
    }
    println!("\ncopies by destination <- source operand class (marked): count, bytes");
    let mut classes: Vec<_> = by_class.into_iter().collect();
    classes.sort_by_key(|c| std::cmp::Reverse((c.1).1));
    for (c, (n, bytes)) in &classes {
        println!("  {c:<14} {n:>5}  {bytes:>6}");
    }
    println!("\nby line and op kind (marked), top {top}:");
    let mut cells: Vec<_> = by_line_kind.into_iter().collect();
    cells.sort_by_key(|c| std::cmp::Reverse(c.1));
    for ((line, kind), bytes) in cells.iter().take(top) {
        println!("  {line:>5}  {kind:<22} {bytes:>6}");
    }
}

fn fail(why: &str) -> ! {
    eprintln!("script_bytes: {why}");
    std::process::exit(2)
}

fn pct(n: u32, of: u32) -> f64 {
    f64::from(n) * 100.0 / f64::from(of.max(1))
}

/// The op's kind as `ldh ir --json` names it.
fn kind_of(op: &ldh_ir::lir::Op) -> String {
    match serde_json::to_value(op) {
        Ok(serde_json::Value::String(s)) => s,
        Ok(serde_json::Value::Object(m)) => m.keys().next().cloned().unwrap_or_default(),
        _ => "?".to_owned(),
    }
}

/// A `copy`'s width, or a `cast`'s that moves bytes as they are.
fn copy_width(op: &ldh_ir::lir::Op) -> Option<u16> {
    match op {
        ldh_ir::lir::Op::Copy { dst, src } | ldh_ir::lir::Op::Cast { dst, src }
            if dst.ty().bytes() == src.ty().bytes() && dst.ty().frac() == src.ty().frac() =>
        {
            Some(dst.ty().bytes() as u16)
        }
        _ => None,
    }
}

/// A `copy`'s operand classes, `dst <- src` (`abs`, `tmp`, `ind`, …).
fn copy_classes(op: &ldh_ir::lir::Op) -> Option<String> {
    let ldh_ir::lir::Op::Copy { dst, src } = op else {
        return None;
    };
    let class = |o: &ldh_ir::lir::Operand| match serde_json::to_value(o) {
        Ok(serde_json::Value::Object(m)) => m.keys().next().cloned().unwrap_or_default(),
        _ => "?".to_owned(),
    };
    Some(format!("{} <- {}", class(dst), class(src)))
}

/// Each of script `sid`'s blocks' bytes in `asm`, from its label to the
/// next of its blocks' labels or the next section.
fn block_bytes(asm: &str, sid: usize) -> BTreeMap<usize, u32> {
    let prefix = format!("S{sid}_B");
    let mut out = BTreeMap::new();
    let mut at: Option<usize> = None;
    for line in asm.lines() {
        if line.starts_with("SECTION") {
            at = None;
            continue;
        }
        if let Some(bid) = line
            .strip_prefix(&prefix)
            .and_then(|r| r.strip_suffix(':'))
            .and_then(|n| n.parse().ok())
        {
            at = Some(bid);
            out.entry(bid).or_insert(0);
            continue;
        }
        if let Some(bid) = at {
            *out.entry(bid).or_insert(0) += size(line);
        }
    }
    out
}

/// What a run of marked code belongs to.
#[derive(Clone, Copy)]
enum Mark {
    Op(usize, usize),
    Term(usize),
    /// A block's bytes after its terminator: data the block reads.
    Other(usize),
}

/// The bytes after each of script `sid`'s marks in `marked`, up to the
/// next mark, block label of another script, or section.
fn op_bytes(marked: &str, sid: usize) -> Vec<(Mark, u32)> {
    let mut out: Vec<(Mark, u32)> = Vec::new();
    let mut at: Option<Mark> = None;
    let mut ours = false;
    for line in marked.lines() {
        if line.starts_with("SECTION") {
            if let Some(Mark::Term(b)) = at {
                at = Some(Mark::Other(b));
            }
            ours = false;
            continue;
        }
        if let Some(rest) = line.strip_prefix("; @op ") {
            let n: Vec<usize> = rest.split(' ').filter_map(|x| x.parse().ok()).collect();
            ours = n[0] == sid;
            at = ours.then_some(Mark::Op(n[1], n[2]));
            continue;
        }
        if let Some(rest) = line.strip_prefix("; @term ") {
            let n: Vec<usize> = rest.split(' ').filter_map(|x| x.parse().ok()).collect();
            ours = n[0] == sid;
            at = ours.then_some(Mark::Term(n[1]));
            continue;
        }
        if !ours {
            continue;
        }
        let Some(mark) = at else { continue };
        let bytes = size(line);
        match out.last_mut() {
            Some((last, n)) if same(*last, mark) => *n += bytes,
            _ => out.push((mark, bytes)),
        }
    }
    out
}

fn same(a: Mark, b: Mark) -> bool {
    match (a, b) {
        (Mark::Op(x, i), Mark::Op(y, j)) => x == y && i == j,
        (Mark::Term(x), Mark::Term(y)) | (Mark::Other(x), Mark::Other(y)) => x == y,
        _ => false,
    }
}

const REGS: [&str; 8] = ["a", "b", "c", "d", "e", "h", "l", "[hl]"];
const PAIRS: [&str; 6] = ["bc", "de", "hl", "sp", "af", "hl,"];
const ONE_BYTE_PLACES: [&str; 8] = [
    "[hl]", "[hl+]", "[hl-]", "[hli]", "[hld]", "[bc]", "[de]", "[c]",
];

/// One RGBDS line's bytes of SM83 code or data; 0 for a label, comment,
/// directive that emits nothing, or blank line. Panics on an instruction
/// it does not know, so a total is never silently short.
fn size(line: &str) -> u32 {
    let line = line.split(';').next().unwrap_or("").trim();
    if line.is_empty() || line.ends_with(':') || !line.contains(char::is_alphanumeric) {
        return 0;
    }
    let (op, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let rest = rest.trim();
    let args: Vec<&str> = if rest.is_empty() {
        Vec::new()
    } else {
        split_args(rest)
    };
    let reg = |s: &str| REGS.contains(&s);
    match op.to_ascii_lowercase().as_str() {
        "assert" | "def" | "export" | "section" | "align" | "pushs" | "pops" => 0,
        "db" => args.iter().map(|a| db_bytes(a)).sum(),
        "dw" => 2 * args.len() as u32,
        "ds" => args
            .first()
            .and_then(|n| parse_num(n))
            .unwrap_or_else(|| panic!("ds of no constant size: {line}")),
        "nop" | "halt" | "di" | "ei" | "ret" | "reti" | "rla" | "rra" | "rlca" | "rrca" | "cpl"
        | "scf" | "ccf" | "daa" | "rst" | "push" | "pop" | "inc" | "dec" => 1,
        "stop" | "jr" => 2,
        "call" => 3,
        "jp" => {
            if args == ["hl"] || args == ["[hl]"] {
                1
            } else {
                3
            }
        }
        "bit" | "set" | "res" | "rl" | "rr" | "rlc" | "rrc" | "sla" | "sra" | "srl" | "swap" => 2,
        "add" | "adc" | "sub" | "sbc" | "and" | "xor" | "or" | "cp" => match args.as_slice() {
            ["hl", _] => 1,
            ["sp", _] => 2,
            [x] | ["a", x] => {
                if reg(x) {
                    1
                } else {
                    2
                }
            }
            _ => panic!("unknown ALU form: {line}"),
        },
        "ldh" => {
            if args.contains(&"[c]") {
                1
            } else {
                2
            }
        }
        "ld" => match args.as_slice() {
            ["sp", "hl"] => 1,
            ["hl", s] if s.starts_with("sp") => 2,
            [d, _] if PAIRS.contains(d) => 3,
            [d, s] if ONE_BYTE_PLACES.contains(d) || ONE_BYTE_PLACES.contains(s) => {
                if *d == "[hl]" && !reg(s) { 2 } else { 1 }
            }
            [d, s] if d.starts_with('[') || s.starts_with('[') => 3,
            [d, s] if reg(d) && reg(s) => 1,
            [d, _] if reg(d) => 2,
            _ => panic!("unknown ld form: {line}"),
        },
        _ => panic!("unknown instruction: {line}"),
    }
}

/// `s`'s operands split at top-level commas (none inside a string or
/// parentheses), lowercased registers left as written.
fn split_args(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut quoted, mut start) = (0i32, false, 0);
    for (i, c) in s.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '(' | '[' if !quoted => depth += 1,
            ')' | ']' if !quoted => depth -= 1,
            ',' if !quoted && depth == 0 => {
                out.push(s[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(s[start..].trim());
    out
}

/// A `db` item's bytes: a string's characters, else one.
fn db_bytes(item: &str) -> u32 {
    item.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .map_or(1, |s| s.chars().count() as u32)
}

fn parse_num(s: &str) -> Option<u32> {
    let s = s.trim();
    if let Some(h) = s.strip_prefix('$') {
        u32::from_str_radix(h, 16).ok()
    } else {
        s.parse().ok()
    }
}
