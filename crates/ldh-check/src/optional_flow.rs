//! D-OPTIONAL-UNCHECKED (03 ▸ Optional references): a field read or
//! written through a `Kind?` (or `Protocol?`) that is not narrowed. Flow
//! typing as TypeScript's (question 223 option (a), rulings ▸ Forty-eighth
//! round 7 and 23, Forty-seventh round 14).
//!
//! Judged (optional_judge.rs): an access through a local or parameter of an
//! optional reference type, a `var` included, and through a field or a
//! top-level `var` of one (`target.vx`, `self.target.vx`); a write counts
//! as a read; `b.alive` is a test, not an access; `kill b` is one (rulings
//! ▸ Seventy-third round 6), and so is `kill bs[0]`, which never narrows.
//!
//! What narrows a local (optional_conds.rs says what a condition rules
//! out): a test narrows every path it dominates: an `if`'s block by its
//! condition, the rest of the block after an `if` whose other paths leave
//! (`return`, `break`, `continue`, `goto`), an `else` by what the
//! condition rules out when false (a trail's own `kill self` leaves too,
//! question 281); a `while`'s body by its condition and
//! what follows it by the condition's falsehood; what follows `wait until
//! c` by `c`; a handler's body by its `when`; the right operand of `&&` by
//! the left's truth and of `||` by its falsehood, wherever the expression
//! stands; an `if` expression's branches likewise. A test narrows only
//! what runs after it: in `b.vx > 0 && b != none` the read is judged. An
//! assignment or an initializer re-types the name: a value known to exist
//! (a reference, or a narrowed name) narrows it from there, any other
//! value, `none` included, ends its narrowing, and so does `&b`. `if let s
//! = b`, `let s = b else { }` and a match arm's binder after a `none =>`
//! arm bind the reference (and narrow `b` where they hold); a binder with
//! no `none =>` arm before it may be none, and is judged.
//!
//! A wait ends the narrowing of a local whose kind some `kill` can kill
//! (optional_waits.rs, question 282): after any node the effects pass says
//! can wait (wait_nodes.rs), such a name must be tested again. A loop's
//! body is walked once, so its top drops every narrowing a later statement
//! of the body can end (optional_loops.rs), as the next iteration would.
//! D-REF-ACROSS-WAIT judges what a wait does to a reference that is not
//! optional (a binder of `if let`, a `Ball`), this rule what it does to an
//! optional one, so one mistake draws one of the two.
//!
//! A field or a top-level `var` is narrowed only within one statement (a
//! test and an access in one condition chain): anything may write it
//! between statements, so its remedy binds it to a local first.
//!
//! What a local is belongs to its declaration, not its name (review rv21
//! F3, F4): the one a name means is found as literal_scan.rs finds it
//! ([`Visible`]), and a binder (of a `for`, a match arm, `let s = v` in a
//! condition) is declared there too, within its scope, so two binders of
//! one name are two locals (review rv26 F10); a parameter, which no
//! other local of its body shares a name with, is keyed by its text.
//!
//! One walk over each item's tree, in source order.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use ldh_diag::Diagnostic;
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{BinExpr, BinOp, Expr, FieldExpr, IfExpr, Item, Node, Pattern, Place};

use crate::literal_scan::{Visible, declared};
use crate::patterns::binders;

#[path = "optional_clauses.rs"]
mod clauses;
#[path = "optional_finally.rs"]
mod finally;
#[path = "optional_never.rs"]
pub(crate) mod never;
#[path = "optional_stmts.rs"]
mod stmts;
#[path = "optional_waits.rs"]
mod waits;
use crate::optional_conds::rules_out;
use crate::optional_judge::{Access, Through, Why, diagnostic, field_key, of_field_expr, of_place};
use crate::optional_loops::{LoopFacts, loop_facts};
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;
use crate::ty::Ty;

/// The local a name means: the `let` or `var` declaring it, by the offset
/// of its declaring name, or, for a name no such local holds (a parameter,
/// a binder), the name itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Decl<'a> {
    At(usize, &'a str),
    Name(&'a str),
}

impl<'a> Decl<'a> {
    fn name(self) -> &'a str {
        match self {
            Decl::At(_, n) | Decl::Name(n) => n,
        }
    }
}

/// What a narrowing is of: a local, or a field path (within one statement).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Key<'a> {
    Local(Decl<'a>),
    Field(&'a str),
}

/// The flow state on one path: the locals narrowed there, and each whose
/// narrowing a wait ended, with that wait's text and line.
#[derive(Clone, Default)]
struct Flow<'a> {
    narrowed: HashSet<Key<'a>>,
    ended: HashMap<Key<'a>, (String, usize)>,
}

/// None where no path reaches (after a `return`).
type State<'a> = Option<Flow<'a>>;

