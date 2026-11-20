//! A `text` value and how it is shown (03 ▸ Templates).
//!
//! A text is a literal's glyphs or a template. A template shown at once
//! (the operand of `text … at`, `say` or a menu item, draw.rs ▸ glyphs)
//! evaluates its holes there; anywhere else it is stored. A stored
//! template's hole that names a local or a parameter, directly or as an
//! index, takes the part of that value its path reaches when stored
//! (rulings ▸ Ninety-second round 1, question 597 (1) (b); text_store.rs),
//! every text in it copied as the glyphs it shows then (Ninety-third round
//! 1, question 603 (a); text_copies.rs); any other hole keeps its source
//! and is read when the text is shown: a top-level `var`, an owner's field, an actor's
//! field, a table cell, and every index that is not a local or a parameter
//! (round 4, question 602 (b)). A constant or a member cannot change, so
//! its value is kept. A hole of type `text` shows that text; a number
//! shows in decimal, by its format; an enum member, `Dir`'s included, or a
//! table's row by its name.

use ldh_ir::ast::{Conversion, EnumId, Expr, Glyph, Glyphs, KindId, TableId, Type};

use crate::error::{DebugCheck, R, Unsupported};
use crate::exec::Exec;
use crate::place::{PlaceRef, Root, Seg};
use crate::text_format::{HOLE_FORMAT, NAMED_GLYPH, Shown, Sink};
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
    /// A value taken when the template was stored: the part of a local's
    /// or a parameter's its path reaches, every text in it its glyphs then
    /// (text_copies.rs), a
    /// constant's, a member's.
    Fixed(Box<Val>),
    /// A stored place, read when shown; `tag` names the actor or scene an
    /// owner's field belongs to, so a read once it is gone stops the run.
    Place { root: Root, tag: Option<Tag> },
    /// The field `field` of the actor `actor` gives when shown.
    ActorField { actor: Box<Source>, field: String },
    /// Row `index` of table `table`, its index read when shown: the row's
    /// record, made from ROM.
    Row { table: TableId, index: Box<Source> },
    /// The one actor of a single kind alive when shown: `P` in `"{P.hp}"`
    /// names the single spawned since, as `P.hp` does anywhere (03 ▸
    /// Templates).
    Single(KindId),
    /// What `value` gives when shown, converted as `conversion` says from
    /// type `from` to `to`: the checker's inserted conversions (an index
    /// fitted to an integer, chains.rs ▸ index_value) keep a live source
    /// live.
    Convert {
        conversion: Conversion,
        from: Box<Type>,
        to: Box<Type>,
        value: Box<Source>,
    },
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
    /// An `fx` or a `px`: its shortest decimal, or `.N` places (question
    /// 789).
    Fixed,
    /// `true` or `false` (question 789).
    Bool,
    Text,
    /// An enum member, `Dir`'s included, or a table's row: by its name
    /// (03 ▸ Templates ▸ Formats).
    Name(Named),
    /// A tile, a frame, an animation, a record, …: not drawn yet.
    Other,
}

/// What a named hole's value names a member of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    Enum(EnumId),
    Dir,
    Row(TableId),
}

/// The members of `Dir`, by tag (ldh-ir's printer's order).
const DIR_MEMBERS: [&str; 4] = ["up", "down", "left", "right"];

impl HoleKind {
    pub fn of(ty: &Type) -> HoleKind {
        match ty {
            Type::Scalar(s) if s.integer() => HoleKind::Integer,
            Type::Scalar(s) if s.fixed() => HoleKind::Fixed,
            Type::Scalar(_) => HoleKind::Bool,
            Type::Index(..) => HoleKind::Integer,
            Type::Text => HoleKind::Text,
            Type::Enum(e) => HoleKind::Name(Named::Enum(*e)),
            Type::Dir => HoleKind::Name(Named::Dir),
            Type::Row(t, _) => HoleKind::Name(Named::Row(*t)),
            _ => HoleKind::Other,
        }
    }
}

