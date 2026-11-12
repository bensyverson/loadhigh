//! Prints the operand types of every arithmetic site in the programs named
//! on the command line, one tab-separated row per site, for
//! `scripts/mixed_arith_survey.py` to classify by design part 04 §6's rows
//! (question 384, the hard line on mixed-type arithmetic).
//!
//! Each file is parsed and checked alone, as `ldh check FILE` checks it. A
//! site is a binary `+ - * / %`, `+| -|`, `& | ^` or comparison, a call of
//! `min`, `max`, `clamp` or `rand`, or a compound assignment. Rows:
//!
//! ```text
//! file  PATH  ERRORS                  (checker errors in the file)
//! skip  PATH  REASON                  (a syntax error: nothing typed)
//! site  PATH  LINE  KIND  OP  OPERANDS  RESULT  CONTEXT  TEXT
//! ```
//!
//! KIND is `bin`, `cmp`, `call` or `compound`; OPERANDS are comma-separated,
//! each a type (`u8`, `fx`, `v2`, `?` for unknown), `lit(5)` or `lit(fx)` for
//! a literal, which adapts, or `const(T)` for a name of a top-level `let`
//! whose type is T. A compound assignment's operands are the place's type
//! and the value's. CONTEXT is where the site's value goes, nearest first,
//! through parentheses: `cast:u8`, `let:u8`, `assign:u8`, `arg:max`,
//! `operand:+`, `field:u8`, `return`, or a node kind.
//!
//! Run: `cargo run -q -p ldh-check --example mixed_arith -- FILE...`

use std::fmt::Write as _;

