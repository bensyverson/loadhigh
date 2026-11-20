//! The bytes a value takes, and D-TYPE-TOO-BIG (rulings ▸ Hundred-fifth
//! round 2; review rv106 F6): a record or union one value of which is
//! bigger than the target's work RAM is refused at its name, and a type
//! written in place elsewhere (`var z: u8[9000]`) where it is written.
//!
//! The widths are 03 ▸ Numbers' and the backend's (ldh-lower
//! composite.rs): a `bool`, an enum, a tile kind, a frame, an animation
//! and a map handle 1 byte, an integer its bits over 8, `fx` 2, `px` 3,
//! `vel2` 4, `v2` 6, an actor reference its slot's address, 2. A record
//! is its fields summed, a union its tag byte and its largest payload, an
//! array its elements, and a ring at least its elements (03 ▸ Composite
//! types). A value whose size the design does not fix yet (a text, an
//! asset handle other than those, a reference, an optional, a ring, an
//! array of unknown length) is counted at the least it takes and marked
//! not exact, so W-TASK-COPIES-ARG never warns on a guess while
//! D-TYPE-TOO-BIG refuses only what is surely too big.
//!
//! Each record and union is sized once, through an explicit stack, so a
//! type that doubles over many declarations is sized in time linear in
//! its fields, with no recursion (project/gotchas.md: the checker's stack
//! budget), and the counts saturate rather than overflow.

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::Parse;
use ldh_syntax::ast::{Item, ItemKind, Node, TypeRef};

use crate::program::CheckedProgram;
use crate::symbols::Symbols;
use crate::ty::Ty;

/// A value's size: at least `bytes`, exactly that when `exact`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Size {
    pub bytes: u64,
    pub exact: bool,
}

impl Size {
    const fn exact(bytes: u64) -> Size {
        Size { bytes, exact: true }
    }

    const fn at_least(bytes: u64) -> Size {
        Size {
            bytes,
            exact: false,
        }
    }

    fn plus(self, o: Size) -> Size {
        Size {
            bytes: self.bytes.saturating_add(o.bytes),
            exact: self.exact && o.exact,
        }
    }

    fn times(self, n: u64) -> Size {
        Size {
            bytes: self.bytes.saturating_mul(n),
            exact: self.exact,
        }
    }

    /// The size exactly, in the 32 bits W-TASK-COPIES-ARG counts in.
    pub fn exact_u32(self) -> Option<u32> {
        self.exact.then(|| u32::try_from(self.bytes).ok()).flatten()
    }
}

/// Sizes values against one set of symbols, each record and union once.
pub(crate) struct Sizer<'s, 'a> {
    syms: &'s Symbols<'a>,
    known: HashMap<&'s str, Size>,
}

/// What a field's type holds under its arrays, rings and optionals: how
/// many, and of what.
struct Peeled<'t> {
    count: u64,
    exact: bool,
    base: &'t Ty,
}

/// A field's type with its arrays, rings and optionals taken off. A loop,
/// not a recursion: a written type may nest arrays deeply.
fn peel(mut ty: &Ty) -> Peeled<'_> {
    let mut count: u64 = 1;
    let mut exact = true;
    loop {
        match ty {
            Ty::Array(elem, Some(n)) => {
                count = count.saturating_mul(u64::from(*n));
                ty = elem;
            }
            // A pool's or a protocol's live actors: no length to count.
            Ty::Array(elem, None) => {
                count = 0;
                exact = false;
                ty = elem;
            }
            // Its bookkeeping beside the elements is not fixed yet.
            Ty::Ring(elem, n) => {
                count = count.saturating_mul(u64::from(*n));
                exact = false;
                ty = elem;
            }
            // Only a reference or a `Dir` is optional (03 ▸ Optional
            // references); `none` is a reference's address 0, but the
            // design fixes no optional's size.
            Ty::Optional(inner) => {
                exact = false;
                ty = inner;
            }
            _ => {
                return Peeled {
                    count,
                    exact,
                    base: ty,
                };
            }
        }
    }
}

/// The size of one value of `ty`, which is no record or union.
fn leaf(ty: &Ty) -> Size {
    match ty {
        Ty::Bool | Ty::Enum(_) => Size::exact(1),
        Ty::Int(i) => Size::exact(u64::from(i.bits) / 8),
        Ty::Fx => Size::exact(2),
        Ty::Px => Size::exact(3),
        Ty::V2 => Size::exact(6),
        Ty::Vel2 => Size::exact(4),
        Ty::Tile(_) | Ty::Frame(_) | Ty::Anim(_) | Ty::Map(_) => Size::at_least(1),
        Ty::Kind(_) | Ty::Protocol(_) => Size::at_least(2),
        Ty::Index(_, i) | Ty::Row(_, i) => Size::at_least(u64::from(i.bits) / 8),
        _ => Size::at_least(0),
    }
}

