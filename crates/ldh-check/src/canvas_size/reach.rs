//! What each scene's code names, for D-CANVAS-SIZE (canvas_size.rs): 04
//! Revision 1594's reach, a scene's start and code, the actors it can hold,
//! and every callable and default those reach, solved once for all scenes
//! (review rv262 F1).

use std::collections::{BTreeSet, HashMap, HashSet};

use ldh_ir::ast::{self, AssetId, Callee, DefaultOf, ExprKind, Name, Program, SceneId, StmtKind};
use ldh_ir::reach::{default_of, expr_children, stmt_roots};
use ldh_ir::spawns::Spawns;

/// Code whose canvases are solved once for every scene that reaches it
/// (review rv262 F1: a walk per scene re-read shared code each time).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Shared {
    /// A callable's body.
    Callable(usize),
    /// A default's expression.
    Default(DefaultOf),
    /// The code of a kind of actor: its fields' defaults, handlers and
    /// script.
    Kind(usize),
}

/// What each scene's code names: its start and code, the code of each
/// kind it can hold, and every callable and default they reach. Each
/// piece of shared code is walked once and the canvases it reaches found
/// once, a reverse search per canvas over the code that reaches it, so
/// the cost is the code's size times the canvases, not times the scenes.
pub(super) struct Reach<'p> {
    canvases: &'p HashSet<AssetId>,
    /// Each shared code's place in the vectors below.
    index: HashMap<Shared, usize>,
    /// The shared code each one names directly, and the canvases.
    calls: Vec<Vec<usize>>,
    direct: Vec<BTreeSet<AssetId>>,
    /// Every canvas each one reaches, once solved.
    reached: Vec<BTreeSet<AssetId>>,
    /// Each scene's own canvases and the shared code it names directly.
    scenes: Vec<(BTreeSet<AssetId>, Vec<usize>)>,
    /// The statements and expressions walked, which a test bounds.
    visited: usize,
}

impl<'p> Reach<'p> {
    /// Walks every scene's code and the shared code it reaches, then
    /// solves what each shared code reaches.
    pub(super) fn new(p: &'p Program, spawns: &Spawns<'p>, canvases: &'p HashSet<AssetId>) -> Self {
        let mut r = Reach {
            canvases,
            index: HashMap::new(),
            calls: Vec::new(),
            direct: Vec::new(),
            reached: Vec::new(),
            scenes: Vec::new(),
            visited: 0,
        };
        let mut todo: Vec<(usize, Shared)> = Vec::new();
        for i in 0..p.scenes.len() {
            let mut w = Walk::new(canvases);
            let s = &p.scenes[i];
            w.owner(s.fields.iter(), &s.handlers, &s.script);
            for setting in &s.settings {
                if let ast::SceneSetting::Map(e) = setting {
                    w.exprs.push(e);
                }
            }
            for x in spawns.scene(SceneId(i as u32)) {
                w.found.push(Shared::Kind(x.kind.index()));
            }
            w.run(p);
            r.visited += w.visited;
            let calls = r.intern(w.found, &mut todo);
            r.scenes.push((w.named, calls));
        }
        while let Some((at, shared)) = todo.pop() {
            let mut w = Walk::new(canvases);
            match shared {
                Shared::Callable(i) => w.blocks.push(&p.callables[i].body.block),
                Shared::Default(d) => w.exprs.extend(default_of(p, &d)),
                Shared::Kind(k) => {
                    let d = &p.kinds[k];
                    w.owner(d.fields.iter().map(|f| &f.decl), &d.handlers, &d.script);
                }
            }
            w.run(p);
            r.visited += w.visited;
            r.calls[at] = r.intern(w.found, &mut todo);
            r.direct[at] = w.named;
        }
        r.solve();
        r
    }

    /// The places of `found`, each new one queued to be walked.
    fn intern(&mut self, found: Vec<Shared>, todo: &mut Vec<(usize, Shared)>) -> Vec<usize> {
        let mut out: Vec<usize> = found
            .into_iter()
            .map(|s| {
                let next = self.index.len();
                *self.index.entry(s).or_insert_with(|| {
                    todo.push((next, s));
                    next
                })
            })
            .collect();
        self.calls.resize_with(self.index.len(), Vec::new);
        self.direct.resize_with(self.index.len(), BTreeSet::new);
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Every canvas each shared code reaches: per canvas, a search back
    /// from the code that names it along the calls.
    fn solve(&mut self) {
        let n = self.calls.len();
        let mut callers: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (from, calls) in self.calls.iter().enumerate() {
            for &to in calls {
                callers[to].push(from);
            }
        }
        self.reached = vec![BTreeSet::new(); n];
        for &canvas in self.canvases {
            let mut stack: Vec<usize> = (0..n)
                .filter(|&i| self.direct[i].contains(&canvas))
                .collect();
            for &i in &stack {
                self.reached[i].insert(canvas);
            }
            while let Some(i) = stack.pop() {
                for &c in &callers[i] {
                    if self.reached[c].insert(canvas) {
                        stack.push(c);
                    }
                }
            }
        }
    }

    /// The canvases scene `scene` names.
    pub(super) fn scene(&self, scene: SceneId) -> BTreeSet<AssetId> {
        let (own, calls) = &self.scenes[scene.index()];
        let mut out = own.clone();
        for &c in calls {
            out.extend(self.reached[c].iter().copied());
        }
        out
    }
}

/// One piece of code's walk: the canvases it names and the shared code it
/// reaches, which it does not enter. A worklist, so a deep expression
/// costs heap, not stack.
struct Walk<'p> {
    canvases: &'p HashSet<AssetId>,
    blocks: Vec<&'p ast::Block>,
    exprs: Vec<&'p ast::Expr>,
    named: BTreeSet<AssetId>,
    found: Vec<Shared>,
    visited: usize,
}

