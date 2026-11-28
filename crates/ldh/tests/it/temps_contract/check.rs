//! Which temporaries may be read before written from each place a
//! compiled routine's exit continues at, over a program's whole emitted
//! text: a backward liveness of the twelve bytes (hT0's eight, hWide's
//! four) across every compiled section, sections joined by their jumps
//! and calls. It shares ldh-gb's typed parse and blocks (sm83), not
//! temps.rs's liveness, which is what it checks.
//!
//! A compiled section is one in ROM the emitter names after a source file
//! (not an `.asm` file's): in bank 1, the scripts' and routines' code,
//! whose returns the contract is about; in ROM0, the kernels the backend
//! writes per program (walks, dispatch, spawns, trampolines). The starts
//! are where a bank-1 exit may continue: the line after a call or
//! restart whose callee may run bank-1 code before it returns (a bank-1
//! label, a restart, a vector in work RAM, or code that may call or jump
//! into bank 1, through `jp hl` or somewhere unknown), a bank-1 label a
//! jump from another bank-1 section lands on, and a bank-1 code label
//! stored as a value (a resume, which an indirect jump reaches). From
//! each, no path may read a temporary before writing it.
//!
//! A path runs through compiled code and stops at a return, at `jp hl`
//! and at a jump into the runtime, which reads only what it wrote itself
//! ([`Report::runtime_readers`] keeps that narrow); a call adds what its
//! compiled callee reads before writing. A line not understood, a fall
//! off a section's end and a relative jump whose landing is not placed
//! read all twelve. `HL` is followed through a section's blocks as the
//! set of temporaries it may address, and an access through it reads
//! them; it is not followed across a call or a jump between sections,
//! where every row sets `HL` before it reads through it (patterns.md §1).

use std::collections::{HashMap, HashSet, VecDeque};

use ldh_gb::sm83::{Code, Edge, Effects, Flow, Insn, Item, Kind, Operand, kind, parse_text};

use super::effects::{Eff, live_in, names_temp, section_effects, spellings_of};
use super::reach::may_return_compiled;

pub(super) const ALL: u16 = (1 << 12) - 1;

/// The scripts' and routines' sections (ldh-gb rom0.rs ▸ BANK1).
const BANK1: &str = "ROMX, BANK[1]";

/// A place an exit continues at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Start {
    /// The line after a call or restart, where a return lands.
    Return { after: String },
    /// A label of a compiled section a jump from another reaches.
    Jump { to: String },
    /// A code label named other than as a jump's or call's target: a
    /// stored resume or vector, which an indirect jump reaches.
    Address { of: String },
}

#[derive(Debug)]
pub struct Breach {
    pub start: Start,
    /// The section the start is in.
    pub section: String,
    /// The bytes some path reads before writing, bit `n` for `hT0 + n`.
    pub live: u16,
    /// The block where a path from the start reads the lowest of them.
    pub read_at: String,
}

pub struct Report {
    pub breaches: Vec<Breach>,
    /// Instructions naming a temporary other than as `ld`/`ldh` of `A` or
    /// `ld hl` of its address, which this does not model.
    pub spellings: Vec<String>,
    /// The runtime sections that name a temporary.
    pub runtime_readers: Vec<String>,
    /// How many starts were checked, by kind: returns, jumps, stored
    /// addresses.
    pub starts: [usize; 3],
}

pub(super) struct Section {
    pub(super) name: String,
    pub(super) compiled: bool,
    /// In ROMX bank 1: the scripts' and routines' code.
    pub(super) bank1: bool,
    pub(super) code: Code,
    /// For a compiled section, each block's effects, in order.
    pub(super) effs: Vec<Vec<Eff>>,
    /// The global label in force where each block begins, a local
    /// label's scope.
    pub(super) scopes: Vec<String>,
    /// The labels the section's data names: where its `jp hl` may go.
    pub(super) table: Vec<String>,
}

impl Section {
    /// The label `name` names from block `b`, in full.
    pub(super) fn full(&self, b: usize, name: &str) -> String {
        if name.starts_with('.') {
            format!("{}{name}", self.scopes[b])
        } else {
            name.to_owned()
        }
    }
}

pub(super) type Node = (usize, usize);

fn section_name(header: &str) -> String {
    header.split('"').nth(1).unwrap_or(header).to_owned()
}

fn in_rom(header: &str) -> bool {
    header.contains("ROM0") || header.contains("ROMX")
}

fn compiled(name: &str) -> bool {
    !name.split(':').next().unwrap_or("").ends_with(".asm")
}

/// The last instruction of a block, and its effects.
pub(super) fn last(code: &Code, b: usize) -> Option<(&Insn, Effects)> {
    let block = &code.blocks[b];
    code.items[block.start..block.end]
        .iter()
        .rev()
        .find_map(|i| match kind(i) {
            Kind::Insn(insn) => Some((insn, Effects::of(insn)?)),
            _ => None,
        })
}

