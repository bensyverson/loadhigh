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

/// The byte set while a scene's field defaults run, so that no map write
/// of theirs is queued (scene_maps.rs ▸ default_writes).
pub(crate) const MAP_HIDDEN: &str = "wMapHidden";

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
    /// Whether some code's spawn (not only a map legend's) fills it.
    pub by_code: bool,
    /// A `recycle` pool's spawn order that code's spawns fill: its count
    /// byte's address ([`ldh_ir::lir::SlotGroup::order`]).
    pub order: Option<u16>,
}

pub(crate) struct Statics {
    /// The locals this pass keeps in their owners' records (held.rs).
    pub held: Vec<crate::held::HeldLocal>,
    /// Program words, vectors and `var`s, in address order.
    pub words: Vec<Symbol>,
    /// Each `var`'s slot and each `let`'s power-on cell (power_on.rs).
    pub vars: HashMap<u32, Slot>,
    /// The starts power-on computes.
    pub power_on: crate::power_on::PowerOn,
    /// The `var`s as fields at their absolute addresses.
    pub var_fields: Vec<Field>,
    pub union_start: u16,
    /// The 16-byte boundary at or after the statics' end: the union's
    /// start under [`UnionAlign::Owner`], whatever `align` this pass took.
    pub owner_start: u16,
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
    /// The counters of each kind's and each scene's `repeat`s that can
    /// wait, hidden fields after its declared ones (repeats.rs).
    pub kind_repeats: Vec<crate::repeats::Counters>,
    pub scene_repeats: Vec<crate::repeats::Counters>,
    /// Per kind and per scene, the fields (by index) whose default does
    /// not fold: their image holds zero, and code computes them at the
    /// spawn or the scene's start (field_defaults.rs).
    pub kind_defaults: Vec<Vec<usize>>,
    pub scene_defaults: Vec<Vec<usize>>,
    /// The two pointers a computed index into an array of records,
    /// unions or arrays sets: a place's, then a value's (indexed.rs).
    pub cursors: Option<(u16, u16)>,
    /// Whether code names a `suspend` of pools or kinds, so an issuer can
    /// find a suspension in force that does not freeze it (named_sites.rs).
    pub named_suspends: bool,
    /// The raster fill's words, when some scene names a band (raster.rs).
    pub raster: Option<crate::raster::Words>,
    /// Each walk's copy in a trail's code, by its binder's origin
    /// (snapshots.rs).
    pub snapshots: HashMap<ast::Origin, Slot>,
    /// The canvases in declaration order, each not one scene's placed
    /// here (canvases.rs).
    pub canvases: Vec<crate::canvases::Entry>,
}

/// What `*at` holds once a placement ran past the address space: WRAM
/// ends at $DFFF, so no real placement ends here, and [`Statics::new`]
/// refuses a program whose placements reach it.
const PAST_END: u16 = u16::MAX;

/// The placement rules of one target's WRAM: the page no small item
/// crosses, and `half`, where WRAM's second 4 KB starts. The emitter keeps
/// a section on one side of it (ldh-gb's WRAMX), so nothing is placed
/// across it either.
#[derive(Clone, Copy)]
pub struct Pages {
    pub size: u16,
    pub half: u16,
}

impl Pages {
    pub fn of(page: u16, wram: ldh_target::Region) -> Self {
        Pages {
            size: page,
            half: wram.start() + wram.len() / 2,
        }
    }
}

/// `at`, or `half` when `bytes` from `at` would straddle it: the placers
/// that do not go through [`place`] (the queue, the shadow OAM, the
/// glyphs) apply the same rule here.
pub(crate) fn off_half(at: u32, bytes: u32, half: u16) -> u32 {
    let half = u32::from(half);
    if at < half && at + bytes > half {
        half
    } else {
        at
    }
}

/// Places `bytes` at `*at`, never across a page unless it is wider than
/// one (then it starts on a page boundary) and never across WRAM's half,
/// and moves past it. A placement past the address space leaves `*at` at
/// [`PAST_END`] instead of wrapping.
pub(crate) fn place(at: &mut u16, bytes: u16, pages: Pages) -> u16 {
    let from = u32::from(*at);
    let (bytes, page) = (u32::from(bytes), u32::from(pages.size));
    let a = if bytes > 1 && from % page != 0 && from / page != (from + bytes - 1) / page {
        (from / page + 1) * page
    } else {
        from
    };
    let a = off_half(a, bytes, pages.half);
    *at = u16::try_from(a + bytes).unwrap_or(PAST_END);
    u16::try_from(a).unwrap_or(PAST_END)
}

