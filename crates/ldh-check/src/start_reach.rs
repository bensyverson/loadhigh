//! What a top-level place's start runs (question 558 (b), rulings ▸
//! Eighty-ninth round 2): its initializer, the field defaults each
//! construction there leaves out, or with no initializer its type's
//! defaults, "as if written `R()`" (rulings ▸ Eighty-eighth round 10; 03
//! ▸ Records): a record's fields at their defaults, a field with none at
//! its own type's start, recursively through nested records, array
//! elements and a union's first variant's payload. A default is evaluated
//! where it is reached, so what it names and calls counts there; a
//! default's own constructions reach further defaults, and a call that
//! leaves a parameter out reaches the parameter's default. A payload
//! variant written bare (`.On`) is a construction that leaves every field
//! out; a pattern's or an `is` test's variant constructs nothing, and
//! none reaches a default here (tests/it/rv108_fixes.rs).
//!
//! A template's holes, in an initializer or a default, are read where the
//! template is shown, not at the start (03 ▸ Templates; Revision 206), so
//! they are passed over, unless a `fn` the start runs shows the template
//! (template_walk.rs). Only the program's own declarations are indexed:
//! a std module's record names none of the program's places.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Arg, CallExpr, Item, ItemKind, Node};

use crate::arg_binding::param_for;
use crate::const_let::descendants;
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::{Def, FieldSig};
use crate::ty::Ty;

mod stated;

/// Where a default is declared.
#[derive(Clone, Copy)]
pub(crate) enum Of<'a> {
    /// Field `field` of record `record`.
    Record { record: &'a str, field: &'a str },
    /// Field `field` of variant `variant`'s payload in union `union`.
    Payload {
        union: &'a str,
        variant: &'a str,
        field: &'a str,
    },
    /// Parameter `param` of the callable `callable`, declared with `word`.
    Param {
        word: &'static str,
        callable: &'a str,
        param: &'a str,
    },
}

/// One default the program declares.
pub(crate) struct Default<'a> {
    pub file: usize,
    pub of: Of<'a>,
    pub expr: Node<'a>,
}

impl Default<'_> {
    /// `the default of Q.a`, `the default of M.On.level`, `the default of
    /// parameter n of fn g`.
    pub fn describe(&self) -> String {
        match self.of {
            Of::Record { record, field } => format!("the default of {record}.{field}"),
            Of::Payload {
                union,
                variant,
                field,
            } => format!("the default of {union}.{variant}.{field}"),
            Of::Param {
                word,
                callable,
                param,
            } => format!("the default of parameter {param} of {word} {callable}"),
        }
    }

    /// The `Record.field` (or `Union.Variant.field`) a default fills, for a
    /// record's or a payload's.
    pub fn field(&self) -> Option<String> {
        match self.of {
            Of::Record { record, field } => Some(format!("{record}.{field}")),
            Of::Payload {
                union,
                variant,
                field,
            } => Some(format!("{union}.{variant}.{field}")),
            Of::Param { .. } => None,
        }
    }
}

/// A declaration's fields or parameters, in order: each one's default's
/// index in [`Defaults::list`], if it has one.
type Slots = Vec<Option<usize>>;

/// What a call or construction leaves out from: its slots, their
/// signatures, and whether it is a construction.
struct Callee<'s, 'a> {
    slots: &'s [Option<usize>],
    sigs: &'s [FieldSig<'a>],
    construction: bool,
}

/// Every record field, payload field and parameter default of the
/// program, and what starting a place of each type reaches.
pub(crate) struct Defaults<'a> {
    pub list: Vec<Default<'a>>,
    /// Each record's fields, in declaration order: the default's index in
    /// `list`, if it has one.
    records: HashMap<&'a str, Slots>,
    /// Each union's variants by name, each payload's fields likewise; the
    /// first variant first.
    unions: HashMap<&'a str, Vec<(&'a str, Slots)>>,
    callables: HashMap<&'a str, Slots>,
    /// What a place of a record or union type starts with, by its name.
    starts: RefCell<HashMap<String, Rc<[usize]>>>,
    /// The file and range of every call's callee, when a union has a
    /// payload: a variant there is not written bare.
    callees: HashSet<(usize, (usize, usize))>,
}

