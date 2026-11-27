//! A section's items in blocks: each with its label, the edges out, and
//! how something outside may enter it. This is what the register tracker's
//! meet (track/meet.rs) used to scan out of the text; the tracker's
//! forward solver (track/walk.rs) and liveness (live.rs) run over these
//! blocks and edges.
//!
//! Items stay in one flat list, so a pass can look ahead across a block's
//! end, and a block is a range of it. An `@`-relative jump has an edge to
//! the block its offset lands in, found by the instructions' byte sizes
//! (the table's), a block begun there when no label does.

use std::collections::HashMap;

use super::{Effects, Insn, Item, Mnemonic, Operand};

/// An item as the passes see it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind<'a> {
    /// A label, or a line at column 0 that stands for one: a jump may
    /// arrive with any register contents.
    Label(&'a str),
    /// Emits no code: a comment, a blank, an `ASSERT`.
    Quiet,
    Insn(&'a Insn),
    /// Emits code this does not model: a `db` or `dw`, a macro.
    Other,
}

/// The kind of `item`.
pub fn kind(item: &Item) -> Kind<'_> {
    match item {
        Item::Label { name, .. } => Kind::Label(name),
        Item::Insn(i) => Kind::Insn(i),
        Item::Comment(_) | Item::Blank | Item::Assert(_) => Kind::Quiet,
        Item::Opaque(s) if directive(s) => Kind::Other,
        Item::Section(s) | Item::Define(s) | Item::Opaque(s) if !s.starts_with(['\t', ' ']) => {
            Kind::Label(s.trim().trim_end_matches(':'))
        }
        Item::Section(_) | Item::Define(_) | Item::Opaque(_) | Item::Data(..) => Kind::Other,
    }
}

/// Whether the line is an assembler directive that hides, repeats or
/// conditions code: `IF`/`ELIF`/`ELSE`/`ENDC`, `REPT`/`FOR`/`WHILE`/
/// `ENDR`/`BREAK` and `MACRO`/`ENDM`. A bare one (`ELSE`, `ENDC`) reads as
/// a label at column 0, and a section's text is not the code that runs.
fn directive(line: &str) -> bool {
    let word = line.split_whitespace().next().unwrap_or("");
    let word = word.split('(').next().unwrap_or(word);
    [
        "IF", "IFDEF", "IFNDEF", "ELIF", "ELSE", "ENDC", "REPT", "FOR", "WHILE", "ENDR", "BREAK",
        "MACRO", "ENDM", "SHIFT",
    ]
    .iter()
    .any(|d| word.eq_ignore_ascii_case(d))
}

/// How something outside the section's text may enter a label.
#[derive(Clone, Debug, Default)]
pub struct Entry {
    /// Every way in is seen: forward jumps in the section and the block
    /// before.
    pub visible: bool,
    /// Named by a jump on a later line.
    pub back: bool,
    /// Named other than as a `jr`/`jp` target in the section, here or
    /// elsewhere in the program's text.
    pub named: bool,
    /// Within reach of an `@`-relative jump.
    pub tainted: bool,
    /// Not a plain label: local (`.x`), exported (`x::`) or a directive.
    pub odd: bool,
}

/// Where control goes after a block.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
    /// Into the next block.
    Fall(usize),
    /// An unconditional jump to a block of this section.
    Jump(usize),
    /// A conditional jump to a block of this section (the fall-through is
    /// its own edge).
    Cond(usize),
    /// Out of the section or to somewhere unknown: a return, `jp hl`, a
    /// jump to another section's label, a relative jump landing nowhere
    /// the sizes can place.
    Out,
}

/// A run of items: from a label or a landing point, through the
/// instruction that ends it.
#[derive(Clone, Debug)]
pub struct Block {
    /// The items it covers, `start..end`.
    pub start: usize,
    pub end: usize,
    /// Its label's name; None for a block begun after a branch or at a
    /// relative jump's landing.
    pub label: Option<String>,
    /// For a label, how it may be entered.
    pub entry: Entry,
    pub edges: Vec<Edge>,
    /// Where a relative jump lands.
    pub landing: bool,
}

