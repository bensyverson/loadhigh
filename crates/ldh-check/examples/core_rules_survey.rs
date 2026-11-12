//! Prints the sites of the core language's new refusals (design part 12;
//! rulings ▸ Fifty-fourth round) in the programs named on the command line,
//! one tab-separated row per site, for `scripts/core_rules_survey.py` to
//! count over the corpus.
//!
//! Each file is parsed and checked alone, as `ldh check FILE` checks it.
//! Rows:
//!
//! ```text
//! file   PATH  ERRORS                          (checker errors in the file)
//! skip   PATH  REASON                          (a syntax error: nothing typed)
//! cond   PATH  LINE  KIND  TYPE  TEXT          (a condition and its type)
//! ifarm  PATH  LINE  OP  ARMS  PARTNER  MIXED  TEXT
//!                                              (an `if` used as an operand)
//! bound  PATH  LINE  KIND  PLACE  GOT  WANT  WIDER  TEXT
//!                                              (a value bound to a parameter
//!                                               or field of a declared type)
//! emit   PATH  LINE  EVENT  VALUES  LITERAL    (one `emit` with values)
//! event  PATH  LINE  EVENT  EMITS  LITERAL_ONLY  BINDERS
//!                                              (an event, over its emits)
//! expr   PATH  LINE  NODEKIND  STATE  TEXT     (an expression typed Unknown,
//!                                               or never typed)
//! ```
//!
//! cond KIND is `if`, `guard`, `while`, `ifexpr`, `when`, `until`, `&&`, `||`
//! or `!`; TYPE is the checker's type (`?` for unknown). ifarm ARMS are the
//! arms' types, `lit` for a literal that adapts; PARTNER is the other
//! operand's type; MIXED is `arms` when the arms are two types, `partner`
//! when the arms' one type is not the partner's, `both`, or `no`. bound KIND is `call`, `spawn` or `construct`; WIDER is
//! `yes` when GOT and WANT are integers and GOT's range is not inside WANT's
//! (a literal is not counted: D-LITERAL-RANGE has it). event BINDERS counts
//! the handlers that name the event with a binder, by words, so roughly.
//!
//! Run: `cargo run -q -p ldh-check --example core_rules_survey -- FILE...`

use std::collections::BTreeMap;
use std::fmt::Write as _;

use ldh_check::ty::Ty;
use ldh_check::{CheckedProgram, Def, NodeKey, Resolution};
use ldh_diag::Severity;
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{
    Arg, BinExpr, BinOp, CallExpr, Clause, Expr, Handler, IfExpr, IfStmt, Node, UnOp, UnaryExpr,
};

fn main() {
    let mut out = String::new();
    for path in std::env::args().skip(1) {
        let source = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) => {
                let _ = writeln!(out, "skip\t{path}\tunreadable: {e}");
                continue;
            }
        };
        survey(&path, &source, &mut out);
    }
    print!("{out}");
}

fn survey(path: &str, source: &str, out: &mut String) {
    let parse = ldh_syntax::check(path, source);
    if !parse.errors().is_empty() {
        let reason = parse.errors()[0].message.replace(['\t', '\n'], " ");
        let _ = writeln!(out, "skip\t{path}\tsyntax: {reason}");
        return;
    }
    let parses = [parse];
    let checked = ldh_check::check(&parses);
    let errors = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .count();
    let _ = writeln!(out, "file\t{path}\t{errors}");
    let parse = &parses[0];
    let root = Node::new(parse.root(), parse.source());
    let mut walker = Walker {
        prog: &checked.program,
        path,
        source,
        emits: BTreeMap::new(),
        binders: BTreeMap::new(),
    };
    let mut stack = Vec::new();
    walker.walk(root, &mut stack, out);
    walker.events(out);
}

/// One `emit`'s place in an event's tally.
struct EventTally {
    line: usize,
    emits: usize,
    literal_only: bool,
}

struct Walker<'p, 'a> {
    prog: &'p CheckedProgram<'a>,
    path: &'p str,
    source: &'p str,
    emits: BTreeMap<String, EventTally>,
    binders: BTreeMap<String, usize>,
}