impl<'a> Defaults<'a> {
    pub fn collect(program: &CheckedProgram<'a>) -> Self {
        let mut d = Defaults {
            list: Vec::new(),
            records: HashMap::new(),
            unions: HashMap::new(),
            callables: HashMap::new(),
            starts: RefCell::default(),
            callees: HashSet::new(),
        };
        for (file, parse) in program.files.iter().enumerate() {
            for item in parse.file().items() {
                d.item(file, &item);
            }
        }
        if d.unions.values().flatten().any(|(_, f)| !f.is_empty()) {
            for (file, parse) in program.files.iter().enumerate() {
                let root = Node::new(parse.root(), parse.source());
                for call in descendants(root).filter(|n| n.kind() == NodeKind::CallExpr) {
                    if let Some(head) = call.children().next() {
                        d.callees.insert((file, head.range()));
                    }
                }
            }
        }
        d
    }

    fn push(&mut self, file: usize, of: Of<'a>, expr: Option<Node<'a>>) -> Option<usize> {
        let expr = expr?;
        self.list.push(Default { file, of, expr });
        Some(self.list.len() - 1)
    }

    fn item(&mut self, file: usize, item: &Item<'a>) {
        let Some(name) = item.name().map(|n| n.text) else {
            return;
        };
        // A name declared twice is D-DECLARED-TWICE: the first stands.
        match item.kind {
            ItemKind::Record if !self.records.contains_key(name) => {
                let fields = item
                    .record_fields()
                    .map(|f| {
                        let field = f.name().map_or("", |n| n.text);
                        let of = Of::Record {
                            record: name,
                            field,
                        };
                        self.push(file, of, f.default().map(|e| e.syntax()))
                    })
                    .collect();
                self.records.insert(name, fields);
            }
            ItemKind::Union if !self.unions.contains_key(name) => {
                let variants = item
                    .variants()
                    .into_iter()
                    .map(|v| {
                        let variant = v.name().map_or("", |n| n.text);
                        let fields = v
                            .fields()
                            .map(|f| {
                                let of = Of::Payload {
                                    union: name,
                                    variant,
                                    field: f.name().map_or("", |n| n.text),
                                };
                                self.push(file, of, f.default().map(|e| e.syntax()))
                            })
                            .collect();
                        (variant, fields)
                    })
                    .collect();
                self.unions.insert(name, variants);
            }
            ItemKind::Fn | ItemKind::Proc | ItemKind::Task
                if !self.callables.contains_key(name) =>
            {
                let word = match item.kind {
                    ItemKind::Fn => "fn",
                    ItemKind::Proc => "proc",
                    _ => "task",
                };
                let Some(c) = item.callable() else { return };
                let params = c
                    .params()
                    .map(|p| {
                        let of = Of::Param {
                            word,
                            callable: name,
                            param: p.name().map_or("", |n| n.text),
                        };
                        self.push(file, of, p.default().map(|e| e.syntax()))
                    })
                    .collect();
                self.callables.insert(name, params);
            }
            _ => {}
        }
    }

