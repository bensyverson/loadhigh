//! D-OPTIONAL-UNCHECKED (03 ▸ Optional references): a field read or
//! written through a `Kind?` (or `Protocol?`) that is not unwrapped.
//!
//! Judged (optional_judge.rs): an access through a local or parameter of an
//! optional reference type, a `var` included, and through a field or a
//! top-level `var` of one (`target.vx`, `self.target.vx`); a write counts
//! as a read; `b.alive` is a test, not an access; `kill b` is one (rulings
//! ▸ Seventy-third round 6), and so is `kill bs[0]`; so is a named optional
//! passed or stored where a plain reference is expected (`hurt(c)`,
//! Seventy-eighth round 2). A name a `let` clause unwrapped is a `let`
//! there (Seventy-eighth round 1): its assignment is refused (write.rs) and
//! ends nothing here.
//!
//! Only `let b`, a clause of an `if`, an `else if` or a `guard`, unwraps
//! (rulings ▸ Seventy-sixth round 1): it narrows the local `b` where the
//! clause holds, to the end of its block (a guard's, to the end of the
//! block around it). `if let s = v` and `let s = v else { }` bind `s`, a
//! plain reference, and leave `v` as it was. No test narrows: a comparison
//! with `none`, `b.alive`, a `while` or `wait until` condition, a
//! handler's `when`, an `&&` chain, a `match` arm after `none =>`; nor does
//! an assignment of a value known to exist. An assignment, or `&b`, ends a
//! narrowing of a `var` (one `let b` unwrapped is a `let`, above). Where an
//! access follows an early exit on `b == none` in a block around it, the
//! remedy offers `guard let b else { … }` where following it compiles
//! (early_exit.rs ▸ ExitIndex, built once per item; the shape the elaborator
//! reads alike, elab/unchecked.rs).
//!
//! A wait ends the narrowing of a local whose kind some `kill` can kill
//! (optional_waits.rs, question 282): after any node the effects pass says
//! can wait (wait_nodes.rs), such a name must be unwrapped again. A loop's
//! body is walked once, so its top drops every narrowing a later statement
//! of the body can end (optional_loops.rs), as the next iteration would.
//! D-REF-ACROSS-WAIT judges what a wait does to a reference that is not
//! optional (a binder of `if let s = v`, a `Ball`), this rule what it does
//! to an unwrapped optional, so one mistake draws one of the two.
//!
//! A field or a top-level `var` is never narrowed (its `let` is
//! D-UNWRAP-NOT-LOCAL, whose narrowing only keeps its uses from saying so
//! again): anything may write it between statements, so its remedy binds
//! it to a local first.
//!
//! What a local is belongs to its declaration, not its name (review rv21
//! F3, F4): the one a name means is found as literal_scan.rs finds it
//! ([`Visible`]), and a binder (of a `for`, a match arm, `let s = v` in a
//! condition) is declared there too, within its scope, so two binders of
//! one name are two locals (review rv26 F10); a parameter, which no
//! other local of its body shares a name with, is keyed by its text.
//!
//! One walk over each item's tree, in source order.

use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};

use ldh_diag::Diagnostic;
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Expr, FieldExpr, Item, Node, Pattern, Place};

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
use crate::optional_judge::{Access, Through, Why, diagnostic, field_key, of_field_expr, of_place};
use crate::optional_loops::{LoopFacts, loop_facts};
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;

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

/// What a narrowing is of: a local, or a field path (only a refused `let`
/// of one, D-UNWRAP-NOT-LOCAL).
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

