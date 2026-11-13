//! The walk over every body: scopes, statements and the item-level rules.
//! Expressions are in expr.rs, writes in write.rs, patterns in patterns.rs
//! and call exclusivity in exclusivity.rs.

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::Parse;
use ldh_syntax::ast::{Block, Clause, Expr, Handler, IfBranch, Node, Stmt, StmtKind, TypeRef};

use crate::builtins;
use crate::program::{NodeKey, Resolution};
use crate::symbols::{Def, Symbols, TypeError};
use crate::ty::Ty;

/// What the walk produces.
#[derive(Default)]
pub(crate) struct Output {
    pub diags: Vec<Diagnostic>,
    pub expr_types: HashMap<NodeKey, Ty>,
    pub resolutions: HashMap<NodeKey, Resolution>,
    /// Calls refused for overlapping arguments (exclusivity.rs).
    pub exclusive_calls: HashSet<NodeKey>,
    /// Each named optional reference passed or stored where a plain
    /// reference is expected (optional_escapes.rs ▸ optional_reference_escapes),
    /// for the flow walk, which knows where it is unwrapped (rulings ▸
    /// Seventy-eighth round 2).
    pub optional_passed: HashSet<NodeKey>,
    /// D-VOICES-UNDECLARED at the first call that plays a voice, reported
    /// only if no scene declares `voices` (voices.rs).
    pub first_voice_call: Option<Diagnostic>,
    /// Each actor and name already told L-SHADOWS-FRAME (shadows_frame.rs).
    pub shadowed_frames: HashSet<(String, String)>,
    /// What each event's `emit`s passed so far (events.rs).
    pub emits: HashMap<String, crate::events::EmitSig>,
    /// Each event's binder types, read from every `emit` before the walk.
    pub event_types: HashMap<String, Vec<Ty>>,
    /// Per event, the most values any of its `emit`s passes (events.rs ▸
    /// extra_binders).
    pub event_widths: HashMap<String, usize>,
    /// Set before the walk only (event_types.rs): each `emit` checked is
    /// recorded here, not held to the others.
    pub raw_emits: Option<Vec<crate::events::RawEmit>>,
}

