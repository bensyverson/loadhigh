//! A `text` value and how it is shown (03 ▸ Templates).
//!
//! A text is a literal's glyphs or a template. A template shown at once
//! (the operand of `text … at`, `say` or a menu item, draw.rs ▸ glyphs)
//! evaluates its holes there; anywhere else it is stored, and a stored
//! template keeps its holes' sources, never their values: a hole that names
//! a place (a `var`, a field, a local, an element, an actor's field) keeps
//! the place, its indexes evaluated when stored, and is read when the text
//! is shown; any other hole the checker lets a stored template hold (a
//! constant, a member, a table cell) is ROM and keeps its value. A hole of
//! type `text` shows that text; a number shows in decimal, by its format.

use ldh_ir::ast::{Expr, ExprKind, Glyph, Glyphs, Name, TemplatePart, Type};

use crate::error::{DebugCheck, R, Unsupported};
use crate::exec::Exec;
use crate::memory::OwnerId;
use crate::place::{PlaceRef, Root, Seg};
use crate::trail::{Birth, Env, TrailLabel};
use crate::value::{ActorRef, MISTYPED, Val};

/// A text: its pieces in order. The empty text is a `text` place's zero.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Text(pub Vec<TextPart>);

/// One piece of a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextPart {
    Glyphs(Glyphs),
    Hole {
        source: Source,
        kind: HoleKind,
        format: Option<String>,
    },
}

/// Where a stored hole's value comes from when the text is shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// A place, read when shown; `tag` names the binding or scene a
    /// local's or a scene field's place belongs to, so a read once it is
    /// gone stops the run.
    Place { place: PlaceRef, tag: Option<Tag> },
    /// A value that cannot change: a constant's, a member's, a table
    /// cell's.
    Fixed(Box<Val>),
}

/// What a stored hole's place belongs to, when it can be gone by the time
/// the text is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag {
    /// A local or parameter: the trail it was stored in and its binding
    /// there, which a later binding at the same index never is (review
    /// rv110 F1).
    Local {
        owner: OwnerId,
        label: Option<TrailLabel>,
        birth: Birth,
    },
    /// An actor's field, by the reference that named the actor: a slot
    /// reused by a new member is a stale reference (review rv110 F2).
    Actor(ActorRef),
    /// A scene's field, by the scene's index: a top-level template may
    /// name one before its scene is current (03 ▸ Naming a scene's field,
    /// Revision 206).
    Scene(usize),
}

/// How a hole shows, from its expression's type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoleKind {
    /// An integer or a typed index, in decimal.
    Integer,
    Text,
    /// An enum member's or a row's name, a fixed-point value: not drawn
    /// yet.
    Other,
}

impl HoleKind {
    pub fn of(ty: &Type) -> HoleKind {
        match ty {
            Type::Scalar(s) if s.integer() => HoleKind::Integer,
            Type::Index(..) => HoleKind::Integer,
            Type::Text => HoleKind::Text,
            _ => HoleKind::Other,
        }
    }
}

/// What a hole the interpreter does not draw yet stops with.
pub const HOLE_KIND: &str = "a text hole of this type";
const HOLE_FORMAT: &str = "a text hole's format the interpreter does not draw";
/// A stored template whose hole names a local or parameter, shown after
/// that binding ended (a `fn` returned it), or by another trail: the place
/// it names is gone, which 03 ▸ Templates does not say what to do with.
pub const LOCAL_ENDED: &str =
    "a stored template shown after the local or parameter in its hole ended";
/// A stored template whose hole names a scene's field, shown while
/// another scene runs, which D-SCENE-NOT-CURRENT refuses where the checker
/// sees it (03 ▸ Naming a scene's field, Revision 208).
const SCENE_GONE: &str = "a scene's field while another scene runs";
/// A text whose holes reach its own place again, which would show without
/// end.
pub const SHOWS_ITSELF: &str = "a text that shows itself through its holes";
/// What a named glyph stops as: the interpreter's cells hold characters,
/// and no font's names reach it yet.
const NAMED_GLYPH: &str = "a named glyph (`\\g{name}`)";

