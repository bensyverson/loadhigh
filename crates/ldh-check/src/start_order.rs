//! D-VAR-NOT-STARTED (question 558 (b), rulings ▸ Eighty-ninth round 2):
//! every top-level `var` starts at power-on in declaration order, file by
//! file in the program's order (04 ▸ Power-on), so a `var`'s start that
//! reads a `var` declared at or after it reads a value that does not exist
//! yet. Its start is its initializer outside a stored template's holes,
//! the defaults it reaches, the bodies of the `fn`s either calls
//! (start_reach.rs), and the holes of each stored template those copy or
//! pass to a parameter a `fn` shows (start_walk.rs; review rv130 F3);
//! with no initializer, its type's defaults. Once per
//! `var` and `var` read, at the first place, the read labeled when it is
//! not in the initializer itself.
//!
//! A start enters only the bodies that may reach a `var` declared at or
//! after it that it has not yet reported, which each body's [`Latest`]
//! tells exactly while it reaches at most [`LATEST`] such `var`s, so a
//! start that reports one read of a chain of defaults stops there (leaf
//! `McuF5a`: on a chain of `n` record defaults each reading a `var`
//! declared last, the `n` starts walked `n²/2` bodies for `n` reports).
//!
//! Each used std module's `var`s start before the program's, a module
//! after the modules it uses (04 ▸ Power-on; rulings ▸ Hundred-fifth round
//! 1), so a program `var` reading a std `var` reads one already started,
//! and a std `var` cannot name a program's: only the program's own `var`s
//! are judged here (a std module's are its own check's, std_modules.rs).
//!
//! A top-level `let` reading a `var` at all is D-LET-NOT-CONSTANT's, and a
//! `let` read is a constant, so neither is judged here. A proc's call is
//! D-PROC-IN-EXPRESSION's at the `var`, so its body is not followed.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Item, ItemKind, Node};

use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::start_walk::{Body, Reach};
use crate::symbols::Def;
use crate::tile_handles::label;

/// A `var` a start reads early: its name, the range in the start's `var`
/// through which it is reached, and, when the read is not in the
/// initializer itself, its file, range and body.
type Early<'a> = (
    &'a str,
    (usize, usize),
    Option<(usize, (usize, usize), Body<'a>)>,
);

/// How many of the latest-declared `var`s a body reaches [`Latest`] keeps.
const LATEST: usize = 4;

/// Where a `var` is declared: its file and the start of its name.
type At = (usize, usize);

/// The latest-declared `var`s a body reads or reaches, at most
/// [`LATEST`], latest first, and whether it reaches others, declared
/// before all of those.
#[derive(Clone, Default)]
struct Latest<'a> {
    top: Vec<(At, &'a str)>,
    more: bool,
}