impl<'p> Walk<'p> {
    fn new(canvases: &'p HashSet<AssetId>) -> Self {
        Walk {
            canvases,
            blocks: Vec::new(),
            exprs: Vec::new(),
            named: BTreeSet::new(),
            found: Vec::new(),
            visited: 0,
        }
    }

    /// An owner's fields' defaults, its handlers' tests and bodies, and its
    /// script.
    fn owner(
        &mut self,
        fields: impl Iterator<Item = &'p ast::FieldDecl>,
        handlers: &'p [ast::Handler],
        script: &'p ast::Body,
    ) {
        self.exprs.extend(fields.filter_map(|f| f.default.as_ref()));
        for h in handlers {
            self.exprs.extend(h.when.as_ref());
            if let ast::Trigger::When(e) = &h.trigger {
                self.exprs.push(e);
            }
            self.blocks.push(&h.body.block);
        }
        self.blocks.push(&script.block);
    }

    fn run(&mut self, p: &'p Program) {
        loop {
            if let Some(b) = self.blocks.pop() {
                self.block(p, b);
            } else if let Some(e) = self.exprs.pop() {
                self.expr(p, e);
            } else {
                return;
            }
        }
    }

    fn block(&mut self, p: &'p Program, block: &'p ast::Block) {
        let mut found: Vec<&'p ast::Stmt> = Vec::new();
        ldh_ir::reach::visit(block, &mut |s| found.push(s));
        for s in found {
            self.visited += 1;
            match &s.kind {
                StmtKind::Call(c) | StmtKind::Await(ast::Wait::Task(c)) => self.call(p, c),
                _ => {}
            }
            self.exprs.extend(stmt_roots(s));
        }
    }

    fn expr(&mut self, p: &'p Program, e: &'p ast::Expr) {
        self.visited += 1;
        match &e.kind {
            ExprKind::Name(Name::Asset(id)) if self.canvases.contains(id) => {
                self.named.insert(*id);
            }
            ExprKind::Call(c) | ExprKind::ChainCall(c) => self.call(p, c),
            ExprKind::Await(w) => {
                if let ast::Wait::Task(c) = &**w {
                    self.call(p, c);
                }
            }
            ExprKind::Default(d) => self.found.push(Shared::Default(*d)),
            _ => {}
        }
        self.exprs.extend(expr_children(e));
    }

    /// A call: its callee's body, as shared code.
    fn call(&mut self, p: &'p Program, c: &'p ast::Call) {
        if let Callee::Fn(id) | Callee::Proc(id) | Callee::Task(id) = c.callee
            && id.index() < p.callables.len()
        {
            self.found.push(Shared::Callable(id.index()));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use ldh_ir::ast::{AssetId, AssetKind};
    use ldh_ir::spawns::Spawns;

    use super::Reach;

    /// The statements and expressions D-CANVAS-SIZE's reach walks over
    /// `n` scenes, each calling one proc of `n` statements, beside one
    /// canvas.
    fn visited(n: usize) -> usize {
        let mut src = String::from(
            "game G { target: dmg, edition: 1 }\ncanvas pad 16x16\nvar g: u8 = 0\nproc shared() {\n",
        );
        for i in 0..n {
            src.push_str(&format!("  g += {}\n", i % 7));
        }
        src.push_str("}\n");
        for i in 0..n {
            src.push_str(&format!(
                "scene S{i} {{\n  shared()\n  loop {{ yield }}\n}}\n"
            ));
        }
        src.push_str("start S0\n");
        let parses = [ldh_syntax::check("t.ldh", &src)];
        let checked = crate::check(&parses);
        let typed = &checked.typed;
        let ids: HashSet<AssetId> = typed
            .assets
            .iter()
            .enumerate()
            .filter(|(_, a)| a.kind == AssetKind::Canvas)
            .map(|(i, _)| AssetId(i as u32))
            .collect();
        assert_eq!(ids.len(), 1);
        let spawns = Spawns::new(typed);
        Reach::new(typed, &spawns, &ids).visited
    }

    /// Review rv262 F1: shared code is walked once, not once per scene
    /// that reaches it, so doubling the scenes and the shared proc
    /// doubles the walk; a walk per scene quadrupled it.
    #[test]
    fn shared_code_is_walked_once_however_many_scenes_reach_it() {
        let (small, large) = (visited(60), visited(120));
        assert!(large <= small * 5 / 2, "{small} then {large}");
    }
}
