//! Members of an embedded std module, `m.item` (std_modules.rs): a value,
//! a callee, or a name the module lacks (D-UNKNOWN-NAME). A module ldh-std
//! does not embed is opaque here, its members Unknown; a `use` of a path
//! that is neither is D-UNKNOWN-NAME at the path.

use ldh_syntax::ast::{Expr, Item, Name, Node, Place, PlaceSeg};

use crate::check::Checker;
use crate::program::Resolution;
use crate::symbols::Def;
use crate::ty::Ty;

impl<'a> Checker<'a, '_> {
    /// `m.member` as a value, `m` the module reached by `base` (at `at`): a
    /// write-only register's read is D-REGISTER-WRITE-ONLY.
    pub fn std_value(&mut self, module: &str, at: Node<'a>, member: Name<'a>) -> Ty {
        self.register_read(module, member.text, at);
        self.std_member_ty(module, at, member)
    }

    /// D-REGISTER-WRITE-ONLY at `at` where member `member` of `module` is a
    /// register ldh-std's table marks write-only (`reg.nr13`, which reads
    /// back $FF; rulings ▸ Seventieth round 3), worded as the elaborator
    /// words it (elab/std_names.rs ▸ write_only_read).
    #[inline(never)]
    fn register_read(&mut self, module: &str, member: &str, at: Node<'a>) {
        if let Some((q, Def::Var)) = self.syms.std_member(module, member) {
            let (start, end) = at.range();
            self.write_only_read(q, start, end);
        }
    }

    /// D-REGISTER-WRITE-ONLY over `start..end` where `q`, a std member's
    /// qualified name, is a write-only register.
    pub(crate) fn write_only_read(&mut self, q: &str, start: usize, end: usize) {
        if let Some(ix) = ldh_std::reg::qualified(q)
            && !ldh_std::reg::REGISTERS[ix].access.readable()
        {
            self.report(
                ldh_diag::Code::RegisterWriteOnly,
                start,
                end,
                &[("place", q)],
            );
        }
    }

    /// Place `p` read as well as written (a compound assignment's place,
    /// an `inout` argument): a write-only register there is
    /// D-REGISTER-WRITE-ONLY, as its read as a value is.
    #[inline(never)]
    pub(crate) fn register_place_read(&mut self, p: Place<'a>) {
        let Some(base) = p.base() else { return };
        if self.local(base.text).is_some() || self.owner_field(base.text).is_some() {
            return;
        }
        match (self.syms.def(base.text), p.segments().as_slice()) {
            (Some(Def::Module), [PlaceSeg::Field(f)]) => self.register_read(base.text, f.text, p.0),
            (Some(Def::Imported), []) => {
                if let Some([(_, module)]) = self.syms.imports.get(base.text).map(Vec::as_slice) {
                    self.register_read(module, base.text, p.0);
                }
            }
            _ => {}
        }
    }

    /// `m.member`'s type, `m` the module reached by `base` (at `at`), read
    /// or written.
    fn std_member_ty(&mut self, module: &str, at: Node<'a>, member: Name<'a>) -> Ty {
        if self.syms.std_module(module).is_none() {
            return Ty::Unknown;
        }
        match self.syms.std_member(module, member.text) {
            Some((q, Def::Var | Def::Const)) => self.syms.global(q).cloned().unwrap_or(Ty::Unknown),
            // A protocol's live conformers, as a program's protocol is
            // (expr.rs ▸ def_value; review rv52 F4).
            Some((q, Def::Protocol)) => Ty::Array(Box::new(Ty::Protocol(q.to_owned())), None),
            Some(_) => Ty::Unknown,
            None => {
                self.unknown_std_member(module, at.range().0, member);
                Ty::Unknown
            }
        }
    }

    /// The type of place `m.v…` (`reg.scx = 4`), `m` the module reached by
    /// `module`, at `at`: the global as `m.v` read is; a module's `let` is
    /// no place (D-LET-REASSIGNED), nor is a read-only register
    /// (D-BUILTIN-READONLY; rulings ▸ Sixty-ninth round 1), whose type
    /// stands.
    pub fn std_place(
        &mut self,
        module: &str,
        segs: &[PlaceSeg<'a>],
        text: &str,
        at: Node<'a>,
        write: bool,
    ) -> Ty {
        let Some(PlaceSeg::Field(f)) = segs.first() else {
            return Ty::Unknown;
        };
        if write && let Some((q, Def::Const)) = self.syms.std_member(module, f.text) {
            if !crate::shadow::ON {
                self.report_at(ldh_diag::Code::LetReassigned, at, &[("name", q)]);
            }
            return Ty::Unknown;
        }
        // A write's own read, if any (a compound assignment's, an `inout`
        // argument's), is judged by its caller (register_place_read).
        let t = if write {
            self.register_written(module, f.text, at);
            self.std_member_ty(module, at, *f)
        } else {
            self.std_value(module, at, *f)
        };
        self.walk_segments(t, &segs[1..], text, at.range().0, write)
    }

    /// D-TYPE-AS-VALUE at `name`, a module a `use` reaches, named alone
    /// where a value or a place stands (`k = reg`; review rv60 F4), worded
    /// by std_modules.rs ▸ module_as_value as the elaborator words it.
    #[inline(never)]
    pub(crate) fn module_as_value(&mut self, name: Name<'a>) -> Ty {
        let (message, remedy) = self.syms.module_as_value(name.text);
        let span = self.parse.span(name.token.start, name.token.end());
        let d = ldh_diag::Diagnostic::new(ldh_diag::Code::TypeAsValue, span, message)
            .with_remedy(remedy);
        let d = if self.label.is_empty() {
            d
        } else {
            d.with_item(self.label.clone())
        };
        self.out.diags.push(d);
        Ty::Unknown
    }

    /// A name `use std.m { name }` brought, written as place `at`: its
    /// type as the name read is, refusing a read-only register as
    /// `reg.ly = 0` is.
    pub fn imported_place(&mut self, name: Name<'a>, at: Node<'a>) -> Ty {
        if let Some([(_, module)]) = self.syms.imports.get(name.text).map(Vec::as_slice) {
            self.register_written(module, name.text, at);
        }
        self.imported_typed(name, false)
    }

    /// D-BUILTIN-READONLY at `at` where member `member` of `module` is a
    /// register ldh-std's table marks read-only (`reg.ly`).
    #[inline(never)]
    fn register_written(&mut self, module: &str, member: &str, at: Node<'a>) {
        if let Some((q, Def::Var)) = self.syms.std_member(module, member)
            && let Some(ix) = ldh_std::reg::qualified(q)
            && !ldh_std::reg::REGISTERS[ix].access.writable()
            && !crate::shadow::ON
        {
            self.report_at(ldh_diag::Code::BuiltinReadonly, at, &[("place", q)]);
        }
    }

    /// When a call's callee is `m.f` for an embedded std module `m`:
    /// `Some(Some(m.f))`, its qualified name, or `Some(None)` after
    /// D-UNKNOWN-NAME when the module has no `f`. None for any other callee.
    #[inline(never)]
    pub fn std_callee(
        &mut self,
        place: Option<Place<'a>>,
        callee: Option<Expr<'a>>,
    ) -> Option<Option<&'a str>> {
        let (base, member, base_node) = match (place, callee) {
            (Some(p), _) => match (p.base(), p.segments().as_slice()) {
                (Some(b), [PlaceSeg::Field(m)]) => (b, *m, None),
                (Some(b), []) => return self.imported_callee(b),
                _ => return None,
            },
            (None, Some(Expr::Name(n))) => return self.imported_callee(n.name()?),
            (None, Some(Expr::Field(f))) => match (f.base(), f.name()) {
                (Some(Expr::Name(n)), Some(m)) => (n.name()?, m, Some(n.0)),
                _ => return None,
            },
            _ => return None,
        };
        if self.local(base.text).is_some()
            || self.owner_field(base.text).is_some()
            || self.syms.def(base.text) != Some(Def::Module)
        {
            return None;
        }
        self.syms.std_module(base.text)?;
        if let Some(n) = base_node {
            let key = self.key(n);
            self.out
                .resolutions
                .insert(key, Resolution::Item(Def::Module));
        }
        match self.syms.std_member(base.text, member.text) {
            Some((q, _)) => {
                self.note_voice_call(q, base.token.start, member.token.end());
                Some(Some(q))
            }
            None => {
                self.unknown_std_member(base.text, base.token.start, member);
                Some(None)
            }
        }
    }

    /// A callee `f` that `use std.m { f }` brought (imports.rs): typed as
    /// `m.f` when its module is embedded and has it, and counted as `m.f`
    /// toward D-VOICES-UNDECLARED (leaf `0QkMkq`); `Some(None)` after
    /// D-AMBIGUOUS-NAME; None, an untyped call, otherwise.
    fn imported_callee(&mut self, name: Name<'a>) -> Option<Option<&'a str>> {
        if self.local(name.text).is_some()
            || self.owner_field(name.text).is_some()
            || self.syms.def(name.text) != Some(Def::Imported)
        {
            return None;
        }
        if self
            .syms
            .imports
            .get(name.text)
            .is_some_and(|m| m.len() > 1)
        {
            self.imported(name);
            return Some(None);
        }
        let (q, _) = self.imported(name)?;
        self.note_voice_call(q, name.token.start, name.token.end());
        Some(Some(q))
    }

    /// D-UNKNOWN-NAME for `module.member`, from `start` to the member's end.
    pub(crate) fn unknown_std_member(&mut self, module: &str, start: usize, member: Name<'a>) {
        let qualified = format!("{module}.{}", member.text);
        let nearest = self.nearest(&qualified);
        self.report_unknown(&qualified, &nearest, start, member.token.end());
    }

    /// `use P`: D-UNKNOWN-NAME when P is neither a module ldh-std embeds
    /// nor one the design names that it does not embed yet.
    pub fn use_path(&mut self, item: &Item<'a>) {
        let Some(path) = item
            .syntax()
            .nodes()
            .find(|n| n.kind == ldh_syntax::NodeKind::Path)
        else {
            return;
        };
        let source = item.source_text();
        let words: Vec<&str> = path
            .significant_tokens()
            .filter(|t| t.kind == ldh_syntax::TokenKind::Ident)
            .map(|t| t.text(source))
            .collect();
        let written = words.join(".");
        if ldh_std::Module::from_path(&written).is_some() {
            if let Some(reach) = words.last() {
                self.selective_names(item, reach);
            }
            return;
        }
        if ldh_std::UNEMBEDDED.contains(&written.as_str()) {
            return;
        }
        let (Some(first), Some(last)) = (path.first_token(), path.last_token()) else {
            return;
        };
        let (start, end) = (first.start, last.end());
        let known = ldh_std::Module::ALL
            .iter()
            .map(|m| m.path())
            .chain(ldh_std::UNEMBEDDED);
        let nearest = crate::nearest::closest(&written, known).join(", ");
        self.report_unknown(&written, &nearest, start, end);
    }
}