/// The state where two paths meet: what both narrowed.
fn join<'a>(a: State<'a>, b: State<'a>) -> State<'a> {
    match (a, b) {
        (None, x) | (x, None) => x,
        (Some(mut a), Some(b)) => {
            a.narrowed.retain(|k| b.narrowed.contains(k));
            a.ended.retain(|k, _| b.ended.contains_key(k));
            Some(a)
        }
    }
}

/// What an expression's operands see narrowed within its statement: each
/// key with the count of waits before it was made, so a wait between the
/// test and the access ends it.
type Narrowed<'a> = [(Key<'a>, u32)];

struct Walk<'p, 'a> {
    program: &'p CheckedProgram<'a>,
    file: usize,
    item: Item<'a>,
    state: State<'a>,
    /// How many waits the walk has passed.
    waits: u32,
    /// Why a local may be none, where a spawn bound it.
    reasons: HashMap<Decl<'a>, String>,
    /// The locals visible at this point of the walk.
    visible: Visible<'a>,
    loops: HashMap<usize, LoopFacts<'a>>,
    /// The locals whose narrowing a wait does not end (optional_waits.rs),
    /// found as the walk meets their values.
    lasting: RefCell<HashSet<Key<'a>>>,
    /// The states at each `break` of each loop the walk is in.
    breaks: Vec<Vec<State<'a>>>,
    /// The `finally`s whose statements' branches the walk is in, innermost
    /// last (optional_finally.rs).
    finals: Vec<finally::Final<'a>>,
    /// Each name whose narrowing an assignment, `&` or a loop's top ended,
    /// in walk order: what a `finally` touched (optional_finally.rs).
    touched: Vec<&'a str>,
    out: Vec<Diagnostic>,
    depth: usize,
    /// Whether the walk skipped a subtree past [`MAX_NODE_DEPTH`], so a
    /// path it did not follow may leave.
    truncated: bool,
}

/// How deep the walk follows the tree. Past the checker's own guard
/// (expr.rs ▸ MAX_EXPR_DEPTH, 256 expressions, each two or more nodes deep)
/// nothing is typed, so nothing there can be judged, and the walk's frames
/// stay within the test thread's stack (tests/it/depth.rs).
const MAX_NODE_DEPTH: usize = 640;

/// Whether `n` is `a && b` or `a || b`.
#[inline(never)]
fn short_circuit(n: Node<'_>) -> bool {
    matches!(BinExpr(n).op(), Some(BinOp::And | BinOp::Or))
}

