//! A `text` value and how it is shown (03 ▸ Templates).
//!
//! A text is a literal's glyphs or a template. A template shown at once
//! (the operand of `text … at`, `say` or a menu item, draw.rs ▸ glyphs)
//! evaluates its holes there; anywhere else it is stored. A stored
//! template's hole that names a local or a parameter, directly or as an
//! index, takes that value when stored (rulings ▸ Ninety-second round 1,
//! question 597 (1) (b)); any other hole keeps its source and is read when
//! the text is shown: a top-level `var`, an owner's field, an actor's
//! field, a table cell, and every index that is not a local or a parameter
//! (round 4, question 602 (b)). A constant or a member cannot change, so
//! its value is kept. A hole of type `text` shows that text; a number
//! shows in decimal, by its format.

use ldh_ir::ast::{Expr, ExprKind, Glyph, Glyphs, Name, TableId, TemplatePart, Type};

use crate::error::{DebugCheck, R, Unsupported};
use crate::exec::Exec;
use crate::memory::OwnerId;
use crate::place::{PlaceRef, Root, Seg};
use crate::trail::Env;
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
    /// A value taken when the template was stored: a local's or a
    /// parameter's, a constant's, a member's.
    Fixed(Box<Val>),
    /// A stored place, read when shown; `tag` names the actor or scene an
    /// owner's field belongs to, so a read once it is gone stops the run.
    Place { root: Root, tag: Option<Tag> },
    /// The field `field` of the actor `actor` gives when shown.
    ActorField { actor: Box<Source>, field: String },
    /// Row `index` of table `table`, its index read when shown: the row's
    /// record, made from ROM.
    Row { table: TableId, index: Box<Source> },
    /// A step into what `base` gives, an index read when shown.
    Step { base: Box<Source>, step: Step },
}

/// One step of a stored hole's path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    X,
    Y,
    /// A record's field, by its position.
    Field(usize),
    Index(Box<Source>),
}

/// What a stored hole's place belongs to, when it can be gone by the time
/// the text is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag {
    /// An actor's own field, by the reference that named the actor: a slot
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
/// A stored template whose hole names a scene's field, shown while
/// another scene runs, which D-SCENE-NOT-CURRENT refuses where the checker
/// sees it (03 ▸ Naming a scene's field, Revision 208).
const SCENE_GONE: &str = "a scene's field while another scene runs";
/// A text whose holes reach its own place again, which would show without
/// end (rulings ▸ Ninety-second round 2, question 597 (2)).
pub const SHOWS_ITSELF: &str = "a text that shows itself through its holes";
/// What a named glyph stops as: the interpreter's cells hold characters,
/// and no font's names reach it yet.
const NAMED_GLYPH: &str = "a named glyph (`\\g{name}`)";

impl Text {
    pub fn literal(g: &Glyphs) -> Text {
        Text(vec![TextPart::Glyphs(g.clone())])
    }
}

/// A stored hole resolved when shown: a place still to read, or a value.
enum Got {
    Place(PlaceRef),
    Value(Val),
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

    /// A stored hole's source: a local's or a parameter's value, a
    /// constant's or a member's, taken now; any other place kept, with its
    /// path, to be read when the text is shown (a top-level template may
    /// name a `var` that starts after it, and an index out of range stops
    /// there). Bounded by the hole's own nesting, which the parser limits.
    fn hole_source(&mut self, e: &'a Expr, env: &mut Env, base: usize, at: &str) -> R<Source> {
        match &e.kind {
            // Named before its scene is current, or after.
            ExprKind::Name(Name::SceneField(s, f)) => Ok(Source::Place {
                root: Root::Field(OwnerId::Scene, self.model.scenes[s.index()].position(*f)),
                tag: Some(Tag::Scene(s.index())),
            }),
            // An `inout` parameter is read through to the caller's place.
            ExprKind::Name(Name::Local(_) | Name::Param(_)) => self.fixed(e, env, base),
            ExprKind::Name(n) => match self.name_place(*n, env, base, at)? {
                Some(p) => {
                    let tag = match p.root {
                        Root::Field(OwnerId::Actor { group, slot }, _) => {
                            Some(Tag::Actor(self.world.reference(group, slot)))
                        }
                        Root::Field(OwnerId::Scene, _) => Some(Tag::Scene(self.world.scene_index)),
                        _ => None,
                    };
                    Ok(Source::Place { root: p.root, tag })
                }
                None => self.fixed(e, env, base),
            },
            ExprKind::Field { base: b, field } => {
                let step = match &b.ty {
                    Type::V2 | Type::Vel2 if field.index() == 0 => Step::X,
                    Type::V2 | Type::Vel2 => Step::Y,
                    Type::Record(_) => Step::Field(field.index()),
                    // A row reads its row record's field (03 ▸ Tables).
                    Type::Row(t, _) => {
                        let index = Box::new(self.hole_source(b, env, base, at)?);
                        return Ok(Source::Step {
                            base: Box::new(Source::Row { table: *t, index }),
                            step: Step::Field(field.index()),
                        });
                    }
                    Type::Kind(_) | Type::Protocol(_) => {
                        let field = self
                            .actor_field_name(&b.ty, *field)
                            .ok_or_else(|| Unsupported::new("an actor field", at))?
                            .to_owned();
                        let actor = Box::new(self.hole_source(b, env, base, at)?);
                        return Ok(Source::ActorField { actor, field });
                    }
                    _ => return self.fixed(e, env, base),
                };
                let b = Box::new(self.hole_source(b, env, base, at)?);
                Ok(Source::Step { base: b, step })
            }
            // A table's subscript reads its one row (table.rs).
            ExprKind::Index { base: b, index } => match b.kind {
                ExprKind::Name(Name::Table(t)) => Ok(Source::Row {
                    table: t,
                    index: Box::new(self.hole_source(index, env, base, at)?),
                }),
                _ => {
                    let b = Box::new(self.hole_source(b, env, base, at)?);
                    let index = Box::new(self.hole_source(index, env, base, at)?);
                    Ok(Source::Step {
                        base: b,
                        step: Step::Index(index),
                    })
                }
            },
            _ => self.fixed(e, env, base),
        }
    }

