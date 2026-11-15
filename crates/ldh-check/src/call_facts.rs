//! The pass over a program's calls (question 428 (c); design part 12 ▸
//! Where the checks no judge owns live): D-EXCLUSIVITY at each call whose
//! arguments overlap (exclusivity.rs holds the rule), the calls it refuses,
//! which the effects pass skips, the first call that plays a voice
//! (voices.rs), and which callables play one (question 107 (b)). A CST
//! pass reading the side tables' resolutions, before the effects pass,
//! moved from the walk.

use std::collections::{HashMap, HashSet};

use ldh_diag::Code;
use ldh_syntax::ast::{Arg, Expr, Item, Node, Place, PlaceSeg};
use ldh_syntax::{NodeKind, Parse};

use crate::arg_binding::param_for;
use crate::exclusivity::{ArgUse, arg_place_text, clashes, expr_path, index_step, program_writes};
use crate::program::{NodeKey, Resolution};
use crate::symbols::Def;

/// What the pass over a program's calls finds.
#[derive(Default)]
pub(crate) struct CallFacts<'a> {
    /// Each D-EXCLUSIVITY.
    pub diags: Vec<ldh_diag::Diagnostic>,
    /// The calls those refuse, which the effect pass skips
    /// (effects/by_value.rs): one call, one report.
    pub refused: std::collections::HashSet<NodeKey>,
    /// D-VOICES-UNDECLARED at the program's first call, in source order,
    /// that plays a voice, reported only if no scene declares `voices`
    /// (voices.rs).
    pub first_voice_call: Option<(usize, ldh_diag::Diagnostic)>,
    /// The program's `fn`s, `proc`s and `task`s that play a voice: by a
    /// call of a voice proc of `std.sound`, of a std callable that plays
    /// one, or of another of these (question 107 (b)). A std module's are
    /// what a program's call of its members is judged by.
    pub plays: HashSet<&'a str>,
    /// Each callable's callees, by name, while the pass runs.
    callees: HashMap<&'a str, HashSet<&'a str>>,
}

/// D-EXCLUSIVITY and the first call that plays a voice, over every call of
/// `program` whose callee resolves to a declared callable: a CST pass on
/// the elaborator's resolutions, before the effect pass, moved from the
/// walk (question 428 (c)).
pub(crate) fn check<'a>(program: &crate::program::CheckedProgram<'a>) -> CallFacts<'a> {
    let syms = &program.symbols;
    let writes = program_writes(syms, program.files);
    let mut out = CallFacts::default();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            if syms.refused(&item) {
                continue;
            }
            let calls = Calls {
                program,
                writes: &writes,
                parse,
                file,
                item,
            };
            let mut stack = vec![Node::new(item.syntax(), item.source_text())];
            while let Some(n) = stack.pop() {
                calls.at(n, &mut out);
                // In source order, so the first voice call is met first
                // and no later one builds a diagnostic (review rv86a F3).
                let from = stack.len();
                stack.extend(n.children());
                stack[from..].reverse();
            }
        }
    }
    out.plays = plays(&out.callees);
    out
}

/// The callables `callees` names that call a voice-playing callable, at
/// any depth, its seeds being the voice calls themselves (`Calls::plays`
/// records them under [`VOICE`]). A walk from the seeds over the reversed
/// call edges, each edge followed once, so a chain of callables costs its
/// length (review rv98 F2: a fixpoint rescanning every caller per pass
/// was quadratic).
fn plays<'a>(callees: &HashMap<&'a str, HashSet<&'a str>>) -> HashSet<&'a str> {
    let mut callers: HashMap<&str, Vec<&'a str>> = HashMap::new();
    for (caller, cs) in callees {
        for c in cs {
            callers.entry(c).or_default().push(caller);
        }
    }
    let mut plays: HashSet<&str> = HashSet::from([VOICE]);
    let mut work = vec![VOICE];
    while let Some(c) = work.pop() {
        for &caller in callers.get(c).into_iter().flatten() {
            if plays.insert(caller) {
                work.push(caller);
            }
        }
    }
    plays.remove(VOICE);
    plays
}

/// The callee a call that plays a voice is recorded as: no declared name,
/// since it holds a space.
const VOICE: &str = "a voice";

/// The calls of one item.
struct Calls<'a, 'p> {
    program: &'p crate::program::CheckedProgram<'a>,
    writes: &'p HashMap<&'a str, Vec<bool>>,
    parse: &'a Parse,
    file: usize,
    item: Item<'a>,
}