/// A section's items, blocks and the labels' entry facts.
#[derive(Clone, Debug)]
pub struct Code {
    pub items: Vec<Item>,
    pub blocks: Vec<Block>,
    /// Each label's entry, by its full name (a local label's under its
    /// scope, `Fa.next`).
    entries: HashMap<String, Entry>,
    /// For each item that is a `jp`/`jr` naming a label of the section,
    /// that label's item.
    targets: Vec<Option<usize>>,
    /// Some line that stays Opaque mentions `@`, so it may be a relative
    /// jump whose landing nothing here can place: every label counts as
    /// within its reach.
    pub opaque_relative: bool,
    /// Some line is an assembler directive (see [`directive`]): a
    /// conditional, a repeat or a macro body changes the instructions a
    /// relative jump crosses and the paths a store lies on.
    pub has_directive: bool,
}

fn plain(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Whether control never goes on to the next item: an unconditional jump
/// or return.
pub fn ends_line(insn: &Insn) -> bool {
    Effects::of(insn).is_some_and(|e| e.flow.ends_line())
}

/// Each item's label scope: the last label before it, or at it, that is
/// not local. RGBDS reads `.next` there as `Scope.next`.
fn scopes<'a>(kinds: &[Kind<'a>]) -> Vec<&'a str> {
    let mut scope = "";
    kinds
        .iter()
        .map(|k| {
            if let Kind::Label(name) = k
                && !name.starts_with('.')
            {
                scope = name;
            }
            scope
        })
        .collect()
}

/// `name` in full where `scope` is the scope: a local label is its
/// scope's.
fn full_name(name: &str, scope: &str) -> String {
    if name.starts_with('.') {
        format!("{scope}{name}")
    } else {
        name.to_owned()
    }
}

impl Code {
    /// The blocks of `items`. `uses` counts each word's occurrences in all
    /// the text that may name a label: this section's and every other the
    /// program has.
    pub fn build(items: Vec<Item>, uses: &HashMap<&str, usize>) -> Code {
        let kinds: Vec<Kind<'_>> = items.iter().map(kind).collect();
        let scope = scopes(&kinds);
        // Each label's item and entry, by full name.
        let mut at: HashMap<String, usize> = HashMap::new();
        let mut entries: HashMap<String, Entry> = HashMap::new();
        let mut insns: Vec<usize> = Vec::new();
        for (i, k) in kinds.iter().enumerate() {
            match k {
                Kind::Label(name) => {
                    // A column-0 line that is no typed label (`Ex:: ` with a
                    // trailing space stays Opaque) may be anything,
                    // exported included.
                    let odd = !matches!(
                        &items[i],
                        Item::Label {
                            exported: false,
                            ..
                        }
                    );
                    let full = full_name(name, scope[i]);
                    at.insert(full.clone(), i);
                    entries.insert(
                        full,
                        Entry {
                            odd: !plain(name) || odd,
                            ..Entry::default()
                        },
                    );
                }
                Kind::Insn(_) | Kind::Other => insns.push(i),
                Kind::Quiet => {}
            }
        }
        // Uses as a jump target, and the lines an `@`-relative jump may land
        // among.
        let mut jumps: HashMap<String, usize> = HashMap::new();
        let mut targets = vec![None; items.len()];
        let mut tainted = vec![false; items.len()];
        for (k, &i) in insns.iter().enumerate() {
            let Kind::Insn(insn) = kinds[i] else { continue };
            if let Some(to) = insn.jump_target() {
                let full = full_name(&to.0, scope[i]);
                if let Some(&l) = at.get(&full) {
                    targets[i] = Some(l);
                    *jumps.entry(full.clone()).or_insert(0) += 1;
                    if l < i
                        && let Some(e) = entries.get_mut(&full)
                    {
                        e.back = true;
                    }
                }
            }
            if let Some(d) = insn.relative() {
                // Every instruction is at least a byte and the jump itself
                // two, so `@+n` lands within the next n instructions and
                // `@-n` within the n before (and on the jump itself):
                // every label among those lines may be where it lands.
                let n = d.unsigned_abs() as usize;
                let (lo, hi) = if d > 0 {
                    (i + 1, insns.get(k + n).copied().unwrap_or(items.len()))
                } else {
                    let before = k.checked_sub(n + 1).map_or(0, |b| insns[b] + 1);
                    (before, i)
                };
                tainted[lo..hi.min(items.len()).max(lo)].fill(true);
            }
        }
        let opaque_relative = items
            .iter()
            .any(|i| matches!(i, Item::Opaque(s) if s.starts_with(['\t', ' ']) && s.contains('@')));
        let has_directive = items
            .iter()
            .any(|i| matches!(i, Item::Opaque(s) if directive(s)));
        for (name, e) in &mut entries {
            // Its own line, its jumps, and nothing else anywhere.
            let n = uses.get(name.as_str()).copied().unwrap_or(0);
            let as_jump = jumps.get(name.as_str()).copied().unwrap_or(0);
            e.named = n > 1 + as_jump;
            e.tainted = tainted[at[name]] || opaque_relative;
            e.visible = !(e.back || e.named || e.tainted || e.odd);
        }
        let mut blocks = blocks_of(&items, &kinds, &targets);
        for b in &mut blocks {
            if let Some(l) = &b.label
                && let Some(e) = entries.get(&full_name(l, scope[b.start]))
            {
                b.entry = e.clone();
            }
        }
        Code {
            items,
            blocks,
            entries,
            targets,
            opaque_relative,
            has_directive,
        }
    }