/// [`place`] for an item whose bytes the caller names as offsets from its
/// start, each added to the base once it is placed: a frame's slots and a
/// spill area's temporaries are `Abs` addresses, so their extent may cross
/// a page and the sum stays a 16-bit address. `None` when any byte would
/// fall past $FFFF, or `*at` is already [`PAST_END`], so no offset added
/// in u16 overflows. `*at` is then [`PAST_END`], and the program is
/// refused as an [`overrun`].
pub fn place_whole(at: &mut u16, bytes: u16, pages: Pages) -> Option<u16> {
    if *at == PAST_END {
        return None;
    }
    let base = place(at, bytes, pages);
    let fits = base != PAST_END && u32::from(base) + u32::from(bytes) <= 0x1_0000;
    if !fits {
        *at = PAST_END;
    }
    fits.then_some(base)
}

/// What [`overrun`] refuses.
pub(crate) const OVERRUN: &str = "a program whose state overruns WRAM";

/// The refusal of a program whose placements run past WRAM.
pub(crate) fn overrun() -> LowerError {
    LowerError::Unsupported {
        what: OVERRUN.into(),
        at: String::new(),
    }
}

/// Where the scene union starts: on the 16-byte boundary at or after the
/// statics' end, or on the page boundary where the biggest arm would
/// cross a page from there (06 ▸ Memory layout ▸ Placement inside the
/// scene union; program.rs ▸ `lower` learns which).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum UnionAlign {
    #[default]
    Owner,
    Page,
}

