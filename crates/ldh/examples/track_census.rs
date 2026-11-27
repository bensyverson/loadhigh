//! The register tracker's census of a game's labels (ldh-gb track/meet.rs;
//! leaf Im7MIu): for every label in the scripts' and routines' code,
//! whether every way in is visible (the line before, or a forward
//! `jr`/`jp` in its section, and named nowhere else in the program), and
//! for those what the predecessors' register, byte and pointer facts agree
//! on.
//!
//! Usage: `cargo run -q -p ldh --example track_census -- PATH [on|off]
//! [SECTION...]`. `on` runs the tracker with its meet (what a label starts
//! from feeds the next label's predecessors), `off` (default) as today,
//! where every label starts from nothing. Prints a summary, then one line
//! per label of each section whose name ends with a SECTION argument
//! (`sequencer.begin`, `:run`). `--asm FILE` writes the emitted assembly
//! to FILE too.

use std::collections::HashMap;

fn words(text: &str) -> HashMap<&str, usize> {
    let mut n = HashMap::new();
    for w in text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
        if !w.is_empty() {
            *n.entry(w).or_insert(0) += 1;
        }
    }
    n
}

/// Whether `label` lies on a cycle of `section`'s blocks: a block it
/// reaches by falling through or jumping jumps back to it. A back edge
/// that closes no cycle is the block order's, not a loop's.
fn on_cycle(section: &str, label: &str) -> bool {
    let mut succ: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut cur: Option<&str> = None;
    let mut falls = false;
    for line in section.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with(';') || line.starts_with("SECTION") {
            continue;
        }
        if !line.starts_with(['\t', ' ']) {
            let name = t.trim_end_matches(':');
            if let (Some(c), true) = (cur, falls) {
                succ.entry(c).or_default().push(name);
            }
            cur = Some(name);
            falls = true;
            continue;
        }
        let (op, rest) = t.split_once(' ').unwrap_or((t, ""));
        let target = rest.rsplit(", ").next().unwrap_or("");
        if let (Some(c), "jp" | "jr") = (cur, op)
            && !target.starts_with('@')
            && target != "hl"
        {
            succ.entry(c).or_default().push(target);
        }
        falls = !(matches!(op, "jp" | "jr") && !rest.contains(", ") || t == "ret" || t == "reti");
    }
    let mut seen: Vec<&str> = Vec::new();
    let mut todo: Vec<&str> = succ.get(label).cloned().unwrap_or_default();
    while let Some(x) = todo.pop() {
        if x == label {
            return true;
        }
        if !seen.contains(&x) {
            seen.push(x);
            todo.extend(succ.get(x).cloned().unwrap_or_default());
        }
    }
    false
}