    /// The defaults a place of type `ty` with no initializer starts with:
    /// a record's fields' defaults, a field with none at its own type's
    /// start, an array's element's, a union's first variant's payload's.
    /// Each once, in declaration order; a type that holds itself (refused
    /// as D-TYPE-HOLDS-ITSELF) ends where it recurs.
    pub fn of_type(&self, program: &CheckedProgram<'a>, ty: &Ty) -> Rc<[usize]> {
        let name = match element(ty) {
            Ty::Record(n) | Ty::Union(n) => n,
            _ => return Rc::from([]),
        };
        if let Some(r) = self.starts.borrow().get(name) {
            return r.clone();
        }
        let mut out = Vec::new();
        let mut seen: HashSet<&str> = HashSet::new();
        // A worklist, so a type nested deep costs heap, not stack; the
        // fields are pushed in reverse so they are met in declaration
        // order.
        let mut todo: Vec<Step<'_>> = vec![Step::Type(ty)];
        while let Some(step) = todo.pop() {
            let ty = match step {
                Step::Default(i) => {
                    if !out.contains(&i) {
                        out.push(i);
                    }
                    continue;
                }
                Step::Type(ty) => element(ty),
            };
            let (fields, sigs) = match ty {
                Ty::Record(n) if seen.insert(n) => match (
                    self.records.get(n.as_str()),
                    program.symbols.records.get(n.as_str()),
                ) {
                    (Some(f), Some(s)) => (f, s),
                    _ => continue,
                },
                Ty::Union(n) if seen.insert(n) => {
                    let first = self.unions.get(n.as_str()).and_then(|v| v.first());
                    let sigs = program
                        .symbols
                        .unions
                        .get(n.as_str())
                        .and_then(|v| v.first());
                    match (first, sigs) {
                        (Some((_, f)), Some(s)) => (f, &s.fields),
                        _ => continue,
                    }
                }
                _ => continue,
            };
            for (default, sig) in fields.iter().zip(sigs).rev() {
                todo.push(match default {
                    Some(i) => Step::Default(*i),
                    None => Step::Type(&sig.ty),
                });
            }
        }
        let out: Rc<[usize]> = Rc::from(out);
        self.starts.borrow_mut().insert(name.clone(), out.clone());
        out
    }

    /// The defaults of record `record`'s fields that `given` (a table's
    /// columns) leaves out, in declaration order. A field with no default
    /// left out is D-ARG-COUNT's (03 ▸ Tables, Revision 195).
    pub fn left_out_of_record(
        &self,
        program: &CheckedProgram<'a>,
        record: &str,
        given: &[&str],
    ) -> Vec<usize> {
        let (Some(slots), Some(sigs)) = (
            self.records.get(record),
            program.symbols.records.get(record),
        ) else {
            return Vec::new();
        };
        slots
            .iter()
            .zip(sigs)
            .filter(|(_, sig)| !given.contains(&sig.name))
            .filter_map(|(slot, _)| *slot)
            .collect()
    }

    /// Callable `name`'s parameters, in order: each one's default's index
    /// in `list`, if it has one.
    pub fn params(&self, name: &str) -> Option<&[Option<usize>]> {
        self.callables.get(name).map(Vec::as_slice)
    }

