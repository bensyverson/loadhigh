//! The mutator: one program's tokens (ldh-syntax's lexer), one site
//! rewritten. Each [`MutationKind`] stays inside the grammar's shape where
//! it can (a literal for a literal, a type name for a type name, an
//! operator of the same family), so most mutants parse and resolve and the
//! checker's typing, not its parser, is what they reach.

use ldh_syntax::TokenKind;

use crate::mutate_forms;
use crate::rng::Rng;
use crate::tokens::{
    COMPARISONS, COMPOUND, LOGICAL, NUMERIC_OPS, TYPES, Toks, is_number, text_of, value_name,
};

/// What a mutation rewrites.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MutationKind {
    /// A number for another number (an edge of some type's range, another
    /// literal of the program, a fixed-point one), `true` for `false`.
    Literal,
    /// A scalar or vector type name for another.
    Type,
    /// A binary or compound operator for another of its family.
    Operator,
    /// `T` and `T?`, `.` and `?.`, a value and `none`, `?? d` added.
    Optional,
    /// A pool's `recycle`, `spawn K` and `spawn K in p`, the kind a pool or
    /// a pool parameter names.
    Pool,
    /// A value wrapped in `max`, `min`, `abs`, `as`, unary minus or a sum.
    Wrap,
    /// A value's name for another name of the program.
    Name,
}

impl MutationKind {
    pub const ALL: [MutationKind; 7] = [
        MutationKind::Literal,
        MutationKind::Type,
        MutationKind::Operator,
        MutationKind::Optional,
        MutationKind::Pool,
        MutationKind::Wrap,
        MutationKind::Name,
    ];

    /// How often [`mutate`] picks it, out of the weights' sum.
    const fn weight(self) -> usize {
        match self {
            MutationKind::Literal | MutationKind::Operator | MutationKind::Wrap => 3,
            MutationKind::Type | MutationKind::Optional | MutationKind::Name => 2,
            MutationKind::Pool => 1,
        }
    }
}

/// One rewrite: the bytes `start..end` of the source become `text`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub kind: MutationKind,
    pub start: usize,
    pub end: usize,
    pub text: String,
}

impl Edit {
    /// `source` with this edit made.
    pub fn apply(&self, source: &str) -> String {
        let mut out = String::with_capacity(source.len() + self.text.len());
        out.push_str(&source[..self.start]);
        out.push_str(&self.text);
        out.push_str(&source[self.end..]);
        out
    }
}

/// A place to rewrite and what it may become.
pub(crate) struct Site {
    pub start: usize,
    pub end: usize,
    pub choices: Vec<String>,
}

/// Numbers at the edges of the scalar types' ranges, and a few plain ones.
const INTS: &[&str] = &[
    "0", "1", "2", "3", "7", "8", "15", "16", "100", "127", "128", "200", "255", "256", "1000",
    "4095", "32767", "32768", "65535", "65536", "-1", "-128", "-129", "0x80", "0xff", "0b1",
];

/// Fixed-point numbers: exact, inexact, negative, at `fx`'s edge.
const FIXED: &[&str] = &[
    "0.5", "1.5", "-1.5", "0.0", "0.25", "127.5", "127.99", "-128.0",
];

/// Every edit of `kind` the mutator could make to `source`, in source
/// order.
pub fn edits(source: &str, kind: MutationKind) -> Vec<Edit> {
    sites(source, kind)
        .into_iter()
        .flat_map(|s| {
            let original = &source[s.start..s.end];
            s.choices
                .into_iter()
                .filter(move |c| c != original)
                .map(move |text| Edit {
                    kind,
                    start: s.start,
                    end: s.end,
                    text,
                })
        })
        .collect()
}

/// `source` with one random edit of `kind`, or None when it has no site
/// for one.
pub fn mutate_once(source: &str, kind: MutationKind, rng: &mut Rng) -> Option<(String, Edit)> {
    let sites = sites(source, kind);
    let site = rng.pick(&sites)?;
    let original = &source[site.start..site.end];
    let choices: Vec<&String> = site.choices.iter().filter(|c| *c != original).collect();
    let text = (*rng.pick(&choices)?).clone();
    let edit = Edit {
        kind,
        start: site.start,
        end: site.end,
        text,
    };
    Some((edit.apply(source), edit))
}

/// `source` with one to three random edits of random kinds, and the edits
/// in the order made (each edit's offsets are into the text before it).
pub fn mutate(source: &str, rng: &mut Rng) -> (String, Vec<Edit>) {
    let total: usize = MutationKind::ALL.iter().map(|k| k.weight()).sum();
    let wanted = 1 + rng.below(3);
    let mut text = source.to_owned();
    let mut made = Vec::new();
    let mut tries = 0;
    while made.len() < wanted && tries < 12 {
        tries += 1;
        let mut roll = rng.below(total);
        let kind = MutationKind::ALL
            .into_iter()
            .find(|k| {
                let hit = roll < k.weight();
                roll = roll.saturating_sub(k.weight());
                hit
            })
            .unwrap_or(MutationKind::Literal);
        if let Some((out, edit)) = mutate_once(&text, kind, rng) {
            text = out;
            made.push(edit);
        }
    }
    (text, made)
}