struct Walk<'p, 'a> {
    program: &'p CheckedProgram<'a>,
    file: usize,
    item: Item<'a>,
    /// The item's words, which a remedy's binder must not be.
    taken: crate::optional_judge::Taken<'a>,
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
    /// Each local an early exit on `== none` tested in a block the walk is
    /// in, with that exit's block as a remedy shows it (`{ return }`) and
    /// the byte where the exit ends.
    exits: Vec<(Decl<'a>, String, usize)>,
    /// What the early-exit remedy asks of the item's tree, built at its
    /// first use (early_exit.rs ▸ ExitIndex; optional_waits.rs ▸
    /// exit_index).
    exit_index: std::cell::OnceCell<crate::early_exit::ExitIndex<'a>>,
    /// Each local a `guard let` in a block the walk is in unwrapped, which
    /// that block alone sees (as the elaborator scopes it).
    guarded: Vec<Key<'a>>,
    /// Each local the clauses of an `if` branch the walk is in unwrapped,
    /// which that branch's block alone sees. With [`Self::guarded`], the
    /// names that are `let`s (rulings ▸ Seventy-eighth round 1): assigning
    /// one is D-LET-REASSIGNED (write.rs), so it ends no unwrapping here.
    branch_lets: Vec<Key<'a>>,
    /// Where each open block's entries of `exits` and `guarded` start.
    marks: Vec<(usize, usize)>,
    out: Vec<Diagnostic>,
    depth: usize,
    /// Whether the walk skipped a subtree past [`MAX_NODE_DEPTH`] or one the
    /// parser could not read (an Error node: its tokens may be the way out;
    /// review rv210 F6), so a path it did not follow may leave.
    truncated: bool,
    /// Whether a may-stop call or `emit` exempts D-NO-RETURN (question 983 (a)).
    may_leave_unseen: bool,
    /// The folded top-level `let`s, built at a loop's first count, for all items.
    consts: &'p OnceCell<crate::const_values::ConstValues<'a>>,
}

/// How deep the walk follows the tree. Past the checker's own guard
/// (expr.rs ▸ MAX_EXPR_DEPTH, 256 expressions, each two or more nodes deep)
/// nothing is typed, so nothing there can be judged, and the walk's frames
/// stay within the test thread's stack (tests/it/depth.rs).
const MAX_NODE_DEPTH: usize = 640;

impl<'a> Walk<'_, 'a> {
    fn node(&mut self, n: Node<'a>) {
        if self.depth >= MAX_NODE_DEPTH {
            self.truncated = true;
            return;
        }
        self.depth += 1;
        self.enter(n);
        self.visit(n);
        self.leave(n);
        self.depth -= 1;
    }

    /// Opens the scope `n` opens, as literal_scan.rs ▸ scan does: a block
    /// or a match arm, or a handler, which sees none of its owner's locals.
    #[inline(never)]
    fn enter(&mut self, n: Node<'a>) {
        self.truncated |= n.node.nodes().any(|c| c.kind == NodeKind::Error);
        match n.kind() {
            NodeKind::Block => {
                self.visible.open(false);
                self.marks.push((self.exits.len(), self.guarded.len()));
            }
            NodeKind::Arm => self.visible.open(false),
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
            NodeKind::Block => {
                self.visible.close();
                self.close_block();
            }
            NodeKind::Arm | NodeKind::Handler => self.visible.close(),
            NodeKind::WaitStmt => {}
            _ => {
                if n.kind() == NodeKind::LetStmt {
                    self.bind_pattern(ldh_syntax::ast::LetStmt(n).pattern());
                } else if let Some(name) = declared(n) {
                    self.visible.declare(name.text, name.token.start);
                }
                let key = NodeKey::of(self.file, n);
                let stops = self.program.effects.stop_nodes.contains(&key);
                self.may_leave_unseen |= stops;
                if self.program.effects.wait_nodes.contains(&key) {
                    self.waited(n);
                } else if stops {
                    // A call or `emit` that may stop the trail: the
                    // statement around may be left here (review rv29 F8).
                    self.way_out(n);
                }
            }
        }
    }

    #[inline(never)]
    fn visit(&mut self, n: Node<'a>) {
        use NodeKind as N;
        match n.kind() {
            N::IfStmt => self.if_stmt(n),
            N::GuardStmt => self.guard_stmt(n),
            N::BinExpr => {
                self.none_test(n);
                self.children(n);
            }
            N::WhileStmt | N::LoopStmt | N::RepeatStmt | N::ForStmt => self.looped(n),
            N::WaitStmt => self.wait_stmt(n),
            N::MatchStmt => self.match_stmt(n),
            N::IfLet => self.if_let(n),
            N::LetStmt => self.let_stmt(n),
            N::VarStmt => self.var_stmt(n),
            N::Assign => self.assign(n),
            N::Arg => {
                self.children(n);
                self.lent(n);
            }
            N::ReturnStmt | N::BreakStmt | N::ContinueStmt | N::GotoStmt => self.leaves(n),
            N::KillStmt => self.kill_stmt(n),
            N::Handler => self.handler(n),
            N::RaceStmt | N::ParStmt => self.branches(n),
            N::SpawnStmt => self.spawn_stmt(n),
            N::FieldExpr => {
                self.field_expr(n);
                self.children(n);
            }
            // An element is passed only through an unwrapped name (review
            // rv68b F2: `hurt(f.ms[0])`).
            N::NameRef | N::IndexExpr => {
                self.passed(n);
                self.children(n);
            }
            N::OptFieldExpr => {
                self.opt_link(n);
                self.children(n);
            }
            N::CoalesceExpr => {
                self.default_unused(n);
                self.children(n);
            }
            N::Place => {
                self.place(n);
                self.children(n);
            }
            _ => self.children(n),
        }
    }