impl<'a> Calls<'a, '_> {
    /// D-EXCLUSIVITY at `n` when it is a call (a statement's, an
    /// expression's or an awaited task's) of a declared callable.
    fn at(&self, n: Node<'a>, out: &mut CallFacts<'a>) {
        let (callee, args): (Option<(&'a str, Node<'a>)>, Vec<Arg<'a>>) = match n.kind() {
            NodeKind::CallStmt => {
                let c = ldh_syntax::ast::CallStmt(n);
                (
                    c.callee().and_then(|p| self.place_callee(p)),
                    c.args().collect(),
                )
            }
            NodeKind::CallExpr => {
                let c = ldh_syntax::ast::CallExpr(n);
                (
                    c.callee().and_then(|e| self.expr_callee(e)),
                    c.args().collect(),
                )
            }
            NodeKind::WaitExpr => {
                let callee = n.child(NodeKind::Place).map(Place);
                let args = n
                    .child(NodeKind::Args)
                    .into_iter()
                    .flat_map(|a| a.children().filter_map(Arg::cast))
                    .collect();
                (callee.and_then(|p| self.place_callee(p)), args)
            }
            _ => return,
        };
        let Some((callee, at)) = callee else { return };
        if let Some(d) = self.exclusivity(n, callee, &args) {
            out.diags.push(d);
            out.refused.insert(NodeKey::of(self.file, n));
        }
        let plays = self.plays(callee);
        if let Some(caller) = self.callable_item() {
            let to = if plays { VOICE } else { callee };
            out.callees.entry(caller).or_default().insert(to);
        }
        if plays {
            self.voice_call(callee, at, out);
        }
    }

    /// The name of the item being walked, when it is a callable.
    fn callable_item(&self) -> Option<&'a str> {
        use ldh_syntax::ast::ItemKind;
        if !matches!(
            self.item.kind,
            ItemKind::Fn | ItemKind::Proc | ItemKind::Task
        ) {
            return None;
        }
        self.item.name().map(|n| n.text)
    }

    /// Whether a call of `callee` plays a voice: a
    /// [`crate::voices::VOICE_PROCS`] proc of `std.sound`, or a member of
    /// another std module that plays one (question 107 (b)). The program's
    /// own callables are judged at their own calls.
    fn plays(&self, callee: &str) -> bool {
        let Some((module, member)) = callee.split_once('.') else {
            return false;
        };
        if module == ldh_std::Module::Sound.name() {
            return crate::voices::VOICE_PROCS.contains(&member);
        }
        self.program
            .std_module(module)
            .is_some_and(|m| m.plays.contains(callee))
    }

    /// Keeps D-VOICES-UNDECLARED at callee `at`, a call of `callee` that
    /// plays a voice, when it precedes the call kept so far.
    fn voice_call(&self, callee: &str, at: Node<'a>, out: &mut CallFacts) {
        let (start, end) = at.range();
        let order = (self.file, start);
        if out
            .first_voice_call
            .as_ref()
            .is_some_and(|(file, d)| (*file, d.primary.start) <= order)
        {
            return;
        }
        let d = ldh_diag::Diagnostic::from_catalog(
            Code::VoicesUndeclared,
            self.parse.span(start, end),
            &[("call", callee)],
        )
        .expect("08's template for D-VOICES-UNDECLARED")
        .with_item(crate::tile_handles::label(&self.item, start));
        out.first_voice_call = Some((self.file, d));
    }

    fn resolution(&self, n: Node<'a>) -> Option<&Resolution> {
        self.program.resolutions.get(&NodeKey::of(self.file, n))
    }

    /// The declared callable `n` names when it resolves to one: its own
    /// name, or a std member's qualified name, with `n`.
    fn callable_at(
        &self,
        n: Node<'a>,
        module: Option<&str>,
        name: &'a str,
    ) -> Option<(&'a str, Node<'a>)> {
        self.callable_name(n, module, name).map(|q| (q, n))
    }

    fn callable_name(&self, n: Node<'a>, module: Option<&str>, name: &'a str) -> Option<&'a str> {
        let Some(Resolution::Item(def)) = self.resolution(n) else {
            return None;
        };
        if !def.is_callable() {
            return None;
        }
        let syms = &self.program.symbols;
        match module {
            Some(m) => syms.std_member(m, name).map(|(q, _)| q),
            None if syms.def(name) == Some(Def::Imported) => {
                if syms.ambiguity(name).is_some() {
                    return None;
                }
                let module = syms.imports.get(name)?.first()?.1;
                syms.std_member(module, name).map(|(q, _)| q)
            }
            None => Some(name),
        }
    }

    fn place_callee(&self, p: Place<'a>) -> Option<(&'a str, Node<'a>)> {
        let base = p.base()?;
        match p.segments().as_slice() {
            [] => self.callable_at(p.0, None, base.text),
            [PlaceSeg::Field(f)] => self.callable_at(p.0, Some(base.text), f.text),
            _ => None,
        }
    }

    fn expr_callee(&self, e: Expr<'a>) -> Option<(&'a str, Node<'a>)> {
        match e {
            Expr::Name(n) => self.callable_at(n.0, None, n.name()?.text),
            Expr::Field(f) => {
                let Some(Expr::Name(m)) = f.base() else {
                    return None;
                };
                self.callable_at(f.0, Some(m.name()?.text), f.name()?.text)
            }
            _ => None,
        }
    }

    /// D-EXCLUSIVITY at call `call` of `callee` with `args`: the first
    /// argument the callee writes that overlaps another.
    fn exclusivity(
        &self,
        call: Node<'a>,
        callee: &str,
        args: &[Arg<'a>],
    ) -> Option<ldh_diag::Diagnostic> {
        let syms = &self.program.symbols;
        let sig = syms.callable(callee)?;
        let writes = self.writes.get(callee);
        let uses: Vec<ArgUse<'_>> = args
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let path = self.arg_path(*a);
                match param_for(&sig.params, args, i) {
                    Some((pidx, param)) => ArgUse::new(
                        path,
                        &param.ty,
                        param.marked,
                        writes.is_some_and(|w| w.get(pidx) == Some(&true)),
                    ),
                    None => ArgUse::unbound(path),
                }
            })
            .collect();
        let task = sig.def == Def::Task;
        let (i, j) = (0..uses.len())
            .flat_map(|i| (0..uses.len()).map(move |j| (i, j)))
            .find(|&(i, j)| i != j && clashes(syms, task, &uses[i], &uses[j]))?;
        let text = call.text();
        let (start, end) = call.range();
        let span = self.parse.span(start, end);
        let d = if uses[i].marked && uses[j].marked {
            ldh_diag::Diagnostic::from_catalog(Code::Exclusivity, span, &[("call", text)])
                .expect("08's template for D-EXCLUSIVITY")
        } else {
            // 08's second wording for D-EXCLUSIVITY (Revision 5).
            let (a, b) = (arg_place_text(args[i]), arg_place_text(args[j]));
            ldh_diag::Diagnostic::from_catalog_also(
                Code::Exclusivity,
                span,
                &[
                    ("call", text),
                    ("written", a),
                    ("callee", callee),
                    ("beside", b),
                ],
            )
            .expect("08's second wording for D-EXCLUSIVITY")
        };
        Some(d.with_item(crate::tile_handles::label(&self.item, start)))
    }

    /// The storage an argument names, as a path; `[]` for an index. None
    /// for a value that names no storage. An actor's own field named bare
    /// is `self`'s.
    fn arg_path(&self, arg: Arg<'a>) -> Option<Vec<String>> {
        let (mut path, base) = if let Some(p) = arg.place() {
            let mut out = vec![p.base()?.text.to_owned()];
            for s in p.segments() {
                out.push(match s {
                    PlaceSeg::Field(f) | PlaceSeg::OptField(f) => f.text.to_owned(),
                    PlaceSeg::Index(e) => index_step(Some(e)),
                });
            }
            (out, p.0)
        } else {
            let v = arg.value()?;
            (expr_path(v)?, root_name(v)?)
        };
        let bare_field = matches!(
            self.resolution(base),
            Some(Resolution::OwnerField | Resolution::ActorField)
        );
        if bare_field && self.item.kind == ldh_syntax::ast::ItemKind::Actor {
            path.insert(0, "self".to_owned());
        }
        Some(path)
    }
}

/// The name node a value's path starts at (`h` of `h.pos[2].x`).
fn root_name(e: Expr<'_>) -> Option<Node<'_>> {
    let mut at = e;
    loop {
        at = match at {
            Expr::Name(n) => return Some(n.0),
            Expr::Field(f) => f.base()?,
            Expr::Index(i) => i.base()?,
            Expr::Paren(p) => p.inner()?,
            _ => return None,
        };
    }
}