impl<'a> Latest<'a> {
    fn of(reads: impl Iterator<Item = (At, &'a str)>) -> Self {
        let mut latest = Latest::default();
        for read in reads {
            latest.add(read);
        }
        latest
    }

    fn add(&mut self, read: (At, &'a str)) {
        if self.top.iter().any(|t| t.0 == read.0) {
            return;
        }
        let k = self.top.partition_point(|t| t.0 > read.0);
        self.top.insert(k, read);
        if self.top.len() > LATEST {
            self.top.pop();
            self.more = true;
        }
    }

    fn join(&mut self, other: &Latest<'a>) {
        other.top.iter().for_each(|&t| self.add(t));
        self.more |= other.more;
    }

    /// Whether the body may reach a `var` declared at or after `here`
    /// that is not in `seen`.
    fn may_reach_new(&self, here: At, seen: &HashSet<&str>) -> bool {
        self.top
            .iter()
            .any(|(at, name)| *at >= here && !seen.contains(name))
            || (self.more && self.top.last().is_some_and(|(at, _)| *at >= here))
    }
}

/// `d` with the suggestion that moves `var` declaration `later` (its lines
/// and the comment lines above it) above `item` and its comment lines,
/// where each stands alone on its lines (diagnostics audit ▸ Part 1 §4):
/// a suggestion, since it changes the order the `var`s start in.
fn moved_above(
    d: Diagnostic,
    parse: &ldh_syntax::Parse,
    later: &Item<'_>,
    item: &Item<'_>,
) -> Diagnostic {
    let src = parse.source();
    let range = |i: &Item<'_>| Node::new(i.syntax(), i.source_text()).range();
    let (Some((from, to)), Some((at, _))) = (
        crate::insertion::own_lines(src, range(later)),
        crate::insertion::own_lines(src, range(item)),
    ) else {
        return d;
    };
    let mut moved = src[from..to].to_owned();
    if !moved.ends_with('\n') {
        moved.push('\n');
    }
    d.clone()
        .with_suggestion(parse.span(at, at), "", moved)
        .and_then(|d| d.with_suggestion(parse.span(from, to), &src[from..to], ""))
        .unwrap_or(d)
}

/// The diagnostics of every top-level `var`'s start in `program`.
pub(crate) fn check<'a>(program: &CheckedProgram<'a>, reach: &Reach<'_, 'a>) -> Vec<Diagnostic> {
    // Where each `var` is declared, the first of a name (a second is
    // D-DECLARED-TWICE).
    let mut declared: HashMap<&str, (usize, usize)> = HashMap::new();
    // That first declaration of each name.
    let mut first: HashMap<&str, Item<'a>> = HashMap::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Var) {
            if let Some(name) = item.binding().and_then(|b| b.name())
                && !declared.contains_key(name.text)
            {
                declared.insert(name.text, (file, name.token.start));
                first.insert(name.text, item);
            }
        }
    }
    if declared.is_empty() {
        return Vec::new();
    }
    let read_at = |file: usize, node: Node<'a>| -> Option<(&'a str, (usize, usize))> {
        if node.kind() != NodeKind::NameRef
            || program.resolutions.get(&NodeKey::of(file, node))
                != Some(&Resolution::Item(Def::Var))
        {
            return None;
        }
        let read = node.text().trim();
        declared.get(read).map(|at| (read, *at))
    };
    let own = reach.own(|_, file, node| read_at(file, node));
    let latest = reach.reachable_join(
        |i| Latest::of(own[i].iter().map(|f| (f.key.1, f.key.0))),
        Latest::join,
    );
    let mut visits = reach.visits();
    // Each `var` the start of `item` (in `file`) reads that is declared at
    // or after `here`, at its first place.
    let mut early_of = |file: usize, item: &ldh_syntax::ast::Item<'a>, here: At| {
        let mut early: Vec<Early<'a>> = Vec::new();
        let seen: RefCell<HashSet<&str>> = RefCell::default();
        visits.begin();
        for root in reach.roots(file, item) {
            if let Some(node) = root.node
                && let Some((read, at)) = read_at(file, node)
                && at >= here
                && seen.borrow_mut().insert(read)
            {
                early.push((read, root.root, None));
            }
            // A body skipped reaches only reads already reported, and
            // so does every body it reaches, so skipping it changes
            // neither what is reported nor where.
            let enter = |b: usize| latest[b].may_reach_new(here, &seen.borrow());
            reach.walk(&mut visits, &root.reached, enter, |b| {
                for f in own[b].iter().filter(|f| f.key.1 >= here) {
                    if seen.borrow_mut().insert(f.key.0) {
                        early.push((f.key.0, root.root, Some((f.file, f.node.range(), f.body))));
                    }
                }
            });
        }
        early
    };
    // The latest-declared `var` the start of each `var` reads, by where it
    // is declared: its initializer's own reads and each reached body's
    // [`Latest`], once per moved `var` rather than a walk per report.
    let mut latest_read: HashMap<At, Option<At>> = HashMap::new();
    let mut latest_of = |file: usize, item: &Item<'a>, at: At| {
        *latest_read.entry(at).or_insert_with(|| {
            reach
                .roots(file, item)
                .iter()
                .flat_map(|root| {
                    let direct = root.node.and_then(|n| read_at(file, n)).map(|r| r.1);
                    let reached = root.reached.iter().filter_map(|&b| latest[b].top.first());
                    direct.into_iter().chain(reached.map(|t| t.0))
                })
                .max()
        })
    };
    let mut out = Vec::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Var) {
            let Some(name) = item.binding().and_then(|b| b.name()) else {
                continue;
            };
            let var = name.text;
            let here = (file, name.token.start);
            let has_init = item.binding().and_then(|b| b.init()).is_some();
            let early = early_of(file, &item, here);
            // Declaring the read `var` just above this one starts it first,
            // where its own start then reads nothing not yet started.
            let movable: Vec<Option<Item<'a>>> = early
                .iter()
                .map(|&(read, ..)| {
                    let at = *declared.get(read)?;
                    let later = *first.get(read).filter(|_| at.0 == file)?;
                    // Its start reads nothing declared at or after `here`.
                    let settled = latest_of(file, &later, at).is_none_or(|m| m < here);
                    (read != var && settled).then_some(later)
                })
                .collect();
            for ((read, root, inner), later) in early.into_iter().zip(movable) {
                let reader = if has_init {
                    format!("the initializer of var {var}")
                } else {
                    format!("the start of var {var}")
                };
                let span = parse.span(root.0, root.1);
                let args = [("reader", reader.as_str()), ("read", read), ("var", var)];
                let d = if read == var {
                    Diagnostic::from_catalog_also(Code::VarNotStarted, span, &args).map(|d| {
                        d.with_remedy(format!("start {var} at a constant and set it in a script"))
                    })
                } else {
                    Diagnostic::from_catalog(Code::VarNotStarted, span, &args)
                }
                .expect("08's template for D-VAR-NOT-STARTED");
                let d = match inner {
                    Some((f, (s, e), body)) => {
                        let who = reach.describe(body);
                        d.with_label(program.files[f].span(s, e), format!("{who} reads {read}"))
                    }
                    None => d,
                };
                let d = match later {
                    Some(later) => moved_above(d, parse, &later, &item),
                    None => d,
                };
                out.push(d.with_item(label(&item, root.0)));
            }
        }
    }
    out
}
