//! The program as the interpreter walks it: the typed AST's owners,
//! fields, handlers, pools and globals (design part 12 ▸ The typed AST 7),
//! read once into tables in declaration order (04 ▸ 3: the walk's order is
//! the declarations').

use ldh_check::CheckedProgram;
use ldh_ir::Button;
use ldh_ir::ast::{
    self, Expr, FieldDecl, GlobalId, HitTarget, Mutability, PoolId, RootField, Stmt,
};
use ldh_tables::{Scalar, Value};

use crate::error::Unsupported;

use crate::value::Storage;

/// How a field starts.
#[derive(Clone, Copy)]
pub enum Init<'a> {
    /// Its written default, evaluated when its owner starts.
    Expr(&'a Expr),
    /// A built-in default.
    Value(Value),
    /// Its type's start, which no default reaches: its storage's zero.
    Zero,
    /// Its type's start, which a default reaches (a record field's, or a
    /// union payload field's), evaluated when its owner starts (start.rs).
    Defaults,
}

/// How a place of storage `s` with no initializer starts (rulings ▸
/// Eighty-eighth round 10).
fn blank(s: &Storage, typed: &ast::Program) -> Init<'static> {
    if crate::start::reaches_a_default(s, typed) {
        Init::Defaults
    } else {
        Init::Zero
    }
}

/// A field of an owner, or a program `var`.
pub struct FieldDef<'a> {
    pub name: &'a str,
    pub storage: Storage,
    pub init: Init<'a>,
}

/// What enters a handler (04 ▸ 3), as the typed AST holds it.
#[derive(Clone)]
pub enum Trigger<'a> {
    Press(Button),
    Release(Button),
    EveryFrame,
    /// `every N`: phase 2 stops on 0 (scheduler.rs ▸ logic).
    Every(u32),
    /// `when c`: an edge, false to true, at the handler's turn.
    When(&'a Expr),
    Event {
        event: ast::EventId,
        binders: Vec<ast::Binder>,
    },
    Hit {
        target: HitTarget,
        binder: Option<ast::Binder>,
    },
}

pub struct HandlerDef<'a> {
    pub trigger: Trigger<'a>,
    /// The `when` guard: a level test (04 ▸ 3).
    pub guard: Option<&'a Expr>,
    pub body: &'a [Stmt],
    /// The handler's source text, for an error's `at`.
    pub origin: ast::Origin,
}

/// A scene or an actor kind.
pub struct OwnerDef<'a> {
    pub name: &'a str,
    /// The fields in the order they start: the root `Actor` fields a kind
    /// does not declare first, at their zero (or `visible`'s true), so a
    /// default can read them; then the declared fields, defaults in
    /// declaration order (04 ▸ 3).
    pub fields: Vec<FieldDef<'a>>,
    /// Each typed field's position in `fields`, by its [`ast::FieldIx`].
    pub positions: Vec<usize>,
    pub handlers: Vec<HandlerDef<'a>>,
    /// The main script's statements.
    pub script: &'a [Stmt],
    /// An actor's sprite size in pixels, width then height.
    pub size: (i64, i64),
    /// An actor's collision box in its sprite: its offset from the
    /// sprite's top left, then its size, all in pixels.
    pub hitbox: (i64, i64, i64, i64),
    /// An actor's sprite, whose animations its `anim` names.
    pub sprite: Option<ast::AssetId>,
}

impl OwnerDef<'_> {
    pub fn field(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|f| f.name == name)
    }

    /// The position in `fields` of the typed field `f`.
    pub fn position(&self, f: ast::FieldIx) -> usize {
        self.positions[f.index()]
    }
}

/// A run of slots the walk visits together: one of a kind's pools, or the
/// kind's single slot (04 ▸ 3: a single actor is a one-slot pool).
pub struct GroupDef<'a> {
    pub kind: usize,
    pub pool: Option<&'a str>,
    pub pool_id: Option<PoolId>,
    pub capacity: usize,
    /// A `recycle` pool, whose spawn replaces its oldest member when full.
    pub recycle: bool,
}

