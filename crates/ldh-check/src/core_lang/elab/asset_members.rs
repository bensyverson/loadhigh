//! A sprite's frames and animations and a tileset's tile kinds as values
//! (03 ▸ Tile kinds and frames are values typed by their asset):
//! `hero.idle` is a `Frame(hero)`, `hero.walk` an `Anim(hero)` and
//! `level_tiles.wall` a `Tile(level_tiles)`, each by its index in its
//! asset's declaration (`AssetDecl::members`, `anims`). A sprite part
//! (04 §7 ▸ Sprite parts) is not built here.

use std::collections::HashMap;

use ldh_ir::ast::{AnimIx, AssetId, Expr as Typed, ExprKind as TKind, Origin, Type};
use ldh_syntax::Parse;
use ldh_syntax::ast::ItemKind;

use super::super::tree::Ident;
use super::{Decls, Elab, Val};
use crate::parts::{Look, PENDING};
use crate::ty::AssetKind;

/// Each asset member's index, by asset and name ([`Decls::member_index`]).
#[derive(Default)]
pub(crate) struct MemberIndex<'a> {
    /// Each frame's or tile kind's index in [`Decls::members`]: a name
    /// listed twice is its first index.
    frames: HashMap<(&'a str, &'a str), usize>,
    /// Each animation's index among its sprite's, in
    /// stmt_forms.rs ▸ anim_names's order (by name).
    anims: HashMap<(&'a str, &'a str), AnimIx>,
}

impl MemberIndex<'_> {
    /// Frame or tile kind `m` of asset `a`: its index.
    pub fn member(&self, a: &str, m: &str) -> Option<usize> {
        self.frames.get(&(a, m)).copied()
    }

    /// Animation `m` of sprite `a`: its index.
    pub fn anim(&self, a: &str, m: &str) -> Option<AnimIx> {
        self.anims.get(&(a, m)).copied()
    }
}

impl<'a> Decls<'a, '_> {
    /// These declarations with `files`' sprites' frames and tilesets'
    /// kinds.
    pub fn with_assets(mut self, files: &'a [Parse]) -> Self {
        let mut members: HashMap<&'a str, Vec<&'a str>> = HashMap::new();
        // Each sfx by name, whether its first declaration is a tone.
        let mut sfx: HashMap<&'a str, bool> = HashMap::new();
        for parse in files {
            for item in parse.file().items() {
                if let (ItemKind::Sfx, Some(name)) = (item.kind, item.name()) {
                    sfx.entry(name.text)
                        .or_insert_with(|| item.sfx_tone().is_some());
                }
                if let (ItemKind::Picture, Some(name)) = (item.kind, item.name())
                    && let Some(tiles) = super::asset_forms::picture_tiles_of(
                        ldh_syntax::ast::Node::new(item.syntax(), item.source_text()),
                    )
                {
                    // The first declaration's, as a sprite's frames are.
                    self.picture_tiles.entry(name.text).or_insert(tiles);
                }
                if let (Some(c), Some(name)) = (item.canvas(), item.name())
                    && let Some(size) = super::asset_forms::canvas_size(&c)
                {
                    self.canvas_sizes.entry(name.text).or_insert(size);
                }
                if let (ItemKind::Sprite, Some(name)) = (item.kind, item.name()) {
                    // A name declared twice means its first declaration (03;
                    // review rv52 F3): a refused second sprite's frames never
                    // replace the first's.
                    members
                        .entry(name.text)
                        .or_insert_with(|| item.sprite_frames().iter().map(|n| n.text).collect());
                }
            }
        }
        // Today's checker's index of the game (tiles.rs), so both read one.
        let tiles = &self.syms.tiles;
        for (set, kinds) in tiles.tileset_kinds() {
            members.insert(set, kinds.clone());
        }
        let map_sets = tiles.map_tilesets().clone();
        // `.rev()`: a name listed twice keeps its first index, as the last
        // insert wins in a collect.
        let frames = members
            .iter()
            .flat_map(|(a, ms)| ms.iter().enumerate().rev().map(move |(i, m)| ((*a, *m), i)))
            .collect();
        let anims = self
            .syms
            .sprite_looks
            .keys()
            .flat_map(|s| {
                let names = super::stmt_forms::anim_names(self.syms, s);
                names
                    .into_iter()
                    .enumerate()
                    .map(move |(i, n)| ((*s, n), AnimIx(i as u32)))
            })
            .collect();
        self.member_index = MemberIndex { frames, anims };
        self.members = members;
        self.tones = sfx
            .into_iter()
            .filter(|(_, t)| *t)
            .map(|(n, _)| n)
            .collect();
        self.map_sets = map_sets;
        self
    }
}