fn sites(source: &str, kind: MutationKind) -> Vec<Site> {
    let toks = Toks::new(source);
    match kind {
        MutationKind::Literal => literal_sites(&toks),
        MutationKind::Type => type_sites(&toks),
        MutationKind::Operator => operator_sites(&toks),
        MutationKind::Optional => mutate_forms::optional_sites(&toks),
        MutationKind::Pool => mutate_forms::pool_sites(&toks),
        MutationKind::Wrap => wrap_sites(&toks),
        MutationKind::Name => name_sites(&toks),
    }
}

fn site(start: usize, end: usize, choices: Vec<String>) -> Site {
    Site {
        start,
        end,
        choices,
    }
}

fn owned(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|s| (*s).to_owned()).collect()
}

fn literal_sites(toks: &Toks<'_>) -> Vec<Site> {
    let mut numbers = owned(INTS);
    numbers.extend(owned(FIXED));
    let mut own = 0;
    for t in toks.all.iter().filter(|t| is_number(t.kind)) {
        if own < 8 && !numbers.iter().any(|n| n == t.text) {
            numbers.push(t.text.to_owned());
            own += 1;
        }
    }
    toks.all
        .iter()
        .filter_map(|t| match t.kind {
            k if is_number(k) => Some(site(t.start, t.end, numbers.clone())),
            TokenKind::Ident if t.text == "true" => Some(site(t.start, t.end, owned(&["false"]))),
            TokenKind::Ident if t.text == "false" => Some(site(t.start, t.end, owned(&["true"]))),
            _ => None,
        })
        .collect()
}

fn type_sites(toks: &Toks<'_>) -> Vec<Site> {
    toks.all
        .iter()
        .filter(|t| t.kind == TokenKind::Ident && TYPES.contains(&t.text))
        .map(|t| site(t.start, t.end, owned(TYPES)))
        .collect()
}

fn operator_sites(toks: &Toks<'_>) -> Vec<Site> {
    let mut out = Vec::new();
    for (i, t) in toks.all.iter().enumerate() {
        let family = [NUMERIC_OPS, COMPARISONS, LOGICAL, COMPOUND]
            .into_iter()
            .find(|f| text_of(t.kind, f).is_some());
        let Some(family) = family else { continue };
        let binary_only = family != COMPOUND;
        if binary_only && !toks.after_value(i) {
            continue;
        }
        let bracket = matches!(t.kind, TokenKind::Lt | TokenKind::Gt);
        if bracket && toks.in_ring_brackets(i) {
            continue;
        }
        let choices = family.iter().map(|(_, s)| (*s).to_owned()).collect();
        out.push(site(t.start, t.end, choices));
    }
    out
}

/// The forms a value is wrapped in: each keeps the value and adds an
/// operation the checkers must type.
fn wrapped(atom: &str) -> Vec<String> {
    const OTHER: &[&str] = &["0", "1", "200", "255", "1.5"];
    let mut out = Vec::new();
    for l in OTHER {
        out.push(format!("max({atom}, {l})"));
        out.push(format!("min({l}, {atom})"));
        out.push(format!("({atom} + {l})"));
    }
    out.push(format!("abs({atom})"));
    out.push(format!("-{atom}"));
    for ty in &TYPES[..9] {
        out.push(format!("({atom} as {ty})"));
        out.push(format!("({atom} as! {ty})"));
    }
    out
}

fn wrap_sites(toks: &Toks<'_>) -> Vec<Site> {
    (0..toks.all.len())
        .filter(|i| toks.atom(*i))
        .map(|i| {
            let t = toks.all[i];
            site(t.start, t.end, wrapped(t.text))
        })
        .collect()
}

fn name_sites(toks: &Toks<'_>) -> Vec<Site> {
    let atoms: Vec<usize> = (0..toks.all.len())
        .filter(|i| toks.atom(*i) && value_name(&toks.all[*i]))
        .collect();
    let mut names: Vec<&str> = atoms.iter().map(|i| toks.all[*i].text).collect();
    names.extend(toks.declared_after("var"));
    names.extend(toks.declared_after("let"));
    names.sort_unstable();
    names.dedup();
    atoms
        .into_iter()
        .map(|i| {
            let t = toks.all[i];
            site(t.start, t.end, owned(&names))
        })
        .collect()
}