/// A named random stream (04 ▸ 6, `rand` streams) and its seed.
pub struct RngDef<'a> {
    pub name: &'a str,
    pub seed: u16,
}

pub struct Model<'a> {
    pub program: &'a CheckedProgram<'a>,
    /// The typed AST the interpreter runs.
    pub typed: &'a ast::Program,
    pub vars: Vec<FieldDef<'a>>,
    /// For each typed global, its index in `vars` when it is a `var`.
    pub global_vars: Vec<Option<usize>>,
    pub scenes: Vec<OwnerDef<'a>>,
    /// Actor kinds in declaration order, one per typed kind.
    pub kinds: Vec<OwnerDef<'a>>,
    /// The walk's groups: each kind's pools in declaration order, then its
    /// single slot, kinds in declaration order.
    pub groups: Vec<GroupDef<'a>>,
    pub rngs: Vec<RngDef<'a>>,
    pub start: usize,
    /// std.sound's procs and image, when the program reaches it (sound.rs).
    pub sound: Option<crate::sound::SoundModel>,
    /// The program's canvases and the scenes naming each (canvas.rs).
    pub canvases: crate::canvas::Canvases,
}

/// The storage of field `f` of owner `owner`, from its typed AST type. The
/// root `Actor` fields `frame`, `anim` and `pal` are handles the
/// interpreter does not evaluate yet (a sprite's frame or animation, a
/// palette), held as a `u8` as the S2 prototype held them.
fn field_storage(
    f: &FieldDecl,
    root: Option<RootField>,
    typed: &ast::Program,
    owner: &str,
) -> Result<Storage, Unsupported> {
    match root {
        Some(RootField::Frame | RootField::Anim | RootField::Pal) => {
            Ok(Storage::Scalar(Scalar::U8))
        }
        _ => Storage::of_type(&f.ty, typed, owner),
    }
}

/// The source text `o` was made from.
pub fn origin_text<'a>(program: &'a CheckedProgram<'a>, o: &ast::Origin) -> &'a str {
    let (start, end) = (o.span.start as usize, o.span.end as usize);
    program
        .files
        .get(o.file.0 as usize)
        .and_then(|f| f.source().get(start..end))
        .unwrap_or("")
}