    /// How the label `name` may be entered, a local label by its full name
    /// (`Fa.next`) or, written as it is (`.next`), the section's last of
    /// that name; None for no label of this section.
    pub fn entry(&self, name: &str) -> Option<&Entry> {
        self.entries.get(name).or_else(|| {
            let b = self
                .blocks
                .iter()
                .rev()
                .find(|b| b.label.as_deref() == Some(name))?;
            Some(&b.entry)
        })
    }

    /// The item of the label of this section that the `jp` or `jr` at item
    /// `i` names, a local label in the jump's own scope.
    pub fn target(&self, i: usize) -> Option<usize> {
        self.targets.get(i).copied().flatten()
    }

    /// For each relative jump whose landing the table's sizes place, the
    /// items between the two that a change of size would move it past:
    /// (the jump, the first, one past the last). None for a relative jump
    /// whose landing is not placed.
    pub fn reaches(&self) -> Vec<Option<(usize, usize, usize)>> {
        let kinds: Vec<Kind<'_>> = self.items.iter().map(kind).collect();
        let mut out = Vec::new();
        for (j, k) in kinds.iter().enumerate() {
            let Kind::Insn(insn) = k else { continue };
            let Some(d) = insn.relative() else { continue };
            out.push(
                landing(&self.items, &kinds, j, d)
                    .map(|l| if l > j { (j, j + 1, l) } else { (j, l, j) }),
            );
        }
        out
    }

    /// Whether a pass that rewrites or deletes by reading the section's
    /// text must leave it alone: a relative jump's landing cannot be
    /// placed, or a directive hides what runs.
    pub fn declines(&self) -> bool {
        self.opaque_relative || self.has_directive
    }

    /// Whether the section may move `SP`: `ld sp, …`, `add sp, …`,
    /// `inc sp`, `dec sp`, or a line the parser left opaque that names it.
    pub fn moves_sp(&self) -> bool {
        self.items.iter().any(|item| match item {
            Item::Insn(i) => {
                matches!(
                    i.op,
                    Mnemonic::Ld | Mnemonic::Add | Mnemonic::Inc | Mnemonic::Dec
                ) && matches!(i.x, Some(Operand::R16(super::R16::Sp)))
            }
            Item::Opaque(s) => s.to_ascii_lowercase().contains("sp"),
            _ => false,
        })
    }

    /// The block that begins at item `i`.
    pub fn block_at(&self, i: usize) -> Option<&Block> {
        self.blocks.iter().find(|b| b.start == i)
    }
}

