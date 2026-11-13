//! The program as the interpreter walks it: the checked program's owners,
//! fields, handlers, pools and callables, read once into typed tables in
//! declaration order (04 ▸ 3: the walk's order is the declarations').

use std::collections::HashMap;

use ldh_check::{CheckedProgram, Def};
use ldh_ir::Button;
use ldh_ir::ast::RootField;
use ldh_syntax::TokenKind;
use ldh_syntax::ast::{
    Binding, Block, Callable, Expr, FieldDecl, Handler, ItemKind, MemberKind, Node, Stmt,
};
use ldh_tables::{Scalar, Value};

use crate::error::Unsupported;
use crate::value::{Storage, Val};

/// How a field starts.
#[derive(Clone, Copy)]
pub enum Init<'a> {
    /// Its written default, evaluated when its owner starts.
    Expr(Expr<'a>),
    /// A built-in default.
    Value(Value),
    /// Its storage's zero.
    Zero,
}

/// A field of an owner, or a program `var`.
pub struct FieldDef<'a> {
    pub name: &'a str,
    pub storage: Storage,
    pub init: Init<'a>,
}

/// What enters a handler (04 ▸ 3).
#[derive(Clone)]
pub enum Trigger<'a> {
    Press(Button),
    Release(Button),
    EveryFrame,
    /// `every N`, N as written: phase 2 stops on 0 and on a count past
    /// `u32` (scheduler.rs ▸ logic).
    Every(i64),
    /// `when c`: an edge, false to true, at the handler's turn.
    When(Expr<'a>),
    Event {
        name: &'a str,
        binders: Vec<&'a str>,
    },
    Hit {
        kind: &'a str,
        binder: Option<&'a str>,
    },
}

pub struct HandlerDef<'a> {
    pub trigger: Trigger<'a>,
    /// The `when` guard: a level test (04 ▸ 3).
    pub guard: Option<Expr<'a>>,
    pub body: Block<'a>,
}

/// A scene or an actor kind.
pub struct OwnerDef<'a> {
    pub name: &'a str,
    pub file: usize,
    pub fields: Vec<FieldDef<'a>>,
    pub handlers: Vec<HandlerDef<'a>>,
    /// The main script's statements.
    pub script: Vec<Stmt<'a>>,
    /// An actor's sprite size in pixels, width then height.
    pub size: (i64, i64),
}

impl OwnerDef<'_> {
    pub fn field(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|f| f.name == name)
    }
}

/// A run of slots the walk visits together: one of a kind's pools, or the
/// kind's single slot (04 ▸ 3: a single actor is a one-slot pool).
pub struct GroupDef<'a> {
    pub kind: usize,
    pub pool: Option<&'a str>,
    pub capacity: usize,
}

/// A named random stream (04 ▸ 6, `rand` streams) and its seed.
pub struct RngDef<'a> {
    pub name: &'a str,
    pub seed: u16,
}

pub struct Model<'a> {
    pub program: &'a CheckedProgram<'a>,
    /// The typed AST every expression is evaluated from.
    pub typed: &'a ldh_ir::ast::Program,
    /// Its expressions by the CST node each stands at (bridge.rs).
    pub index: crate::bridge::Index<'a>,
    pub vars: Vec<FieldDef<'a>>,
    /// The file each `var` is declared in, parallel to `vars`.
    pub var_files: Vec<usize>,
    /// Each top-level constant's file and definition, whose typed AST
    /// expression is of its type already.
    pub consts: HashMap<&'a str, (usize, Expr<'a>)>,
    pub scenes: Vec<OwnerDef<'a>>,
    /// Actor kinds in declaration order.
    pub kinds: Vec<OwnerDef<'a>>,
    /// The walk's groups: each kind's pools in declaration order, then its
    /// single slot, kinds in declaration order.
    pub groups: Vec<GroupDef<'a>>,
    pub rngs: Vec<RngDef<'a>>,
    pub callables: HashMap<&'a str, (usize, Callable<'a>)>,
    pub start: usize,
}

/// The storage of field `f` of owner `owner`, from its typed AST type. The
/// root `Actor` fields `frame`, `anim` and `pal` are handles the
/// interpreter does not evaluate yet (a sprite's frame or animation, a
/// palette), held as a `u8` as the S2 prototype held them.
fn field_storage(
    f: &ldh_ir::ast::FieldDecl,
    root: Option<RootField>,
    owner: &str,
) -> Result<Storage, Unsupported> {
    match root {
        Some(RootField::Frame | RootField::Anim | RootField::Pal) => {
            Ok(Storage::Scalar(Scalar::U8))
        }
        _ => Storage::of_type(&f.ty, owner),
    }
}

