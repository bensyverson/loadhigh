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
    /// Each actor's and scene's body, and each top-level `var`'s and
    /// `let`'s initializer, which runs when no scene is current (rulings ▸
    /// Eighty-eighth round 8, question 523).
    callers: Vec<(usize, Item<'a>, Vec<Step<'a>>)>,
    callables: HashMap<&'a str, Callable<'a>>,
    /// The callables' names in declaration order, each once.
    order: Vec<&'a str>,
}

impl<'a> Uses<'a> {
    pub fn collect(program: &CheckedProgram<'a>) -> Self {
        let mut uses = Uses {
            callers: Vec::new(),
            callables: HashMap::new(),
            order: Vec::new(),
        };
        for (file, parse) in program.files.iter().enumerate() {
            for item in parse.file().items() {
                let word = match item.kind {
                    ItemKind::Actor | ItemKind::Scene | ItemKind::Var | ItemKind::Const => {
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
                    if uses
                        .callables
                        .insert(name, Callable { file, word, steps })
                        .is_none()
                    {
                        uses.order.push(name);
                    }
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
    /// but a cycle beside that error is read whole: every callable in it
    /// names what any of them names, so the result is the same whichever
    /// callable is met first (review rv96 F2). The callables are taken in
    /// declaration order, and the cycles found without native recursion,
    /// so a long chain of calls costs no native stack.
    fn callable_names(&self) -> HashMap<&'a str, Vec<Named<'a>>> {
        let ix: HashMap<&'a str, usize> = self
            .order
            .iter()
            .enumerate()
            .map(|(i, n)| (*n, i))
            .collect();
        let body = |i: usize| &self.callables[self.order[i]];
        let calls: Vec<Vec<usize>> = (0..self.order.len())
            .map(|i| {
                body(i)
                    .steps
                    .iter()
                    .filter_map(|s| match *s {
                        Step::Calls(_, callee) => ix.get(callee).copied(),
                        Step::Names(..) => None,
                    })
                    .collect()
            })
            .collect();
        let mut done: Vec<Option<Vec<Named<'a>>>> = vec![None; self.order.len()];
        let comps = components(&calls);
        // Each callable's component, by its index in `comps`.
        let mut comp_of = vec![0; self.order.len()];
        for (c, comp) in comps.iter().enumerate() {
            comp.iter().for_each(|&i| comp_of[i] = c);
        }
        for comp in &comps {
            let own = |i: usize, out: &mut Found<'a>, whole: &[Named<'a>]| {
                let c = body(i);
                for step in &c.steps {
                    match *step {
                        Step::Names(node, scene, field) => out.push(Named {
                            scene,
                            field,
                            via: Some(Via {
                                file: c.file,
                                node,
                                word: c.word,
                                callable: self.order[i],
                            }),
                        }),
                        Step::Calls(_, callee) => match ix.get(callee) {
                            Some(&j) if comp_of[j] == comp_of[i] => {
                                whole.iter().for_each(|n| out.push(*n));
                            }
                            Some(&j) => {
                                done[j].iter().flatten().for_each(|n| out.push(*n));
                            }
                            None => {}
                        },
                    }
                }
            };
            // What the cycle names as a whole, then each member's own
            // order of it.
            let mut whole = Found::default();
            for &i in comp {
                own(i, &mut whole, &[]);
            }
            let each: Vec<(usize, Vec<Named<'a>>)> = comp
                .iter()
                .map(|&i| {
                    let mut out = Found::default();
                    own(i, &mut out, &whole.list);
                    (i, out.list)
                })
                .collect();
            for (i, out) in each {
                done[i] = Some(out);
            }
        }
        self.order
            .iter()
            .zip(done)
            .map(|(n, d)| (*n, d.unwrap_or_default()))
            .collect()
    }
}

/// The fields a callable names, each (scene, field) once, at the first
/// place found, in the order found. The set makes each addition one hash:
/// a scan of the list made a chain of callables each naming its own field
/// cost the cube of its length (review rv98).
#[derive(Default)]
struct Found<'a> {
    list: Vec<Named<'a>>,
    seen: HashSet<(&'a str, &'a str)>,
}

impl<'a> Found<'a> {
    /// Adds `n` unless a field of its scene and name is already here.
    fn push(&mut self, n: Named<'a>) {
        if self.seen.insert((n.scene, n.field)) {
            self.list.push(n);
        }
    }
}

/// The strongly connected components of the graph whose node `i` has the
/// edges `edges[i]` (Tarjan's algorithm, with an explicit stack), each in
/// ascending order, every component after those it reaches.
fn components(edges: &[Vec<usize>]) -> Vec<Vec<usize>> {
    const NONE: usize = usize::MAX;
    let n = edges.len();
    let (mut index, mut low) = (vec![NONE; n], vec![0; n]);
    let mut on_stack = vec![false; n];
    let (mut stack, mut out) = (Vec::new(), Vec::new());
    let mut next = 0;
    for root in 0..n {
        if index[root] != NONE {
            continue;
        }
        let mut frames = vec![(root, 0)];
        index[root] = next;
        low[root] = next;
        next += 1;
        stack.push(root);
        on_stack[root] = true;
        while let Some(&(v, e)) = frames.last() {
            if let Some(&w) = edges[v].get(e) {
                frames.last_mut().expect("a frame").1 += 1;
                if index[w] == NONE {
                    index[w] = next;
                    low[w] = next;
                    next += 1;
                    stack.push(w);
                    on_stack[w] = true;
                    frames.push((w, 0));
                } else if on_stack[w] {
                    low[v] = low[v].min(index[w]);
                }
                continue;
            }
            frames.pop();
            if let Some(&(u, _)) = frames.last() {
                low[u] = low[u].min(low[v]);
            }
            if low[v] == index[v] {
                let mut comp = Vec::new();
                while let Some(w) = stack.pop() {
                    on_stack[w] = false;
                    comp.push(w);
                    if w == v {
                        break;
                    }
                }
                comp.sort_unstable();
                out.push(comp);
            }
        }
    }
    out
}

/// What `item`'s body names and calls, in source order. A top-level
/// `var`'s or `let`'s template is stored, its holes read where it is shown
/// (03 ▸ Templates; rulings ▸ Forty-third round 9), not at power-on, so
/// its initializer's holes are passed over, as const_let.rs passes them.
fn steps<'a>(program: &CheckedProgram<'a>, file: usize, item: &Item<'a>) -> Vec<Step<'a>> {
    let node = Node::new(item.syntax(), item.source_text());
    let stored = matches!(item.kind, ItemKind::Var | ItemKind::Const);
    // The end of the hole being passed over: the nodes before it are in it.
    let mut hole_end = 0;
    let mut out = Vec::new();
    for d in node.node.descendants() {
        let n = Node::new(d, node.source);
        if stored {
            let (start, end) = n.range();
            if start < hole_end {
                continue;
            }
            if n.kind() == NodeKind::Hole {
                hole_end = end;
                continue;
            }
        }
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