/// The body being checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Owner<'a> {
    Top,
    Actor(&'a str),
    Scene(&'a str),
    Callable(&'a str, Def),
    Test(Option<&'a str>),
}

/// How a local was bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LocalKind {
    Let,
    Var,
    Param {
        inout: bool,
    },
    /// A binder of `on Event(…)`, read-only as a `let` is, typed by its
    /// event's `emit`s and untyped where they pass only literals (04 ▸
    /// Events; literal_shift.rs refuses shifting one by a variable count).
    Binder,
}

#[derive(Debug, Clone)]
pub(crate) struct Local {
    pub ty: Ty,
    pub kind: LocalKind,
    /// A literal-only local's type by 03 ▸ Inference and its values' range
    /// (literal_locals.rs), which a typed assignment may still promote; `ty`
    /// is the same, or Unknown until the walk reaches such an assignment.
    pub literal: Option<Box<crate::literal_locals::Promotable>>,
}

pub(crate) struct Checker<'a, 's> {
    pub syms: &'s Symbols<'a>,
    pub parse: &'a Parse,
    pub file: usize,
    pub out: &'s mut Output,
    /// For each callable, which parameters its body writes (exclusivity.rs).
    pub param_writes: &'s HashMap<&'a str, Vec<bool>>,
    /// Each top-level `let`'s folded value (const_values.rs).
    pub consts: &'s crate::const_values::ConstValues<'a>,
    pub owner: Owner<'a>,
    pub label: String,
    pub scopes: Vec<Vec<(&'a str, Local)>>,
    /// Each scope's names, to the index of the latest binding in `scopes`:
    /// a lookup or a twice-bound test that scanned the scope made a body of
    /// n locals cost n squared (tests/review_probes3.rs).
    scope_names: Vec<std::collections::HashMap<&'a str, usize>>,
    /// How deep the expression being typed is (expr.rs).
    pub depth: usize,
    /// The expected type handed to the next `rand` call (implicit.rs).
    pub rand_want: Option<Ty>,
    /// The shift whose value goes straight into a number place, and that
    /// place's type, which its literal's remedy names (literal_shift.rs).
    pub shift_place: Option<(NodeKey, crate::literal_shift::ShiftPlace)>,
    /// Single kinds whose `alive` an enclosing condition tests.
    pub guarded: Vec<&'a str>,
    /// Kinds a `spawn` earlier in this owner spawned.
    pub spawned: Vec<&'a str>,
    /// Typing a top-level `let`'s initializer, which is evaluated at
    /// compile time, so an array rule in it is not a fill (array_rule.rs).
    pub top_let: bool,
    /// The one variant whose missing payload is reported otherwise, so
    /// `bare_variant_value` says nothing of that node (variant_args.rs): a
    /// side of a union's refused `==` (D-UNION-EQUALITY), a variant of
    /// another type than the context's (D-TYPE-MISMATCH), a cell of a
    /// refused column. A node, not a flag: an expression nested inside the
    /// marked one is checked as anywhere else (review rv13 H2).
    pub quiet_payload: Option<NodeKey>,
    /// The item's literal writes by the local written, read before its
    /// walk, which type its literal-only locals (literal_scan.rs); None
    /// where no scan ran, which leaves them untyped. Boxed, off frames.
    pub literal_writes: Option<Box<crate::literal_scan::LiteralWrites<'a>>>,
    /// The element type of each `any`/`all` predicate being typed, the
    /// innermost last: what `it` names there (03 ▸ Protocols; args.rs).
    pub it_elems: Vec<Ty>,
    /// The words of the item a remedy's binder was last made fresh in
    /// (optional_remedy.rs ▸ ItemWords).
    pub taken: crate::optional_remedy::ItemWords<'a>,
    /// Each name a `let` clause unwrapped in a scope open here, by that
    /// scope's depth, with the clause's form (`if let`, `guard let`): a
    /// `let`, which may be read and written through but not reassigned
    /// (rulings ▸ Seventy-eighth round 1; write.rs).
    pub unwrapped: Vec<(usize, &'a str, &'static str)>,
}

impl<'a, 's> Checker<'a, 's> {
    pub fn new(
        syms: &'s Symbols<'a>,
        parse: &'a Parse,
        file: usize,
        out: &'s mut Output,
        param_writes: &'s HashMap<&'a str, Vec<bool>>,
        consts: &'s crate::const_values::ConstValues<'a>,
    ) -> Self {
        Checker {
            syms,
            parse,
            file,
            out,
            param_writes,
            consts,
            owner: Owner::Top,
            label: String::new(),
            scopes: Vec::new(),
            scope_names: Vec::new(),
            depth: 0,
            rand_want: None,
            shift_place: None,
            guarded: Vec::new(),
            spawned: Vec::new(),
            top_let: false,
            quiet_payload: None,
            literal_writes: None,
            it_elems: Vec::new(),
            taken: Default::default(),
            unwrapped: Vec::new(),
        }
    }

    /// Reports `code` over `start..end`, filling 08's templates with `args`.
    pub fn report(&mut self, code: Code, start: usize, end: usize, args: &[(&str, &str)]) {
        let d = self.diagnostic(code, start, end, args);
        self.out.diags.push(d);
    }

    pub fn diagnostic(
        &self,
        code: Code,
        start: usize,
        end: usize,
        args: &[(&str, &str)],
    ) -> Diagnostic {
        let d = Diagnostic::from_catalog(code, self.parse.span(start, end), args)
            .expect("08's template, filled with its holes");
        if self.label.is_empty() {
            d
        } else {
            d.with_item(self.label.clone())
        }
    }

    /// As [`Self::diagnostic`] at `node`, with the row's second wording.
    pub fn also_diagnostic(&self, code: Code, node: Node<'_>, args: &[(&str, &str)]) -> Diagnostic {
        let (start, end) = node.range();
        let d = Diagnostic::from_catalog_also(code, self.parse.span(start, end), args)
            .expect("08's second wording, filled with its holes");
        if self.label.is_empty() {
            d
        } else {
            d.with_item(self.label.clone())
        }
    }

    pub fn report_at(&mut self, code: Code, node: Node<'_>, args: &[(&str, &str)]) {
        let (start, end) = node.range();
        self.report(code, start, end, args);
    }

    pub fn key(&self, node: Node<'_>) -> NodeKey {
        NodeKey::of(self.file, node)
    }

    // ---- scopes -----------------------------------------------------------

    /// One empty scope, an item's outermost.
    pub fn reset_scopes(&mut self) {
        self.scopes.clear();
        self.scope_names.clear();
        self.unwrapped.clear();
        self.push();
    }

    pub fn push(&mut self) {
        self.scopes.push(Vec::new());
        self.scope_names.push(Default::default());
    }

    pub fn pop(&mut self) {
        self.scopes.pop();
        self.scope_names.pop();
        let depth = self.scopes.len();
        self.unwrapped.retain(|(d, ..)| *d <= depth);
    }

    pub fn local(&self, name: &str) -> Option<&Local> {
        self.scopes
            .iter()
            .zip(&self.scope_names)
            .rev()
            .find_map(|(scope, names)| names.get(name).map(|&i| &scope[i].1))
    }

    /// How many scopes are open down to the one that binds the local
    /// `name` means here.
    pub fn local_depth(&self, name: &str) -> Option<usize> {
        let i = self
            .scope_names
            .iter()
            .rposition(|names| names.contains_key(name))?;
        Some(i + 1)
    }

    /// The local `name` means here, to change, found as [`Self::local`]
    /// finds it.
    pub fn local_mut(&mut self, name: &str) -> Option<&mut Local> {
        self.scopes
            .iter_mut()
            .zip(&self.scope_names)
            .rev()
            .find_map(|(scope, names)| names.get(name).map(|&i| &mut scope[i].1))
    }

    /// Binds a local, refusing a name that shadows a field of the enclosing
    /// owner or a built-in, one this scope already binds (D-MEMBER-TWICE;
    /// a callable's parameters are its own check, items.rs), or one an
    /// enclosing scope binds (D-SHADOWS-LOCAL, rulings ▸ Forty-first round
    /// 2), unless the name is a field's, whose D-SHADOWS-FIELD says it
    /// alone. Each scope is asked through its name index, never scanned.
    pub fn bind(&mut self, name: ldh_syntax::ast::Name<'a>, decl: &str, local: Local) {
        let (start, end) = (name.token.start, name.token.end());
        if name.text != "_" && !matches!(local.kind, LocalKind::Param { .. }) {
            let twice = self
                .scope_names
                .last()
                .is_some_and(|names| names.contains_key(name.text));
            if twice {
                let owner = format!("one scope of {}", self.label);
                self.report(
                    Code::MemberTwice,
                    start,
                    end,
                    &[("member", name.text), ("owner", &owner)],
                );
            } else if let Some(outer) = self.local(name.text)
                && self.owner_field(name.text).is_none()
            {
                let outer = match outer.kind {
                    LocalKind::Param { .. } => "parameter",
                    _ => "outer local",
                };
                self.report(
                    Code::ShadowsLocal,
                    start,
                    end,
                    &[("name", name.text), ("outer", outer)],
                );
            }
        }
        if name.text != "_" {
            if self.owner_field(name.text).is_some() {
                self.report(Code::ShadowsField, start, end, &[("name", name.text)]);
            } else if self.guards(name.text) {
                self.report(
                    Code::ShadowsBuiltin,
                    start,
                    end,
                    &[("decl", decl), ("name", name.text)],
                );
            }
        }
        if let (Some(scope), Some(names)) = (self.scopes.last_mut(), self.scope_names.last_mut()) {
            names.insert(name.text, scope.len());
            scope.push((name.text, local));
        }
    }

    /// Gives the latest local named `name` in the innermost scope its
    /// literal type (literal_locals.rs), found through the scope's index.
    pub fn set_literal(&mut self, name: &str, p: crate::literal_locals::Promotable) {
        if let (Some(scope), Some(names)) = (self.scopes.last_mut(), self.scope_names.last())
            && let Some(&i) = names.get(name)
        {
            scope[i].1.literal = Some(Box::new(p));
        }
    }

    /// Gives the local `name` means here, in whichever scope, `p`'s type as
    /// its type, and `p` (literal_locals.rs ▸ promote_by_assignment), found
    /// through each scope's index.
    pub fn set_local_ty(&mut self, name: &str, p: crate::literal_locals::Promotable) {
        let scopes = self.scopes.iter_mut().zip(&self.scope_names).rev();
        for (scope, names) in scopes {
            if let Some(&i) = names.get(name) {
                scope[i].1.ty = p.ty.clone();
                scope[i].1.literal = Some(Box::new(p));
                return;
            }
        }
    }

    /// Whether a declaration named `name` here would hide a built-in: a
    /// global one anywhere, an actor's own only inside an actor.
    pub fn guards(&self, name: &str) -> bool {
        builtins::GLOBAL_GUARDED.contains(&name)
            || (matches!(self.owner, Owner::Actor(_)) && builtins::OWNER_GUARDED.contains(&name))
    }

    /// A field of the enclosing actor or scene named bare.
    pub fn owner_field(&self, name: &str) -> Option<Ty> {
        let fields = match self.owner {
            Owner::Actor(k) => &self.syms.kinds.get(k)?.fields,
            Owner::Scene(s) | Owner::Test(Some(s)) => self.syms.scenes.get(s)?,
            _ => return None,
        };
        fields.iter().find(|f| f.name == name).map(|f| f.ty.clone())
    }

    /// Resolves a written type, reporting why it does not.
    pub fn resolve_type(&mut self, t: TypeRef<'a>) -> Ty {
        if self.ambiguous_type(t) {
            return Ty::Unknown;
        }
        match self.syms.resolve_type(t) {
            // `foes.Index`, which symbols.rs leaves Unknown (typed_index.rs).
            Ok(Ty::Unknown) => self.syms.typed_index(t).unwrap_or(Ty::Unknown),
            Ok(ty) => ty,
            Err(TypeError::Unknown { name, start, end }) => {
                self.undeclared_type_head(t, name, start, end);
                Ty::Unknown
            }
            Err(TypeError::OptionalValue { text, start, end }) => {
                self.report(Code::OptionalValue, start, end, &[("ty", text)]);
                Ty::Unknown
            }
        }
    }

    /// Whether written type `t` names a type two modules bring (`Cell` from
    /// std.grid and std.topdown): D-AMBIGUOUS-NAME at it, a use of the name
    /// (03 Revision 38; review rv52 F5), as a value's is (imports.rs).
    #[inline(never)]
    fn ambiguous_type(&mut self, t: TypeRef<'a>) -> bool {
        let ldh_syntax::ast::TypeShape::Named { path, .. } = t.shape() else {
            return false;
        };
        let [head] = path.as_slice() else {
            return false;
        };
        let two = self.syms.def(head.text) == Some(crate::symbols::Def::Imported)
            && self
                .syms
                .imports
                .get(head.text)
                .is_some_and(|m| m.len() > 1);
        if two {
            let _ = self.imported(*head);
        }
        two
    }

    // ---- statements -------------------------------------------------------

    pub fn block(&mut self, b: Block<'a>) {
        self.push();
        let guards = self.guarded.len();
        for s in b.stmts() {
            self.stmt(s);
            self.early_exit_guard(s);
        }
        self.guarded.truncate(guards);
        self.pop();
    }

    /// `if !K.alive { return }`: after an `if` with no `else` whose
    /// condition is `!K.alive` and whose block leaves, `K` is live for the
    /// rest of the block.
    fn early_exit_guard(&mut self, s: Stmt<'a>) {
        let Stmt::If(i) = s else { return };
        let branches = i.if_branches();
        let [IfBranch { clauses, block }] = branches.as_slice() else {
            return;
        };
        let [Clause::Test(Expr::Unary(u))] = clauses.as_slice() else {
            return;
        };
        let leaves = block.stmts().last().is_some_and(|last| {
            matches!(
                last.kind(),
                StmtKind::Return | StmtKind::Goto | StmtKind::Break | StmtKind::Continue
            )
        });
        if u.op() == Some(ldh_syntax::ast::UnOp::Not)
            && leaves
            && let Some(operand) = u.operand()
        {
            self.collect_guards(operand);
        }
    }

    pub fn stmt(&mut self, s: Stmt<'a>) {
        match s {
            Stmt::Let(l) => {
                let declared = l.ty().map(|t| self.resolve_type(t));
                let value = l.value();
                let binder = l.pattern().and_then(crate::implicit::single_binder);
                let v = self.initializer("let", binder, declared.as_ref(), value);
                let narrowed = match (&v, l.else_block()) {
                    (Ty::Optional(inner), Some(_)) => (**inner).clone(),
                    _ => v.clone(),
                };
                if let (Some(t), Some(e)) = (&declared, value) {
                    let name = l.pattern().map_or("", |p| p.0.text());
                    self.check_value(t, &v, e, "local", name, l.0);
                }
                if let Some(b) = l.else_block() {
                    if let Some(Expr::Spawn(s)) = value {
                        self.recycling_else(s.0, b);
                    }
                    self.block(b);
                } else {
                    self.let_refutable(l);
                }
                if let Some(p) = l.pattern() {
                    self.bind_let(p, binder, declared, narrowed, value);
                }
            }
            Stmt::Var(v) => {
                let declared = v.ty().map(|t| self.resolve_type(t));
                let value = v.value();
                let vt = self.initializer("var", v.name(), declared.as_ref(), value);
                if let (Some(t), Some(e)) = (&declared, value) {
                    self.check_value(t, &vt, e, "local", v.name().map_or("", |n| n.text), v.0);
                }
                if let Some(name) = v.name() {
                    self.bind_var(name, declared, vt, value);
                }
            }
            Stmt::Assign(a) => self.assign(a),
            Stmt::Call(c) => {
                if let Some(callee) = c.callee() {
                    self.call(c.0, Some(callee), None, c.args().collect());
                }
                self.pushed_variant(c);
            }
            Stmt::If(i) => self.if_stmt(i),
            Stmt::Guard(g) => self.guard_stmt(g),
            Stmt::IfLet(i) => self.if_let_stmt(i),
            Stmt::Match(m) => self.match_stmt(m),
            Stmt::For(f) => self.for_stmt(f),
            Stmt::Spawn(sp) => {
                self.spawn(sp.0, sp.kind_name(), sp.args().collect());
                if let Some(b) = sp.else_block() {
                    self.recycling_else(sp.0, b);
                    self.block(b);
                }
            }
            Stmt::Other(kind, n) => self.other(kind, n),
        }
    }

    /// A statement this part reads only through its parts.
    fn other(&mut self, kind: StmtKind, n: Node<'a>) {
        if kind == StmtKind::Await {
            self.await_form(n);
            return;
        }
        if kind == StmtKind::Emit {
            self.emit(n);
            return;
        }
        if kind == StmtKind::Wait {
            self.wait_stmt(n);
            return;
        }
        if kind == StmtKind::Return {
            self.return_value(n);
            return;
        }
        if kind == StmtKind::Test && self.test_set(n) {
            return;
        }
        if kind == StmtKind::Kill
            && let Some(target) = n.children().find_map(Expr::cast)
        {
            self.killed_nones(target);
        }
        match kind {
            StmtKind::Anim => self.anim_stmt(n),
            StmtKind::Play | StmtKind::Music => self.sound_name(kind, n),
            _ => {}
        }
        if kind == StmtKind::While {
            // `while K.alive { … }`: the condition, the first expression,
            // guards the rest of the loop.
            let guards = self.guarded.len();
            if let Some(cond) = n.children().find_map(Expr::cast) {
                self.condition(cond);
                self.collect_guards(cond);
                for c in n
                    .children()
                    .filter(|c| !std::ptr::eq(c.node, cond.syntax().node))
                {
                    self.descend_one(c);
                }
            }
            self.guarded.truncate(guards);
            return;
        }
        if kind == StmtKind::Goto
            && let Some(scene) = n.words().nth(1)
            && self.syms.def(scene.text) != Some(Def::Scene)
        {
            self.report_undeclared(scene.text, scene.token.start, scene.token.end());
        }
        self.descend(n);
        if kind == StmtKind::Test {
            self.expect_condition(n);
        }
    }

    /// Checks every expression, block and statement under `n`.
    pub fn descend(&mut self, n: Node<'a>) {
        for c in n.children() {
            self.descend_one(c);
        }
    }

    /// Checks child `c` of a node read through its parts.
    fn descend_one(&mut self, c: Node<'a>) {
        if let Some(e) = Expr::cast(c) {
            self.expr(e);
        } else if let Some(b) = Block::cast(c) {
            self.block(b);
        } else if let Some(s) = Stmt::cast(c) {
            self.stmt(s);
        } else if c.kind() == ldh_syntax::NodeKind::Handler {
            self.handler(Handler(c));
        } else {
            self.descend(c);
        }
    }
}