impl Statics {
    pub fn new(
        m: &Model<'_>,
        page: u16,
        wram: ldh_target::Region,
        align: UnionAlign,
        code_needs_cursors: bool,
        held: &[crate::held::HeldLocal],
    ) -> Result<Self, LowerError> {
        let p = m.p;
        let page = Pages::of(page, wram);
        let unsupported = |what: &str, o: &ast::Origin| LowerError::Unsupported {
            what: what.to_owned(),
            at: m.at(o),
        };
        // Whether a field default folds to its slot's `n` leaves' numbers;
        // one that does not is computed by code (field_defaults.rs).
        let folds = |e: &ast::Expr, n: usize| crate::composite::folds_to(p, e, m.refs, n);
        // A start value folded to its leaves' numbers, or refused by name
        // (never 0).
        // With none, the type's start: a record's defaults, a union's
        // first variant (composite.rs ▸ start_leaves).
        let starts = |e: Option<&ast::Expr>,
                      t: &ast::Type,
                      n: usize,
                      o: &ast::Origin|
         -> Result<Vec<i64>, LowerError> {
            let raw = |v: Vec<ldh_tables::Value>| v.iter().map(|v| v.raw()).collect();
            match e {
                Some(e) => crate::composite::fold_leaves_in(p, e, m.refs)
                    .filter(|v| v.len() == n)
                    .map(raw)
                    .ok_or_else(|| {
                        unsupported("a field default it cannot fold to a number", &e.origin)
                    }),
                // A slot whose leaves are not its type's (a root field's, a
                // ring's header) starts at zero.
                None if crate::composite::leaves(p, t, m.refs).is_none_or(|l| l.len() != n) => {
                    Ok(vec![0; n])
                }
                None => crate::composite::start_leaves(p, t, m.refs)
                    .filter(|v| v.len() == n)
                    .map(raw)
                    .ok_or_else(|| unsupported("a default it cannot fold to a number", o)),
            }
        };
        let leaves_of = |t: &ast::Type, what: &str, o: &ast::Origin| {
            leaves(p, t, m.refs).ok_or_else(|| {
                let what = format!("{what} holding {}", crate::naming::unlaid(p, t, m.refs));
                unsupported(&what, o)
            })
        };
        // [`leaves_of`] for a `saved` var's own place, its text leaves
        // wide (question 996 (a)).
        let leaves_of_saved = |t: &ast::Type, what: &str, o: &ast::Origin| {
            crate::composite::leaves_saved(p, t, m.refs).ok_or_else(|| {
                let what = format!("{what} holding {}", crate::naming::unlaid(p, t, m.refs));
                unsupported(&what, o)
            })
        };
        // The LIR fields of a slot, one a leaf, named by the field's path,
        // then the trace's view of each union payload field in it, by the
        // tag it waits on (composite.rs ▸ views).
        let lir_fields = |name: &str, slot: &Slot, start: &[i64], t: &ast::Type| -> Vec<Field> {
            let mut out: Vec<Field> = slot
                .leaves
                .iter()
                .zip(start)
                .map(|(l, &start)| Field {
                    name: format!("{name}{}", l.path),
                    offset: slot.offset + l.rel,
                    ty: l.ty,
                    start,
                    traced: l.traced,
                    when: None,
                })
                .collect();
            out.extend(crate::composite::views(p, t, m.refs).into_iter().map(|v| {
                let mut whens: Vec<ldh_ir::FieldWhen> = v
                    .when
                    .iter()
                    .map(|(tag, is)| ldh_ir::FieldWhen {
                        field: format!("{name}{tag}"),
                        is: *is,
                        above: Vec::new(),
                    })
                    .collect();
                // `views` gives a payload view at least one variant.
                let mut last = whens.pop();
                if let Some(l) = &mut last {
                    l.above = whens;
                }
                Field {
                    name: format!("{name}{}", v.path),
                    offset: slot.offset + v.rel,
                    ty: v.ty,
                    start: 0,
                    traced: true,
                    when: last,
                }
            }));
            out
        };
        // One suspend site per `suspend` each time the code lowering
        // lowers it: an inlined proc's and a task's once per call site.
        let mut sites: u16 = 0;
        let mut named_suspends = false;
        for t in m
            .kind_trails
            .iter()
            .chain(&m.scene_trails)
            .flatten()
            .filter(|t| !t.is_branch())
        {
            crate::reach::visit_reach(m, t.block, &mut |s| {
                if matches!(s.kind, StmtKind::Suspend { .. } | StmtKind::Cut { .. }) {
                    sites += 1;
                }
                named_suspends |= matches!(
                    s.kind,
                    StmtKind::Suspend {
                        which: ast::Suspended::Named(_),
                        ..
                    }
                );
            });
        }
        let suspend_bytes = sites.div_ceil(8).max(1);
        let mut at = wram.start();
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
        // The pointer a stored reference's generation test reads through off a fixed
        // address (refs.rs), a script-held reference's fields (script_refs.rs), a pool's
        // `first`, a spawn's reference (pool_values.rs) and late arguments (spawn_args.rs).
        if m.refs == crate::refs::RefForm::Checked
            || crate::script_refs::any(p)
            || crate::pool_values::needs_scratch(p)
            || crate::spawn_args::any_computed(p, m.refs)
        {
            word(crate::refs::REF_AT.to_owned(), 2, &mut at);
        }
        for &e in &m.events {
            word(format!("wEv_{}", p.events[e.index()].name), 3, &mut at);
        }
        // Each event's payload words (payloads.rs).
        for (name, bytes) in crate::payloads::words(m)? {
            word(name, bytes, &mut at);
        }
        let camera = crate::camera::place(m, &mut |n, b| word(n, b, &mut at));
        for (name, bytes) in crate::bg_pal::words(m) {
            word(name, bytes, &mut at);
        }
        crate::ends::refuse_stored_refs(m)?;
        let mut vars = HashMap::new();
        let mut var_fields = Vec::new();
        let power_on = crate::power_on::PowerOn::of(m);
        for &g in &m.vars {
            let d = &p.globals[g.index()];
            // A `saved` var's own place holds a restored text's run whole
            // (question 996 (a)), so its text leaves are wide however its
            // type names them.
            let leaves = if d.saved {
                leaves_of_saved(&d.ty, "a `var`", &d.origin)?
            } else {
                leaves_of(&d.ty, "a `var`", &d.origin)?
            };
            let offset = word(format!("wVar_{}", d.name), size(&leaves), &mut at);
            if at == PAST_END {
                return Err(overrun());
            }
            let slot = Slot { offset, leaves };
            let start = if power_on.vars.contains(&g) {
                vec![0; slot.leaves.len()]
            } else {
                starts(d.value.as_ref(), &d.ty, slot.leaves.len(), &d.origin)?
            };
            var_fields.extend(lir_fields(&d.name, &slot, &start, &d.ty));
            vars.insert(g.0, slot);
        }
        vars.extend(power_on.cells(m, &mut |n, b| word(n, b, &mut at)));
        let raster = {
            let of = |g: ast::GlobalId| {
                vars.get(&g.0)
                    .filter(|_| m.vars.contains(&g))
                    .map(|s: &Slot| (s.offset, s.scalar()))
            };
            crate::raster::place(m, &of, &mut |n, b| word(n, b, &mut at))
        };
        if crate::settings::any_window(m) {
            for (name, bytes) in crate::settings::HUD_WORDS {
                word(name.to_owned(), bytes, &mut at);
            }
        }
        // Each `rng`'s stream word, seeded at power-on as a `var` starts
        // (rand_streams.rs).
        var_fields.extend(crate::rand_streams::words(p, &mut |n, b| {
            word(n, b, &mut at)
        }));
        let cursors = (code_needs_cursors || crate::indexed::needs_cursors(p)).then(|| {
            (
                word(crate::indexed::CURSOR_PLACE.to_owned(), 2, &mut at),
                word(crate::indexed::CURSOR_VALUE.to_owned(), 2, &mut at),
            )
        });
        if crate::text_store::stages() > 0 {
            let bytes = crate::text_store::stages() * crate::text_store::text_bytes();
            word(crate::text_store::STAGE.to_owned(), bytes, &mut at);
        }
        let frames = crate::frames::frames(m, &mut at, page, &mut words);
        let task_frames = crate::frames::task_frames(m, &mut at, page, &mut words);
        let snapshots = crate::snapshots::place(m, &mut at, page, &mut words);
        let mut rings = crate::rings::place(m, &mut at, page, &mut words)?;
        let mut groups = crate::slot_groups::groups(m)?;
        crate::recycles::place_orders(m, &mut groups, &mut at, page, &mut words);
        crate::played::place(m, &mut at, page, &mut words);
        crate::sprite_looks::place(m, &mut at, page, &mut words);
        let mut canvases = crate::canvases::of(m);
        crate::canvases::place_statics(&mut canvases, &mut |name, bytes| {
            let address = place(&mut at, bytes, page);
            words.push(Symbol {
                name,
                address,
                bytes,
            });
            address
        });
        // The shadows of the `ram` maps several scenes show, or a power-on
        // start reads, which no scene's arm of the union can hold (06 ▸
        // Memory layout).
        for (_, name, bytes) in crate::scene_maps::var_shadows(m, &power_on) {
            let address = place(&mut at, bytes, page);
            words.push(Symbol {
                name,
                address,
                bytes,
            });
        }
        if at == PAST_END {
            return Err(overrun());
        }
        let ceil = |step: u16| {
            let step = u32::from(step);
            u16::try_from(u32::from(at).div_ceil(step) * step).map_err(|_| overrun())
        };
        let owner_start = ceil(crate::memory::OWNER_ALIGN)?;
        let union_start = match align {
            UnionAlign::Owner => owner_start,
            UnionAlign::Page => ceil(page.size)?,
        };

        // The blocks of an owner's trails, whose `repeat`s keep counters.
        let mut kind_fields = Vec::new();
        let mut kind_lir_fields = Vec::new();
        let walk_slots = |src: &ast::ForSource| crate::repeats::walk_slots(m, &groups, src);
        let mut kind_repeats = Vec::new();
        let mut kind_defaults = Vec::new();
        for (ki, &k) in m.kinds.iter().enumerate() {
            let d = &p.kinds[k.index()];
            let mut next = ACTOR_BASE;
            let mut slots = Vec::new();
            let mut lir = Vec::new();
            let mut computed = Vec::new();
            for (fi, f) in d.fields.iter().enumerate() {
                // A root field's storage is the base's (patterns.md §8),
                // whatever its declared type (`anim`, `frame`).
                let (offset, lv) = match f.root {
                    Some(r) => (root_offset(r), root_leaves(r)),
                    None => {
                        let lv = leaves_of(&f.decl.ty, "a field", &f.decl.origin)?;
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
                    // Computed at the spawn (field_defaults.rs).
                    (Some(e), _) if !folds(e, slot.leaves.len()) => {
                        computed.push(fi);
                        vec![0; slot.leaves.len()]
                    }
                    _ => starts(default, &f.decl.ty, slot.leaves.len(), &f.decl.origin)?,
                };
                // A root field's type is its declared one, never a union.
                lir.extend(lir_fields(&f.decl.name, &slot, &start, &f.decl.ty));
                slots.push(slot);
            }
            let mut counters =
                crate::repeats::place(p, trail_blocks(&m.kind_trails[ki]), &walk_slots, &mut next);
            counters.hold(m, held, lir::ScriptOwner::Kind(ki), &mut next);
            lir.extend(crate::repeats::fields(&counters));
            kind_repeats.push(counters);
            kind_defaults.push(computed);
            lir.sort_by_key(|f| f.offset);
            kind_fields.push(slots);
            kind_lir_fields.push(lir);
        }

        let mut scene_fields = Vec::new();
        let mut scene_lir_fields = Vec::new();
        let mut scene_repeats = Vec::new();
        let mut scene_defaults = Vec::new();
        for (si, &s) in m.scenes.iter().enumerate() {
            let d = &p.scenes[s.index()];
            let mut next = 1;
            let mut slots = Vec::new();
            let mut lir = Vec::new();
            let mut computed = Vec::new();
            for (fi, f) in d.fields.iter().enumerate() {
                let lv = match rings.get_mut(&(scene_fields.len(), fi)) {
                    Some(r) => {
                        r.head = union_start + next;
                        crate::rings::header()
                    }
                    None => leaves_of(&f.ty, "a field", &f.origin)?,
                };
                let slot = Slot {
                    offset: next,
                    leaves: lv,
                };
                next += size(&slot.leaves);
                let start = match &f.default {
                    // Computed at the scene's start (field_defaults.rs).
                    Some(e) if !folds(e, slot.leaves.len()) => {
                        computed.push(fi);
                        vec![0; slot.leaves.len()]
                    }
                    _ => starts(f.default.as_ref(), &f.ty, slot.leaves.len(), &f.origin)?,
                };
                lir.extend(lir_fields(&f.name, &slot, &start, &f.ty));
                slots.push(slot);
            }
            let mut counters =
                crate::repeats::place(p, trail_blocks(&m.scene_trails[si]), &walk_slots, &mut next);
            counters.hold(m, held, lir::ScriptOwner::Scene(si), &mut next);
            lir.extend(crate::repeats::fields(&counters));
            scene_repeats.push(counters);
            scene_defaults.push(computed);
            scene_fields.push(slots);
            scene_lir_fields.push(lir);
        }

        let mut pooled = vec![false; m.kinds.len()];
        for g in &groups {
            pooled[g.kind] |= g.pool.is_some();
        }
        Ok(Statics {
            words,
            vars,
            power_on,
            var_fields,
            union_start,
            owner_start,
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
            held: held.to_vec(),
            kind_repeats,
            scene_repeats,
            kind_defaults,
            scene_defaults,
            cursors,
            named_suspends,
            raster,
            snapshots,
            canvases,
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

    /// The counters of `owner`'s `repeat`s that can wait.
    pub fn repeats(&self, owner: lir::ScriptOwner) -> &crate::repeats::Counters {
        match owner {
            lir::ScriptOwner::Kind(k) => &self.kind_repeats[k],
            lir::ScriptOwner::Scene(s) => &self.scene_repeats[s],
        }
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

/// The blocks of an owner's trails (not their `race` branches, which
/// are inside them).
fn trail_blocks<'a>(ts: &[crate::model::TrailSrc<'a>]) -> Vec<&'a ast::Block> {
    ts.iter()
        .filter(|t| !t.is_branch())
        .map(|t| t.block)
        .collect()
}

/// Every statement of a block and its nested blocks, in order (ldh-ir's,
/// shared with the checker).
pub(crate) use ldh_ir::reach::visit;
