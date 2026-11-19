//! What the code lowering addresses before trail shapes are known: the
//! program words, the `var`s and emit vectors (06 ▸ Memory layout, the
//! `var`s row), each owner's fields (patterns.md §8: the actor base, then
//! the kind's own fields), and which slot groups each scene's arm holds.

use std::collections::HashMap;

use ldh_ir::ast::{self, StmtKind};
use ldh_ir::lir::{self, Field, Symbol};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::composite::{Leaf, leaves, size};
use crate::model::Model;

/// The word holding a chosen scene map's handle.
pub(crate) const MAP_SHOWN: &str = "wMapShown";

/// The prefix of an `edits` map's log's word, before the map's name.
pub(crate) const EDIT_LOG: &str = "wEdits_";

/// The actor base's size (patterns.md §8: kind, gen, pos, frame, flip,
/// pal, visible, anim, anim_t).
pub(crate) const ACTOR_BASE: u16 = 14;

/// A root `Actor` field's offset in the base.
fn root_offset(r: ast::RootField) -> u16 {
    match r {
        ast::RootField::Pos => 2,
        ast::RootField::Frame => 8,
        ast::RootField::Flip => 9,
        ast::RootField::Pal => 10,
        ast::RootField::Visible => 11,
        ast::RootField::Anim => 12,
    }
}

/// A root `Actor` field's leaves in the base: `pos` two `px`.
pub(crate) fn root_leaves(r: ast::RootField) -> Vec<Leaf> {
    let one = |ty| {
        vec![Leaf {
            rel: 0,
            ty,
            path: String::new(),
            traced: true,
        }]
    };
    match r {
        ast::RootField::Pos => ["x", "y"]
            .iter()
            .enumerate()
            .map(|(i, axis)| Leaf {
                rel: 3 * i as u16,
                ty: Scalar::Px,
                path: format!(".{axis}"),
                traced: true,
            })
            .collect(),
        ast::RootField::Flip | ast::RootField::Visible => one(Scalar::Bool),
        ast::RootField::Frame | ast::RootField::Pal | ast::RootField::Anim => one(Scalar::U8),
    }
}

/// Where a field, `var` or scene field is kept: its first byte's offset
/// (or address) and its leaves (composite.rs).
#[derive(Clone, Debug)]
pub(crate) struct Slot {
    pub offset: u16,
    pub leaves: Vec<Leaf>,
}

impl Slot {
    /// The scalar a one-leaf slot holds; None for a record or vector.
    pub fn scalar(&self) -> Option<Scalar> {
        match self.leaves.as_slice() {
            [l] if l.path.is_empty() => Some(l.ty),
            _ => None,
        }
    }
}

/// A pool or a single actor's slot, before addresses.
#[derive(Clone, Debug)]
pub(crate) struct GroupSrc {
    pub kind: usize,
    pub pool: Option<ast::PoolId>,
    pub capacity: u16,
    pub scenes: Vec<usize>,
    pub first_index: usize,
}

pub(crate) struct Statics {
    /// Program words, vectors and `var`s, in address order.
    pub words: Vec<Symbol>,
    pub vars: HashMap<u32, Slot>,
    /// The `var`s as fields at their absolute addresses.
    pub var_fields: Vec<Field>,
    pub union_start: u16,
    /// Per kind, by field index.
    kind_fields: Vec<Vec<Slot>>,
    pub kind_lir_fields: Vec<Vec<Field>>,
    /// Per scene, by field index.
    pub scene_fields: Vec<Vec<Slot>>,
    pub scene_lir_fields: Vec<Vec<Field>>,
    pub groups: Vec<GroupSrc>,
    pub pooled: Vec<bool>,
    /// By callable: its K1 frame, or why it has none (frames.rs).
    pub frames: Vec<Result<crate::frames::Frame, String>>,
    /// Each task call site's frame, by the `await`s that reach it.
    pub task_frames: HashMap<crate::frames::TaskPath, Result<crate::frames::Frame, String>>,
    /// Each scene's ring fields, by (scene, field index).
    pub rings: HashMap<(usize, usize), lir::Ring>,
    /// `camera`, when code names it (camera.rs).
    pub camera: Option<Slot>,
}

/// Places `bytes` at `*at`, never across a page, and moves past it.
pub(crate) fn place(at: &mut u16, bytes: u16, page: u16) -> u16 {
    if bytes > 1 && *at / page != (*at + bytes - 1) / page {
        *at = (*at / page + 1) * page;
    }
    let a = *at;
    *at += bytes;
    a
}

