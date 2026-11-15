//! D-TEMPLATE-HOLE-NOT-ADDRESSABLE (03 ▸ Templates; rulings ▸ Forty-eighth
//! round 5, question 221): a template is stored wherever it is not the
//! operand of `say`, `text … at` or a menu item, and a stored template's
//! hole must be a name, a field path, a table cell with an address for its
//! index, a constant or a member. A stored template keeps references to
//! its holes' sources, never copied values, so a value computed in a hole
//! would have nowhere to live once its statement ends; a template shown at
//! once may hold any expression.
//!
//! Shown: the operand of `say`, of `text … at`, and each item of a `menu`
//! list, through parentheses and an `if` expression's branches; a
//! `dialog`'s prompt and choices are a `say`'s and a menu's. Stored is
//! every other place, each named for the message: a `let`'s, `var`'s or
//! assignment's name, a field default's, a top-level `var`'s or `let`'s
//! (rulings ▸ Forty-third round 9: its holes are read where it is shown), a
//! parameter of the callable an argument is passed to, a field of the
//! record built or the actor spawned, a callable's result, and, for an
//! array's element or an `if`'s branch, the place the whole is stored in,
//! and a table's cell, its column (rulings ▸ Eighty-eighth round 8).
//!
//! Which holes have no address is stored_template_holes.rs's.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{
    Arg, AssignStmt, Expr, FieldDecl, Hole, Item, ItemKind, LetStmt, Literal, Node, Param, Place,
    VarStmt,
};

use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::stored_template_holes::{Verdict, fixed_remedy, verdict};
use crate::symbols::Def;
use crate::tile_handles::label;

/// Where a value stands, for this rule.
#[derive(Debug, Clone)]
enum At {
    /// Shown at once.
    Shown,
    /// A `menu` list or a `dialog`'s choices: each item is shown.
    ShownItems,
    /// An `Args` node: each argument is stored in the callee's parameter,
    /// named by [`Callee::place`].
    Args(Callee),
    /// Stored in the place named.
    Stored(String),
    /// Stored where no rule names the place: [`A_VALUE`], unallocated,
    /// since nearly every node of a program stands so.
    Value,
}

/// What an argument list binds: the callee's parameters, and how a place
/// among them is named.
#[derive(Debug, Clone)]
struct Callee {
    /// `parameter t of task tell`'s `parameter`, or `field`.
    word: &'static str,
    /// `task tell`, `Line`.
    of: String,
    params: Vec<String>,
}

impl Callee {
    /// The place argument `a`, the `i`th written, is stored in.
    fn place(&self, i: usize, a: &Arg<'_>) -> String {
        let param = match a.label() {
            Some(l) => self.params.iter().find(|p| *p == l.text),
            None => self.params.get(i),
        };
        match param {
            Some(p) => format!("{} {p} of {}", self.word, self.of),
            None => format!("an argument of {}", self.of),
        }
    }
}

/// Anything stored that no rule names otherwise.
const A_VALUE: &str = "a value";

/// Where no `let` can stand before a template (a top-level `var` or
/// `let`, a field default): the remedy says so (rulings ▸ Forty-seventh
/// round 6).
fn local_kind(k: NodeKind) -> bool {
    use NodeKind as N;
    matches!(
        k,
        N::Block
            | N::LetStmt
            | N::VarStmt
            | N::Assign
            | N::CallStmt
            | N::IfStmt
            | N::IfLet
            | N::GuardStmt
            | N::MatchStmt
            | N::WhileStmt
            | N::LoopStmt
            | N::RepeatStmt
            | N::ForStmt
            | N::ReturnStmt
            | N::SpawnStmt
            | N::EmitStmt
            | N::TextStmt
            | N::AwaitStmt
            | N::WaitStmt
            | N::RaceStmt
            | N::ParStmt
            | N::SuspendStmt
            | N::CutStmt
            | N::AllowStmt
            | N::TestStmt
    )
}

struct Pass<'p, 'a> {
    program: &'p CheckedProgram<'a>,
    file: usize,
    out: Vec<Diagnostic>,
}