/// What a hole the interpreter does not draw yet stops with. A name (an
/// enum's, `Dir`'s or a row's) with a format no longer reaches it from a
/// checked program (D-HOLE-FORMAT, question 890 (b)); the arm stays as the
/// stop for any kind this reader has no case for.
pub const HOLE_KIND: &str = "a text hole of this type";
/// The stops of a text the renderer cannot draw yet, which a run with no
/// `display` in its record does not queue rather than stop on (draw.rs ▸
/// text_glyphs).
pub(crate) const UNDRAWN: [&str; 3] = [HOLE_KIND, HOLE_FORMAT, NAMED_GLYPH];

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
    /// What stored source `s` names now: its indexes read, an actor's
    /// field found, a table's row made.
    fn resolve(&mut self, s: &Source, env: &mut Env, at: &str) -> R<Got> {
        Ok(match s {
            Source::Fixed(v) => Got::Value((**v).clone()),
            Source::Place { root, tag } => {
                if let Some(tag) = tag {
                    self.still_there(tag)?;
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
            Source::Single(k) => Got::Value(Val::Actor(Some(self.single(k.index())?))),
            Source::Convert {
                conversion,
                from,
                to,
                value,
            } => {
                let v = self.source_value(value, env, at)?;
                Got::Value(self.convert(*conversion, v, from, to, at)?)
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
    pub(crate) fn project(&mut self, v: Val, seg: Seg, at: &str) -> R<Val> {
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

    /// The glyphs text `t` shows now, its stored holes read, as far as
    /// one past `room` ([`Shown`]).
    pub(crate) fn render(
        &mut self,
        t: &Text,
        env: &mut Env,
        at: &str,
        room: usize,
    ) -> R<Vec<char>> {
        let mut out = Shown::new(room);
        self.render_into(t, env, at, &mut Vec::new(), &mut out)?;
        out.done()
    }

    /// Text `t`'s pieces onto `out`, its stored holes read now, `open` the
    /// places whose texts are being read, so one reached again is the
    /// `text_shows_itself` check. Nothing past `out`'s room is read.
    pub(crate) fn render_into<S: Sink>(
        &mut self,
        t: &Text,
        env: &mut Env,
        at: &str,
        open: &mut Vec<PlaceRef>,
        out: &mut S,
    ) -> R<()> {
        for part in &t.0 {
            if out.full() {
                break;
            }
            match part {
                TextPart::Glyphs(g) => out.glyphs(g, at)?,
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
    fn render_hole<S: Sink>(
        &mut self,
        source: &Source,
        kind: HoleKind,
        format: Option<&str>,
        env: &mut Env,
        at: &str,
        open: &mut Vec<PlaceRef>,
        out: &mut S,
    ) -> R<()> {
        if out.full() {
            return Ok(());
        }
        // A copied value is shown where it is kept, not cloned: a clone of
        // a nested text at every level costs its whole depth again.
        if let Source::Fixed(v) = source {
            return self.show_hole(v, kind, format, env, at, open, out);
        }
        match self.resolve(source, env, at)? {
            Got::Value(v) => self.show_hole(&v, kind, format, env, at, open, out),
            Got::Place(place) => {
                if open.contains(&place) {
                    return Err(DebugCheck::TextShowsItself.into());
                }
                let v = self.read(&place, env, at)?;
                // `open` holds the text places read above this one, each a
                // level below the outermost text shown, which no place
                // names: a text read here is level `open.len() + 2`.
                let limit = ldh_tables::MAX_TEXT_DEPTH;
                let nests =
                    matches!((kind, &v), (HoleKind::Text, Val::Text(_))) && format.is_none();
                if nests && open.len() + 2 > usize::from(limit) {
                    return Err(DebugCheck::TextTooDeep { limit }.into());
                }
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
    fn still_there(&self, tag: &Tag) -> R<()> {
        match *tag {
            Tag::Actor(r) => {
                if self.world.resolve(r)?.is_none() {
                    return Err(DebugCheck::DeadActor.into());
                }
            }
            Tag::Scene(k) if k != self.world.scene_index => {
                return Err(DebugCheck::SceneNotCurrent.into());
            }
            Tag::Scene(_) => {}
        }
        Ok(())
    }

    /// A hole's value `v` shown by its kind and format onto `out`; a text
    /// is shown in turn, a level deeper.
    #[allow(clippy::too_many_arguments)]
    fn show_hole<S: Sink>(
        &mut self,
        v: &Val,
        kind: HoleKind,
        format: Option<&str>,
        env: &mut Env,
        at: &str,
        open: &mut Vec<PlaceRef>,
        out: &mut S,
    ) -> R<()> {
        match (kind, v) {
            (HoleKind::Text, Val::Text(t)) if format.is_none() => {
                self.deeper(crate::depth::TEXT_WEIGHT, at)?;
                let shown = self.render_into(t, env, at, open, out);
                self.shallower(crate::depth::TEXT_WEIGHT);
                shown
            }
            (HoleKind::Name(of), Val::Num(n)) if format.is_none() => {
                match self.member_name(of, n.raw()) {
                    Some(name) => out.glyphs(&Glyphs(name.chars().map(Glyph::Char).collect()), at),
                    None => out.value(v, HoleKind::Other, format, at),
                }
            }
            _ => out.value(v, kind, format, at),
        }
    }

    /// The name of member or row `raw` of `of`: None for a row written
    /// with no name, or a value past the members.
    fn member_name(&self, of: Named, raw: i64) -> Option<&str> {
        let i = usize::try_from(raw).ok()?;
        match of {
            Named::Enum(e) => self.model.typed.enums[e.index()]
                .members
                .get(i)
                .map(String::as_str),
            Named::Dir => DIR_MEMBERS.get(i).copied(),
            Named::Row(t) => self.model.typed.tables[t.index()]
                .rows
                .get(i)?
                .name
                .as_deref(),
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
        out: &mut Shown,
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