    /// The defaults call `call` in `file` reaches by leaving their fields
    /// or parameters out: a construction's (a record's or a union
    /// variant's), each left-out field at its default or with none at its
    /// type's start; a call's left-out parameters' defaults. A payload
    /// variant written bare (`.On`, `M.On`; 03 ▸ Unions, Revision 32) is a
    /// construction that leaves every field out (review rv108 F2). Empty
    /// for any other node.
    pub fn left_out(
        &self,
        program: &CheckedProgram<'a>,
        file: usize,
        call: Node<'a>,
    ) -> Vec<usize> {
        let (head, bare) = match call.kind() {
            NodeKind::CallExpr => match call.children().next() {
                Some(head) => (head, false),
                None => return Vec::new(),
            },
            NodeKind::ImplicitMember | NodeKind::FieldExpr
                if !self.callees.contains(&(file, call.range())) =>
            {
                (call, true)
            }
            _ => return Vec::new(),
        };
        let Some(Callee {
            slots: defaults,
            sigs,
            construction,
        }) = self.callee(program, file, head, call, bare)
        else {
            return Vec::new();
        };
        let args: Vec<Arg<'_>> = if bare {
            Vec::new()
        } else {
            CallExpr(call).args().collect()
        };
        let mut given = vec![false; sigs.len()];
        for i in 0..args.len() {
            if let Some((p, _)) = param_for(sigs, &args, i) {
                given[p] = true;
            }
        }
        let mut out = Vec::new();
        for ((default, sig), given) in defaults.iter().zip(sigs).zip(given) {
            match (given, default) {
                (true, _) => {}
                (false, Some(i)) => out.push(*i),
                // A call missing a parameter with no default is
                // D-ARG-COUNT's.
                (false, None) if construction => {
                    for i in self.of_type(program, &sig.ty).iter() {
                        if !out.contains(i) {
                            out.push(*i);
                        }
                    }
                }
                (false, None) => {}
            }
        }
        out
    }

    /// What `call` calls, when it leaves anything out: its fields' or
    /// parameters' defaults and signatures, and whether it is a
    /// construction. `head` is its callee, `call` itself when `bare` (a
    /// variant written with no parentheses).
    fn callee<'s>(
        &'s self,
        program: &'s CheckedProgram<'a>,
        file: usize,
        head: Node<'a>,
        call: Node<'a>,
        bare: bool,
    ) -> Option<Callee<'s, 'a>> {
        let callee = head;
        let syms = &program.symbols;
        if callee.kind() == NodeKind::NameRef && !bare {
            let name = callee.text().trim();
            return match program.resolutions.get(&NodeKey::of(file, callee)) {
                Some(Resolution::Item(Def::Record)) => Some(Callee {
                    slots: self.records.get(name)?,
                    sigs: syms.records.get(name)?,
                    construction: true,
                }),
                Some(Resolution::Item(Def::Fn | Def::Proc | Def::Task)) => Some(Callee {
                    slots: self.callables.get(name)?,
                    sigs: &syms.callables.get(name)?.params,
                    construction: false,
                }),
                _ => None,
            };
        }
        // A variant, `.On(…)` or `M.On(…)`, is typed as its union; bare,
        // `M.On` names the union itself, not a field of a value.
        let Some(Ty::Union(union)) = program.expr_types.get(&NodeKey::of(file, call)) else {
            return None;
        };
        let member = match callee.kind() {
            NodeKind::ImplicitMember => callee.text().trim().trim_start_matches('.').trim(),
            NodeKind::FieldExpr
                if !bare
                    || callee.children().next().is_some_and(|base| {
                        base.kind() == NodeKind::NameRef
                            && program.resolutions.get(&NodeKey::of(file, base))
                                == Some(&Resolution::Item(Def::Union))
                    }) =>
            {
                callee.words().last()?.text
            }
            _ => return None,
        };
        let (_, defaults) = self
            .unions
            .get(union.as_str())?
            .iter()
            .find(|(v, _)| *v == member)?;
        // A bare variant with no payload leaves nothing out.
        if bare && defaults.is_empty() {
            return None;
        }
        let sigs = syms
            .unions
            .get(union.as_str())?
            .iter()
            .find(|v| v.name == member)?;
        Some(Callee {
            slots: defaults,
            sigs: &sigs.fields,
            construction: true,
        })
    }
}

/// A step of [`Defaults::of_type`]'s worklist.
enum Step<'t> {
    Type(&'t Ty),
    Default(usize),
}

/// The type an array's elements have, through every dimension; any other
/// type itself.
fn element(mut ty: &Ty) -> &Ty {
    while let Ty::Array(e, _) = ty {
        ty = e;
    }
    ty
}

/// The nodes under `n` in source order, a template's holes passed over.
pub(crate) fn outside_holes<'n>(n: Node<'n>) -> impl Iterator<Item = Node<'n>> {
    let mut hole_end = 0;
    descendants(n).filter(move |d| {
        let (start, end) = d.range();
        if start < hole_end {
            return false;
        }
        if d.kind() == NodeKind::Hole {
            hole_end = end;
            return false;
        }
        true
    })
}
