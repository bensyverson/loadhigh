//! A readable printer of the Core, for golden tests. Source-like; each
//! statement line ends with its origin after `--`, and an expression whose
//! origin is not plainly its own CST node (a hidden node, or one a sugar
//! row made) prints as `«expr | origin»`. An origin prints as its CST
//! node's kind or why it is hidden, the source text it spans, and its
//! sugar: `Assign "x += 2" from compound-assign`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt::Write as _;

use ldh_ir::ast::{Link, Origin};
use ldh_syntax::ast::{BinOp, CastKind, UnOp};

use super::tree::{
    Arg, Call, Callee, Expr, ExprKind, Place, PlaceBase, Seg, Spawn, TemplatePart, Wait,
};

/// What the printer needs beyond the tree: each file's source, and the
/// name of each CST kind's discriminant.
pub(crate) struct Printer<'p> {
    pub sources: Vec<&'p str>,
    pub kinds: HashMap<u16, String>,
    /// The origin of the annotation being printed: a node inside it with
    /// the same origin prints bare, so a copied place reads `«a[i].hp | …»`
    /// and not one annotation per node.
    pub within: Cell<Option<Origin>>,
    /// The origin of every expression, place, call, spawn and pattern
    /// printed, in order: what the shared-origin check reads (debug.rs ▸
    /// shared_cst_origins), since the printed text hides same-origin
    /// nesting.
    pub seen: RefCell<Vec<Origin>>,
}