impl<'a> Walk<'_, 'a> {
    fn node(&mut self, n: Node<'a>, narrowed: &Narrowed<'a>) {
        if self.depth >= MAX_NODE_DEPTH {
            self.truncated = true;
            return;
        }
        self.depth += 1;
        self.enter(n);
        self.visit(n, narrowed);
        self.leave(n);
        self.depth -= 1;
    }

    /// Opens the scope `n` opens, as literal_scan.rs ▸ scan does: a block
    /// or a match arm, or a handler, which sees none of its owner's locals.
    #[inline(never)]
    fn enter(&mut self, n: Node<'a>) {
        match n.kind() {
            NodeKind::Block | NodeKind::Arm => self.visible.open(false),
            NodeKind::Handler => self.visible.open(true),
            _ => {}
        }
    }

    /// Closes the scope `n` opened, or declares the local `n` declares;
    /// past a node that can wait, ends every narrowing (a wait statement
    /// does so itself: wait_stmt).
    #[inline(never)]
    fn leave(&mut self, n: Node<'a>) {
        match n.kind() {
            NodeKind::Block | NodeKind::Arm | NodeKind::Handler => self.visible.close(),
            NodeKind::WaitStmt => {}
            _ => {
                if n.kind() == NodeKind::LetStmt {
                    self.bind_pattern(ldh_syntax::ast::LetStmt(n).pattern());
                } else if let Some(name) = declared(n) {
                    self.visible.declare(name.text, name.token.start);
                }
                if self
                    .program
                    .effects
                    .wait_nodes
                    .contains(&NodeKey::of(self.file, n))
                {
                    self.waited(n);
                } else if self
                    .program
                    .effects
                    .stop_nodes
                    .contains(&NodeKey::of(self.file, n))
                {
                    // A call or `emit` that may stop the trail: the
                    // statement around may be left here (review rv29 F8).
                    self.way_out(n);
                }
            }
        }
    }

    #[inline(never)]
    fn visit(&mut self, n: Node<'a>, narrowed: &Narrowed<'a>) {
        use NodeKind as N;
        match n.kind() {
            // A statement's narrowing of a field ends with it.
            N::Block => self.children(n, &[]),
            N::IfStmt => self.if_stmt(n, narrowed),
            N::GuardStmt => self.guard_stmt(n, narrowed),
            N::IfExpr => self.if_expr(IfExpr(n), narrowed),
            N::BinExpr if short_circuit(n) => self.operands(BinExpr(n), narrowed),
            N::BinExpr => {
                self.none_test(n, narrowed);
                self.children(n, narrowed);
            }
            N::WhileStmt | N::LoopStmt | N::RepeatStmt | N::ForStmt => self.looped(n, narrowed),
            N::WaitStmt => self.wait_stmt(n, narrowed),
            N::MatchStmt => self.match_stmt(n, narrowed),
            N::IfLet => self.if_let(n, narrowed),
            N::LetStmt => self.let_stmt(n, narrowed),
            N::VarStmt => self.var_stmt(n, narrowed),
            N::Assign => self.assign(n, narrowed),
            N::Arg => {
                self.children(n, narrowed);
                self.lent(n);
            }
            N::ReturnStmt | N::BreakStmt | N::ContinueStmt | N::GotoStmt => {
                self.leaves(n, narrowed);
            }
            N::KillStmt => self.kill_stmt(n, narrowed),
            N::Handler => self.handler(n),
            N::RaceStmt | N::ParStmt => self.branches(n, narrowed),
            N::SpawnStmt => self.spawn_stmt(n, narrowed),
            N::FieldExpr => {
                self.field_expr(n, narrowed);
                self.children(n, narrowed);
            }
            N::OptFieldExpr => {
                self.opt_link(n, narrowed);
                self.children(n, narrowed);
            }
            N::CoalesceExpr => {
                self.default_unused(n, narrowed);
                self.children(n, narrowed);
            }
            N::Place => {
                self.place(n, narrowed);
                self.children(n, narrowed);
            }
            _ => self.children(n, narrowed),
        }
    }

    fn children(&mut self, n: Node<'a>, narrowed: &Narrowed<'a>) {
        for c in n.children() {
            self.node(c, narrowed);
        }
    }

    // ---- keys and the state ------------------------------------------------

    /// Declares the names pattern `p` binds in the current scope, each as
    /// its own local: two binders of one name never share a key, so what
    /// one was narrowed to cannot reach the other (review rv26 F10).
    fn bind_pattern(&mut self, p: Option<Pattern<'a>>) {
        for name in p.map(binders).unwrap_or_default() {
            self.visible.declare(name.text, name.token.start);
        }
    }

    /// The local `name` means here.
    fn decl(&self, name: &'a str) -> Decl<'a> {
        self.visible
            .resolve(name)
            .map_or(Decl::Name(name), |at| Decl::At(at, name))
    }

    /// What a test's subject is narrowed as: a local or parameter, or a
    /// field path.
    fn key_of(&self, e: Expr<'a>) -> Option<Key<'a>> {
        match e {
            Expr::Name(n) => {
                let text = n.name()?.text;
                match self.program.resolutions.get(&NodeKey::of(self.file, n.0)) {
                    Some(Resolution::Local | Resolution::Param) => {
                        let key = Key::Local(self.decl(text));
                        self.note_lasting(key, n.0);
                        Some(key)
                    }
                    Some(
                        Resolution::OwnerField
                        | Resolution::ActorField
                        | Resolution::Item(Def::Var),
                    ) => Some(Key::Field(text)),
                    _ => None,
                }
            }
            Expr::Field(f) => Some(Key::Field(field_key(f.0.text().trim()))),
            _ => None,
        }
    }

    /// The keys `cond` proves are not none when it is `when`. This is the
    /// seam a condition chain's clause or a `guard` narrows by.
    fn tested(&self, cond: Expr<'a>, when: bool) -> Vec<Key<'a>> {
        let mut subjects = Vec::new();
        rules_out(cond, when, &mut subjects);
        subjects
            .into_iter()
            .filter_map(|s| self.key_of(s))
            .collect()
    }

    /// `narrowed` and `keys`, made now.
    fn with(&self, narrowed: &Narrowed<'a>, keys: &[Key<'a>]) -> Vec<(Key<'a>, u32)> {
        let mut v = narrowed.to_vec();
        v.extend(keys.iter().map(|k| (*k, self.waits)));
        v
    }

    /// Narrows the locals among `keys` for the rest of the path; a field's
    /// narrowing does not outlive its statement.
    fn narrow(&mut self, keys: &[Key<'a>]) {
        if let Some(f) = &mut self.state {
            for k in keys.iter().filter(|k| matches!(k, Key::Local(_))) {
                f.narrowed.insert(*k);
                f.ended.remove(k);
            }
        }
    }

    /// Ends the narrowing of `key`: it may be none from here.
    fn kill(&mut self, key: Key<'a>) {
        if let Key::Local(d) = key {
            self.touched.push(d.name());
        }
        if let Some(f) = &mut self.state {
            f.narrowed.remove(&key);
            f.ended.remove(&key);
        }
    }

    fn is_narrowed(&self, key: Key<'a>, narrowed: &Narrowed<'a>) -> bool {
        match &self.state {
            None => true,
            Some(f) => f.narrowed.contains(&key) || narrowed.contains(&(key, self.waits)),
        }
    }

    /// Whether `v` is known to exist here: a reference, or a narrowed name.
    fn exists(&self, v: Option<Expr<'a>>) -> bool {
        let Some(v) = v else { return false };
        if let Expr::Paren(p) = v {
            return self.exists(p.inner());
        }
        let ty = self
            .program
            .expr_types
            .get(&NodeKey::of(self.file, v.syntax()));
        matches!(ty, Some(Ty::Kind(_) | Ty::Protocol(_)))
            || self.key_of(v).is_some_and(|k| self.is_narrowed(k, &[]))
    }

    /// A wait at `n`: every narrowing ends but those of a kind nothing
    /// kills (optional_waits.rs).
    fn waited(&mut self, n: Node<'a>) {
        self.waits += 1;
        let Some(f) = &mut self.state else { return };
        let start = n.range().0;
        let line = self.program.files[self.file].span(start, start).line as usize;
        let text = n.text();
        let cut = text.find(['{', '\n']).unwrap_or(text.len());
        let text = match n.kind() {
            NodeKind::WaitExpr => format!("await {}", text[..cut].trim()),
            _ => text[..cut].trim().to_owned(),
        };
        let lasting = self.lasting.borrow();
        let ended: Vec<Key<'a>> = f
            .narrowed
            .iter()
            .filter(|k| !lasting.contains(k))
            .copied()
            .collect();
        for k in ended {
            f.narrowed.remove(&k);
            f.ended.insert(k, (text.clone(), line));
        }
        drop(lasting);
        // The statement around may be aborted here, its `finally` run.
        self.way_out(n);
    }

    // ---- accesses ----------------------------------------------------------

    #[inline(never)]
    fn field_expr(&mut self, n: Node<'a>, narrowed: &Narrowed<'a>) {
        if let Some(a) = of_field_expr(self.program, self.file, FieldExpr(n)) {
            self.judge(a, narrowed);
        }
    }

    #[inline(never)]
    fn place(&mut self, n: Node<'a>, narrowed: &Narrowed<'a>) {
        if let Some(a) = of_place(self.program, self.file, Place(n)) {
            self.judge(a, narrowed);
        }
        self.place_link(Place(n), narrowed);
    }

    /// D-OPTIONAL-UNCHECKED at access `a`, unless it is narrowed here.
    fn judge(&mut self, a: Access<'a>, narrowed: &Narrowed<'a>) {
        let key = match a.through {
            Through::Local(n) => Key::Local(self.decl(n)),
            Through::Field(t) => Key::Field(field_key(t)),
            // A pool's subscript never narrows (design ▸ P4).
            Through::Subscript(_) => {
                let why = Why::Unnarrowed { spawned: None };
                let d = diagnostic(self.program, self.file, &self.item, &a, why);
                self.out.push(d);
                return;
            }
        };
        if self.is_narrowed(key, narrowed) {
            return;
        }
        let ended = self.state.as_ref().and_then(|f| f.ended.get(&key)).cloned();
        // A local first seen here after a wait: its own type says whether
        // the wait ended its narrowing.
        if ended.is_some() && matches!(key, Key::Local(_)) && self.outlives_waits(&a.ty) {
            return;
        }
        let why = match (ended, key) {
            (Some((w, line)), _) => Why::Waited(w, line),
            (None, Key::Local(d)) => Why::Unnarrowed {
                spawned: self.reasons.get(&d).cloned(),
            },
            (None, Key::Field(_)) => Why::Unnarrowed { spawned: None },
        };
        let d = diagnostic(self.program, self.file, &self.item, &a, why);
        self.out.push(d);
    }
}

/// D-OPTIONAL-UNCHECKED at each unchecked access through an optional
/// reference.
pub(crate) fn check(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            let root = Node::new(item.syntax(), item.source_text());
            let mut walk = Walk {
                program,
                file,
                item,
                state: Some(Flow::default()),
                waits: 0,
                reasons: HashMap::new(),
                visible: Visible::default(),
                loops: loop_facts(program, file, root),
                lasting: RefCell::default(),
                breaks: Vec::new(),
                finals: Vec::new(),
                touched: Vec::new(),
                out: Vec::new(),
                depth: 0,
                truncated: false,
            };
            walk.visible.open(false);
            walk.node(root, &[]);
            never::settle_fixes(&mut walk.out);
            out.extend(walk.out);
        }
    }
    out
}