/// The name a label line defines: a column-0 line is kept whole
/// (`.u8at   ; comment`, `Name::`).
fn label_name(line: &str) -> &str {
    line.split([' ', '\t', ';'])
        .next()
        .unwrap_or(line)
        .trim_end_matches(':')
}

/// Each block's label in full, a local one under its scope, and the
/// scope where each block begins.
fn full_labels(code: &Code) -> (Vec<Option<String>>, Vec<String>) {
    let mut scope = String::new();
    let mut at = HashMap::new();
    let mut scopes = vec![String::new(); code.items.len() + 1];
    for (i, item) in code.items.iter().enumerate() {
        if let Kind::Label(line) = kind(item) {
            let name = label_name(line);
            if name.starts_with('.') {
                at.insert(i, format!("{scope}{name}"));
            } else {
                scope = name.to_owned();
                at.insert(i, scope.clone());
            }
        }
        scopes[i] = scope.clone();
    }
    let labels = code
        .blocks
        .iter()
        .map(|b| b.label.as_ref().and(at.get(&b.start).cloned()))
        .collect();
    let starts = code
        .blocks
        .iter()
        .map(|b| scopes[b.start].clone())
        .collect();
    (labels, starts)
}

/// Checks the contract over `text`, a program's whole emitted assembly.
pub fn check(text: &str) -> Report {
    let (items, _) = parse_text(text);
    let mut spellings = Vec::new();
    let mut runtime_readers = Vec::new();
    let mut parts: Vec<(String, String, Vec<Item>)> = Vec::new();
    for item in items {
        match &item {
            Item::Section(h) => parts.push((section_name(h), h.clone(), vec![item.clone()])),
            _ => {
                if let Some(p) = parts.last_mut() {
                    p.2.push(item);
                }
            }
        }
    }
    let mut sections: Vec<Section> = Vec::new();
    let mut defined = HashSet::new();
    for (name, header, items) in parts {
        defined.extend(items.iter().filter_map(|i| match kind(i) {
            Kind::Label(line) => Some(label_name(line).to_owned()),
            _ => None,
        }));
        let compiled = compiled(&name);
        // An instruction, or a line the parser kept that is indented; a
        // definition (`hT0:: ds 8`) starts at column 0.
        let reads = |i: &Item| match i {
            Item::Insn(_) => names_temp(&i.to_string()),
            Item::Opaque(t) => t.starts_with(['\t', ' ']) && names_temp(t),
            _ => false,
        };
        if !compiled && items.iter().any(reads) {
            runtime_readers.push(name.clone());
        }
        if !in_rom(&header) {
            continue;
        }
        if compiled {
            spellings_of(&items, &mut spellings);
        }
        let code = Code::build(items, &HashMap::new());
        let table = code
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Data(_, values) => Some(values.iter().map(|v| v.0.clone())),
                _ => None,
            })
            .flatten()
            .collect();
        let (_, scopes) = full_labels(&code);
        let effs = if compiled {
            section_effects(&code)
        } else {
            Vec::new()
        };
        sections.push(Section {
            name,
            compiled,
            bank1: compiled && header.ends_with(BANK1),
            code,
            effs,
            scopes,
            table,
        });
    }
    // Every labeled block in ROM, by its label in full.
    let mut index: HashMap<String, Node> = HashMap::new();
    for (s, sec) in sections.iter().enumerate() {
        for (b, l) in full_labels(&sec.code).0.into_iter().enumerate() {
            if let Some(l) = l {
                index.insert(l, (s, b));
            }
        }
    }
    let compiled_at = |t: &str| index.get(t).copied().filter(|n| sections[n.0].compiled);
    // The graph over compiled blocks: each one's successors (its callee's
    // entry among them) and what a way out reads.
    let mut succs: HashMap<Node, Vec<Node>> = HashMap::new();
    let mut boundary: HashMap<Node, u16> = HashMap::new();
    let mut starts: Vec<(Start, Node)> = Vec::new();
    let mut memo = HashMap::new();
    for (s, sec) in sections.iter().enumerate().filter(|(_, x)| x.compiled) {
        for (b, block) in sec.code.blocks.iter().enumerate() {
            let mut out = Vec::new();
            let mut bound = 0;
            let tail = last(&sec.code, b);
            if block.edges.is_empty() {
                bound = ALL;
            }
            for e in &block.edges {
                match *e {
                    Edge::Fall(t) | Edge::Jump(t) | Edge::Cond(t) => out.push((s, t)),
                    Edge::Out => match tail {
                        Some((_, fx))
                            if matches!(
                                fx.flow,
                                Flow::Return | Flow::CondReturn | Flow::JumpHl
                            ) => {}
                        Some((insn, fx)) if matches!(fx.flow, Flow::Jump | Flow::CondJump) => {
                            match insn.jump_target() {
                                Some(t) => {
                                    if let Some(to) = compiled_at(&sec.full(b, &t.0)) {
                                        out.push(to);
                                        if sec.bank1 && sections[to.0].bank1 {
                                            starts.push((Start::Jump { to: t.0.clone() }, to));
                                        }
                                    }
                                }
                                None => bound = ALL,
                            }
                        }
                        _ => bound = ALL,
                    },
                }
            }
            if let Some((insn, fx)) = tail
                && matches!(fx.flow, Flow::Call | Flow::CondCall | Flow::Reset)
            {
                let target = insn.target().map(|t| sec.full(b, &t.0));
                if let Some(to) = target.as_deref().and_then(compiled_at) {
                    out.push(to);
                }
                let returns_compiled = match &target {
                    Some(t) => may_return_compiled(&sections, &index, &defined, t, &mut memo),
                    None => true,
                };
                if returns_compiled
                    && let Some(Edge::Fall(next)) =
                        block.edges.iter().find(|e| matches!(e, Edge::Fall(_)))
                {
                    let after = insn.to_string();
                    starts.push((Start::Return { after }, (s, *next)));
                }
            }
            succs.insert((s, b), out);
            boundary.insert((s, b), bound);
        }
    }
    // Code labels named as values anywhere in ROM: a stored address.
    for sec in &sections {
        for item in &sec.code.items {
            let words: Vec<&str> = match item {
                Item::Insn(i) => {
                    let target = i.target().map(|t| t.0.as_str());
                    [&i.x, &i.y]
                        .into_iter()
                        .flatten()
                        .filter_map(|o| match o {
                            Operand::Imm(e) | Operand::Mem(e) if Some(e.0.as_str()) != target => {
                                Some(e.0.as_str())
                            }
                            _ => None,
                        })
                        .collect()
                }
                Item::Data(_, values) => values.iter().map(|e| e.0.as_str()).collect(),
                _ => Vec::new(),
            };
            for w in words {
                let toks = w.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.'));
                for tok in toks {
                    let Some((s, b)) = compiled_at(tok).filter(|n| sections[n.0].bank1) else {
                        continue;
                    };
                    let code = &sections[s].code;
                    let blk = &code.blocks[b];
                    let first = code.items[blk.start..blk.end]
                        .iter()
                        .map(kind)
                        .find(|k| !matches!(k, Kind::Label(_) | Kind::Quiet));
                    if matches!(first, Some(Kind::Insn(_))) {
                        starts.push((Start::Address { of: tok.to_owned() }, (s, b)));
                    }
                }
            }
        }
    }
    // Liveness to the fixpoint: it only grows.
    let mut live: HashMap<Node, u16> = succs.keys().map(|k| (*k, 0)).collect();
    loop {
        let mut changed = false;
        for (s, sec) in sections
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, x)| x.compiled)
        {
            for b in (0..sec.code.blocks.len()).rev() {
                let n = (s, b);
                let out = succs[&n].iter().fold(boundary[&n], |a, t| a | live[t]);
                let new = live_in(&sec.effs[b], out);
                if new != live[&n] {
                    live.insert(n, new);
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    // Where the lowest live byte is first read: the nearest block, by the
    // live edges, that reads it itself or leaves it to a way out.
    let witness = |from: Node, bits: u16| -> String {
        let bit = bits.isolate_lowest_one();
        let mut seen = HashSet::from([from]);
        let mut queue = VecDeque::from([from]);
        while let Some(n) = queue.pop_front() {
            let sec = &sections[n.0];
            if live_in(&sec.effs[n.1], boundary[&n]) & bit != 0 {
                let blk = &sec.code.blocks[n.1];
                let lines: Vec<String> = sec.code.items[blk.start..blk.end]
                    .iter()
                    .map(|i| i.to_string())
                    .collect();
                return format!("{}: {}", sec.name, lines.join(" / "));
            }
            for t in &succs[&n] {
                if live[t] & bit != 0 && seen.insert(*t) {
                    queue.push_back(*t);
                }
            }
        }
        String::from("?")
    };
    let mut count = [0; 3];
    for (st, _) in &starts {
        count[match st {
            Start::Return { .. } => 0,
            Start::Jump { .. } => 1,
            Start::Address { .. } => 2,
        }] += 1;
    }
    let breaches = starts
        .into_iter()
        .filter(|(_, n)| live[n] != 0)
        .map(|(start, n)| Breach {
            start,
            section: sections[n.0].name.clone(),
            live: live[&n],
            read_at: witness(n, live[&n]),
        })
        .collect();
    Report {
        breaches,
        spellings,
        runtime_readers,
        starts: count,
    }
}
