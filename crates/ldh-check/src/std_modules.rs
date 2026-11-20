//! The std modules a program reaches with `use std.m` (03 ▸ Scopes and
//! names). Each module ldh-std embeds is parsed and checked on its own, as
//! its own file (`std/platformer.ldh`) in its own namespace, and its
//! top-level items are what a program names as `m.<item>`: records, unions,
//! enums, callables and constants, their types qualified by the module
//! (`platformer.Body`), so a program's own `Body` is another type.
//!
//! A module is checked once per process, however many programs or files
//! use it: its source is compiled in, so the result is a constant, kept in
//! a [`OnceLock`]. Its diagnostics are reported to every program that uses
//! it, named by the std file; ldh-std's test keeps each module at none, so
//! one reaching a user is a toolchain bug, visible rather than dropped.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::OnceLock;

use ldh_diag::Diagnostic;
use ldh_std::Module;
use ldh_syntax::Parse;
use ldh_syntax::ast::{Name, TypeRef};

use crate::effects::{Closed, Effects, Target};
use crate::program::{CheckedProgram, NodeKey};
use crate::symbols::{
    CallableSig, Def, FieldSig, KindSig, Symbols, TableSig, TypeError, VariantSig,
};
use crate::ty::Ty;

/// One embedded std module, checked on its own.
pub struct StdModule {
    pub module: Module,
    /// The module's own checked program, one file, its names unqualified:
    /// the bodies, types, resolutions and effect facts a consumer runs.
    pub program: CheckedProgram<'static>,
    /// The module's own diagnostics: its syntax errors if it has any, else
    /// the checker's.
    pub diagnostics: Vec<Diagnostic>,
    /// The module's items as a program names them, keys and types
    /// qualified.
    pub(crate) exports: Symbols<'static>,
    /// Which parameters each callable writes, by qualified name.
    pub(crate) param_writes: HashMap<&'static str, Vec<bool>>,
    /// Each callable's effects, by qualified name, its targets qualified.
    pub(crate) effects: HashMap<&'static str, Effects>,
    /// The callables that play a voice through `std.sound`, by qualified
    /// name (question 107 (b)): a program's call of one is
    /// D-VOICES-UNDECLARED's when no scene declares `voices`.
    pub(crate) plays: HashSet<&'static str>,
    /// Whether the module declares a `var`: reading through its name
    /// otherwise reads no state.
    pub(crate) has_state: bool,
    /// The module's first `var` or `let` in source order, else its first
    /// declaration, unqualified: what D-TYPE-AS-VALUE offers in place of
    /// the module's name (`reg.div`).
    pub(crate) first_value: &'static str,
}

impl fmt::Debug for StdModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StdModule")
            .field("module", &self.module)
            .field("diagnostics", &self.diagnostics.len())
            .finish_non_exhaustive()
    }
}

const COUNT: usize = Module::ALL.len();
static PARSES: [OnceLock<[Parse; 1]>; COUNT] = [const { OnceLock::new() }; COUNT];
static MODULES: [OnceLock<StdModule>; COUNT] = [const { OnceLock::new() }; COUNT];

/// The checked module `m`, checked on first use.
pub fn std_module(m: Module) -> &'static StdModule {
    let i = Module::ALL
        .iter()
        .position(|x| *x == m)
        .expect("every module is in Module::ALL");
    MODULES[i].get_or_init(|| {
        let files = PARSES[i].get_or_init(|| [ldh_syntax::check(m.file(), m.source())]);
        build(m, files)
    })
}

fn build(m: Module, files: &'static [Parse]) -> StdModule {
    let checked = crate::check(files);
    let syntax: Vec<Diagnostic> = files.iter().flat_map(|p| p.errors().to_vec()).collect();
    let diagnostics = if syntax.is_empty() {
        checked.diagnostics
    } else {
        syntax
    };
    let program = checked.program;
    let q = Qualifier::new(m.name(), &program.symbols);
    let exports = q.symbols(&program.symbols);
    let param_writes = crate::exclusivity::param_writes(&program.symbols, files)
        .into_iter()
        .map(|(n, w)| (q.name(n), w))
        .collect();
    let effects = program
        .symbols
        .callables
        .keys()
        .filter_map(|n| Some((q.name(n), q.effects(program.effects.callable(n)?))))
        .collect();
    let has_state = program.symbols.defs.values().any(|d| *d == Def::Var);
    let first_value = first_value(files);
    let plays = program.voice_callables.iter().map(|n| q.name(n)).collect();
    StdModule {
        plays,
        first_value,
        module: m,
        program,
        diagnostics,
        exports,
        param_writes,
        effects,
        has_state,
    }
}