use ldh_check::ty::Ty;
use ldh_check::{CheckedProgram, Def, NodeKey, Resolution};
use ldh_diag::Severity;
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{
    AssignStmt, BinExpr, BinOp, CallExpr, CastExpr, Expr, LitKind, Node, Place, PlaceSeg, UnOp,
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

/// The rows of one program.
fn survey(path: &str, source: &str, out: &mut String) {
    let parse = ldh_syntax::check(path, source);
    if !parse.errors().is_empty() {
        let first = &parse.errors()[0];
        let reason = first.message.replace(['\t', '\n'], " ");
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
    let walker = Walker {
        prog: &checked.program,
        path,
        source,
    };
    let mut stack = Vec::new();
    walker.walk(root, &mut stack, out);
}

struct Walker<'p, 'a> {
    prog: &'p CheckedProgram<'a>,
    path: &'p str,
    source: &'p str,
}

impl<'a> Walker<'_, 'a> {
    /// Visits `n` and its descendants; `stack` holds `n`'s ancestors.
    fn walk(&self, n: Node<'a>, stack: &mut Vec<Node<'a>>, out: &mut String) {
        self.site(n, stack, out);
        stack.push(n);
        for c in n.children() {
            self.walk(c, stack, out);
        }
        stack.pop();
    }

    fn site(&self, n: Node<'a>, stack: &[Node<'a>], out: &mut String) {
        let (kind, op, operands) = match n.kind() {
            NodeKind::BinExpr => {
                let b = BinExpr(n);
                let Some(op) = b.op() else { return };
                let kind = match op {
                    BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => "cmp",
                    BinOp::Add
                    | BinOp::Sub
                    | BinOp::Mul
                    | BinOp::Div
                    | BinOp::Rem
                    | BinOp::SatAdd
                    | BinOp::SatSub
                    | BinOp::BitAnd
                    | BinOp::BitOr
                    | BinOp::BitXor => "bin",
                    _ => return,
                };
                let op_text = b.op_token().map_or("?", |t| t.text(n.source)).to_owned();
                let operands = [b.lhs(), b.rhs()]
                    .iter()
                    .map(|e| e.map_or("?".to_owned(), |e| self.operand(e)))
                    .collect();
                (kind, op_text, operands)
            }
            NodeKind::CallExpr => {
                let c = CallExpr(n);
                let Some(name) = c.callee().and_then(callee_name) else {
                    return;
                };
                if !matches!(name, "min" | "max" | "clamp" | "rand") {
                    return;
                }
                let operands = c
                    .args()
                    .map(|a| a.value().map_or("?".to_owned(), |e| self.operand(e)))
                    .collect();
                ("call", name.to_owned(), operands)
            }
            NodeKind::Assign => {
                let a = AssignStmt(n);
                let (Some(op), Some(place), Some(value)) = (a.op(), a.place(), a.value()) else {
                    return;
                };
                let op_text = n
                    .tokens()
                    .find(|t| BinOp::of(t.kind) == Some(op))
                    .map_or("?", |t| t.text(n.source));
                let place_ty = shown(&self.place_ty(place));
                let value = if is_literal(value) {
                    literal_operand(value, self.ty(value.syntax()))
                } else {
                    self.operand(value)
                };
                ("compound", op_text.to_owned(), vec![place_ty, value])
            }
            _ => return,
        };
        let result = if kind == "compound" {
            "-".to_owned()
        } else {
            shown(&self.ty(n))
        };
        let context = self.context(n, stack);
        let line = 1 + self.source[..n.range().0].matches('\n').count();
        let text = n.text().split_whitespace().collect::<Vec<_>>().join(" ");
        let _ = writeln!(
            out,
            "site\t{}\t{line}\t{kind}\t{op}\t{}\t{result}\t{context}\t{text}",
            self.path,
            operands.join(","),
        );
    }

    fn ty(&self, n: Node<'a>) -> Ty {
        self.prog
            .expr_types
            .get(&NodeKey::of(0, n))
            .cloned()
            .unwrap_or(Ty::Unknown)
    }

    /// An operand as a row shows it: a literal, a top-level constant, or a
    /// typed value.
    fn operand(&self, e: Expr<'a>) -> String {
        let t = self.ty(e.syntax());
        if let Ty::IntLit(_) | Ty::FixedLit = t {
            return literal_operand(e, t);
        }
        if let Some(Expr::Name(name)) = unparen(e) {
            let key = NodeKey::of(0, name.0);
            if let Some(Resolution::Item(Def::Const)) = self.prog.resolutions.get(&key) {
                return format!("const({})", shown(&t));
            }
        }
        shown(&t)
    }

    /// The type of `place`: its base's, as the checker records it, then
    /// each segment's.
    fn place_ty(&self, place: Place<'a>) -> Ty {
        let mut t = self.ty(place.0);
        let mut segs = place.segments();
        // A scene's field by the scene's name, `Play.score`, and a
        // program-wide `var`: the checker records no base type for these.
        let resolved = self.prog.resolutions.get(&NodeKey::of(0, place.0));
        let syms = &self.prog.symbols;
        match (resolved, place.base()) {
            (Some(Resolution::Item(Def::Scene)), Some(base)) if !segs.is_empty() => {
                if let PlaceSeg::Field(f) = segs[0] {
                    t = syms
                        .scenes
                        .get(base.text)
                        .and_then(|fs| fs.iter().find(|x| x.name == f.text))
                        .map_or(Ty::Unknown, |x| x.ty.clone());
                    segs.remove(0);
                }
            }
            (Some(Resolution::Item(Def::Var)), Some(base)) if t == Ty::Unknown => {
                t = syms.global(base.text).cloned().unwrap_or(Ty::Unknown);
            }
            _ => {}
        }
        for seg in segs {
            t = match seg {
                PlaceSeg::Field(f) => self.member(&t, f.text),
                // A chain's step is not typed yet (leaf 5MZetN).
                PlaceSeg::OptField(_) => Ty::Unknown,
                PlaceSeg::Index(_) => match t {
                    Ty::Array(e, _) | Ty::Ring(e, _) => *e,
                    _ => Ty::Unknown,
                },
            };
        }
        t
    }

    fn member(&self, t: &Ty, name: &str) -> Ty {
        let syms = &self.prog.symbols;
        let field = |fields: Option<&Vec<ldh_check::FieldSig<'_>>>| {
            fields
                .and_then(|fs| fs.iter().find(|f| f.name == name))
                .map(|f| f.ty.clone())
        };
        let found = match t {
            Ty::V2 if matches!(name, "x" | "y") => Some(Ty::Px),
            Ty::Vel2 if matches!(name, "x" | "y") => Some(Ty::Fx),
            Ty::Record(r) => field(syms.records.get(r.as_str())),
            Ty::Kind(k) => field(syms.kinds.get(k.as_str()).map(|k| &k.fields)),
            Ty::Protocol(p) => field(syms.protocols.get(p.as_str())),
            Ty::Optional(inner) => return self.member(inner, name),
            _ => None,
        };
        // The root protocol `Actor`'s `pos`, which no kind declares.
        let actor_pos = matches!(t, Ty::Kind(_) | Ty::Protocol(_)) && name == "pos";
        found.unwrap_or(if actor_pos { Ty::V2 } else { Ty::Unknown })
    }

    /// Where the value of `n` goes, nearest first, through parentheses and
    /// argument wrappers; up to three steps.
    fn context(&self, n: Node<'a>, stack: &[Node<'a>]) -> String {
        let mut steps = Vec::new();
        let mut child = n;
        for &a in stack.iter().rev() {
            if matches!(
                a.kind(),
                NodeKind::ParenExpr | NodeKind::Arg | NodeKind::Args
            ) {
                child = a;
                continue;
            }
            steps.push(self.step(a, child));
            child = a;
            if steps.len() == 3 || !steps.last().is_some_and(|s| s.starts_with("arg:")) {
                break;
            }
        }
        if steps.is_empty() {
            "-".to_owned()
        } else {
            steps.join(">")
        }
    }

    fn step(&self, a: Node<'a>, child: Node<'a>) -> String {
        let written = || {
            a.child(NodeKind::Type)
                .map_or("-".to_owned(), |t| t.text().to_owned())
        };
        match a.kind() {
            NodeKind::CastExpr => {
                let c = CastExpr(a);
                c.ty()
                    .map_or("cast:?".to_owned(), |t| format!("cast:{}", t.0.text()))
            }
            NodeKind::LetStmt | NodeKind::VarStmt => format!("let:{}", written()),
            NodeKind::Field => format!("field:{}", written()),
            NodeKind::Assign => {
                let s = AssignStmt(a);
                let compound = if s.is_compound() {
                    "compound"
                } else {
                    "assign"
                };
                let t = s.place().map_or(Ty::Unknown, |p| self.place_ty(p));
                format!("{compound}:{}", shown(&t))
            }
            NodeKind::CallExpr => {
                let c = CallExpr(a);
                let name = c.callee().and_then(callee_name).unwrap_or("?");
                if c.callee()
                    .is_some_and(|e| e.syntax().range() == child.range())
                {
                    "callee".to_owned()
                } else {
                    format!("arg:{name}")
                }
            }
            NodeKind::BinExpr => {
                let op = BinExpr(a)
                    .op_token()
                    .map_or("?", |t| t.text(a.source))
                    .to_owned();
                format!("operand:{op}")
            }
            NodeKind::ReturnStmt => "return".to_owned(),
            k => format!("{k:?}"),
        }
    }
}

