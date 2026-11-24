//! D-SINGLE-KIND-UNGUARDED (03 ▸ Single kinds; rulings ▸ Forty-seventh
//! round 9): a single kind (one no pool holds) named by its name, `K.hp`
//! read or written or `K` used, outside its own actor is refused unless
//! the body could only reach it live: an earlier `spawn K` in the same
//! item, or a test of `K.alive` that holds there (an `if`'s or `while`'s
//! condition or a conjunct of it over its block, an `&&`'s left side over
//! its right, an `if` value's condition over its then value, a `guard`'s
//! or an early exit's `!K.alive` over the rest of its block, a `when`
//! trigger or a handler's guard over its body). A test and a top-level
//! declaration are exempt. A use the elaborator refuses (a kind as a
//! `for`'s source, a member it lacks) is that error's alone (08 ▸ Style
//! guide 3; the diagnostics audit ▸ Found on the way). A CST post-pass on
//! the elaborator's resolutions, moved from the walk (members.rs ▸
//! single_kind; question 428 (c)), with its wording, span and item; a
//! kind's name is one only where it resolves to the kind.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{
    Block, Clause, Expr, Handler, IfBranch, Item, ItemKind, Node, Place, PlaceSeg, Stmt, StmtKind,
    UnOp,
};

use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;

/// How deep the pass descends: past the parser's nesting limit a recovered
/// tree can be thousands of nodes deep, and the checker refuses what is
/// nested past its own limit (D-NESTING-TOO-DEEP).
const MAX_DEPTH: usize = 2 * crate::expr::MAX_EXPR_DEPTH;

/// Every D-SINGLE-KIND-UNGUARDED of `program`.
pub(crate) fn check(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            if program.symbols.refused(&item) {
                continue;
            }
            let name = item.name().map_or("", |n| n.text);
            let own = match item.kind {
                ItemKind::Actor => Some(name),
                ItemKind::Scene | ItemKind::Fn | ItemKind::Proc | ItemKind::Task => None,
                _ => continue,
            };
            let mut pass = Pass {
                program,
                parse,
                file,
                own,
                item,
                labels: crate::tile_handles::Labels::of(&item),
                guarded: Vec::new(),
                spawned: Vec::new(),
                depth: 0,
                out: &mut out,
            };
            pass.body();
        }
    }
    out
}

struct Pass<'a, 'p> {
    program: &'p CheckedProgram<'a>,
    parse: &'a ldh_syntax::Parse,
    file: usize,
    /// The actor kind whose own body this is.
    own: Option<&'a str>,
    item: Item<'a>,
    /// The item's labels, found once (review rv86a F3).
    labels: crate::tile_handles::Labels,
    /// Single kinds whose `alive` a test that holds here tested.
    guarded: Vec<&'a str>,
    /// Kinds a `spawn` earlier in this item spawned.
    spawned: Vec<&'a str>,
    depth: usize,
    out: &'p mut Vec<Diagnostic>,
}