impl Statics {
    pub fn new(m: &Model<'_>, page: u16, wram_start: u16) -> Result<Self, LowerError> {
        let p = m.p;
        let unsupported = |what: &str, o: &ast::Origin| LowerError::Unsupported {
            what: what.to_owned(),
            at: m.at(o),
        };
        // A start value folded to its leaves' numbers, or refused by name
        // (never 0).
        let starts = |e: Option<&ast::Expr>, n: usize| -> Result<Vec<i64>, LowerError> {
            let Some(e) = e else { return Ok(vec![0; n]) };
            crate::composite::fold_leaves_in(p, e, m.refs)
                .filter(|v| v.len() == n)
                .map(|v| v.iter().map(|v| v.raw()).collect())
                .ok_or_else(|| unsupported("a start value it cannot fold to a number", &e.origin))
        };
        let leaves_of = |t: &ast::Type, what: &str, o: &ast::Origin| {
            leaves(p, t, m.refs).ok_or_else(|| unsupported(what, o))
        };
        // The LIR fields of a slot, one a leaf, named by the field's path.
        let lir_fields = |name: &str, slot: &Slot, start: &[i64]| -> Vec<Field> {
            slot.leaves
                .iter()
                .zip(start)
                .map(|(l, &start)| Field {
                    name: format!("{name}{}", l.path),
                    offset: slot.offset + l.rel,
                    ty: l.ty,
                    start,
                    traced: l.traced,
                })
                .collect()
        };
        // One suspend site per `suspend` each time the code lowering
        // lowers it: an inlined proc's and a task's once per call site.
        let mut sites: u16 = 0;
        for t in m
            .kind_trails
            .iter()
            .chain(&m.scene_trails)
            .flatten()
            .filter(|t| !t.is_branch())
        {
            crate::reach::visit_reach(p, t.block, &mut |s| {
                if matches!(s.kind, StmtKind::Suspend { .. }) {
                    sites += 1;
                }
            });
        }
        let suspend_bytes = sites.div_ceil(8).max(1);
        let mut at = wram_start;
        let mut words = Vec::new();
        let mut word = |name: String, bytes: u16, at: &mut u16| {
            let address = place(at, bytes, page);
            words.push(Symbol {
                name,
                address,
                bytes,
            });
            address
        };
        for (name, bytes) in [
            ("wReady", 1),
            ("wTicks", 4),
            ("wScene", 1),
            ("wNextScene", 1),
            ("wEmitPos", 1),
            ("wSuspOwner", 2),
            ("wRaisedH", 2),
            ("wSuspend", suspend_bytes),
            ("wRng", 2),
            ("wSfxReq", 1),
            // A u16 bumped at every scene start (ldh-gb's `SceneStart`),
            // which `ldh measure` reads through `$measured`.
            ("wSceneStarts", 2),
        ] {
            word(name.to_owned(), bytes, &mut at);
        }
        // The shown map's handle and the `edits` maps' logs.
        for (name, bytes) in crate::edit_logs::map_words(m)? {
            word(name, bytes, &mut at);
        }
        // The pointer a stored reference's generation test reads through
        // when its place is not at a fixed address (refs.rs).
        if m.refs == crate::refs::RefForm::Checked {
            word(crate::refs::REF_AT.to_owned(), 2, &mut at);
        }
        for &e in &m.events {
            word(format!("wEv_{}", p.events[e.index()].name), 3, &mut at);
        }
        let camera = crate::camera::place(m, &mut |n, b| word(n, b, &mut at));
        crate::ends::refuse_stored_refs(m)?;
        let mut vars = HashMap::new();
        let mut var_fields = Vec::new();
        for &g in &m.vars {
            let d = &p.globals[g.index()];
            let lv = leaves_of(&d.ty, "a `var` of this type", &d.origin)?;
            let a = word(format!("wVar_{}", d.name), size(&lv), &mut at);
            let slot = Slot {
                offset: a,
                leaves: lv,
            };
            let start = starts(d.value.as_ref(), slot.leaves.len())?;
            var_fields.extend(lir_fields(&d.name, &slot, &start));
            vars.insert(g.0, slot);
        }
        let frames = crate::frames::frames(m, &mut at, page, &mut words);
        let task_frames = crate::frames::task_frames(m, &mut at, page, &mut words);
        let mut rings = crate::rings::place(m, &mut at, page, &mut words)?;
        let union_start = at.div_ceil(16) * 16;

        let mut kind_fields = Vec::new();
        let mut kind_lir_fields = Vec::new();
        for &k in &m.kinds {
            let d = &p.kinds[k.index()];
            let mut next = ACTOR_BASE;
            let mut slots = Vec::new();
            let mut lir = Vec::new();
            for f in &d.fields {
                // A root field's storage is the base's (patterns.md §8),
                // whatever its declared type (`anim`, `frame`).
                let (offset, lv) = match f.root {
                    Some(r) => (root_offset(r), root_leaves(r)),
                    None => {
                        let lv = leaves_of(&f.decl.ty, "a field of this type", &f.decl.origin)?;
                        let o = next;
                        next += size(&lv);
                        (o, lv)
                    }
                };
                let slot = Slot { offset, leaves: lv };
                let default = f.decl.default.as_ref();
                // Every actor starts visible (04 ▸ 3): the one root field
                // whose start is not its type's zero.
                let start = match (default, f.root) {
                    (None, Some(ast::RootField::Visible)) => vec![1],
                    _ => starts(default, slot.leaves.len())?,
                };
                lir.extend(lir_fields(&f.decl.name, &slot, &start));
                slots.push(slot);
            }
            lir.sort_by_key(|f| f.offset);
            kind_fields.push(slots);
            kind_lir_fields.push(lir);
        }

        let mut scene_fields = Vec::new();
        let mut scene_lir_fields = Vec::new();
        for &s in &m.scenes {
            let d = &p.scenes[s.index()];
            let mut next = 1;
            let mut slots = Vec::new();
            let mut lir = Vec::new();
            for (fi, f) in d.fields.iter().enumerate() {
                let lv = match rings.get_mut(&(scene_fields.len(), fi)) {
                    Some(r) => {
                        r.head = union_start + next;
                        crate::rings::header()
                    }
                    None => leaves_of(&f.ty, "a field of this type", &f.origin)?,
                };
                let slot = Slot {
                    offset: next,
                    leaves: lv,
                };
                next += size(&slot.leaves);
                let start = starts(f.default.as_ref(), slot.leaves.len())?;
                lir.extend(lir_fields(&f.name, &slot, &start));
                slots.push(slot);
            }
            scene_fields.push(slots);
            scene_lir_fields.push(lir);
        }

        let groups = groups(m)?;
        let mut pooled = vec![false; m.kinds.len()];
        for g in &groups {
            pooled[g.kind] |= g.pool.is_some();
        }
        Ok(Statics {
            words,
            vars,
            var_fields,
            union_start,
            kind_fields,
            kind_lir_fields,
            scene_fields,
            scene_lir_fields,
            groups,
            pooled,
            frames,
            task_frames,
            rings,
            camera,
        })
    }

