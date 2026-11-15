//! A template stored (03 ▸ Templates): each hole's source found, a
//! local's or a parameter's value taken now, as far as the hole's path
//! reaches into it (question 597 (1) (b) and 603 (a): the hole's value is
//! what its path reaches, so `{m.name}` copies `m.name`, not all of `m`,
//! review rv122 F2), and every other place kept to be read when the text
//! is shown (text.rs).

use ldh_ir::ast::{Expr, ExprKind, Name, TemplatePart, Type};

use crate::error::{R, Unsupported};
use crate::exec::Exec;
use crate::memory::OwnerId;
use crate::place::{Root, Seg};
use crate::text::{HoleKind, Source, Step, Tag, Text, TextPart};
use crate::trail::Env;
use crate::value::Val;

/// What a stored hole's expression names, as found: a local's or a
/// parameter's value, or the part of it a path reaches, not yet copied;
/// or a stored source.
enum Found {
    Local(Val),
    Source(Source),
}

impl<'a> Exec<'_, 'a> {
    /// A template stored: its glyphs, and each hole's source.
    pub(crate) fn store_template(
        &mut self,
        parts: &'a [TemplatePart],
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<Val> {
        let mut out = Vec::with_capacity(parts.len());
        // The glyphs this store copies from locals and parameters, which a
        // text place's glyph buffer bounds (text_copies.rs).
        let mut held = 0;
        for p in parts {
            out.push(match p {
                TemplatePart::Text(g) => TextPart::Glyphs(g.clone()),
                TemplatePart::Hole { value, format } => TextPart::Hole {
                    source: self.hole_source(value, env, base, at, &mut held)?,
                    kind: HoleKind::of(&value.ty),
                    format: format.clone(),
                },
            });
        }
        Ok(Val::Text(Text(out)))
    }

    /// A stored hole's source: the part of a local's or a parameter's
    /// value its path reaches, its texts copied as glyphs and counted in
    /// `held`, a constant's or a member's, taken now; any other place
    /// kept, with its path, to be read when the text is shown (a top-level
    /// template may name a `var` that starts after it, and an index out of
    /// range stops there).
    fn hole_source(
        &mut self,
        e: &'a Expr,
        env: &mut Env,
        base: usize,
        at: &str,
        held: &mut usize,
    ) -> R<Source> {
        let found = self.find_source(e, env, base, at, held)?;
        self.settle_found(found, env, at, held)
    }

    /// Found `f` as a stored source: a local's part copied now.
    fn settle_found(&mut self, f: Found, env: &mut Env, at: &str, held: &mut usize) -> R<Source> {
        match f {
            Found::Local(mut v) => {
                self.copy_value(&mut v, env, at, held)?;
                Ok(Source::Fixed(Box::new(v)))
            }
            Found::Source(s) => Ok(s),
        }
    }

    /// What hole `e` names: a field or an element of a local's value at an
    /// index known now is taken now, so only the part the path reaches is
    /// copied. Bounded by the hole's own nesting, which the parser limits.
    fn find_source(
        &mut self,
        e: &'a Expr,
        env: &mut Env,
        base: usize,
        at: &str,
        held: &mut usize,
    ) -> R<Found> {
        let source = match &e.kind {
            // Named before its scene is current, or after.
            ExprKind::Name(Name::SceneField(s, f)) => Source::Place {
                root: Root::Field(OwnerId::Scene, self.model.scenes[s.index()].position(*f)),
                tag: Some(Tag::Scene(s.index())),
            },
            // An `inout` parameter is read through to the caller's place.
            ExprKind::Name(Name::Local(_) | Name::Param(_)) => {
                return Ok(Found::Local(self.value(e, env, base)?));
            }
            ExprKind::Name(Name::Single(k)) => Source::Single(*k),
            // A conversion of a live source stays live (round 4); one of a
            // value taken now is applied now.
            ExprKind::Convert { conversion, value } => {
                match self.find_source(value, env, base, at, held)? {
                    Found::Local(v) => {
                        let v = self.convert(*conversion, v, &value.ty, &e.ty, at)?;
                        return Ok(Found::Local(v));
                    }
                    Found::Source(Source::Fixed(v)) => Source::Fixed(Box::new(self.convert(
                        *conversion,
                        *v,
                        &value.ty,
                        &e.ty,
                        at,
                    )?)),
                    Found::Source(live) => Source::Convert {
                        conversion: *conversion,
                        from: Box::new(value.ty.clone()),
                        to: Box::new(e.ty.clone()),
                        value: Box::new(live),
                    },
                }
            }
            ExprKind::Name(n) => match self.name_place(*n, env, base, at)? {
                Some(p) => {
                    let tag = match p.root {
                        Root::Field(OwnerId::Actor { group, slot }, _) => {
                            Some(Tag::Actor(self.world.reference(group, slot)))
                        }
                        Root::Field(OwnerId::Scene, _) => Some(Tag::Scene(self.world.scene_index)),
                        _ => None,
                    };
                    Source::Place { root: p.root, tag }
                }
                None => self.fixed(e, env, base)?,
            },
            ExprKind::Field { base: b, field } => {
                let (step, seg) = match &b.ty {
                    Type::V2 | Type::Vel2 if field.index() == 0 => (Step::X, Seg::X),
                    Type::V2 | Type::Vel2 => (Step::Y, Seg::Y),
                    Type::Record(_) => (Step::Field(field.index()), Seg::Field(field.index())),
                    // A row reads its row record's field (03 ▸ Tables).
                    Type::Row(t, _) => {
                        let index = Box::new(self.hole_source(b, env, base, at, held)?);
                        return Ok(Found::Source(Source::Step {
                            base: Box::new(Source::Row { table: *t, index }),
                            step: Step::Field(field.index()),
                        }));
                    }
                    Type::Kind(_) | Type::Protocol(_) => {
                        let field = self
                            .actor_field_name(&b.ty, *field)
                            .ok_or_else(|| Unsupported::new("an actor field", at))?
                            .to_owned();
                        let actor = Box::new(self.hole_source(b, env, base, at, held)?);
                        return Ok(Found::Source(Source::ActorField { actor, field }));
                    }
                    _ => return Ok(Found::Source(self.fixed(e, env, base)?)),
                };
                match self.find_source(b, env, base, at, held)? {
                    Found::Local(v) => return Ok(Found::Local(self.project(v, seg, at)?)),
                    Found::Source(b) => Source::Step {
                        base: Box::new(b),
                        step,
                    },
                }
            }
            // A table's subscript reads its one row (table.rs).
            ExprKind::Index { base: b, index } => match b.kind {
                ExprKind::Name(Name::Table(t)) => Source::Row {
                    table: t,
                    index: Box::new(self.hole_source(index, env, base, at, held)?),
                },
                _ => {
                    let b = self.find_source(b, env, base, at, held)?;
                    let index = self.hole_source(index, env, base, at, held)?;
                    match (b, index) {
                        // An element of a local's array or ring at an index
                        // known now. A pool parameter's slot is read when
                        // shown, and an index read when shown keeps the
                        // whole local.
                        (Found::Local(v @ (Val::Array(_) | Val::Ring(_))), Source::Fixed(i)) => {
                            let i = i.int(at)?;
                            return Ok(Found::Local(self.element(v, i, at)?));
                        }
                        (b, index) => Source::Step {
                            base: Box::new(self.settle_found(b, env, at, held)?),
                            step: Step::Index(Box::new(index)),
                        },
                    }
                }
            },
            _ => self.fixed(e, env, base)?,
        };
        Ok(Found::Source(source))
    }

    /// `e`'s value now, kept as a stored hole's source.
    fn fixed(&mut self, e: &'a Expr, env: &mut Env, base: usize) -> R<Source> {
        Ok(Source::Fixed(Box::new(self.value(e, env, base)?)))
    }
}