impl Text {
    pub fn literal(g: &Glyphs) -> Text {
        Text(vec![TextPart::Glyphs(g.clone())])
    }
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
        for p in parts {
            out.push(match p {
                TemplatePart::Text(g) => TextPart::Glyphs(g.clone()),
                TemplatePart::Hole { value, format } => TextPart::Hole {
                    source: self.hole_source(value, env, base, at)?,
                    kind: HoleKind::of(&value.ty),
                    format: format.clone(),
                },
            });
        }
        Ok(Val::Text(Text(out)))
    }

    /// A stored hole's source: its place, not read until the text is
    /// shown (a top-level template may name a `var` that starts after it,
    /// and an index out of range stops there), or its value when it names
    /// no place.
    fn hole_source(&mut self, e: &'a Expr, env: &mut Env, base: usize, at: &str) -> R<Source> {
        let Some(place) = self.hole_place(e, env, base, at)? else {
            return Ok(Source::Fixed(Box::new(self.value(e, env, base)?)));
        };
        let tag = match place.root {
            Root::Local(i) => Some(Tag::Local {
                owner: self.owner,
                label: self.label,
                birth: env.slots[i].2,
            }),
            Root::Field(OwnerId::Actor { group, slot }, _) => {
                Some(Tag::Actor(self.world.reference(group, slot)))
            }
            Root::Field(OwnerId::Scene, _) => Some(Tag::Scene(match base_name(e) {
                Some(Name::SceneField(s, _)) => s.index(),
                _ => self.world.scene_index,
            })),
            _ => None,
        };
        Ok(Source::Place { place, tag })
    }

    /// The place hole `e` names, or None for a value no place holds.
    fn hole_place(
        &mut self,
        e: &'a Expr,
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<Option<PlaceRef>> {
        match &e.kind {
            // Named before its scene is current, or after.
            ExprKind::Name(Name::SceneField(s, f)) => Ok(Some(PlaceRef {
                root: Root::Field(OwnerId::Scene, self.model.scenes[s.index()].position(*f)),
                path: Vec::new(),
            })),
            ExprKind::Name(n) => self.name_place(*n, env, base, at),
            ExprKind::Field { base: b, field } => match &b.ty {
                Type::V2 | Type::Vel2 => {
                    let seg = if field.index() == 0 { Seg::X } else { Seg::Y };
                    Ok(self.hole_place(b, env, base, at)?.map(|p| p.then(seg)))
                }
                Type::Record(_) => Ok(self
                    .hole_place(b, env, base, at)?
                    .map(|p| p.then(Seg::Field(field.index())))),
                Type::Kind(_) | Type::Protocol(_) => {
                    let r = match self.value(b, env, base)? {
                        Val::Actor(Some(r)) => r,
                        Val::Actor(None) => return Err(DebugCheck::DeadActor.into()),
                        _ => return Err(Unsupported::new(MISTYPED, at).into()),
                    };
                    let name = self
                        .actor_field_name(&b.ty, *field)
                        .ok_or_else(|| Unsupported::new("an actor field", at))?;
                    Ok(Some(PlaceRef {
                        root: self.actor_field(r, name, at)?,
                        path: Vec::new(),
                    }))
                }
                // A row's field is ROM.
                _ => Ok(None),
            },
            ExprKind::Index { base: b, index } => match self.hole_place(b, env, base, at)? {
                Some(p) => {
                    let i = self.value(index, env, base)?.int(at)?;
                    Ok(Some(p.then(Seg::Index(i))))
                }
                None => Ok(None),
            },
            _ => Ok(None),
        }
    }

    /// The glyphs text `t` shows now, its stored holes read.
    pub(crate) fn render(&mut self, t: &Text, env: &mut Env, at: &str) -> R<Vec<char>> {
        let mut out = Vec::new();
        self.render_into(t, env, at, &mut Vec::new(), &mut out)?;
        Ok(out)
    }

    /// [`Exec::render`], `open` the places whose texts are being shown, so
    /// one reached again is the [`SHOWS_ITSELF`] stop.
    fn render_into(
        &mut self,
        t: &Text,
        env: &mut Env,
        at: &str,
        open: &mut Vec<PlaceRef>,
        out: &mut Vec<char>,
    ) -> R<()> {
        for part in &t.0 {
            match part {
                TextPart::Glyphs(g) => out.extend(chars(g, at)?),
                TextPart::Hole {
                    source,
                    kind,
                    format,
                } => {
                    let fmt = format.as_deref();
                    match source {
                        Source::Fixed(v) => self.show_hole(v, *kind, fmt, env, at, open, out)?,
                        Source::Place { place, tag } => {
                            if let Some(tag) = tag {
                                self.still_there(tag, place, env, at)?;
                            }
                            if open.contains(place) {
                                return Err(Unsupported::new(SHOWS_ITSELF, at).into());
                            }
                            let v = self.read(place, env, at)?;
                            open.push(place.clone());
                            let shown = self.show_hole(&v, *kind, fmt, env, at, open, out);
                            open.pop();
                            shown?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Whether `place` still is what `tag` says it was stored as: a local
    /// still bound in the trail it was stored in, an actor still in its
    /// slot, a scene's field while its scene runs.
    fn still_there(&self, tag: &Tag, place: &PlaceRef, env: &Env, at: &str) -> R<()> {
        match *tag {
            Tag::Local {
                owner,
                label,
                birth,
            } => {
                let bound = matches!(place.root, Root::Local(i)
                    if owner == self.owner
                        && label == self.label
                        && env.slots.get(i).is_some_and(|s| s.2 == birth));
                if !bound {
                    return Err(Unsupported::new(LOCAL_ENDED, at).into());
                }
            }
            Tag::Actor(r) => {
                if self.world.resolve(r)?.is_none() {
                    return Err(DebugCheck::DeadActor.into());
                }
            }
            Tag::Scene(k) if k != self.world.scene_index => {
                return Err(Unsupported::new(SCENE_GONE, at).into());
            }
            Tag::Scene(_) => {}
        }
        Ok(())
    }

    /// A hole's value `v` shown by its kind and format onto `out`; a text
    /// is shown in turn, a level deeper.
    #[allow(clippy::too_many_arguments)]
    fn show_hole(
        &mut self,
        v: &Val,
        kind: HoleKind,
        format: Option<&str>,
        env: &mut Env,
        at: &str,
        open: &mut Vec<PlaceRef>,
        out: &mut Vec<char>,
    ) -> R<()> {
        match (kind, v) {
            (HoleKind::Integer, Val::Num(n)) => {
                out.extend(number(n.raw(), format, at)?.chars());
                Ok(())
            }
            (HoleKind::Text, Val::Text(t)) if format.is_none() => {
                self.deeper(crate::depth::FORM_WEIGHT, at)?;
                let shown = self.render_into(t, env, at, open, out);
                self.shallower(crate::depth::FORM_WEIGHT);
                shown
            }
            _ => Err(Unsupported::new(HOLE_KIND, at).into()),
        }
    }

    /// A hole of a template shown at once: its value evaluated now and
    /// shown by its type and format.
    pub(crate) fn show_now(
        &mut self,
        value: &'a Expr,
        format: Option<&str>,
        env: &mut Env,
        base: usize,
        at: &str,
        out: &mut Vec<char>,
    ) -> R<()> {
        let v = self.value(value, env, base)?;
        self.show_hole(
            &v,
            HoleKind::of(&value.ty),
            format,
            env,
            at,
            &mut Vec::new(),
            out,
        )
    }
}

/// The name at the base of hole `e`'s field path.
fn base_name(e: &Expr) -> Option<Name> {
    let mut at = e;
    loop {
        match &at.kind {
            ExprKind::Name(n) => return Some(*n),
            ExprKind::Field { base, .. } | ExprKind::Index { base, .. } => at = base,
            _ => return None,
        }
    }
}

impl PlaceRef {
    fn then(mut self, seg: Seg) -> PlaceRef {
        self.path.push(seg);
        self
    }
}

/// An integer in decimal by its format (03 ▸ Templates ▸ Formats): none
/// for its digits, `+` signed, `N` right-aligned in N cells, `0N`
/// zero-padded to N after its sign; a wider number keeps every digit.
fn number(raw: i64, format: Option<&str>, at: &str) -> R<String> {
    let Some(f) = format else {
        return Ok(raw.to_string());
    };
    if f == "+" {
        return Ok(format!("{raw:+}"));
    }
    let width = |s: &str| {
        s.parse::<usize>()
            .ok()
            .filter(|_| s.bytes().all(|b| b.is_ascii_digit()))
    };
    match (f.strip_prefix('0'), width(f)) {
        (Some(rest), _) if !rest.is_empty() => match width(rest) {
            Some(w) => Ok(format!("{raw:0w$}")),
            None => Err(Unsupported::new(HOLE_FORMAT, at).into()),
        },
        (_, Some(w)) => Ok(format!("{raw:>w$}")),
        _ => Err(Unsupported::new(HOLE_FORMAT, at).into()),
    }
}

/// The characters glyphs `g` draw, one a glyph, its escapes already read
/// by the checker; a named glyph is not drawn yet.
pub(crate) fn chars(g: &Glyphs, at: &str) -> R<Vec<char>> {
    g.0.iter()
        .map(|g| match g {
            Glyph::Char(c) => Ok(*c),
            Glyph::Named(_) => Err(Unsupported::new(NAMED_GLYPH, at).into()),
        })
        .collect()
}