impl<'a> Walker<'_, 'a> {
    fn walk(&mut self, n: Node<'a>, stack: &mut Vec<Node<'a>>, out: &mut String) {
        self.visit(n, stack, out);
        stack.push(n);
        for c in n.children() {
            self.walk(c, stack, out);
        }
        stack.pop();
    }

    fn visit(&mut self, n: Node<'a>, stack: &[Node<'a>], out: &mut String) {
        self.conditions(n, out);
        self.if_arms(n, stack, out);
        self.bound_values(n, out);
        self.emit(n, out);
        self.handler(n);
        self.unknown(n, stack, out);
    }

    fn line(&self, n: Node<'a>) -> usize {
        1 + self.source[..n.range().0].matches('\n').count()
    }

    fn ty(&self, n: Node<'a>) -> Option<Ty> {
        self.prog.expr_types.get(&NodeKey::of(0, n)).cloned()
    }

    // ---- conditions -------------------------------------------------------

    fn conditions(&self, n: Node<'a>, out: &mut String) {
        match n.kind() {
            NodeKind::IfStmt => {
                for b in IfStmt(n).if_branches() {
                    self.clauses(&b.clauses, "if", out);
                }
            }
            NodeKind::GuardStmt => {
                self.clauses(&ldh_syntax::ast::GuardStmt(n).clauses(), "guard", out);
            }
            NodeKind::WhileStmt => {
                if let Some(e) = n.children().find_map(Expr::cast) {
                    self.cond("while", e, out);
                }
            }
            NodeKind::IfExpr => {
                if let Some(e) = IfExpr(n).cond() {
                    self.cond("ifexpr", e, out);
                }
            }
            NodeKind::Handler => {
                if let Some(e) = Handler(n).guard() {
                    self.cond("when", e, out);
                }
            }
            NodeKind::Trigger => {
                if let Some(e) = ldh_syntax::ast::Trigger(n).condition() {
                    self.cond("when", e, out);
                }
            }
            NodeKind::WaitStmt | NodeKind::WaitExpr if n.has_word("until") => {
                if let Some(e) = n.children().find_map(Expr::cast) {
                    self.cond("until", e, out);
                }
            }
            NodeKind::BinExpr => {
                let b = BinExpr(n);
                let kind = match b.op() {
                    Some(BinOp::And) => "&&",
                    Some(BinOp::Or) => "||",
                    _ => return,
                };
                for e in [b.lhs(), b.rhs()].into_iter().flatten() {
                    self.cond(kind, e, out);
                }
            }
            NodeKind::UnaryExpr => {
                let u = UnaryExpr(n);
                if u.op() == Some(UnOp::Not)
                    && let Some(e) = u.operand()
                {
                    self.cond("!", e, out);
                }
            }
            _ => {}
        }
    }

    fn clauses(&self, clauses: &[Clause<'a>], kind: &str, out: &mut String) {
        for c in clauses {
            if let Clause::Test(e) = c {
                self.cond(kind, *e, out);
            }
        }
    }

    fn cond(&self, kind: &str, e: Expr<'a>, out: &mut String) {
        let t = self.ty(e.syntax()).unwrap_or(Ty::Unknown);
        if t == Ty::Bool {
            return;
        }
        let _ = writeln!(
            out,
            "cond\t{}\t{}\t{kind}\t{}\t{}",
            self.path,
            self.line(e.syntax()),
            shown(&t),
            flat(e.syntax().text()),
        );
    }

    // ---- an `if` used as an operand ----------------------------------------

    fn if_arms(&self, n: Node<'a>, stack: &[Node<'a>], out: &mut String) {
        if n.kind() != NodeKind::IfExpr {
            return;
        }
        let Some(parent) = stack.iter().rev().find(|a| a.kind() != NodeKind::ParenExpr) else {
            return;
        };
        if parent.kind() != NodeKind::BinExpr {
            return;
        }
        let op = BinExpr(*parent)
            .op_token()
            .map_or("?", |t| t.text(parent.source))
            .to_owned();
        let mut arms = Vec::new();
        let mut cur = Some(Expr::If(IfExpr(n)));
        while let Some(Expr::If(i)) = cur {
            arms.extend(i.then_value());
            cur = i.else_value();
        }
        arms.extend(cur);
        let tys: Vec<Ty> = arms
            .iter()
            .map(|a| self.ty(a.syntax()).unwrap_or(Ty::Unknown))
            .collect();
        let shown_arms: Vec<String> = tys.iter().map(arm).collect();
        let typed: Vec<&String> = shown_arms
            .iter()
            .filter(|a| *a != "lit" && *a != "litfx")
            .collect();
        let arms_differ = typed.windows(2).any(|w| w[0] != w[1])
            || (tys.iter().any(|t| matches!(t, Ty::IntLit(_)))
                && tys.iter().any(|t| matches!(t, Ty::FixedLit)));
        // The other operand, when it has a type of its own: the arms'
        // one type (the first typed arm's) meets it under the operator.
        let b = BinExpr(*parent);
        let (s, e) = n.range();
        let me = b.lhs().is_some_and(|l| {
            let (ls, le) = l.syntax().range();
            ls <= s && e <= le
        });
        let partner = if me { b.rhs() } else { b.lhs() }
            .and_then(|e| self.ty(e.syntax()))
            .map_or("?".to_owned(), |t| arm(&t));
        let partner_differs = partner != "?"
            && partner != "lit"
            && partner != "litfx"
            && typed.first().is_some_and(|t| **t != partner && *t != "?");
        let mixed = match (arms_differ, partner_differs) {
            (true, true) => "both",
            (true, false) => "arms",
            (false, true) => "partner",
            (false, false) => "no",
        };
        let _ = writeln!(
            out,
            "ifarm\t{}\t{}\t{op}\t{}\t{partner}\t{mixed}\t{}",
            self.path,
            self.line(n),
            shown_arms.join(","),
            flat(n.text()),
        );
    }

    // ---- values bound to a parameter or field --------------------------------

    fn bound_values(&self, n: Node<'a>, out: &mut String) {
        let syms = &self.prog.symbols;
        match n.kind() {
            NodeKind::CallExpr => {
                let c = CallExpr(n);
                let Some(Expr::Name(callee)) = c.callee() else {
                    return;
                };
                let Some(name) = callee.name().map(|n| n.text) else {
                    return;
                };
                if let Some(sig) = syms.callables.get(name) {
                    self.bind(n, "call", name, &sig.params, c.args(), out);
                } else if let Some(fields) = syms.records.get(name) {
                    self.bind(n, "construct", name, fields, c.args(), out);
                }
            }
            NodeKind::CallStmt => {
                let c = ldh_syntax::ast::CallStmt(n);
                let Some(place) = c.callee() else { return };
                let Some(name) = place.base().map(|b| b.text) else {
                    return;
                };
                if place.segments().is_empty()
                    && let Some(sig) = syms.callables.get(name)
                {
                    self.bind(n, "call", name, &sig.params, c.args(), out);
                }
            }
            NodeKind::SpawnExpr | NodeKind::SpawnStmt => {
                let (kind, args): (_, Vec<Arg<'a>>) = if n.kind() == NodeKind::SpawnExpr {
                    let s = ldh_syntax::ast::SpawnExpr(n);
                    (s.kind_name(), s.args().collect())
                } else {
                    let s = ldh_syntax::ast::SpawnStmt(n);
                    (s.kind_name(), s.args().collect())
                };
                let Some(k) = kind.and_then(|k| syms.kinds.get(k.text)) else {
                    return;
                };
                self.bind(
                    n,
                    "spawn",
                    kind.map_or("?", |k| k.text),
                    &k.fields,
                    args.into_iter(),
                    out,
                );
            }
            _ => {}
        }
    }

    fn bind(
        &self,
        site: Node<'a>,
        kind: &str,
        callee: &str,
        places: &[ldh_check::FieldSig<'_>],
        args: impl Iterator<Item = Arg<'a>>,
        out: &mut String,
    ) {
        for (i, arg) in args.enumerate() {
            let Some(value) = arg.value() else { continue };
            let place = match arg.label() {
                Some(l) => places.iter().find(|p| p.name == l.text),
                None => places.get(i),
            };
            let Some(place) = place else { continue };
            let got = self.ty(value.syntax()).unwrap_or(Ty::Unknown);
            let literal = matches!(got, Ty::IntLit(_) | Ty::FixedLit);
            let wider = !literal
                && match (got.numeric(), place.ty.numeric()) {
                    (Ty::Int(g), Ty::Int(w)) => !g.fits_in(*w),
                    _ => false,
                };
            let _ = writeln!(
                out,
                "bound\t{}\t{}\t{kind}\t{callee}.{}\t{}\t{}\t{}\t{}",
                self.path,
                self.line(value.syntax()),
                place.name,
                shown(&got),
                shown(&place.ty),
                if wider { "yes" } else { "no" },
                flat(site.text()),
            );
        }
    }

    // ---- emits and events ------------------------------------------------------

    fn emit(&mut self, n: Node<'a>, out: &mut String) {
        if n.kind() != NodeKind::EmitStmt {
            return;
        }
        let Some(event) = n.words().nth(1) else {
            return;
        };
        let values: Vec<Expr<'a>> = n
            .child(NodeKind::Args)
            .into_iter()
            .flat_map(|a| a.children().filter_map(Arg::cast))
            .filter_map(|a| a.value())
            .collect();
        if values.is_empty() {
            return;
        }
        let literal = values
            .iter()
            .all(|v| matches!(self.ty(v.syntax()), Some(Ty::IntLit(_) | Ty::FixedLit)));
        let _ = writeln!(
            out,
            "emit\t{}\t{}\t{}\t{}\t{}",
            self.path,
            self.line(n),
            event.text,
            values.len(),
            if literal { "yes" } else { "no" },
        );
        let line = self.line(n);
        let tally = self
            .emits
            .entry(event.text.to_owned())
            .or_insert(EventTally {
                line,
                emits: 0,
                literal_only: true,
            });
        tally.emits += 1;
        tally.literal_only &= literal;
    }

    fn handler(&mut self, n: Node<'a>) {
        if n.kind() != NodeKind::Handler {
            return;
        }
        let Some(t) = Handler(n).trigger() else {
            return;
        };
        let words = t.words();
        if words.len() > 2 && words[0].text == "on" && words[2].text != "as" {
            *self.binders.entry(words[1].text.to_owned()).or_default() += 1;
        }
    }

    fn events(&self, out: &mut String) {
        for (name, t) in &self.emits {
            let _ = writeln!(
                out,
                "event\t{}\t{}\t{name}\t{}\t{}\t{}",
                self.path,
                t.line,
                t.emits,
                if t.literal_only { "yes" } else { "no" },
                self.binders.get(name).copied().unwrap_or(0),
            );
        }
    }

    // ---- expressions the checker could not type ---------------------------------

    /// An expression with no recorded type, or recorded Unknown. A call's
    /// callee name and a name that resolves to a declaration other than a `var`
    /// or `let` (a kind, scene, type, module, function) are not values and are
    /// skipped.
    fn unknown(&self, n: Node<'a>, stack: &[Node<'a>], out: &mut String) {
        if Expr::cast(n).is_none() {
            return;
        }
        if let Some(parent) = stack.last()
            && parent.kind() == NodeKind::CallExpr
            && CallExpr(*parent)
                .callee()
                .is_some_and(|c| c.syntax().range() == n.range())
        {
            return;
        }
        if n.kind() == NodeKind::NameRef
            && let Some(Resolution::Item(def)) = self.prog.resolutions.get(&NodeKey::of(0, n))
            && !matches!(def, Def::Var | Def::Const)
        {
            return;
        }
        let state = match self.ty(n) {
            None => "missing",
            Some(Ty::Unknown) => "unknown",
            Some(_) => return,
        };
        let _ = writeln!(
            out,
            "expr\t{}\t{}\t{:?}\t{state}\t{}",
            self.path,
            self.line(n),
            n.kind(),
            flat(n.text()),
        );
    }
}

fn flat(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('\t', " ")
}

fn shown(t: &Ty) -> String {
    match t {
        Ty::Unknown => "?".to_owned(),
        Ty::IntLit(_) => "lit".to_owned(),
        Ty::FixedLit => "litfx".to_owned(),
        t => t.numeric().to_string().replace([',', '\t'], ";"),
    }
}

/// An `if` arm's type: `lit` for a literal, which adapts.
fn arm(t: &Ty) -> String {
    match t {
        Ty::IntLit(_) => "lit".to_owned(),
        Ty::FixedLit => "litfx".to_owned(),
        t => shown(t),
    }
}