impl<'a> Pass<'_, 'a> {
    /// Each template under `root`, which stands `at`, judged where it is
    /// stored; `local`: inside a body's statement. One walk, by an explicit
    /// stack, so the deepest accepted expression costs no native stack.
    fn walk(&mut self, item: &Item<'a>, root: Node<'a>, at: At, local: bool) {
        let mut todo = vec![(root, at, local)];
        while let Some((n, at, local)) = todo.pop() {
            if n.kind() == NodeKind::Literal {
                match &at {
                    At::Stored(place) => self.stored(item, place, Literal(n), local),
                    At::Value => self.stored(item, A_VALUE, Literal(n), local),
                    _ => {}
                }
            }
            let local = (local || local_kind(n.kind())) && n.kind() != NodeKind::Field;
            let start = todo.len();
            for (c, cat) in self.children(item, n, &at) {
                todo.push((c, cat, local));
            }
            // Source order, for the reports' order.
            todo[start..].reverse();
        }
    }

    /// `n`'s children, each with where it stands.
    fn children(&self, item: &Item<'a>, n: Node<'a>, at: &At) -> Vec<(Node<'a>, At)> {
        use NodeKind as N;
        let value = |c: Node<'a>| Expr::cast(c).is_some();
        let stored = |s: Option<&str>| s.map_or(At::Value, |s| At::Stored(s.to_owned()));
        let mut out = Vec::new();
        let (mut exprs, mut args) = (0, 0);
        for c in n.children() {
            let is_value = value(c);
            let cat = match n.kind() {
                N::ParenExpr | N::Arg | N::Cell => at.clone(),
                N::IfExpr if is_value && exprs > 0 => at.clone(),
                N::ListExpr | N::MenuSrc => match at {
                    At::ShownItems => At::Shown,
                    At::Stored(_) => at.clone(),
                    _ => At::Value,
                },
                N::Args => match (at, Arg::cast(c)) {
                    (At::Args(callee), Some(a)) => {
                        args += 1;
                        At::Stored(callee.place(args - 1, &a))
                    }
                    _ => At::Value,
                },
                N::LetStmt if is_value => stored(LetStmt(n).pattern().map(|p| p.0.text().trim())),
                N::VarStmt if is_value => stored(VarStmt(n).name().map(|w| w.text)),
                N::Assign
                    if is_value
                        && AssignStmt(n).value().map(|v| v.syntax().range()) == Some(c.range()) =>
                {
                    stored(AssignStmt(n).place().map(|p| p.0.text().trim()))
                }
                N::Field if is_value => stored(FieldDecl(n).name().map(|w| w.text)),
                // A record's field is a parameter of its constructor.
                N::Param if is_value && item.kind == ItemKind::Record => {
                    stored(Param(n).name().map(|w| w.text))
                }
                // A callable's default is stored in its parameter when a
                // call leaves it out.
                N::Param if is_value => stored(default_of(item, Param(n)).as_deref()),
                N::ReturnStmt if is_value => stored(result_of(item).as_deref()),
                N::TextStmt if is_value && exprs == 0 => At::Shown,
                N::WaitExpr => self.wait_child(n, c, is_value, exprs),
                _ if c.kind() == N::Args => self.callee(n).map_or(At::Value, At::Args),
                _ => At::Value,
            };
            exprs += usize::from(is_value);
            out.push((c, cat));
        }
        out
    }

    /// A child `c` of wait form `n`: `say`'s operand and `dialog`'s prompt
    /// are shown, and a `menu`'s list and a `dialog`'s choices show each
    /// item; an awaited task's arguments are stored in its parameters.
    fn wait_child(&self, n: Node<'a>, c: Node<'a>, is_value: bool, exprs: usize) -> At {
        match n.words().next().map(|w| w.text) {
            Some("say") if is_value && exprs == 0 => At::Shown,
            Some("dialog") if is_value && exprs == 0 => At::Shown,
            Some("dialog") if is_value => At::ShownItems,
            Some("menu") if c.kind() == NodeKind::MenuSrc => At::ShownItems,
            _ if c.kind() == NodeKind::Args => self.callee(n).map_or(At::Value, At::Args),
            _ => At::Value,
        }
    }

    /// What the arguments of call or spawn `n` are stored in.
    fn callee(&self, n: Node<'a>) -> Option<Callee> {
        let syms = &self.program.symbols;
        if matches!(n.kind(), NodeKind::SpawnStmt | NodeKind::SpawnExpr) {
            let kind = n.words().nth(1)?.text;
            let fields = crate::builtins::with_actor_fields(syms.kinds.get(kind)?.fields.clone());
            return Some(Callee {
                word: "field",
                of: kind.to_owned(),
                params: fields.iter().map(|f| f.name.to_owned()).collect(),
            });
        }
        let at = match n.kind() {
            NodeKind::CallExpr => n.children().next()?,
            NodeKind::CallStmt | NodeKind::WaitExpr => n.child(NodeKind::Place)?,
            _ => return None,
        };
        let name = at.text().trim();
        let res = self.program.resolutions.get(&NodeKey::of(self.file, at));
        let bare = match at.kind() {
            NodeKind::Place => Place(at).segments().is_empty(),
            k => k == NodeKind::NameRef,
        };
        let callable = |word: &str| {
            let sig = syms.callables.get(name)?;
            Some(Callee {
                word: "parameter",
                of: format!("{word} {name}"),
                params: sig.params.iter().map(|p| p.name.to_owned()).collect(),
            })
        };
        match res {
            Some(Resolution::Item(Def::Task)) => callable("task"),
            Some(Resolution::Item(Def::Proc)) => callable("proc"),
            Some(Resolution::Item(Def::Fn)) => callable("fn"),
            Some(Resolution::Item(Def::Record)) => Some(Callee {
                word: "field",
                of: name.to_owned(),
                params: syms
                    .records
                    .get(name)?
                    .iter()
                    .map(|f| f.name.to_owned())
                    .collect(),
            }),
            Some(Resolution::Builtin) | None if bare => {
                let (params, _) = crate::builtins::signature(name)?;
                Some(Callee {
                    word: "parameter",
                    of: name.to_owned(),
                    params: params.iter().map(|p| p.name.to_owned()).collect(),
                })
            }
            _ => None,
        }
    }

    /// Judges each hole of `l`, when it is a template stored in `place`.
    fn stored(&mut self, item: &Item<'a>, place: &str, l: Literal<'a>, local: bool) {
        let holes: Vec<Hole<'a>> = l.holes().collect();
        for h in holes {
            let Some(e) = h.expr() else { continue };
            if verdict(self.program, self.file, e) != Verdict::NoAddress {
                continue;
            }
            let (start, end) = e.syntax().range();
            let text = e.syntax().text().trim();
            let d = Diagnostic::from_catalog(
                Code::TemplateHoleNotAddressable,
                self.program.files[self.file].span(start, end),
                &[("place", place), ("expr", text)],
            )
            .expect("08's template, filled with its holes")
            .with_item(label(item, start));
            let d = if local {
                d
            } else {
                d.with_remedy(fixed_remedy(e))
            };
            self.out.push(d);
        }
    }
}