    /// `e`'s value now, kept as a stored hole's source.
    fn fixed(&mut self, e: &'a Expr, env: &mut Env, base: usize) -> R<Source> {
        Ok(Source::Fixed(Box::new(self.value(e, env, base)?)))
    }

    /// What stored source `s` names now: its indexes read, an actor's
    /// field found, a table's row made.
    fn resolve(&mut self, s: &Source, env: &mut Env, at: &str) -> R<Got> {
        Ok(match s {
            Source::Fixed(v) => Got::Value((**v).clone()),
            Source::Place { root, tag } => {
                if let Some(tag) = tag {
                    self.still_there(tag, at)?;
                }
                Got::Place(PlaceRef {
                    root: *root,
                    path: Vec::new(),
                })
            }
            Source::ActorField { actor, field } => match self.source_value(actor, env, at)? {
                Val::Actor(Some(r)) => Got::Place(PlaceRef {
                    root: self.actor_field(r, field, at)?,
                    path: Vec::new(),
                }),
                Val::Actor(None) => return Err(DebugCheck::DeadActor.into()),
                _ => return Err(Unsupported::new(MISTYPED, at).into()),
            },
            Source::Row { table, index } => {
                let i = self.source_value(index, env, at)?.int(at)?;
                Got::Value(self.table_row(*table, i, at)?)
            }
            Source::Step { base, step } => {
                let got = self.resolve(base, env, at)?;
                let seg = match step {
                    Step::X => Seg::X,
                    Step::Y => Seg::Y,
                    Step::Field(i) => Seg::Field(*i),
                    Step::Index(i) => Seg::Index(self.source_value(i, env, at)?.int(at)?),
                };
                match got {
                    Got::Place(p) => Got::Place(p.then(seg)),
                    Got::Value(v) => Got::Value(self.project(v, seg, at)?),
                }
            }
        })
    }

    /// The value stored source `s` gives now.
    fn source_value(&mut self, s: &Source, env: &mut Env, at: &str) -> R<Val> {
        match self.resolve(s, env, at)? {
            Got::Place(p) => self.read(&p, env, at),
            Got::Value(v) => Ok(v),
        }
    }

    /// Step `seg` into value `v`.
    fn project(&mut self, v: Val, seg: Seg, at: &str) -> R<Val> {
        match (v, seg) {
            (Val::Vec2(x, _), Seg::X) => Ok(Val::Num(x)),
            (Val::Vec2(_, y), Seg::Y) => Ok(Val::Num(y)),
            (Val::Record(mut fields), Seg::Field(i)) if i < fields.len() => {
                Ok(fields.swap_remove(i))
            }
            (v, Seg::Index(i)) => self.element(v, i, at),
            _ => Err(Unsupported::new(MISTYPED, at).into()),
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
                } => self.render_hole(source, *kind, format.as_deref(), env, at, open, out)?,
            }
        }
        Ok(())
    }

    /// A stored hole shown onto `out`: its source read now.
    #[allow(clippy::too_many_arguments)]
    fn render_hole(
        &mut self,
        source: &Source,
        kind: HoleKind,
        format: Option<&str>,
        env: &mut Env,
        at: &str,
        open: &mut Vec<PlaceRef>,
        out: &mut Vec<char>,
    ) -> R<()> {
        match self.resolve(source, env, at)? {
            Got::Value(v) => self.show_hole(&v, kind, format, env, at, open, out),
            Got::Place(place) => {
                if open.contains(&place) {
                    return Err(Unsupported::new(SHOWS_ITSELF, at).into());
                }
                let v = self.read(&place, env, at)?;
                open.push(place);
                let shown = self.show_hole(&v, kind, format, env, at, open, out);
                open.pop();
                shown
            }
        }
    }

    /// Whether an owner's field is still what `tag` says it was stored
    /// as: an actor still in its slot, a scene's field while its scene
    /// runs.
    fn still_there(&self, tag: &Tag, at: &str) -> R<()> {
        match *tag {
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