impl<'s, 'a> Sizer<'s, 'a> {
    pub fn new(syms: &'s Symbols<'a>) -> Self {
        Sizer {
            syms,
            known: HashMap::new(),
        }
    }

    /// The size of one value of `ty`.
    pub fn size_of(&mut self, ty: &Ty) -> Size {
        if let Ty::Record(name) | Ty::Union(name) = peel(ty).base {
            self.aggregate(name);
        }
        self.sized(ty)
    }

    /// The size of one value of `ty`, the records and unions it holds
    /// as far as they are sized: one still open counts at least 0.
    fn sized(&self, ty: &Ty) -> Size {
        let p = peel(ty);
        let one = match p.base {
            Ty::Record(name) | Ty::Union(name) => self
                .key(name)
                .and_then(|k| self.known.get(k).copied())
                .unwrap_or(Size::at_least(0)),
            t => leaf(t),
        };
        let s = one.times(p.count);
        Size {
            exact: s.exact && p.exact,
            ..s
        }
    }

    /// The size of record or union `name`; at least 0 for a name neither
    /// declares. A field that leads back into a record or union still
    /// being sized counts at least 0: that type holds itself, which is
    /// D-TYPE-HOLDS-ITSELF's.
    pub fn aggregate(&mut self, name: &str) -> Size {
        let Some(root) = self.key(name) else {
            return Size::at_least(0);
        };
        if let Some(&s) = self.known.get(root) {
            return s;
        }
        let syms = self.syms;
        // Each open record or union, its fields' types and the next of them
        // to look at.
        let mut stack: Vec<(&'s str, Vec<&'s Ty>, usize)> =
            vec![(root, field_types(syms, root), 0)];
        let mut open: HashSet<&'s str> = HashSet::from([root]);
        while let Some((name, fields, next)) = stack.last_mut() {
            let name: &'s str = name;
            let mut push = None;
            while let Some(ty) = fields.get(*next) {
                *next += 1;
                if let Ty::Record(n) | Ty::Union(n) = peel(ty).base
                    && let Some(k) = self.key(n)
                    && !self.known.contains_key(k)
                    && !open.contains(k)
                {
                    push = Some(k);
                    break;
                }
            }
            if let Some(k) = push {
                open.insert(k);
                stack.push((k, field_types(syms, k), 0));
                continue;
            }
            let size = self.sum(name);
            self.known.insert(name, size);
            open.remove(name);
            stack.pop();
        }
        self.known.get(root).copied().unwrap_or(Size::at_least(0))
    }

    /// The symbols' own key for record or union `name`.
    fn key(&self, name: &str) -> Option<&'s str> {
        let syms = self.syms;
        syms.records
            .get_key_value(name)
            .map(|(k, _)| *k)
            .or_else(|| syms.unions.get_key_value(name).map(|(k, _)| *k))
    }

    /// Record or union `name`'s size from its fields', every record and
    /// union they hold sized or open.
    fn sum(&self, name: &str) -> Size {
        let syms = self.syms;
        let fields = |sigs: &[crate::symbols::FieldSig<'_>]| {
            sigs.iter()
                .fold(Size::exact(0), |s, f| s.plus(self.sized(&f.ty)))
        };
        if let Some(sigs) = syms.records.get(name) {
            return fields(sigs);
        }
        let Some(variants) = syms.unions.get(name) else {
            return Size::at_least(0);
        };
        let mut largest = Size::exact(0);
        for v in variants {
            let s = fields(&v.fields);
            largest = Size {
                bytes: largest.bytes.max(s.bytes),
                exact: largest.exact && s.exact,
            };
        }
        Size::exact(1).plus(largest)
    }
}

/// The types of record or union `name`'s fields, every variant's.
fn field_types<'s>(syms: &'s Symbols<'_>, name: &str) -> Vec<&'s Ty> {
    if let Some(sigs) = syms.records.get(name) {
        return sigs.iter().map(|f| &f.ty).collect();
    }
    syms.unions.get(name).map_or_else(Vec::new, |vs| {
        vs.iter()
            .flat_map(|v| v.fields.iter().map(|f| &f.ty))
            .collect()
    })
}

/// D-TYPE-TOO-BIG's judge: the target's work RAM, the program's types
/// that hold themselves, and one sizer, shared by the types written in
/// place ([`TooBig::written`]) and the records and unions
/// ([`TooBig::declared`]), so each record and union is sized once.
pub(crate) struct TooBig<'s, 'a> {
    target: ldh_target::Target,
    ram: u64,
    holders: HashSet<String>,
    sizer: Sizer<'s, 'a>,
}