/// `the default of parameter t of proc p`: where a callable's parameter
/// default is stored.
fn default_of(item: &Item<'_>, p: Param<'_>) -> Option<String> {
    let of = result_of(item)?;
    let callable = of.strip_prefix("the result of ")?;
    Some(format!(
        "the default of parameter {} of {callable}",
        p.name()?.text
    ))
}

/// `the result of fn label`: what a template returned is stored in.
fn result_of(item: &Item<'_>) -> Option<String> {
    let word = match item.kind {
        ItemKind::Fn => "fn",
        ItemKind::Proc => "proc",
        ItemKind::Task => "task",
        _ => return None,
    };
    let name = item.name().map_or("", |n| n.text);
    Some(format!("the result of {word} {name}"))
}

/// D-TEMPLATE-HOLE-NOT-ADDRESSABLE at each hole without an address of a
/// stored template.
pub(crate) fn check(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (file, parse) in program.files.iter().enumerate() {
        let mut pass = Pass {
            program,
            file,
            out: Vec::new(),
        };
        for item in parse.file().items() {
            match item.kind {
                ItemKind::Var | ItemKind::Const => {
                    if let Some(b) = item.binding()
                        && let (Some(name), Some(init)) = (b.name(), b.init())
                    {
                        pass.walk(
                            &item,
                            init.syntax(),
                            At::Stored(name.text.to_owned()),
                            false,
                        );
                    }
                }
                // A table's cells are stored, each in its column, worded as
                // the cell's type is (rulings ▸ Eighty-eighth round 8,
                // question 522).
                ItemKind::Table => {
                    let table = item.name().map_or("", |n| n.text);
                    let columns = item.table_columns();
                    for row in item.table_rows() {
                        for (cell, column) in row.cells().zip(&columns) {
                            let place = format!("column {} of {table}", column.text);
                            pass.walk(&item, cell.0, At::Stored(place), false);
                        }
                    }
                }
                _ => {
                    let root = Node::new(item.syntax(), item.source_text());
                    pass.walk(&item, root, At::Value, false);
                }
            }
        }
        out.extend(pass.out);
    }
    out
}