/// The button a word names.
pub fn button(word: &str) -> Option<Button> {
    Some(match word {
        "a" => Button::A,
        "b" => Button::B,
        "select" => Button::Select,
        "start" => Button::Start,
        "right" => Button::Right,
        "left" => Button::Left,
        "up" => Button::Up,
        "down" => Button::Down,
        _ => return None,
    })
}

fn int_token(n: Node<'_>) -> Option<i64> {
    n.tokens()
        .find(|t| t.kind == TokenKind::Int)
        .and_then(|t| t.text(n.source).replace('_', "").parse().ok())
}

fn trigger<'a>(h: &Handler<'a>) -> Result<Trigger<'a>, Unsupported> {
    let Some(t) = h.trigger() else {
        return Err(Unsupported::new("a handler without a trigger", h.0.text()));
    };
    let words: Vec<&'a str> = t.words().iter().map(|w| w.text).collect();
    let bad = || Unsupported::new("a trigger", t.0.text());
    Ok(match words.as_slice() {
        ["on", "press", b] => Trigger::Press(button(b).ok_or_else(bad)?),
        ["on", "release", b] => Trigger::Release(button(b).ok_or_else(bad)?),
        ["on", "hit", kind] => Trigger::Hit { kind, binder: None },
        ["on", "hit", kind, "as", binder] => Trigger::Hit {
            kind,
            binder: Some(binder),
        },
        ["on", name, binders @ ..] => Trigger::Event {
            name,
            binders: binders.to_vec(),
        },
        ["every", "frame"] => Trigger::EveryFrame,
        ["every"] => Trigger::Every(int_token(t.0).ok_or_else(bad)?),
        ["when", ..] => Trigger::When(t.condition().ok_or_else(bad)?),
        _ => return Err(bad()),
    })
}

impl<'a> Model<'a> {
    /// Reads `program` into the walk's tables.
    pub fn new(
        program: &'a CheckedProgram<'a>,
        typed: &'a ldh_ir::ast::Program,
    ) -> Result<Self, Unsupported> {
        let s = &program.symbols;
        let mut m = Model {
            program,
            typed,
            index: crate::bridge::Index::build(typed),
            vars: Vec::new(),
            var_files: Vec::new(),
            consts: HashMap::new(),
            scenes: Vec::new(),
            kinds: Vec::new(),
            groups: Vec::new(),
            rngs: Vec::new(),
            callables: HashMap::new(),
            start: 0,
        };
        let mut pools: Vec<(&'a str, &'a str, usize)> = Vec::new();
        let mut start = None;
        for (file, parse) in program.files.iter().enumerate() {
            let src = parse.source();
            for item in parse.file().items() {
                let node = Node::new(item.syntax(), src);
                let name = item.name().map(|n| n.text).unwrap_or("");
                let at = node.text();
                match item.kind {
                    ItemKind::Game | ItemKind::Enum | ItemKind::Use => {}
                    ItemKind::Var => {
                        let b = Binding(node);
                        let g = typed
                            .globals
                            .iter()
                            .find(|g| g.name == name)
                            .ok_or_else(|| Unsupported::new("a var the typed AST lacks", at))?;
                        m.var_files.push(file);
                        m.vars.push(FieldDef {
                            name,
                            storage: Storage::of_type(&g.ty, at)?,
                            init: b.init().map_or(Init::Zero, Init::Expr),
                        });
                    }
                    ItemKind::Const => {
                        let b = Binding(node);
                        if let Some(e) = b.init() {
                            m.consts.insert(name, (file, e));
                        }
                    }
                    ItemKind::Rng => {
                        let seed =
                            int_token(node).ok_or_else(|| Unsupported::new("an rng seed", at))?;
                        m.rngs.push(RngDef {
                            name,
                            seed: seed as u16,
                        });
                    }
                    ItemKind::Fn | ItemKind::Proc | ItemKind::Task => {
                        m.callables.insert(name, (file, Callable(node)));
                    }
                    ItemKind::Pool => {
                        // Its capacity and kind as the typed AST resolved
                        // them (part 12 ▸ The typed AST 7), a constant's
                        // value included.
                        let p =
                            typed.pools.iter().find(|p| p.name == name).ok_or_else(|| {
                                Unsupported::new("a pool the typed AST lacks", at)
                            })?;
                        if p.recycle {
                            return Err(Unsupported::new("a recycling pool", at));
                        }
                        let kind = typed.kinds[p.kind.index()].name.as_str();
                        pools.push((name, kind, usize::from(p.capacity)));
                    }
                    ItemKind::Actor => {
                        let k =
                            typed.kinds.iter().find(|k| k.name == name).ok_or_else(|| {
                                Unsupported::new("a kind the typed AST lacks", at)
                            })?;
                        if k.hitbox.is_some() {
                            return Err(Unsupported::new("a hitbox (part 2)", at));
                        }
                        let fields = k.fields.iter().map(|f| (&f.decl, f.root));
                        let mut owner = owner(name, file, &item.members(), src, fields)?;
                        owner.size = (i64::from(k.size.width), i64::from(k.size.height));
                        m.kinds.push(owner);
                    }
                    ItemKind::Scene => {
                        let sc = typed
                            .scenes
                            .iter()
                            .find(|sc| sc.name == name)
                            .ok_or_else(|| Unsupported::new("a scene the typed AST lacks", at))?;
                        let fields = sc.fields.iter().map(|f| (f, None));
                        m.scenes
                            .push(owner(name, file, &item.members(), src, fields)?);
                    }
                    ItemKind::Start => start = node.words().nth(1).map(|w| w.text),
                    _ => {
                        return Err(Unsupported::new(
                            "an item the interpreter does not run yet",
                            at,
                        ));
                    }
                }
            }
        }
        for (k, kind) in m.kinds.iter().enumerate() {
            for (pool, _, cap) in pools.iter().filter(|p| p.1 == kind.name) {
                m.groups.push(GroupDef {
                    kind: k,
                    pool: Some(pool),
                    capacity: *cap,
                });
            }
            m.groups.push(GroupDef {
                kind: k,
                pool: None,
                capacity: 1,
            });
        }
        let start = start.ok_or_else(|| Unsupported::new("a program without `start`", ""))?;
        m.start = m
            .scene(start)
            .ok_or_else(|| Unsupported::new("a start scene", start))?;
        debug_assert!(s.defs.get(start) == Some(&Def::Scene));
        Ok(m)
    }