    /// A kind field's offset and type (None: a record or vector).
    pub fn kind_field(
        &self,
        kind: usize,
        f: ast::FieldIx,
    ) -> Result<(u16, Option<Scalar>), LowerError> {
        let s = self.kind_slot(kind, f)?;
        Ok((s.offset, s.scalar()))
    }

    /// The offsets of a vector kind field's `x` and `y`: `pos`'s are 3
    /// apart (a `px` and its subpixel), any other's as its leaves fall.
    pub fn kind_vector(&self, kind: usize, f: ast::FieldIx) -> Result<[u16; 2], LowerError> {
        let s = self.kind_slot(kind, f)?;
        match s.leaves.as_slice() {
            [x, y] if x.path == ".x" && y.path == ".y" => Ok([s.offset + x.rel, s.offset + y.rel]),
            _ => Err(LowerError::Internal(format!(
                "kind {kind}'s field {} is not a vector",
                f.index()
            ))),
        }
    }

    /// Where a kind keeps field `f`.
    pub fn kind_slot(&self, kind: usize, f: ast::FieldIx) -> Result<&Slot, LowerError> {
        self.kind_fields[kind]
            .get(f.index())
            .ok_or_else(|| LowerError::Internal(format!("kind {kind} has no field {}", f.index())))
    }

    /// Pool `p`'s slot group: None for a pool no scene's code spawns
    /// into, whose every walk is empty.
    pub fn pool_group(&self, p: ast::PoolId) -> Option<usize> {
        self.groups.iter().position(|g| g.pool == Some(p))
    }

    pub fn single_group(&self, kind: usize) -> Option<usize> {
        self.groups
            .iter()
            .position(|g| g.kind == kind && g.pool.is_none())
    }
}

