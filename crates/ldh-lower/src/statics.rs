//! What the code lowering addresses before trail shapes are known: the
//! program words, the `var`s and emit vectors (06 ▸ Memory layout, the
//! `var`s row), each owner's fields (patterns.md §8: the actor base, then
//! the kind's own fields), and which slot groups each scene's arm holds.

use std::collections::HashMap;

use ldh_ir::ast::{self, StmtKind};
use ldh_ir::lir::{Field, Symbol};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::fold::fold;
use crate::model::Model;

/// The actor base's size (patterns.md §8: kind, gen, pos, frame, flip,
/// pal, visible, anim, anim_t).
pub(crate) const ACTOR_BASE: u16 = 14;

/// A root `Actor` field's offset in the base, and its type (None: `pos`,
/// two `px`).
fn root_offset(r: ast::RootField) -> (u16, Option<Scalar>) {
    match r {
        ast::RootField::Pos => (2, None),
        ast::RootField::Frame => (8, Some(Scalar::U8)),
        ast::RootField::Flip => (9, Some(Scalar::Bool)),
        ast::RootField::Pal => (10, Some(Scalar::U8)),
        ast::RootField::Visible => (11, Some(Scalar::Bool)),
        ast::RootField::Anim => (12, Some(Scalar::U8)),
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
    pub vars: HashMap<u32, (u16, Scalar)>,
    /// The `var`s as fields at their absolute addresses.
    pub var_fields: Vec<Field>,
    pub union_start: u16,
    /// Per kind, by field index: offset and type (None: a `pos`).
    kind_fields: Vec<Vec<(u16, Option<Scalar>)>>,
    pub kind_lir_fields: Vec<Vec<Field>>,
    pub scene_fields: Vec<Vec<(u16, Scalar)>>,
    pub scene_lir_fields: Vec<Vec<Field>>,
    pub groups: Vec<GroupSrc>,
    pub pooled: Vec<bool>,
}

fn scalar_of(t: &ast::Type) -> Option<Scalar> {
    match t {
        ast::Type::Scalar(s) => Some(*s),
        ast::Type::Enum(_) => Some(Scalar::U8),
        _ => None,
    }
}

/// Places `bytes` at `*at`, never across a page, and moves past it.
fn place(at: &mut u16, bytes: u16, page: u16) -> u16 {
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
        // A start value folded to a number, or refused by name (never 0).
        let start_of = |e: Option<&ast::Expr>| -> Result<i64, LowerError> {
            let Some(e) = e else { return Ok(0) };
            fold(p, e)
                .map(|v| v.raw())
                .ok_or_else(|| unsupported("a start value it cannot fold to a number", &e.origin))
        };
        let mut sites: u16 = 0;
        for t in m.kind_trails.iter().chain(&m.scene_trails).flatten() {
            visit(&t.body.block, &mut |s| {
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
        for &e in &m.events {
            word(format!("wEv_{}", p.events[e.index()].name), 3, &mut at);
        }
        let mut vars = HashMap::new();
        let mut var_fields = Vec::new();
        for &g in &m.vars {
            let d = &p.globals[g.index()];
            let ty =
                scalar_of(&d.ty).ok_or_else(|| unsupported("a `var` of this type", &d.origin))?;
            let a = word(format!("wVar_{}", d.name), ty.bytes() as u16, &mut at);
            vars.insert(g.0, (a, ty));
            let start = start_of(d.value.as_ref())?;
            var_fields.push(Field {
                name: d.name.clone(),
                offset: a,
                ty,
                start,
            });
        }
        let union_start = at.div_ceil(16) * 16;

        let mut kind_fields = Vec::new();
        let mut kind_lir_fields = Vec::new();
        for &k in &m.kinds {
            let d = &p.kinds[k.index()];
            let mut next = ACTOR_BASE;
            let mut offs = Vec::new();
            let mut lir = Vec::new();
            for f in &d.fields {
                let (offset, ty) = match f.root {
                    Some(r) => root_offset(r),
                    None => {
                        let ty = scalar_of(&f.decl.ty)
                            .ok_or_else(|| unsupported("a field of this type", &f.decl.origin))?;
                        let o = next;
                        next += ty.bytes() as u16;
                        (o, Some(ty))
                    }
                };
                let default = f.decl.default.as_ref();
                match ty {
                    Some(ty) => lir.push(Field {
                        name: f.decl.name.clone(),
                        offset,
                        ty,
                        // Every actor starts visible (04 ▸ 3): the one root
                        // field whose start is not its type's zero.
                        start: match (default, f.root) {
                            (None, Some(ast::RootField::Visible)) => 1,
                            _ => start_of(default)?,
                        },
                    }),
                    None => {
                        let (x, y) = match default {
                            None => (None, None),
                            Some(e) => match &e.kind {
                                ast::ExprKind::Vector { x, y } => (Some(&**x), Some(&**y)),
                                _ => {
                                    return Err(unsupported(
                                        "a start value it cannot fold to a number",
                                        &e.origin,
                                    ));
                                }
                            },
                        };
                        for (axis, o, e) in [("x", offset, x), ("y", offset + 3, y)] {
                            lir.push(Field {
                                name: format!("{}.{axis}", f.decl.name),
                                offset: o,
                                ty: Scalar::Px,
                                start: start_of(e)?,
                            });
                        }
                    }
                }
                offs.push((offset, ty));
            }
            lir.sort_by_key(|f| f.offset);
            kind_fields.push(offs);
            kind_lir_fields.push(lir);
        }

        let mut scene_fields = Vec::new();
        let mut scene_lir_fields = Vec::new();
        for &s in &m.scenes {
            let d = &p.scenes[s.index()];
            let mut next = 1;
            let mut offs = Vec::new();
            let mut lir = Vec::new();
            for f in &d.fields {
                let ty = scalar_of(&f.ty)
                    .ok_or_else(|| unsupported("a field of this type", &f.origin))?;
                let start = start_of(f.default.as_ref())?;
                offs.push((next, ty));
                lir.push(Field {
                    name: f.name.clone(),
                    offset: next,
                    ty,
                    start,
                });
                next += ty.bytes() as u16;
            }
            scene_fields.push(offs);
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
        })
    }

    /// A kind field's offset and type (None: a `pos`, two `px`).
    pub fn kind_field(
        &self,
        kind: usize,
        f: ast::FieldIx,
    ) -> Result<(u16, Option<Scalar>), LowerError> {
        self.kind_fields[kind]
            .get(f.index())
            .copied()
            .ok_or_else(|| LowerError::Internal(format!("kind {kind} has no field {}", f.index())))
    }

    pub fn pool_group(&self, p: ast::PoolId) -> usize {
        self.groups
            .iter()
            .position(|g| g.pool == Some(p))
            .expect("every pool a spawn names has a group")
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

/// The slot groups in walk order: kinds in declaration order, and within a
/// kind its pools in declaration order, then its single slot; each with the
/// scenes whose code can spawn into it (a scene's own scripts, and the
/// scripts of every kind spawned there).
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

fn groups(m: &Model<'_>) -> Result<Vec<GroupSrc>, LowerError> {
    // (kind, pool) → scenes.
    let mut found: Vec<(GroupKey, Vec<usize>)> = Vec::new();
    for si in 0..m.scenes.len() {
        let mut kinds_seen: Vec<usize> = Vec::new();
        let mut work: Vec<&ast::Block> = m.scene_trails[si].iter().map(|t| &t.body.block).collect();
        while let Some(b) = work.pop() {
            let mut spawned = Vec::new();
            visit(b, &mut |s| {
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
            for key in spawned {
                match found.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, scenes)) if !scenes.contains(&si) => scenes.push(si),
                    Some(_) => {}
                    None => found.push((key, vec![si])),
                }
                if !kinds_seen.contains(&key.0) {
                    kinds_seen.push(key.0);
                    work.extend(m.kind_trails[key.0].iter().map(|t| &t.body.block));
                }
            }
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