/// The index of the instruction `n` bytes from the one at `i`, by the
/// table's sizes: `Some(i)` for 0, and None where a size is not known or
/// `n` does not fall on an instruction.
fn landing(items: &[Item], kinds: &[Kind<'_>], i: usize, n: i64) -> Option<usize> {
    let size = |j: usize| match kinds[j] {
        Kind::Insn(x) => Effects::of(x).map(|e| i64::from(e.cost.bytes)),
        Kind::Quiet => Some(0),
        _ => None,
    };
    if n == 0 {
        return Some(i);
    }
    let mut at = 0i64;
    if n > 0 {
        let mut j = i;
        while at < n {
            if j >= items.len() {
                return None;
            }
            at += size(j)?;
            j += 1;
        }
        (at == n).then_some(j)
    } else {
        let mut j = i;
        while at > n {
            j = j.checked_sub(1)?;
            at -= size(j)?;
        }
        (at == n).then_some(j)
    }
}

fn blocks_of(items: &[Item], kinds: &[Kind<'_>], targets: &[Option<usize>]) -> Vec<Block> {
    // Where a block begins: a label, the item after a branch, a landing.
    let mut starts = vec![false; items.len() + 1];
    starts[0] = true;
    let mut lands: HashMap<usize, usize> = HashMap::new();
    for (i, k) in kinds.iter().enumerate() {
        match k {
            Kind::Label(_) => starts[i] = true,
            Kind::Insn(insn) => {
                if Effects::of(insn).is_some_and(|e| e.flow.branches()) {
                    starts[i + 1] = true;
                }
                if let Some(d) = insn.relative()
                    && let Some(to) = landing(items, kinds, i, d)
                {
                    starts[to] = true;
                    lands.insert(i, to);
                }
            }
            _ => {}
        }
    }
    let begins: Vec<usize> = (0..items.len()).filter(|i| starts[*i]).collect();
    let block_of = |item: usize| begins.iter().position(|b| *b == item);
    let mut blocks = Vec::new();
    for (n, &start) in begins.iter().enumerate() {
        let end = begins.get(n + 1).copied().unwrap_or(items.len());
        let label = match kinds[start] {
            Kind::Label(name) => Some(name.to_owned()),
            _ => None,
        };
        let last = (start..end).rev().find_map(|j| match kinds[j] {
            Kind::Insn(i) => Some((j, i)),
            _ => None,
        });
        let next = (n + 1 < begins.len()).then_some(n + 1);
        let fall = next.map(Edge::Fall);
        let mut edges = Vec::new();
        match last.and_then(|(j, i)| Some((j, Effects::of(i)?))) {
            Some((j, e)) if e.flow.branches() => {
                let to = match lands.get(&j) {
                    Some(l) => block_of(*l),
                    None => targets[j].and_then(block_of),
                };
                let jump = |f: fn(usize) -> Edge| to.map_or(Edge::Out, f);
                match e.flow {
                    super::Flow::Jump => edges.push(jump(Edge::Jump)),
                    super::Flow::CondJump => {
                        edges.push(jump(Edge::Cond));
                        edges.extend(fall);
                    }
                    super::Flow::Call | super::Flow::CondCall | super::Flow::Reset => {
                        edges.extend(fall);
                    }
                    super::Flow::CondReturn => {
                        edges.push(Edge::Out);
                        edges.extend(fall);
                    }
                    _ => edges.push(Edge::Out),
                }
            }
            _ => edges.extend(fall),
        }
        blocks.push(Block {
            start,
            end,
            label,
            entry: Entry::default(),
            edges,
            landing: lands.values().any(|l| *l == start),
        });
    }
    blocks
}

impl Insn {
    /// The label a `jp` or `jr`, conditional or not, names; a call's
    /// target, `jp hl` and an `@` target are not one.
    pub fn jump_target(&self) -> Option<&super::Expr> {
        if !matches!(self.op, Mnemonic::Jp | Mnemonic::Jr) {
            return None;
        }
        match (&self.x, &self.y) {
            (Some(Operand::Imm(e)), None) | (Some(_), Some(Operand::Imm(e)))
                if !e.0.starts_with('@') =>
            {
                Some(e)
            }
            _ => None,
        }
    }

    /// The `@` offset of a relative `jp` or `jr`: `jr nc, @+3` is 3, `jr @`
    /// 0.
    pub fn relative(&self) -> Option<i64> {
        if !matches!(self.op, Mnemonic::Jp | Mnemonic::Jr) {
            return None;
        }
        match (&self.x, &self.y) {
            (Some(Operand::Here(n)), None) | (Some(_), Some(Operand::Here(n))) => {
                Some(i64::from(*n))
            }
            // The spaced spelling, `@ + 3`, which prints back as written
            // but is no `Here`.
            (Some(Operand::Imm(e)), None) | (Some(_), Some(Operand::Imm(e))) => {
                let rest = e.0.strip_prefix('@')?.replace(' ', "");
                if rest.is_empty() {
                    Some(0)
                } else {
                    rest.parse().ok()
                }
            }
            _ => None,
        }
    }
}