/// A callee's last name: `min` for `min(…)`, `rand` for `bag.rand(…)`.
fn callee_name(e: Expr<'_>) -> Option<&str> {
    match e {
        Expr::Name(n) => n.name().map(|n| n.text),
        Expr::Field(f) => f.name().map(|n| n.text),
        _ => None,
    }
}

fn unparen(e: Expr<'_>) -> Option<Expr<'_>> {
    match e {
        Expr::Paren(p) => p.inner().and_then(unparen),
        e => Some(e),
    }
}

/// Whether `e` is made of number literals alone (with signs, parentheses,
/// operators, or `rand` of literals), so it adapts to the other side.
fn is_literal(e: Expr<'_>) -> bool {
    match e {
        Expr::Literal(l) => matches!(l.kind(), LitKind::Int | LitKind::Fixed),
        Expr::Paren(p) => p.inner().is_some_and(is_literal),
        Expr::Unary(u) => u.op() == Some(UnOp::Neg) && u.operand().is_some_and(is_literal),
        Expr::Binary(b) => b.lhs().is_some_and(is_literal) && b.rhs().is_some_and(is_literal),
        Expr::Call(c) => {
            c.callee().and_then(callee_name) == Some("rand")
                && c.args().all(|a| a.value().is_some_and(is_literal))
        }
        _ => false,
    }
}

/// A literal operand: `lit(fx)` for a fixed-point one, else `lit(TEXT)`.
fn literal_operand(e: Expr<'_>, t: Ty) -> String {
    let fixed = matches!(t, Ty::FixedLit | Ty::Fx | Ty::Px)
        || e.syntax().text().contains('.') && !e.syntax().text().contains("..");
    if fixed {
        "lit(fx)".to_owned()
    } else {
        let text: String = e.syntax().text().split_whitespace().collect();
        format!("lit({})", text.replace(',', ";"))
    }
}

/// A type as the rows show it: a typed index or row as its integer.
fn shown(t: &Ty) -> String {
    match t {
        Ty::Unknown => "?".to_owned(),
        Ty::IntLit(_) | Ty::FixedLit => "lit".to_owned(),
        t => t.numeric().to_string().replace([',', '\t'], ";"),
    }
}
