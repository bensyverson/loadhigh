//! Where actors and scenes name scene fields, directly or through the
//! `proc`s, `task`s and `fn`s they call (rulings ▸ Forty-eighth round 6,
//! question 222): a callable names the fields its body names and those its
//! callees name, each with the place in the callable that names it.

use std::collections::{HashMap, HashSet};

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Item, ItemKind, Node, Place};

use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;

/// The place in a callable that names a field.
#[derive(Clone, Copy)]
pub(super) struct Via<'a> {
    pub file: usize,
    pub node: Node<'a>,
    /// `proc`, `task` or `fn`.
    pub word: &'static str,
    pub callable: &'a str,
}

/// A scene field named, and, when through a call, where the callee names
/// it.
#[derive(Clone, Copy)]
pub(super) struct Named<'a> {
    pub scene: &'a str,
    pub field: &'a str,
    pub via: Option<Via<'a>>,
}

/// One place an actor or scene names a field: the naming itself, or a
/// call of a callable that names it.
pub(super) struct Use<'a> {
    pub file: usize,
    pub item: Item<'a>,
    pub node: Node<'a>,
    pub named: Named<'a>,
}

/// What a body names and calls, in source order.
enum Step<'a> {
    Names(Node<'a>, &'a str, &'a str),
    Calls(Node<'a>, &'a str),
}

/// A callable's body: its file, its keyword and its steps.
struct Callable<'a> {
    file: usize,
    word: &'static str,
    steps: Vec<Step<'a>>,
}

pub(super) struct Uses<'a> {
    /// Each actor's and scene's body.
    callers: Vec<(usize, Item<'a>, Vec<Step<'a>>)>,
    callables: HashMap<&'a str, Callable<'a>>,
}

impl<'a> Uses<'a> {
    pub fn collect(program: &CheckedProgram<'a>) -> Self {
        let mut uses = Uses {
            callers: Vec::new(),
            callables: HashMap::new(),
        };
        for (file, parse) in program.files.iter().enumerate() {
            for item in parse.file().items() {
                let word = match item.kind {
                    ItemKind::Actor | ItemKind::Scene => {
                        let steps = steps(program, file, &item);
                        uses.callers.push((file, item, steps));
                        continue;
                    }
                    ItemKind::Proc => "proc",
                    ItemKind::Task => "task",
                    ItemKind::Fn => "fn",
                    _ => continue,
                };
                if let Some(name) = item.name().map(|n| n.text) {
                    let steps = steps(program, file, &item);
                    uses.callables.insert(name, Callable { file, word, steps });
                }
            }
        }
        uses
    }

    /// Whether any body names a scene's field: most programs' none does.
    pub fn any(&self) -> bool {
        let names = |s: &[Step<'_>]| s.iter().any(|s| matches!(s, Step::Names(..)));
        self.callers.iter().any(|(_, _, s)| names(s))
            || self.callables.values().any(|c| names(&c.steps))
    }

    /// Every place an actor or scene names a field, in source order within
    /// each body.
    pub fn places(&self) -> Vec<Use<'a>> {
        let names = self.callable_names();
        let mut out = Vec::new();
        for (file, item, steps) in &self.callers {
            for step in steps {
                match *step {
                    Step::Names(node, scene, field) => out.push(Use {
                        file: *file,
                        item: *item,
                        node,
                        named: Named {
                            scene,
                            field,
                            via: None,
                        },
                    }),
                    Step::Calls(node, callee) => {
                        for named in names.get(callee).into_iter().flatten() {
                            out.push(Use {
                                file: *file,
                                item: *item,
                                node,
                                named: *named,
                            });
                        }
                    }
                }
            }
        }
        out
    }

    /// The fields each callable names, its own and its callees', each once
    /// at the first place found. The call graph is acyclic (D-RECURSION),
    /// but a cycle is cut rather than followed; walked with an explicit
    /// stack, so a long chain of calls costs no native stack.
    fn callable_names(&self) -> HashMap<&'a str, Vec<Named<'a>>> {
        let mut done: HashMap<&'a str, Vec<Named<'a>>> = HashMap::new();
        let mut open: HashSet<&'a str> = HashSet::new();
        for &start in self.callables.keys() {
            let mut todo = vec![(start, false)];
            while let Some((name, ready)) = todo.pop() {
                if done.contains_key(name) {
                    continue;
                }
                let Some(c) = self.callables.get(name) else {
                    continue;
                };
                if !ready {
                    if !open.insert(name) {
                        continue;
                    }
                    todo.push((name, true));
                    for step in &c.steps {
                        if let Step::Calls(_, callee) = *step
                            && !done.contains_key(callee)
                            && !open.contains(callee)
                        {
                            todo.push((callee, false));
                        }
                    }
                    continue;
                }
                let mut out: Vec<Named<'a>> = Vec::new();
                let mut push = |n: Named<'a>| {
                    if !out.iter().any(|o| (o.scene, o.field) == (n.scene, n.field)) {
                        out.push(n);
                    }
                };
                for step in &c.steps {
                    match *step {
                        Step::Names(node, scene, field) => push(Named {
                            scene,
                            field,
                            via: Some(Via {
                                file: c.file,
                                node,
                                word: c.word,
                                callable: name,
                            }),
                        }),
                        Step::Calls(_, callee) => {
                            for n in done.get(callee).into_iter().flatten() {
                                push(*n);
                            }
                        }
                    }
                }
                open.remove(name);
                done.insert(name, out);
            }
        }
        done
    }
}

/// What `item`'s body names and calls, in source order.
fn steps<'a>(program: &CheckedProgram<'a>, file: usize, item: &Item<'a>) -> Vec<Step<'a>> {
    let node = Node::new(item.syntax(), item.source_text());
    let mut out = Vec::new();
    for d in node.node.descendants() {
        let n = Node::new(d, node.source);
        if let Some((scene, field)) = super::scene_field(program, file, n) {
            out.push(Step::Names(n, scene, field));
        } else if let Some(callee) = callee(program, file, n) {
            out.push(Step::Calls(n, callee));
        }
    }
    out
}

/// The program's `proc`, `task` or `fn` that call `n` calls, bare or
/// awaited: never a std module's member, which names no scene of the
/// program.
fn callee<'a>(program: &CheckedProgram<'a>, file: usize, n: Node<'a>) -> Option<&'a str> {
    let at = match n.kind() {
        NodeKind::CallExpr => n
            .children()
            .next()
            .filter(|c| c.kind() == NodeKind::NameRef)?,
        NodeKind::CallStmt | NodeKind::WaitExpr => {
            let p = n.child(NodeKind::Place)?;
            Place(p).segments().is_empty().then_some(p)?
        }
        _ => return None,
    };
    match program.resolutions.get(&NodeKey::of(file, at)) {
        Some(Resolution::Item(Def::Proc | Def::Task | Def::Fn)) => {
            at.words().next().map(|w| w.text)
        }
        _ => None,
    }
}