impl<'a> Elab<'a, '_> {
    /// `a.m` for asset `a` of kind `kind`: a frame, animation or tile kind;
    /// D-UNKNOWN-NAME for a name the asset lacks.
    pub(super) fn asset_member(
        &mut self,
        origin: Origin,
        a: &str,
        kind: AssetKind,
        m: Ident<'a>,
        at: Origin,
    ) -> Val {
        let Some((id, _)) = self.decls.asset(a) else {
            let why = self.defect(origin, format!("an asset with no id: {a}"));
            return Val::unknown(origin, why);
        };
        let index = self.decls.member_index.member(a, m.text);
        let typed = |ty: Type, kind: TKind| Val::Typed(Typed { ty, origin, kind });
        let found = match (kind, index) {
            (AssetKind::Tiles, Some(i)) => u16::try_from(i)
                .ok()
                .map(|i| typed(Type::Tile(id), TKind::TileKind { set: id, kind: i })),
            (AssetKind::Sprite, _) => self.sprite_member(origin, id, a, m.text, index),
            _ => None,
        };
        if let Some(v) = found {
            return v;
        }
        // A part, `lead.hat`, or a parted sprite's `pending`.
        if kind == AssetKind::Sprite
            && let Some((name, ty)) = self.decls.sprite_part_member(a, id, m.text)
        {
            return typed(ty, TKind::Name(name));
        }
        // `hero.frames`, an array of the sprite's frames; a frame or an
        // animation of the name was found first.
        if kind == AssetKind::Sprite
            && m.text == "frames"
            && let Ok(n) = u32::try_from(self.decls.members.get(a).map_or(0, Vec::len))
        {
            let ty = Type::Array(Box::new(Type::Frame(id)), n);
            return typed(ty, TKind::Frames(id));
        }
        // `lead.Hat`, a part's enum, is a type (parts.rs).
        if kind == AssetKind::Sprite
            && let Some(why) = self.part_enum_as_value(origin, a, m)
        {
            return Val::unknown(origin, why);
        }
        if kind == AssetKind::Sprite {
            let why = self.sprite_lacks(origin, a, m, at);
            return Val::unknown(origin, why);
        }
        // An error path only: the list is cloned once, for the nearest names.
        let names = self.decls.members.get(a).cloned().unwrap_or_default();
        let near = crate::nearest::closest(m.text, names.iter().copied())
            .into_iter()
            .map(|n| format!("{a}.{n}"))
            .collect::<Vec<_>>();
        let why = self.unknown_named(&format!("{a}.{}", m.text), &near, at);
        Val::unknown(origin, why)
    }

    /// `a.m` at `origin`, `m` at `at`, where sprite `a` has no member `m`
    /// (rulings ▸ Forty-third round 1), moved from the walk (parts.rs ▸
    /// sprite_field, sprite_lacks; question 428 (c)): `pending` on a
    /// sprite without parts is D-UNKNOWN-NAME over `a.pending`, any other
    /// name D-UNKNOWN-FRAME at `m`. Kept whatever else is reported.
    pub(super) fn sprite_lacks(
        &mut self,
        origin: Origin,
        a: &str,
        m: Ident<'a>,
        at: Origin,
    ) -> super::Reported {
        let d = if m.text == PENDING {
            let whole = ldh_ir::ast::Span {
                start: origin.span.start,
                end: at.span.end,
            };
            self.catalog_also(
                ldh_diag::Code::UnknownName,
                Origin { span: whole, ..at },
                &[("name", &format!("{a}.{PENDING}"))],
            )
        } else {
            let span = self.span(at.file.0, at.span);
            crate::looks::unknown_look(
                self.decls.syms,
                span,
                a,
                crate::looks::Expected::Either,
                m.text,
            )
        };
        self.report_moved(vec![d]);
        super::Reported::issued()
    }

    /// Member `m` of sprite `a` (`id`), at frame `index` where it is one: a
    /// name that is both a frame and an animation is the frame (parts.rs ▸
    /// fill_sprite).
    pub(super) fn sprite_member(
        &mut self,
        origin: Origin,
        id: AssetId,
        a: &str,
        m: &str,
        index: Option<usize>,
    ) -> Option<Val> {
        let typed = |ty: Type, kind: TKind| Some(Val::Typed(Typed { ty, origin, kind }));
        match self.decls.syms.sprite_look_of(a, m)? {
            Look::Frame => {
                let frame = u16::try_from(index?).ok()?;
                typed(Type::Frame(id), TKind::Frame { sprite: id, frame })
            }
            Look::Anim => {
                let anim = self.decls.member_index.anim(a, m)?;
                typed(Type::Anim(id), TKind::Anim { sprite: id, anim })
            }
        }
    }
}