impl<'a> Model<'a> {
    /// The profile of the target the program builds for (`dmg` when it
    /// names none): the write budget, the screen and the hardware maps.
    pub fn profile(&self) -> &'static ldh_target::Profile {
        self.typed
            .game
            .as_ref()
            .map_or(ast::Target::Dmg, |g| g.target)
            .profile()
    }

    /// Reads the typed program into the walk's tables. Every declaration
    /// the typed AST lists runs: an enum, union, record or table is read
    /// where a value names it, an asset where a statement does, a raster
    /// where a scene shows it (raster.rs); a `test` runs only under `ldh
    /// test`. The typed AST holds no `asm` item; a program that calls one
    /// has no typed AST (lib.rs ▸ REFUSED), and one never called changes
    /// nothing the interpreter runs.
    pub fn new(
        program: &'a CheckedProgram<'a>,
        typed: &'a ast::Program,
    ) -> Result<Self, Unsupported> {
        let text = |o: &ast::Origin| origin_text(program, o);
        // What the backend refuses at the asset's declaration, the
        // interpreter refuses too, with the same name (05 ▸ Camera and
        // streaming; ldh-lower edit_logs.rs): the camera streamer's ring
        // does not draw a logged `cell 16` cell, so neither executor runs
        // a `cell 16` `edits` map past the hardware map, shown or not.
        let profile = typed
            .game
            .as_ref()
            .map_or(ast::Target::Dmg, |g| g.target)
            .profile();
        for d in &typed.assets {
            if let ast::AssetData::Map(map) = &d.data
                && matches!(map.storage.cells, ast::MapCells::Edits(_))
                && map.cell != 8
            {
                let (cols, rows) = crate::stream::tiles(map);
                if cols > profile.maps.width_tiles || rows > profile.maps.height_tiles {
                    return Err(Unsupported::new(
                        "a `cell 16` `edits` map past the hardware map (the camera streamer's ring)",
                        text(&d.origin),
                    ));
                }
            }
        }
        let mut m = Model {
            program,
            typed,
            vars: Vec::new(),
            global_vars: Vec::new(),
            scenes: Vec::new(),
            kinds: Vec::new(),
            groups: Vec::new(),
            rngs: Vec::new(),
            start: 0,
            sound: None,
            canvases: crate::canvas::Canvases::of(typed),
        };
        m.global_vars = var_indexes(program, typed);
        for i in vars_in_start_order(program, typed) {
            let g = &typed.globals[i];
            let storage = Storage::of_type(&g.ty, typed, text(&g.origin))?;
            let init = g
                .value
                .as_ref()
                .map_or_else(|| blank(&storage, typed), Init::Expr);
            m.vars.push(FieldDef {
                name: g.name.as_str(),
                storage,
                init,
            });
        }
        for r in &typed.rngs {
            let seed = r
                .seed
                .ok_or_else(|| Unsupported::new("an rng seed", text(&r.origin)))?;
            m.rngs.push(RngDef {
                name: r.name.as_str(),
                seed,
            });
        }
        for k in &typed.kinds {
            let fields = k.fields.iter().map(|f| (&f.decl, f.root));
            let mut owner = owner(typed, &k.name, fields, &k.handlers, &k.script.block)?;
            owner.size = (i64::from(k.size.width), i64::from(k.size.height));
            owner.hitbox = hitbox(owner.size, k.hitbox);
            owner.sprite = k.sprite;
            m.kinds.push(owner);
        }
        for sc in &typed.scenes {
            // Every scene setting runs: `map`, `hud` and `messages`
            // (assets.rs ▸ start_settings, say.rs), `voices` (sound.rs),
            // `raster` (raster.rs) and `sprites cycle` (cycle.rs).
            let fields = sc.fields.iter().map(|f| (f, None));
            m.scenes.push(owner(
                typed,
                &sc.name,
                fields,
                &sc.handlers,
                &sc.script.block,
            )?);
        }
        m.groups = walk_groups(typed);
        let start = typed
            .start
            .ok_or_else(|| Unsupported::new("a program without `start`", ""))?;
        m.start = start.index();
        m.sound = crate::sound::SoundModel::new(&m)?;
        Ok(m)
    }

    /// The tables a constant's evaluation reads: the typed AST and the
    /// places [`Model::new`] names (`var` indexes, field positions,
    /// groups), not their storage or code, which no constant reads; so a
    /// top-level template stores a run's sources (review rv127 F1). The
    /// world stands in one more scene, no program's, as none is current
    /// before tick 0 (04 ▸ Power-on), and no actor is live. So `ldh check`
    /// evaluates the constants of a program a run cannot set up: only the
    /// checker's refusal skips them (08 ▸ D-LET-FAULTS; review rv125 F1).
    pub fn for_constants(program: &'a CheckedProgram<'a>, typed: &'a ast::Program) -> Self {
        let named = |name: &'a str, positions: Vec<usize>| OwnerDef {
            name,
            fields: Vec::new(),
            positions,
            handlers: Vec::new(),
            script: &[],
            size: (0, 0),
            hitbox: (0, 0, 0, 0),
            sprite: None,
        };
        let mut scenes: Vec<OwnerDef<'a>> = typed
            .scenes
            .iter()
            .map(|sc| named(&sc.name, positions(sc.fields.iter())))
            .collect();
        let start = scenes.len();
        scenes.push(named("", Vec::new()));
        let kinds = typed
            .kinds
            .iter()
            .map(|k| named(&k.name, positions(k.fields.iter().map(|f| &f.decl))))
            .collect();
        Model {
            program,
            typed,
            vars: Vec::new(),
            global_vars: var_indexes(program, typed),
            scenes,
            kinds,
            groups: walk_groups(typed),
            rngs: Vec::new(),
            start,
            sound: None,
            canvases: crate::canvas::Canvases::default(),
        }
    }

    pub fn kind(&self, name: &str) -> Option<usize> {
        self.kinds.iter().position(|o| o.name == name)
    }

    /// The group `spawn kind [in pool]` reserves in.
    pub fn group(&self, kind: usize, pool: Option<PoolId>) -> Option<usize> {
        self.groups
            .iter()
            .position(|g| g.kind == kind && g.pool_id == pool)
    }

    /// The `var` a typed global is, if one.
    pub fn var_of(&self, g: GlobalId) -> Option<usize> {
        self.global_vars.get(g.index()).copied().flatten()
    }
}