impl<'a> Pass<'a, '_> {
    /// An item's body in the walk's order: its fields' defaults, its
    /// handlers, then its script (or a callable's parameters and body).
    fn body(&mut self) {
        let item = self.item;
        let node = Node::new(item.syntax(), item.source_text());
        for c in node.children() {
            if c.kind() != NodeKind::Handler && Stmt::cast(c).is_none() {
                self.visit(c);
            }
        }
        for h in item.handlers() {
            self.handler(h);
        }
        for s in item.script() {
            self.stmt(s);
        }
    }

    fn handler(&mut self, h: Handler<'a>) {
        let guards = self.guarded.len();
        if let Some(t) = h.trigger() {
            for c in t.0.children() {
                if t.condition()
                    .is_some_and(|e| std::ptr::eq(e.syntax().node, c.node))
                {
                    continue;
                }
                self.visit(c);
            }
            if let Some(c) = t.condition() {
                self.visit(c.syntax());
                if t.words().first().is_some_and(|w| w.text == "when") {
                    self.collect_guards(c);
                }
            }
        }
        if let Some(g) = h.guard() {
            self.visit(g.syntax());
            self.collect_guards(g);
        }
        if let Some(b) = h.body() {
            self.block(b);
        }
        self.guarded.truncate(guards);
    }

    fn block(&mut self, b: Block<'a>) {
        let guards = self.guarded.len();
        for s in b.stmts() {
            self.stmt(s);
            self.early_exit_guard(s);
        }
        self.guarded.truncate(guards);
    }

    fn stmt(&mut self, s: Stmt<'a>) {
        match s {
            Stmt::If(i) => {
                for IfBranch { clauses, block } in i.if_branches() {
                    let guards = self.guarded.len();
                    for c in clauses {
                        self.clause(c);
                        if let Clause::Test(e) = c {
                            self.collect_guards(e);
                        }
                    }
                    self.block(block);
                    self.guarded.truncate(guards);
                }
            }
            Stmt::Guard(g) => {
                let clauses = g.clauses();
                for c in &clauses {
                    self.clause(*c);
                }
                if let Some(b) = g.else_block() {
                    self.block(b);
                }
                for c in clauses {
                    if let Clause::Test(e) = c {
                        self.collect_guards(e);
                    }
                }
            }
            Stmt::Other(StmtKind::While, n) => {
                let guards = self.guarded.len();
                let cond = n.children().find_map(Expr::cast);
                if let Some(c) = cond {
                    self.visit(c.syntax());
                    self.collect_guards(c);
                }
                for c in n.children() {
                    if !cond.is_some_and(|e| std::ptr::eq(e.syntax().node, c.node)) {
                        self.visit(c);
                    }
                }
                self.guarded.truncate(guards);
            }
            s => self.visit(s.syntax()),
        }
    }

    fn clause(&mut self, c: Clause<'a>) {
        match c {
            Clause::Test(e) => self.visit(e.syntax()),
            Clause::Bind(l) => self.visit(l.0),
            Clause::Unwrap(u) => self.visit(u.0),
        }
    }

    /// `if !K.alive { return }`: after an `if` with no `else` whose one
    /// test is `!K.alive` and whose block leaves, `K` is live for the rest
    /// of the block.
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
        if u.op() == Some(UnOp::Not)
            && leaves
            && let Some(operand) = u.operand()
        {
            self.collect_guards(operand);
        }
    }

    /// Every node under `n`, `n` included, with the forms that guard or
    /// spawn read as they are.
    fn visit(&mut self, n: Node<'a>) {
        if self.depth >= MAX_DEPTH {
            return;
        }
        self.depth += 1;
        self.visit_inner(n);
        self.depth -= 1;
    }

    fn visit_inner(&mut self, n: Node<'a>) {
        if let Some(b) = Block::cast(n) {
            return self.block(b);
        }
        if let Some(s) = Stmt::cast(n)
            && matches!(
                s,
                Stmt::If(_) | Stmt::Guard(_) | Stmt::Other(StmtKind::While, _)
            )
        {
            return self.stmt(s);
        }
        if n.kind() == NodeKind::Handler {
            return self.handler(Handler(n));
        }
        if let Some(e) = Expr::cast(n) {
            match e {
                Expr::Binary(b) if b.op() == Some(ldh_syntax::ast::BinOp::And) => {
                    return self.conjunction(e);
                }
                // A kind's name called is no use of the kind (`Ball()`,
                // the elaborator's D-TYPE-MISMATCH), as the walk read it.
                Expr::Call(c) => {
                    let callee = c.callee().map(|f| f.syntax().node);
                    for child in n.children() {
                        let named = matches!(Expr::cast(child), Some(Expr::Name(_)));
                        if !(named && callee.is_some_and(|f| std::ptr::eq(f, child.node))) {
                            self.visit(child);
                        }
                    }
                    return;
                }
                Expr::If(i) => {
                    let guards = self.guarded.len();
                    if let Some(c) = i.cond() {
                        self.visit(c.syntax());
                        self.collect_guards(c);
                    }
                    if let Some(v) = i.then_value() {
                        self.visit(v.syntax());
                    }
                    self.guarded.truncate(guards);
                    if let Some(v) = i.else_value() {
                        self.visit(v.syntax());
                    }
                    return;
                }
                Expr::Name(name) => {
                    if let Some(k) = self.kind_at(name.0) {
                        self.single_kind(k, name.0, &format!("{k} used"));
                    }
                    return;
                }
                Expr::Field(_) => {
                    self.field_chain(n);
                    return self.chain_parts(n);
                }
                // The kind lives once spawned: its arguments are read
                // before (review rv86a F1).
                Expr::Spawn(s) => return self.spawn(n, s.kind_name()),
                _ => {}
            }
        }
        match Stmt::cast(n) {
            Some(Stmt::Spawn(s)) => return self.spawn(n, s.kind_name()),
            // A single kind is no set: as a `for`'s source it is the
            // elaborator's D-TYPE-MISMATCH alone.
            Some(Stmt::For(f)) => {
                let source = f
                    .iterable()
                    .filter(|e| matches!(e, Expr::Name(name) if self.kind_at(name.0).is_some()))
                    .map(|e| e.syntax().node);
                for c in n.children() {
                    if !source.is_some_and(|s| std::ptr::eq(s, c.node)) {
                        self.visit(c);
                    }
                }
                return;
            }
            Some(Stmt::Assign(a)) => {
                for c in n.children() {
                    match a.place() {
                        Some(p) if std::ptr::eq(p.0.node, c.node) => self.place(c, true),
                        _ => self.visit(c),
                    }
                }
                return;
            }
            _ => {}
        }
        if n.kind() == NodeKind::Place {
            return self.place(n, false);
        }
        for c in n.children() {
            self.visit(c);
        }
    }

    /// What a field chain `n` holds past its fields: its base, unless that
    /// is a kind's name, which the chain read (field_chain), and any other
    /// part a link holds.
    /// In a loop, not by recursion: a chain may be as long as the parser
    /// allows.
    fn chain_parts(&mut self, n: Node<'a>) {
        let mut link = Some(n);
        while let Some(at) = link.take() {
            for c in at.children() {
                match Expr::cast(c) {
                    Some(Expr::Field(_)) => link = Some(c),
                    Some(Expr::Name(base)) if self.kind_at(base.0).is_some() => {}
                    _ => self.visit(c),
                }
            }
        }
    }

    /// `a && b && c`, left-nested: each operand guarded by the ones before
    /// it, the chain walked once (review rv26 F8).
    fn conjunction(&mut self, e: Expr<'a>) {
        let mut spine = Vec::new();
        let mut at = e;
        while let Expr::Binary(b) = at
            && b.op() == Some(ldh_syntax::ast::BinOp::And)
        {
            spine.push(b);
            match b.lhs() {
                Some(l) => at = l,
                None => break,
            }
        }
        let guards = self.guarded.len();
        if let Some(innermost) = spine.last().and_then(|b| b.lhs()) {
            self.visit(innermost.syntax());
            self.collect_guards(innermost);
        }
        for b in spine.iter().rev() {
            if let Some(r) = b.rhs() {
                self.visit(r.syntax());
                self.collect_guards(r);
            }
        }
        self.guarded.truncate(guards);
    }

    /// `K.f…` read, the outermost field of a chain `n`: reported at `K`,
    /// naming the chain, unless its first member is `alive`.
    fn field_chain(&mut self, n: Node<'a>) {
        let mut at = Expr::cast(n);
        let mut first = None;
        while let Some(Expr::Field(f)) = at {
            first = f.name();
            at = f.base();
        }
        let Some(Expr::Name(base)) = at else { return };
        let Some(k) = self.kind_at(base.0) else {
            return;
        };
        if first.is_some_and(|m| m.text == "alive") {
            return;
        }
        // A member the kind lacks (`Ball.first`) is the elaborator's
        // D-UNKNOWN-NAME alone, as in a place; one it declares, of a type
        // refused for itself (`hp: Nope`), is still read unguarded (review
        // rv210's suspected finding).
        if first.is_some_and(|m| !self.program.symbols.kinds[k].has_member(m.text)) {
            return;
        }
        let access = format!("{} read", n.text().trim());
        self.single_kind(k, base.0, &access);
    }

    /// Place `n`, an assignment's target where `written`: `K.f…` is
    /// reported over the place; then what the place holds.
    fn place(&mut self, n: Node<'a>, written: bool) {
        let first = Place(n).segments().first().copied();
        if let Some(PlaceSeg::Field(f)) = first
            && f.text != "alive"
            && let Some(k) = self.kind_at(n)
            && self.program.symbols.kinds[k].has_member(f.text)
        {
            let verb = if written { "written" } else { "read" };
            let access = format!("{} {verb}", n.text().trim());
            self.single_kind(k, n, &access);
        }
        for c in n.children() {
            self.visit(c);
        }
    }

    /// Spawn `n` of `kind`: its arguments and `else` read before the kind
    /// lives (review rv86a F1). Out of line, off `visit`'s frame, which
    /// every nesting level holds.
    #[inline(never)]
    fn spawn(&mut self, n: Node<'a>, kind: Option<ldh_syntax::ast::Name<'a>>) {
        for c in n.children() {
            self.visit(c);
        }
        self.spawned(kind);
    }

    fn spawned(&mut self, kind: Option<ldh_syntax::ast::Name<'a>>) {
        if let Some(k) = kind
            && self.program.symbols.def(k.text) == Some(Def::Kind)
        {
            self.spawned.push(k.text);
        }
    }

    /// The kind node `n` (a name, or a place's base) resolves to, where it
    /// is a single kind.
    fn kind_at(&self, n: Node<'a>) -> Option<&'a str> {
        let key = NodeKey::of(self.file, n);
        if self.program.resolutions.get(&key) != Some(&Resolution::Item(Def::Kind)) {
            return None;
        }
        let name = n.words().next()?.text;
        let sig = self.program.symbols.kinds.get(name)?;
        (!sig.pooled()).then_some(name)
    }

    /// Records the single kinds whose `alive` `e`, or a conjunct of it,
    /// tests.
    fn collect_guards(&mut self, e: Expr<'a>) {
        match e {
            Expr::Field(f) if f.name().is_some_and(|n| n.text == "alive") => {
                if let Some(Expr::Name(n)) = f.base()
                    && let Some(name) = n.name()
                {
                    self.guarded.push(name.text);
                }
            }
            Expr::Binary(b) if b.op() == Some(ldh_syntax::ast::BinOp::And) => {
                if let Some(l) = b.lhs() {
                    self.collect_guards(l);
                }
                if let Some(r) = b.rhs() {
                    self.collect_guards(r);
                }
            }
            Expr::Paren(p) => {
                if let Some(i) = p.inner() {
                    self.collect_guards(i);
                }
            }
            _ => {}
        }
    }

    /// D-SINGLE-KIND-UNGUARDED at `at` for kind `kind`, `access` naming
    /// the use, unless this body may name it.
    fn single_kind(&mut self, kind: &'a str, at: Node<'a>, access: &str) {
        let exempt =
            self.own == Some(kind) || self.guarded.contains(&kind) || self.spawned.contains(&kind);
        if exempt {
            return;
        }
        let (start, end) = at.range();
        let label = self.labels.at(start);
        let owner = label.split(',').next().unwrap_or("").to_owned();
        let d = Diagnostic::from_catalog(
            Code::SingleKindUnguarded,
            self.parse.span(start, end),
            &[("access", access), ("owner", &owner), ("kind", kind)],
        )
        .expect("08's template for D-SINGLE-KIND-UNGUARDED");
        let d = crate::insertion::wrapped(d, self.parse, start, &format!("{kind}.alive"));
        self.out.push(d.with_item(label));
    }
}