/// The first `var` or `let` of a module's one file, else its first
/// declaration; empty for a file that declares nothing.
fn first_value(files: &'static [Parse]) -> &'static str {
    use ldh_syntax::ast::ItemKind;
    let mut items = Vec::new();
    for p in files {
        items.extend(p.file().items());
    }
    let named = |values: bool| {
        items
            .iter()
            .filter(|i| !values || matches!(i.kind, ItemKind::Var | ItemKind::Const))
            .find_map(|i| crate::symbols::declared_names(i).first().map(|n| n.text))
    };
    named(true).or_else(|| named(false)).unwrap_or("")
}

/// Renames a module's own items to the names a program reaches them by.
struct Qualifier {
    /// Each item's name, to `m.name`.
    names: HashMap<&'static str, &'static str>,
}

impl Qualifier {
    fn new(module: &str, syms: &Symbols<'static>) -> Self {
        let builtin: HashSet<&str> = Symbols::collect(&[]).defs.keys().copied().collect();
        let names = syms
            .defs
            .iter()
            .filter(|(n, d)| !builtin.contains(*n) && !matches!(d, Def::Module | Def::Imported))
            .map(|(n, _)| {
                // A module this one uses keeps its own name, `sound.pending`:
                // a std module is one instance however many paths reach it
                // (rulings ▸ Sixty-seventh round 8).
                let nested = n
                    .split_once('.')
                    .is_some_and(|(head, _)| syms.modules.contains_key(head));
                if nested {
                    return (*n, *n);
                }
                // Leaked once per module per process (std_module's cache), so
                // a program's symbols can key on them as on its own source
                // text.
                (*n, &*Box::leak(format!("{module}.{n}").into_boxed_str()))
            })
            .collect();
        Qualifier { names }
    }

    /// The qualified name of item `n`, or `n` itself for a name the module
    /// does not declare (a built-in type, `Dir`).
    fn name(&self, n: &'static str) -> &'static str {
        self.names.get(n).copied().unwrap_or(n)
    }

    fn type_name(&self, n: &str) -> String {
        self.names
            .get(n)
            .map_or_else(|| n.to_owned(), |q| (*q).to_owned())
    }

    fn ty(&self, t: &Ty) -> Ty {
        match t {
            Ty::Enum(n) => Ty::Enum(self.type_name(n)),
            Ty::Union(n) => Ty::Union(self.type_name(n)),
            Ty::Record(n) => Ty::Record(self.type_name(n)),
            Ty::Kind(n) => Ty::Kind(self.type_name(n)),
            Ty::Protocol(n) => Ty::Protocol(self.type_name(n)),
            Ty::Optional(t) => Ty::Optional(Box::new(self.ty(t))),
            Ty::Array(t, n) => Ty::Array(Box::new(self.ty(t)), *n),
            Ty::Ring(t, n) => Ty::Ring(Box::new(self.ty(t)), *n),
            t => t.clone(),
        }
    }

    fn fields(&self, fs: &[FieldSig<'static>]) -> Vec<FieldSig<'static>> {
        fs.iter()
            .map(|f| FieldSig {
                ty: self.ty(&f.ty),
                ..f.clone()
            })
            .collect()
    }

    fn target(&self, t: &Target) -> Target {
        match t {
            Target::Global(n) => Target::Global(self.type_name(n)),
            Target::Field { owner, field } => Target::Field {
                owner: self.type_name(owner),
                field: field.clone(),
            },
            Target::ProtocolField { protocol, field } => Target::ProtocolField {
                protocol: self.type_name(protocol),
                field: field.clone(),
            },
            t @ (Target::Param(_) | Target::Device(_)) => t.clone(),
        }
    }

    fn effects(&self, e: &Effects) -> Effects {
        let flat = |ws: Vec<(&Target, NodeKey)>, rs: Vec<&Target>| {
            Closed::new(
                ws.into_iter().map(|(t, n)| (self.target(t), n)).collect(),
                rs.into_iter().map(|t| self.target(t)).collect(),
                Vec::new(),
            )
        };
        Effects {
            closed: flat(e.writes().collect(), e.reads().collect()),
            foreign: flat(e.foreign_writes().collect(), e.foreign_reads().collect()),
            through: e
                .through_params()
                .map(|p| {
                    let set = flat(e.writes_through(p).collect(), e.reads_through(p).collect());
                    (p.to_owned(), set)
                })
                .collect(),
            ..e.clone()
        }
    }

    /// The module's items, keyed and typed as a program reaches them.
    fn symbols(&self, s: &Symbols<'static>) -> Symbols<'static> {
        let q = |n: &&'static str| self.name(n);
        let mine = |n: &&'static str| self.names.contains_key(n);
        let mut out = Symbols::default();
        for (n, d) in s.defs.iter().filter(|(n, _)| mine(n)) {
            out.defs.insert(q(n), *d);
        }
        for (n, t) in s.globals.iter().filter(|(n, _)| mine(n)) {
            out.globals.insert(q(n), self.ty(t));
        }
        for (n, c) in s.callables.iter().filter(|(n, _)| mine(n)) {
            let sig = CallableSig {
                def: c.def,
                params: self.fields(&c.params),
                ret: self.ty(&c.ret),
            };
            out.callables.insert(q(n), sig);
        }
        for (n, fs) in s.records.iter().filter(|(n, _)| mine(n)) {
            out.records.insert(q(n), self.fields(fs));
        }
        for (n, vs) in s.unions.iter().filter(|(n, _)| mine(n)) {
            let vs = vs
                .iter()
                .map(|v| VariantSig {
                    name: v.name,
                    fields: self.fields(&v.fields),
                })
                .collect();
            out.unions.insert(q(n), vs);
        }
        for (n, ms) in s.enums.iter().filter(|(n, _)| mine(n)) {
            out.enums.insert(q(n), ms.clone());
        }
        for (n, fs) in s.protocols.iter().filter(|(n, _)| mine(n)) {
            out.protocols.insert(q(n), self.fields(fs));
        }
        for (n, k) in s.kinds.iter().filter(|(n, _)| mine(n)) {
            let k = KindSig {
                fields: self.fields(&k.fields),
                conforms: k.conforms.iter().map(q).collect(),
                pools: k.pools.iter().map(q).collect(),
                sprite: k.sprite.as_ref().map(q),
            };
            out.kinds.insert(q(n), k);
        }
        for (n, fs) in s.scenes.iter().filter(|(n, _)| mine(n)) {
            out.scenes.insert(q(n), self.fields(fs));
        }
        for (n, p) in s.pools.iter().filter(|(n, _)| mine(n)) {
            let sig = crate::symbols::PoolSig {
                kind: q(&p.kind),
                ..*p
            };
            out.pools.insert(q(n), sig);
        }
        for (n, t) in s.tables.iter().filter(|(n, _)| mine(n)) {
            let t = TableSig {
                row: q(&t.row),
                rows: t.rows,
                names: t.names.clone(),
                first_unnamed: t.first_unnamed,
            };
            out.tables.insert(q(n), t);
        }
        out
    }
}

/// The key std.sound is kept under when a program reaches it through an
/// inline tone and not a `use`: no `use` writes it, so `sound.x` resolves
/// only in a program that uses the module.
const IMPLIED_SOUND: &str = "std.sound";

impl<'a> Symbols<'a> {
    /// Brings in std.sound, which an inline tone's effect player calls (04
    /// §7a ▸ An inline tone), without putting `sound` in the program's
    /// scope: its items are the program's under their qualified names, as a
    /// `use` gives them, but the module's own name is not declared.
    pub(crate) fn reach_std_sound(&mut self) {
        if self
            .modules
            .values()
            .any(|m| m.module == ldh_std::Module::Sound)
        {
            return;
        }
        self.import(IMPLIED_SOUND, std_module(ldh_std::Module::Sound));
    }

    /// Brings in std module `m`'s items as `name.item`.
    pub(crate) fn import(&mut self, name: &'a str, m: &'static StdModule) {
        self.modules.insert(name, m);
        let e = &m.exports;
        self.defs.extend(e.defs.iter().map(|(k, v)| (*k, *v)));
        self.globals
            .extend(e.globals.iter().map(|(k, v)| (*k, v.clone())));
        self.callables
            .extend(e.callables.iter().map(|(k, v)| (*k, v.clone())));
        self.records
            .extend(e.records.iter().map(|(k, v)| (*k, v.clone())));
        self.unions
            .extend(e.unions.iter().map(|(k, v)| (*k, v.clone())));
        self.enums
            .extend(e.enums.iter().map(|(k, v)| (*k, v.clone())));
        self.protocols
            .extend(e.protocols.iter().map(|(k, v)| (*k, v.clone())));
        self.kinds
            .extend(e.kinds.iter().map(|(k, v)| (*k, v.clone())));
        self.scenes
            .extend(e.scenes.iter().map(|(k, v)| (*k, v.clone())));
        self.pools.extend(e.pools.iter().map(|(k, v)| (*k, *v)));
        self.tables
            .extend(e.tables.iter().map(|(k, v)| (*k, v.clone())));
    }

    /// The embedded std module the program reaches as `name`.
    pub fn std_module(&self, name: &str) -> Option<&'static StdModule> {
        self.modules.get(name).copied()
    }

    /// D-TYPE-AS-VALUE's wording for `name`, a module a `use` reaches,
    /// named alone where a value or a place stands (review rv60 F4): its
    /// message and remedy, the remedy naming the module's first value.
    /// Both checkers word it from here.
    pub(crate) fn module_as_value(&self, name: &str) -> (String, String) {
        match self.std_module(name) {
            Some(m) => (
                format!("{name} is the module {}, not a value", m.module.path()),
                format!("write one of its members, {name}.{}", m.first_value),
            ),
            None => (
                format!("{name} is a module, not a value"),
                format!("write one of its members, {name}.…"),
            ),
        }
    }

    /// Item `member` of the embedded std module reached as `module`: its
    /// qualified name and what it declares; None when the module lacks it
    /// (or is not an embedded module).
    pub fn std_member(&self, module: &str, member: &str) -> Option<(&'a str, Def)> {
        self.modules.get(module)?;
        let qualified = format!("{module}.{member}");
        self.defs
            .get_key_value(qualified.as_str())
            .map(|(k, d)| (*k, *d))
    }

    /// The module type a name `use std.m { X }` brought stands for, `m.X`,
    /// when one embedded module alone brings it and declares it a type (03
    /// ▸ How `use std.m` resolves); None otherwise, the name untyped. So a
    /// written `Cell` is `grid.Cell`, and `actor Hero: Gridded` conforms to
    /// `grid.Gridded`.
    pub(crate) fn imported_type(&self, name: &str) -> Option<&'a str> {
        if self.defs.get(name) != Some(&Def::Imported) {
            return None;
        }
        let [(_, reach)] = self.imports.get(name)?.as_slice() else {
            return None;
        };
        let (q, def) = self.std_member(reach, name)?;
        matches!(
            def,
            Def::Record | Def::Union | Def::Enum | Def::Protocol | Def::Kind
        )
        .then_some(q)
    }

    /// A written type `m.T` whose head names an embedded std module: the
    /// type, or why it does not resolve. None for any other type.
    pub(crate) fn std_type(
        &self,
        head: &Name<'a>,
        path: &[Name<'a>],
        t: TypeRef<'a>,
    ) -> Option<Result<Ty, TypeError<'a>>> {
        let [_, member] = path else { return None };
        self.std_module(head.text)?;
        let found = self
            .std_member(head.text, member.text)
            .and_then(|(q, _)| self.named_type(q))
            .filter(Ty::is_known);
        Some(found.ok_or_else(|| {
            let (start, end) = (head.token.start, member.token.end());
            TypeError::Unknown {
                name: &t.syntax().source[start..end],
                start,
                end,
            }
        }))
    }
}