/// Every statement of a block and its nested blocks, in order.
pub(crate) fn visit(block: &ast::Block, f: &mut dyn FnMut(&ast::Stmt)) {
    for s in block {
        f(s);
        match &s.kind {
            StmtKind::If {
                then, otherwise, ..
            } => {
                visit(then, f);
                if let Some(o) = otherwise {
                    visit(o, f);
                }
            }
            StmtKind::Guard { otherwise, .. } => visit(otherwise, f),
            StmtKind::Match { arms, .. } => arms.iter().for_each(|a| visit(&a.body, f)),
            StmtKind::While { body, .. }
            | StmtKind::Repeat { body, .. }
            | StmtKind::For { body, .. }
            | StmtKind::Suspend { body, .. }
            | StmtKind::AllowTear(body)
            | StmtKind::Cut { body, .. } => visit(body, f),
            StmtKind::Race { branches, finally } | StmtKind::Par { branches, finally } => {
                branches.iter().for_each(|b| visit(b, f));
                if let Some(b) = finally {
                    visit(b, f);
                }
            }
            StmtKind::Spawn {
                otherwise: Some(b), ..
            } => visit(b, f),
            _ => {}
        }
    }
}

/// A slot group by kind and pool (None: a single actor).
type GroupKey = (usize, Option<ast::PoolId>);

/// The spawn a statement makes: a spawn statement's, or a `let`'s, an
/// `if let`'s or a `guard let`'s whose value is a spawn.
fn spawn_in(s: &ast::Stmt) -> Option<&ast::Spawn> {
    fn of(e: &ast::Expr) -> Option<&ast::Spawn> {
        match &e.kind {
            ast::ExprKind::Spawn(sp) => Some(sp),
            _ => None,
        }
    }
    match &s.kind {
        StmtKind::Spawn { spawn, .. } => Some(spawn),
        StmtKind::Let { value, .. } => of(value),
        StmtKind::Guard { clauses, .. } | StmtKind::If { clauses, .. } => {
            clauses.iter().find_map(|c| match c {
                ast::Clause::Let { value, .. } => of(value),
                ast::Clause::Test(_) => None,
            })
        }
        _ => None,
    }
}

/// The slot groups in walk order: kinds in declaration order, and within a
/// kind its pools in declaration order, then its single slot; each with the
/// scenes whose code can spawn into it (a scene's own scripts, and the
/// scripts of every kind spawned there, each through every call it makes:
/// reach.rs).
fn groups(m: &Model<'_>) -> Result<Vec<GroupSrc>, LowerError> {
    // (kind, pool) → scenes.
    let mut found: Vec<(GroupKey, Vec<usize>)> = Vec::new();
    for si in 0..m.scenes.len() {
        let mut kinds_seen: Vec<usize> = Vec::new();
        let mut work: Vec<&ast::Block> = m.scene_trails[si]
            .iter()
            .filter(|t| !t.is_branch())
            .map(|t| t.block)
            .collect();
        // The scene's legend spawns first, then every spawn its code and
        // its actors' code can make.
        let mut spawned = crate::scene_maps::legend_keys(m, si);
        loop {
            for key in spawned.drain(..) {
                match found.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, scenes)) if !scenes.contains(&si) => scenes.push(si),
                    Some(_) => {}
                    None => found.push((key, vec![si])),
                }
                if !kinds_seen.contains(&key.0) {
                    kinds_seen.push(key.0);
                    work.extend(
                        m.kind_trails[key.0]
                            .iter()
                            .filter(|t| !t.is_branch())
                            .map(|t| t.block),
                    );
                }
            }
            let Some(b) = work.pop() else {
                break;
            };
            crate::reach::visit_reach(m.p, b, &mut |s| {
                if let Some(spawn) = spawn_in(s)
                    && let ast::Spawned::Kind(k) = spawn.kind
                {
                    let pool = match spawn.into {
                        ast::SpawnTarget::Pool(p) => Some(p),
                        _ => None,
                    };
                    spawned.push((m.kind_ix(k), pool));
                }
            });
        }
    }
    // A kind's pools in declaration order, then its single slot, as the
    // interpreter walks them (ldh-interp model.rs ▸ groups; 04 ▸ 3).
    let pool_rank = |p: Option<ast::PoolId>| {
        p.map_or(usize::MAX, |p| {
            m.pools.iter().position(|&x| x == p).expect("every pool")
        })
    };
    found.sort_by_key(|((k, p), _)| (*k, pool_rank(*p)));
    let mut out: Vec<GroupSrc> = Vec::new();
    for ((kind, pool), mut scenes) in found {
        scenes.sort();
        let capacity = pool.map_or(1, |p| m.p.pools[p.index()].capacity);
        let first_index = out
            .iter()
            .filter(|g| g.kind == kind)
            .map(|g| g.capacity as usize)
            .sum();
        out.push(GroupSrc {
            kind,
            pool,
            capacity,
            scenes,
            first_index,
        });
    }
    Ok(out)
}