/// Where a declaration was written: the typed AST lists them by id (names
/// sorted), and the walk goes as written (04 ▸ 3), as each file's `var`s
/// start.
fn written(o: &ast::Origin) -> (ast::FileId, u32) {
    (o.file, o.span.start)
}

/// The typed globals that are `var`s, in the order they start at power-on
/// (04 ▸ Power-on; rulings ▸ Hundred-fifth round 1): each used std
/// module's first, a module after the modules it uses, which is the order
/// the typed AST numbers their files after the program's (ldh-check
/// std_merge.rs), then the program's, file by file; each file's in
/// declaration order.
fn vars_in_start_order(program: &CheckedProgram<'_>, typed: &ast::Program) -> Vec<usize> {
    let own = program.files.len();
    let mut vars: Vec<usize> = (0..typed.globals.len())
        .filter(|&g| typed.globals[g].mutability == Mutability::Var)
        .collect();
    vars.sort_by_key(|&g| {
        let o = &typed.globals[g].origin;
        ((o.file.0 as usize) < own, written(o))
    });
    vars
}

/// For each typed global, its index among the `var`s when it is one.
fn var_indexes(program: &CheckedProgram<'_>, typed: &ast::Program) -> Vec<Option<usize>> {
    let mut out = vec![None; typed.globals.len()];
    for (v, g) in vars_in_start_order(program, typed).into_iter().enumerate() {
        out[g] = Some(v);
    }
    out
}

/// The walk's groups: each kind's pools in declaration order, then its
/// single slot, kinds in declaration order.
fn walk_groups(typed: &ast::Program) -> Vec<GroupDef<'_>> {
    let mut kinds: Vec<usize> = (0..typed.kinds.len()).collect();
    kinds.sort_by_key(|&k| written(&typed.kinds[k].origin));
    let mut pools: Vec<usize> = (0..typed.pools.len()).collect();
    pools.sort_by_key(|&p| written(&typed.pools[p].origin));
    let mut groups = Vec::new();
    for k in kinds {
        for i in pools.iter().copied() {
            let p = &typed.pools[i];
            if p.kind.index() == k {
                groups.push(GroupDef {
                    kind: k,
                    pool: Some(p.name.as_str()),
                    pool_id: Some(PoolId(i as u32)),
                    capacity: usize::from(p.capacity),
                    recycle: p.recycle,
                });
            }
        }
        groups.push(GroupDef {
            kind: k,
            pool: None,
            pool_id: None,
            capacity: 1,
            recycle: false,
        });
    }
    groups
}