impl<'s, 'a> TooBig<'s, 'a> {
    pub fn new(program: &'s CheckedProgram<'a>) -> Self {
        let target = program
            .files
            .iter()
            .find_map(|p| {
                let game = p.file().items().find(|i| i.kind == ItemKind::Game)?;
                let value = crate::check_sources::target_value(&game)?;
                value.text().trim().parse::<ldh_target::Target>().ok()
            })
            .unwrap_or(crate::check_sources::DEFAULT_TARGET);
        TooBig {
            target,
            ram: u64::from(target.profile().wram.len()),
            holders: crate::holds_itself::holders(program),
            sizer: Sizer::new(&program.symbols),
        }
    }

    /// The diagnostic for a value of `decl` of `bytes`, over `start..end`
    /// of `parse`, in `item`.
    fn report(
        &self,
        parse: &Parse,
        (start, end): (usize, usize),
        decl: &str,
        bytes: u64,
        item: String,
    ) -> Diagnostic {
        Diagnostic::from_catalog(
            Code::TypeTooBig,
            parse.span(start, end),
            &[
                ("decl", decl),
                ("bytes", &bytes.to_string()),
                ("ram", &self.ram.to_string()),
                ("target", self.target.name()),
            ],
        )
        .expect("08's template, filled with its holes")
        .with_item(item)
    }

    /// True where `ty` holds, under its arrays, rings and optionals, a
    /// record or union that is its own cause: one that holds itself
    /// (D-TYPE-HOLDS-ITSELF's) or one already too big.
    fn holds_a_cause(&mut self, ty: &Ty) -> bool {
        match peel(ty).base {
            Ty::Record(n) | Ty::Union(n) => {
                self.holders.contains(n.as_str()) || self.sizer.aggregate(n).bytes > self.ram
            }
            _ => false,
        }
    }

    /// D-TYPE-TOO-BIG at each type written in `item` of `parse`, other
    /// than a record's or a union's own (those are [`Self::declared`]'s,
    /// at the type's name), one value of which passes work RAM: a `var`'s,
    /// a `let`'s, an owner's field's, a parameter's, a return type, a
    /// local's, an event's payload, a cast's (leaf `lRDeDh`). Once per
    /// written type, at the outermost: `u8[255][255][255]` is one cause.
    /// A type that does not resolve under the file's symbols `syms` keeps
    /// its own code alone. An explicit stack, not a recursion
    /// (project/gotchas.md: the checker's stack budget).
    pub fn written(
        &mut self,
        syms: &Symbols<'a>,
        parse: &'a Parse,
        item: &Item<'a>,
        out: &mut Vec<Diagnostic>,
    ) {
        if matches!(item.kind, ItemKind::Record | ItemKind::Union) {
            return;
        }
        let mut label = None;
        let mut stack = vec![Node::new(item.syntax(), item.source_text())];
        while let Some(node) = stack.pop() {
            let Some(t) = TypeRef::cast(node) else {
                stack.extend(node.children());
                continue;
            };
            let Ok(ty) = syms.resolve_type(t) else {
                continue;
            };
            let size = self.sizer.size_of(&ty);
            if size.bytes <= self.ram || self.holds_a_cause(&ty) {
                continue;
            }
            let label = label.get_or_insert_with(|| crate::save_ram::item_label(item));
            let d = self.report(
                parse,
                node.range(),
                node.text().trim(),
                size.bytes,
                label.clone(),
            );
            out.push(d);
        }
    }

    /// Every D-TYPE-TOO-BIG of `program`'s records and unions: each one
    /// value of which passes the target's work RAM, once per cause, so a
    /// type holding a record or union already too big is that one's, and
    /// a type that holds itself is D-TYPE-HOLDS-ITSELF's. A field or
    /// payload written too big is its record's or union's, reported here.
    pub fn declared(&mut self, program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
        let syms = &program.symbols;
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for parse in program.files {
            for item in parse.file().items() {
                let word = match item.kind {
                    ItemKind::Record => "record",
                    ItemKind::Union => "union",
                    _ => continue,
                };
                let Some(name) = item.name() else { continue };
                if syms.refused(&item)
                    || !seen.insert(name.text)
                    || self.holders.contains(name.text)
                {
                    continue;
                }
                let size = self.sizer.aggregate(name.text);
                if size.bytes <= self.ram {
                    continue;
                }
                let held_too_big = field_types(syms, name.text).into_iter().any(|ty| {
                    matches!(peel(ty).base, Ty::Record(n) | Ty::Union(n)
                        if self.sizer.aggregate(n).bytes > self.ram)
                });
                if held_too_big {
                    continue;
                }
                let decl = format!("{word} {}", name.text);
                let span = (name.token.start, name.token.end());
                out.push(self.report(parse, span, &decl, size.bytes, decl.clone()));
            }
        }
        out
    }
}