    fn children(&mut self, n: Node<'a>) {
        for c in n.children() {
            self.node(c);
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

    /// What a subject is keyed as: a local or parameter, or a field path.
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

    /// Narrows `key` for the rest of the path.
    fn narrow(&mut self, key: Key<'a>) {
        if let Some(f) = &mut self.state {
            f.narrowed.insert(key);
            f.ended.remove(&key);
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

    /// Whether `key` is a name a `let` clause unwrapped in a scope open
    /// here: a `let`, whose assignment is refused rather than followed.
    fn is_unwrapped_let(&self, key: Key<'a>) -> bool {
        self.guarded.contains(&key) || self.branch_lets.contains(&key)
    }

    fn is_narrowed(&self, key: Key<'a>) -> bool {
        match &self.state {
            None => true,
            Some(f) => f.narrowed.contains(&key),
        }
    }

    // ---- accesses ----------------------------------------------------------

    #[inline(never)]
    fn field_expr(&mut self, n: Node<'a>) {
        if let Some(a) = of_field_expr(self.program, self.file, FieldExpr(n)) {
            self.judge(a);
        }
        self.passed(n);
    }

    /// A named optional passed or stored where a plain reference is
    /// expected (rulings ▸ Seventy-eighth round 2).
    #[inline(never)]
    fn passed(&mut self, n: Node<'a>) {
        if let Some(a) = crate::optional_judge::of_passed(self.program, self.file, n) {
            self.judge(a);
        }
    }

    #[inline(never)]
    fn place(&mut self, n: Node<'a>) {
        if let Some(a) = of_place(self.program, self.file, Place(n)) {
            self.judge(a);
        }
        if let Some(a) = crate::optional_judge::of_place_through(self.program, self.file, Place(n))
        {
            self.judge(a);
        }
        self.place_link(Place(n));
    }

    /// D-OPTIONAL-UNCHECKED at access `a`, unless it is unwrapped here, or
    /// it is read through a name that is not ([`Access::via`]), whose own
    /// access is the one report.
    fn judge(&mut self, a: Access<'a>) {
        if let Some(Through::Local(v)) = a.via
            && !self.is_narrowed(Key::Local(self.decl(v)))
        {
            return;
        }
        let key = match a.through {
            Through::Local(n) => Key::Local(self.decl(n)),
            Through::Field(t) => Key::Field(field_key(t)),
            // A pool's subscript is never unwrapped in place (design ▸ P4).
            Through::Subscript(_) => {
                let why = Why::Unnarrowed {
                    spawned: None,
                    early: None,
                };
                let d = diagnostic(self.program, self.file, (&self.item, &self.taken), &a, why);
                self.out.push(d);
                return;
            }
        };
        if self.is_narrowed(key) {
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
                early: self.early_exit(d, (&a.ty, a.at)),
            },
            (None, Key::Field(_)) => Why::Unnarrowed {
                spawned: None,
                early: None,
            },
        };
        let d = diagnostic(self.program, self.file, (&self.item, &self.taken), &a, why);
        self.out.push(d);
    }
}

/// D-OPTIONAL-UNCHECKED at each unchecked access through an optional
/// reference.
pub(crate) fn check(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let consts = OnceCell::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            let root = Node::new(item.syntax(), item.source_text());
            let mut walk = Walk {
                program,
                file,
                item,
                taken: crate::optional_judge::Taken::new(item.syntax().text(item.source_text())),
                state: Some(Flow::default()),
                waits: 0,
                reasons: HashMap::new(),
                visible: Visible::default(),
                loops: loop_facts(program, file, root),
                lasting: RefCell::default(),
                breaks: Vec::new(),
                finals: Vec::new(),
                touched: Vec::new(),
                exits: Vec::new(),
                exit_index: std::cell::OnceCell::new(),
                guarded: Vec::new(),
                branch_lets: Vec::new(),
                marks: Vec::new(),
                out: Vec::new(),
                depth: 0,
                truncated: false,
                may_leave_unseen: false,
                consts: &consts,
            };
            walk.visible.open(false);
            walk.node(root);
            if walk.state.is_some() && !walk.truncated && !walk.may_leave_unseen {
                walk.out.extend(crate::no_return::at_end(parse, &item));
            }
            never::settle_fixes(&mut walk.out);
            out.extend(walk.out);
        }
    }
    out
}