/// Each typed field's position among its owner's fields as they start:
/// the implied root `Actor` fields, then the declared ones (04 ▸ 3).
fn positions<'f>(fields: impl Iterator<Item = &'f FieldDecl>) -> Vec<usize> {
    let implied: Vec<bool> = fields
        .map(|f| f.origin.link == ast::Link::Hidden(ast::Hidden::Implied))
        .collect();
    let mut out = vec![0; implied.len()];
    let n = implied.len();
    let order = (0..n).filter(|&i| implied[i]);
    for (pos, i) in order.chain((0..n).filter(|&i| !implied[i])).enumerate() {
        out[i] = pos;
    }
    out
}

/// A kind's collision box in a sprite of `size`: the declared one at its
/// `at`, or with no `at` bottom-centered in the sprite (05 ▸ PG-2,
/// recommended, the S2 prototype's rule: `hitbox 12x15` in 16x16 sits at
/// (2, 1)); with no `hitbox`, the sprite's own box.
fn hitbox((w, h): (i64, i64), declared: Option<ast::Hitbox>) -> (i64, i64, i64, i64) {
    let Some(b) = declared else {
        return (0, 0, w, h);
    };
    let (bw, bh) = (i64::from(b.size.width), i64::from(b.size.height));
    match b.at {
        Some((x, y)) => (i64::from(x), i64::from(y), bw, bh),
        // Floor division, as the prototype's `//`: a box wider than its
        // sprite by an odd count sits one pixel further left.
        None => ((w - bw).div_euclid(2), h - bh, bw, bh),
    }
}

/// The trigger a typed handler has.
fn trigger(t: &ast::Trigger) -> Trigger<'_> {
    match t {
        ast::Trigger::Press(b) => Trigger::Press(*b),
        ast::Trigger::Release(b) => Trigger::Release(*b),
        ast::Trigger::EveryFrame => Trigger::EveryFrame,
        ast::Trigger::Every(n) => Trigger::Every(*n),
        ast::Trigger::When(c) => Trigger::When(c),
        ast::Trigger::Event { event, binders } => Trigger::Event {
            event: *event,
            binders: binders.clone(),
        },
        ast::Trigger::Hit { target, binder } => Trigger::Hit {
            target: *target,
            binder: *binder,
        },
    }
}

/// An owner's fields, handlers and script as the typed AST declares them:
/// the fields in its order (a kind's own fields, then each root `Actor`
/// field it does not declare; part 12 ▸ The typed AST 7), each with its
/// default.
fn owner<'a>(
    typed: &ast::Program,
    name: &'a str,
    typed_fields: impl Iterator<Item = (&'a FieldDecl, Option<RootField>)>,
    handlers: &'a [ast::Handler],
    script: &'a [Stmt],
) -> Result<OwnerDef<'a>, Unsupported> {
    let typed_fields: Vec<_> = typed_fields.collect();
    let positions = positions(typed_fields.iter().map(|&(f, _)| f));
    let mut placed = Vec::with_capacity(typed_fields.len());
    for (i, (f, root)) in typed_fields.into_iter().enumerate() {
        let storage = field_storage(f, root, typed, name)?;
        let init = match (&f.default, root) {
            (Some(d), _) => Init::Expr(d),
            // Every actor starts visible (04 ▸ 3), the one root field
            // whose start is not its type's.
            (None, Some(RootField::Visible)) => Init::Value(Value::bool(true)),
            (None, _) => blank(&storage, typed),
        };
        let name = f.name.as_str();
        placed.push((
            positions[i],
            FieldDef {
                name,
                storage,
                init,
            },
        ));
    }
    placed.sort_by_key(|&(pos, _)| pos);
    let fields = placed.into_iter().map(|(_, f)| f).collect();
    let handlers = handlers
        .iter()
        .map(|h| HandlerDef {
            trigger: trigger(&h.trigger),
            guard: h.when.as_ref(),
            body: &h.body.block,
            origin: h.origin,
        })
        .collect();
    Ok(OwnerDef {
        name,
        fields,
        positions,
        handlers,
        script,
        size: (0, 0),
        hitbox: (0, 0, 0, 0),
        sprite: None,
    })
}