impl Printer<'_> {
    pub fn origin(&self, o: &Origin) -> String {
        let whole = self
            .sources
            .get(o.file.0 as usize)
            .and_then(|s| s.get(o.span.start as usize..o.span.end as usize))
            .unwrap_or("?");
        // A statement's first line names it well enough.
        let text = match whole.split_once('\n') {
            Some((first, _)) => format!("{}…", first.trim_end()),
            None => whole.to_owned(),
        };
        let mut out = match o.link {
            Link::Cst(k) => {
                let kind = self.kinds.get(&k.0).map_or("?", String::as_str);
                format!("{kind} {text:?}")
            }
            Link::Hidden(why) => format!("hidden {} {text:?}", why.word()),
        };
        if let Some(s) = o.sugar {
            let _ = write!(out, " from {}", s.word());
        }
        out
    }

    /// Whether `o` is plainly the CST node an expression prints as.
    fn plain(o: &Origin) -> bool {
        matches!(o.link, Link::Cst(_)) && o.sugar.is_none()
    }

    pub fn expr(&self, e: &Expr<'_>) -> String {
        self.seen.borrow_mut().push(e.origin);
        self.annotated(&e.origin, || self.bare(e))
    }

    /// `text()`, inside `«… | origin»` unless `o` is plain or is the
    /// annotation's being printed.
    pub fn annotated(&self, o: &Origin, text: impl FnOnce() -> String) -> String {
        if Self::plain(o) || self.within.get() == Some(*o) {
            return text();
        }
        let outer = self.within.replace(Some(*o));
        let t = text();
        self.within.set(outer);
        format!("«{t} | {}»", self.origin(o))
    }

    fn bare(&self, e: &Expr<'_>) -> String {
        match &e.kind {
            ExprKind::Lit(_, t) => (*t).to_owned(),
            ExprKind::Folded(super::tree::Folded::Int(v)) => v.to_string(),
            ExprKind::Folded(super::tree::Folded::Fixed(r)) => r.to_string(),
            ExprKind::Template(parts) => {
                let mut s = String::from("\"");
                for p in parts {
                    match p {
                        TemplatePart::Text(t) => s.push_str(t),
                        TemplatePart::Hole { expr, format } => {
                            s.push('{');
                            s.push_str(&expr.as_ref().map_or("?".into(), |e| self.expr(e)));
                            if let Some(f) = format {
                                let _ = write!(s, ":{f}");
                            }
                            s.push('}');
                        }
                    }
                }
                s.push('"');
                s
            }
            ExprKind::Name(n) => (*n).to_owned(),
            ExprKind::Builtin(n) => (*n).to_owned(),
            ExprKind::Temp(t) => format!("%{}", t.0),
            ExprKind::Field(b, f) => format!("{}.{}", self.expr(b), f.text),
            ExprKind::OptField(b, f) => format!("{}?.{}", self.expr(b), f.text),
            ExprKind::Index(b, i) => format!("{}[{}]", self.expr(b), self.expr(i)),
            ExprKind::MapOf(b) => format!("map {}", self.expr(b)),
            ExprKind::SceneMap => "map".into(),
            ExprKind::Coalesce(a, d) => format!("({} ?? {})", self.expr(a), self.expr(d)),
            ExprKind::Unary(op, x) => {
                let w = match op {
                    UnOp::Neg => "-",
                    UnOp::Not => "!",
                    UnOp::BitNot => "~",
                };
                format!("{w}{}", self.expr(x))
            }
            ExprKind::Binary(op, l, r) => {
                format!("({} {} {})", self.expr(l), bin_word(*op), self.expr(r))
            }
            ExprKind::Cast(k, x, t) => {
                let w = match k {
                    CastKind::Checked => "as",
                    CastKind::Wrapping => "as!",
                };
                let ty = t.map_or("?", |t| t.0.text());
                format!("({} {w} {ty})", self.expr(x))
            }
            ExprKind::Is {
                subject,
                union,
                variant,
            } => {
                let u = union.map_or(String::new(), |u| u.text.to_owned());
                let v = variant.map_or("?", |v| v.text);
                format!("({} is {u}.{v})", self.expr(subject))
            }
            ExprKind::If(c, a, b) => format!(
                "if {} {{ {} }} else {{ {} }}",
                self.expr(c),
                self.expr(a),
                self.expr(b)
            ),
            ExprKind::Call(c) => self.call_text(c),
            ExprKind::Tuple(xs) => format!("({})", self.list(xs)),
            ExprKind::List(xs) => format!("[{}]", self.list(xs)),
            ExprKind::Rule {
                binder,
                lo,
                hi,
                body,
            } => format!(
                "[for {} in {}..{}: {}]",
                binder.map_or("?", |b| b.text),
                self.expr(lo),
                self.expr(hi),
                self.expr(body)
            ),
            ExprKind::Member(m) => format!(".{}", m.map_or("?", |m| m.text)),
            ExprKind::Spawn(s) => self.spawn_text(s),
            ExprKind::Await(w) => format!("await {}", self.wait(w)),
            ExprKind::TooDeep => "<too deep>".into(),
            ExprKind::Missing => "?".into(),
        }
    }

    fn list(&self, xs: &[Expr<'_>]) -> String {
        xs.iter()
            .map(|x| self.expr(x))
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub fn wait(&self, w: &Wait<'_>) -> String {
        match w {
            Wait::Call(c) => self.call(c),
            Wait::Form { node, operands } => {
                let first = node.text().split_whitespace().next().unwrap_or("?");
                format!("{first}({})", self.list(operands))
            }
        }
    }

    pub fn call(&self, c: &Call<'_>) -> String {
        self.seen.borrow_mut().push(c.origin);
        self.annotated(&c.origin, || self.call_text(c))
    }

    fn call_text(&self, c: &Call<'_>) -> String {
        let callee = match &c.callee {
            Callee::Expr(e) => self.expr(e),
            Callee::Place(p) => self.place(p),
        };
        let mut args: Vec<String> = c.args.iter().map(|a| self.arg(a)).collect();
        args.extend(c.unbound.iter().map(|a| format!("unbound {}", self.arg(a))));
        format!("{callee}({})", args.join(", "))
    }

    pub fn arg(&self, a: &Arg<'_>) -> String {
        match a {
            Arg::Value(e) => self.expr(e),
            Arg::Ref(p) => format!("&{}", self.place(p)),
            Arg::Default {
                callee,
                param,
                origin,
            } => self.annotated(origin, || format!("default({callee}.{param})")),
            Arg::Missing { param } => format!("missing({param})"),
            Arg::Written { label, value } => match label {
                Some(l) => format!("{}: {}", l.text, self.arg(value)),
                None => self.arg(value),
            },
        }
    }

    pub fn spawn(&self, s: &Spawn<'_>) -> String {
        self.seen.borrow_mut().push(s.origin);
        self.annotated(&s.origin, || self.spawn_text(s))
    }

    fn spawn_text(&self, s: &Spawn<'_>) -> String {
        let args: Vec<String> = s
            .args
            .iter()
            .map(|a| format!("{}: {}", a.field.unwrap_or("?"), self.arg(&a.value)))
            .collect();
        let pool = s.pool.map_or(String::new(), |p| format!(" in {}", p.text));
        format!(
            "spawn {}({}){pool}",
            s.kind.map_or("?", |k| k.text),
            args.join(", ")
        )
    }

    pub fn place(&self, p: &Place<'_>) -> String {
        self.seen.borrow_mut().push(p.origin);
        self.annotated(&p.origin, || self.place_text(p))
    }

    fn place_text(&self, p: &Place<'_>) -> String {
        let mut s = match p.base {
            PlaceBase::Name(n) => n.text.to_owned(),
            PlaceBase::Temp(t) => format!("%{}", t.0),
            PlaceBase::Missing => "?".into(),
        };
        for seg in &p.segs {
            match seg {
                Seg::Field(f) => {
                    let _ = write!(s, ".{}", f.text);
                }
                Seg::OptField(f) => {
                    let _ = write!(s, "?.{}", f.text);
                }
                Seg::Index(e) => {
                    let _ = write!(s, "[{}]", self.expr(e));
                }
            }
        }
        s
    }
}

fn bin_word(op: BinOp) -> &'static str {
    match op {
        BinOp::Or => "||",
        BinOp::And => "&&",
        BinOp::Eq => "==",
        BinOp::Ne => "!=",
        BinOp::Lt => "<",
        BinOp::Le => "<=",
        BinOp::Gt => ">",
        BinOp::Ge => ">=",
        BinOp::Range => "..",
        BinOp::RangeIncl => "..=",
        BinOp::BitAnd => "&",
        BinOp::BitXor => "^",
        BinOp::BitOr => "|",
        BinOp::Shl => "<<",
        BinOp::Shr => ">>",
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::SatAdd => "+|",
        BinOp::SatSub => "-|",
        BinOp::WrapAdd => "+%",
        BinOp::WrapSub => "-%",
        BinOp::Mul => "*",
        BinOp::WrapMul => "*%",
        BinOp::Div => "/",
        BinOp::Rem => "%",
    }
}