    pub fn scene(&self, name: &str) -> Option<usize> {
        self.scenes.iter().position(|o| o.name == name)
    }

    pub fn kind(&self, name: &str) -> Option<usize> {
        self.kinds.iter().position(|o| o.name == name)
    }

    /// The group `spawn kind [in pool]` reserves in.
    pub fn group(&self, kind: usize, pool: Option<&str>) -> Option<usize> {
        self.groups
            .iter()
            .position(|g| g.kind == kind && g.pool == pool)
    }

    /// Whether `name` is a pool, and its group.
    pub fn pool(&self, name: &str) -> Option<usize> {
        self.groups.iter().position(|g| g.pool == Some(name))
    }

    pub fn var(&self, name: &str) -> Option<usize> {
        self.vars.iter().position(|v| v.name == name)
    }
}

/// An owner's fields, handlers and script: the fields as the typed AST
/// declares them, in its order (a kind's own fields, then each root
/// `Actor` field it does not declare; part 12 ▸ The typed AST 7), each
/// with its written default from the CST.
fn owner<'a>(
    name: &'a str,
    file: usize,
    members: &[ldh_syntax::ast::Member<'a>],
    src: &'a str,
    typed_fields: impl Iterator<Item = (&'a ldh_ir::ast::FieldDecl, Option<RootField>)>,
) -> Result<OwnerDef<'a>, Unsupported> {
    let mut fields = Vec::new();
    for (f, root) in typed_fields {
        fields.push(FieldDef {
            name: f.name.as_str(),
            storage: field_storage(f, root, name)?,
            init: match root {
                // Every actor starts visible (04 ▸ 3), the one root field
                // whose start is not its zero.
                Some(RootField::Visible) if f.default.is_none() => Init::Value(Value::bool(true)),
                _ => Init::Zero,
            },
        });
    }
    let mut handlers = Vec::new();
    let mut script = Vec::new();
    for member in members {
        let node = Node::new(member.node, src);
        match member.kind {
            MemberKind::SceneSetting(_) => {
                return Err(Unsupported::new("a scene setting (part 2)", node.text()));
            }
            MemberKind::Field => {
                let f = FieldDecl(node);
                let fname = f.name().map(|n| n.text).unwrap_or("");
                let i = fields
                    .iter()
                    .position(|x| x.name == fname)
                    .ok_or_else(|| Unsupported::new("a field the typed AST lacks", node.text()))?;
                if let Some(d) = f.default() {
                    fields[i].init = Init::Expr(d);
                }
            }
            MemberKind::Handler => {
                let h = Handler(node);
                let body = h
                    .body()
                    .ok_or_else(|| Unsupported::new("a handler without a body", node.text()))?;
                handlers.push(HandlerDef {
                    trigger: trigger(&h)?,
                    guard: h.guard(),
                    body,
                });
            }
            MemberKind::Statement => {
                if let Some(st) = Stmt::cast(node) {
                    script.push(st);
                }
            }
        }
    }
    Ok(OwnerDef {
        name,
        file,
        fields,
        handlers,
        script,
        size: (0, 0),
    })
}

/// A field's initial value when it has no expression to evaluate.
pub fn plain_init<'a>(f: &FieldDef<'a>) -> Option<Val> {
    match f.init {
        Init::Expr(_) => None,
        Init::Value(v) => Some(Val::Num(v)),
        Init::Zero => Some(f.storage.zero()),
    }
}