/// Each section's text, by its quoted name.
fn sections(asm: &str) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = HashMap::new();
    let mut name = String::new();
    for line in asm.lines() {
        if line.starts_with("SECTION") {
            name = line.split('"').nth(1).unwrap_or("").to_owned();
        }
        let s = out.entry(name.clone()).or_default();
        s.push_str(line);
        s.push('\n');
    }
    out
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let asm_out = args.iter().position(|a| a == "--asm").map(|i| {
        let file = args.get(i + 1).cloned().unwrap_or_default();
        args.drain(i..(i + 2).min(args.len()));
        file
    });
    let Some(path) = args.first() else {
        eprintln!("usage: track_census PATH [on|off] [SECTION...]");
        std::process::exit(2);
    };
    let meet = args.iter().skip(1).any(|m| m == "on");
    let shown: Vec<&String> = args
        .iter()
        .skip(1)
        .filter(|m| *m != "on" && *m != "off")
        .collect();
    let passes = ldh_opt::Passes::all();
    let (made, rows) = ldh_gb::track_census(meet, || {
        ldh::game::load(path, None).and_then(|g| {
            let checked = ldh::game::check(path, &g)?;
            ldh::build::lower_and_emit(&ldh::build::gbcli(), path, &checked, &passes)
        })
    });
    let asm = match made {
        Ok((_, asm)) => asm,
        Err(e) => {
            eprintln!("track_census: {e:?}");
            std::process::exit(1)
        }
    };
    if let Some(file) = &asm_out
        && let Err(e) = std::fs::write(file, &asm)
    {
        eprintln!("track_census: {file}: {e}");
        std::process::exit(1)
    }
    let all = words(&asm);
    let by_section = sections(&asm);
    let section_words: HashMap<&str, HashMap<&str, usize>> = by_section
        .iter()
        .map(|(k, v)| (k.as_str(), words(v)))
        .collect();
    // A label named outside its own section (a table, a trampoline, the
    // runtime) has a way in the tracker cannot see.
    let outside = |r: &ldh_gb::CensusRow| {
        let total = all.get(r.label.as_str()).copied().unwrap_or(0);
        let inside = section_words
            .get(r.section.as_str())
            .and_then(|w| w.get(r.label.as_str()))
            .copied()
            .unwrap_or(0);
        total > inside
    };
    let visible = |r: &ldh_gb::CensusRow| {
        !(r.back || r.named || r.tainted || r.odd || outside(r)) && (r.fall || r.jumps > 0)
    };
    let n = rows.len();
    let vis: Vec<&ldh_gb::CensusRow> = rows.iter().filter(|r| visible(r)).collect();
    let multi: Vec<&&ldh_gb::CensusRow> = vis
        .iter()
        .filter(|r| r.jumps + usize::from(r.fall) > 1)
        .collect();
    let count = |f: &dyn Fn(&ldh_gb::CensusRow) -> bool| rows.iter().filter(|r| f(r)).count();
    println!("meet: {}", if meet { "on" } else { "off" });
    println!("labels in the tracked sections: {n}");
    println!(
        "  named elsewhere or a call target: {}",
        count(&|r| r.named || outside(r))
    );
    let back = |r: &ldh_gb::CensusRow| r.back && !r.named && !outside(r);
    let looped = |r: &ldh_gb::CensusRow| {
        by_section
            .get(r.section.as_str())
            .is_some_and(|t| on_cycle(t, &r.label))
    };
    println!(
        "  reached by a back edge (and not named): {}, on a loop {}, the block order's only {}",
        count(&back),
        count(&|r| back(r) && looped(r)),
        count(&|r| back(r) && !looped(r))
    );
    println!("  within an @-jump's reach: {}", count(&|r| r.tainted));
    println!("  not a plain label: {}", count(&|r| r.odd));
    println!(
        "  no way in (dead): {}",
        count(&|r| !r.fall && r.jumps == 0)
    );
    println!("  every way in visible: {}", vis.len());
    println!("    of which one predecessor: {}", vis.len() - multi.len());
    println!("    of which two or more: {}", multi.len());
    let sum = |v: &[&&ldh_gb::CensusRow], f: &dyn Fn(&ldh_gb::CensusRow) -> usize| -> usize {
        v.iter().map(|r| f(r)).sum()
    };
    println!(
        "    at the joins of two or more: registers agreed {} of {} ({} constants), bytes agreed {} (fewest a predecessor held {})",
        sum(&multi, &|r| r.regs),
        7 * multi.len(),
        sum(&multi, &|r| r.consts),
        sum(&multi, &|r| r.bytes),
        sum(&multi, &|r| r.fewest_bytes)
    );
    let visr: Vec<&&ldh_gb::CensusRow> = vis.iter().collect();
    println!(
        "  pointer prologue's HL: held by every predecessor at {} visible labels, surviving at {}",
        vis.iter()
            .filter(|r| r.ind_preds == r.jumps + usize::from(r.fall))
            .count(),
        vis.iter().filter(|r| r.ind).count()
    );
    println!(
        "  labels whose block has a pointer prologue: {} ({} visible); the surviving HL is the first one's pointer at {}",
        count(&|r| r.head_ptr.is_some()),
        vis.iter().filter(|r| r.head_ptr.is_some()).count(),
        sum(&visr, &|r| usize::from(r.head_hit))
    );
    // `rarg`'s prologue left in the code (ld hl, PTR / ld a, [hl+] /
    // ld h, [hl]), which the meet exists to remove.
    let prologues = |text: &str| {
        let lines: Vec<&str> = text.lines().collect();
        lines
            .windows(3)
            .filter(|w| {
                w[0].starts_with("\tld hl, $") && w[1] == "\tld a, [hl+]" && w[2] == "\tld h, [hl]"
            })
            .count()
    };
    let mut tracked: Vec<&str> = rows.iter().map(|r| r.section.as_str()).collect();
    tracked.sort_unstable();
    tracked.dedup();
    println!(
        "  pointer prologues left in the tracked sections: {}",
        tracked
            .iter()
            .map(|s| by_section.get(*s).map_or(0, |t| prologues(t)))
            .sum::<usize>()
    );
    for want in &shown {
        let mut secs: Vec<&str> = rows
            .iter()
            .map(|r| r.section.as_str())
            .filter(|s| s.ends_with(want.as_str()))
            .collect();
        secs.dedup();
        for sec in secs {
            println!(
                "\n{sec}: {} pointer prologues left",
                by_section.get(sec).map_or(0, |t| prologues(t))
            );
            println!("  label        in  vis regs const bytes ind(preds) head   hit");
            for r in rows.iter().filter(|r| r.section == sec) {
                let why = if visible(r) {
                    "yes".to_owned()
                } else if r.named || outside(r) {
                    "named".to_owned()
                } else if r.back {
                    "back".to_owned()
                } else if r.tainted {
                    "@".to_owned()
                } else if !r.fall && r.jumps == 0 {
                    "dead".to_owned()
                } else {
                    "odd".to_owned()
                };
                println!(
                    "  {:<12} {}{:<2} {:<5} {:<4} {:<5} {:<5} {}({})      {:<6} {}",
                    r.label,
                    if r.fall { "f" } else { " " },
                    r.jumps,
                    why,
                    r.regs,
                    r.consts,
                    r.bytes,
                    if r.ind { "y" } else { "-" },
                    r.ind_preds,
                    r.head_ptr.map_or("-".to_owned(), |p| format!("${p:04X}")),
                    if r.head_hit { "HIT" } else { "" }
                );
            }
        }
    }
}
