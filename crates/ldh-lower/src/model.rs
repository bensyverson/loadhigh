//! The typed AST in walk order: kinds, scenes, pools, `var`s and events in
//! declaration order (the typed AST's lists are in name order), each
//! owner's trails (handlers in declaration order, then the main script),
//! and each trail's `waits` fact.

use ldh_check::Waits;
use ldh_ir::ast::{self, Origin};
use ldh_ir::lir::{ScriptOwner, Trigger};

use crate::LowerError;
use crate::waits::{FirstWaits, body_waits, first_waits};

/// Declaration order: file, then byte offset.
fn order_key(o: &Origin) -> (u32, u32) {
    (o.file.0, o.span.start)
}

fn in_order<T>(items: &[T], origin: impl Fn(&T) -> &Origin) -> Vec<usize> {
    let mut ix: Vec<usize> = (0..items.len()).collect();
    ix.sort_by_key(|&i| order_key(origin(&items[i])));
    ix
}

/// One trail's source.
pub(crate) struct TrailSrc<'a> {
    pub name: String,
    pub trigger: Trigger,
    /// The statements it runs: a handler's or the main script's body, or
    /// for a `race` branch's trail ([`Trigger::Branch`]) the branch.
    pub block: &'a ast::Block,
    pub when: Option<&'a ast::Expr>,
    pub origin: &'a Origin,
    /// The trigger's own binders (`on hit K as b`), which this slice does
    /// not lower a use of.
    pub binders: Vec<ast::LocalSlot>,
    pub waits: Waits,
    /// The waits that store to this trail's own record: `waits` less the
    /// `race` branches after the first, which have records of their own
    /// (patterns.md §8). It decides the record's shape.
    pub record_waits: Waits,
    pub first: FirstWaits,
}

impl TrailSrc<'_> {
    pub fn is_main(&self) -> bool {
        self.trigger == Trigger::Main
    }

    /// Whether this is a `race` branch's trail, whose code is its parent
    /// trail's script's.
    pub fn is_branch(&self) -> bool {
        self.trigger == Trigger::Branch
    }

    /// Whether the trail has no record: a handler that never waits. A
    /// `race` branch after the first always has one, waits or not: the
    /// fork stores its resume there and the walk first runs it at that
    /// record's turn, later in the fork's tick (review rv129 F2).
    pub fn is_d(&self) -> bool {
        !self.is_main()
            && !self.is_branch()
            && self.waits == Waits::Never
            && !matches!(self.trigger, Trigger::Every(_) | Trigger::When)
    }
}

/// An owner's trails in walk order, and its `race`s' trails.
type OwnerTrails<'a> = (Vec<TrailSrc<'a>>, Vec<crate::races::RaceTrails>);

/// The program in walk order.
pub(crate) struct Model<'a> {
    pub p: &'a ast::Program,
    /// LIR kind index → typed id.
    pub kinds: Vec<ast::KindId>,
    pub scenes: Vec<ast::SceneId>,
    pub events: Vec<ast::EventId>,
    pub pools: Vec<ast::PoolId>,
    /// The `var`s, in declaration order.
    pub vars: Vec<ast::GlobalId>,
    pub kind_trails: Vec<Vec<TrailSrc<'a>>>,
    pub scene_trails: Vec<Vec<TrailSrc<'a>>>,
    /// Every `race`'s trails, by its owner (races.rs).
    pub races: Vec<(ScriptOwner, crate::races::RaceTrails)>,
    /// How a stored reference to an actor is kept (refs.rs).
    pub refs: crate::refs::RefForm,
    /// Each file's name and line starts, for block positions.
    files: Vec<(String, Vec<u32>)>,
    /// Whether some record field's default calls a proc (pinned.rs).
    pub effectful_defaults: bool,
    /// Per kind (walk index): whether a `kill` of another actor can end
    /// one of its slots (kills.rs).
    pub killable: Vec<bool>,
    /// Per callable: whether a call of it is lowered in place (placed.rs).
    pub placed: Vec<bool>,
    /// Why each `for` over an array or a table that could not be
    /// rewritten (for_arrays.rs) is refused, by the `for`'s origin.
    pub for_refusals: crate::for_arrays::Refusals,
    /// The walks' copies (by binder origin) whose walk's body can wait
    /// (for_arrays.rs ▸ Walks::waiting).
    pub waiting_snapshots: std::collections::HashSet<Origin>,
    /// The (task, trail) pairs this lowering shares (shares.rs).
    pub shares: crate::shares::Shares,
    /// Each shared pair's canonical path and records, and every site's
    /// canonical path (shares.rs ▸ Canon).
    pub canon: crate::shares::Canon,
    /// What the code lowering meets of each copied pair, for the next
    /// pass's choice (shares.rs ▸ Measure).
    pub measured: std::cell::RefCell<crate::shares::Measured>,
}

impl<'a> Model<'a> {
    pub fn new(checked: &'a ldh_check::Checked<'_>) -> Result<Self, LowerError> {
        let p = checked.runnable().ok_or(LowerError::NotRunnable)?;
        Self::over(checked, p, &Default::default(), &Default::default())
    }

    /// The model of `p`, which is the checked program's typed AST or the
    /// lowering's rewrite of it (for_arrays.rs): the checker's facts are
    /// keyed by body spans, which a rewrite keeps.
    pub fn over(
        checked: &'a ldh_check::Checked<'_>,
        p: &'a ast::Program,
        walks: &crate::for_arrays::Walks,
        shares: &crate::shares::Shares,
    ) -> Result<Self, LowerError> {
        let kinds = in_order(&p.kinds, |k| &k.origin)
            .into_iter()
            .map(|i| ast::KindId(i as u32))
            .collect::<Vec<_>>();
        let scenes = in_order(&p.scenes, |s| &s.origin)
            .into_iter()
            .map(|i| ast::SceneId(i as u32))
            .collect();
        let events = in_order(&p.events, |e| &e.origin)
            .into_iter()
            .map(|i| ast::EventId(i as u32))
            .collect();
        let pools = in_order(&p.pools, |e| &e.origin)
            .into_iter()
            .map(|i| ast::PoolId(i as u32))
            .collect();
        let vars = in_order(&p.globals, |g| &g.origin)
            .into_iter()
            .filter(|&i| p.globals[i].mutability == ast::Mutability::Var)
            .map(|i| ast::GlobalId(i as u32))
            .collect();
        let files = checked
            .program
            .files
            .iter()
            .map(|f| {
                let starts = std::iter::once(0)
                    .chain(f.source().match_indices('\n').map(|(i, _)| i as u32 + 1))
                    .collect();
                (f.file_name().to_owned(), starts)
            })
            .collect();
        let mut m = Model {
            p,
            kinds,
            scenes,
            events,
            pools,
            vars,
            kind_trails: Vec::new(),
            scene_trails: Vec::new(),
            races: Vec::new(),
            refs: crate::refs::RefForm::Address,
            files,
            effectful_defaults: crate::pinned::effectful_defaults(p),
            killable: Vec::new(),
            placed: Vec::new(),
            for_refusals: walks.refused.clone(),
            waiting_snapshots: walks.waiting.clone(),
            shares: shares.clone(),
            canon: Default::default(),
            measured: Default::default(),
        };
        m.refs = crate::refs::RefForm::of(&m);
        m.killable = crate::kills::killable(&m);
        m.placed = crate::placed::placed_set(&m);
        let facts = &checked.program.effects;
        // A kind no scene can spawn is dead code, left out: it keeps its
        // place and its fields, and has no trail, so none of its code, nor
        // a routine only it calls, is built (question 810 (b); the checker
        // warns of it with W-KIND-NEVER-SPAWNED, from the same walk).
        let live = ldh_ir::spawns::spawnable_kinds(p);
        let mut canon = crate::shares::Canon::default();
        for &k in &m.kinds.clone() {
            if !live[k.index()] {
                m.kind_trails.push(Vec::new());
                continue;
            }
            let d = &p.kinds[k.index()];
            let owner = ScriptOwner::Kind(m.kind_trails.len());
            let (t, races) =
                m.trails(owner, &d.handlers, &d.script, &d.origin, facts, &mut canon)?;
            m.races.extend(races.into_iter().map(|r| (owner, r)));
            m.kind_trails.push(t);
        }
        for &s in &m.scenes.clone() {
            let d = &p.scenes[s.index()];
            let owner = ScriptOwner::Scene(m.scene_trails.len());
            let (t, races) =
                m.trails(owner, &d.handlers, &d.script, &d.origin, facts, &mut canon)?;
            m.races.extend(races.into_iter().map(|r| (owner, r)));
            m.scene_trails.push(t);
        }
        m.canon = canon;
        Ok(m)
    }

    /// The target's machine facts (06 ▸ The target seam).
    pub fn profile(&self) -> &'static ldh_target::Profile {
        self.p
            .game
            .as_ref()
            .map_or(ast::Target::Dmg, |g| g.target)
            .profile()
    }

    /// The LIR kind index of a typed kind.
    pub fn kind_ix(&self, k: ast::KindId) -> usize {
        self.kinds.iter().position(|&x| x == k).expect("every kind")
    }

    pub fn scene_ix(&self, s: ast::SceneId) -> usize {
        self.scenes
            .iter()
            .position(|&x| x == s)
            .expect("every scene")
    }

    pub fn event_ix(&self, e: ast::EventId) -> usize {
        self.events
            .iter()
            .position(|&x| x == e)
            .expect("every event")
    }

    /// How many files are the program's own: the std modules' are
    /// numbered after them (ldh-check std_merge.rs).
    pub fn own_files(&self) -> usize {
        self.files.len()
    }

    /// `file:line` of an origin, and the file and line apart.
    pub fn position(&self, o: &Origin) -> (String, u32) {
        match self.files.get(o.file.0 as usize) {
            Some((name, starts)) => {
                let line = starts.partition_point(|&s| s <= o.span.start);
                (name.clone(), line as u32)
            }
            None => ("<std>".to_owned(), 0),
        }
    }

    pub fn at(&self, o: &Origin) -> String {
        let (f, l) = self.position(o);
        format!("{f}:{l}")
    }

    fn trails(
        &self,
        who: ScriptOwner,
        handlers: &'a [ast::Handler],
        script: &'a ast::Body,
        owner: &'a Origin,
        facts: &ldh_check::EffectFacts,
        canon: &mut crate::shares::Canon,
    ) -> Result<OwnerTrails<'a>, LowerError> {
        let mut out = Vec::new();
        let mut races = Vec::new();
        for i in in_order(handlers, |h| &h.origin) {
            let h = &handlers[i];
            let (name, trigger, binders) = self.trigger(&h.trigger, &h.origin)?;
            // A `when c` handler's `when` is its edge's condition
            // (trail_code.rs), not a level test.
            let when = match &h.trigger {
                ast::Trigger::When(c) => Some(c),
                _ => h.when.as_ref(),
            };
            out.push(self.trail(name, trigger, &h.body, when, &h.origin, binders, facts)?);
            let parent = out.len() - 1;
            let mut walk = crate::branch_trails::TrailWalk::new(who.into(), canon);
            self.branch_trails(
                &h.body.block,
                parent,
                &Vec::new(),
                &mut out,
                &mut races,
                &mut walk,
            )?;
        }
        if !script.block.is_empty() {
            out.push(self.trail(
                "main".into(),
                Trigger::Main,
                script,
                None,
                owner,
                vec![],
                facts,
            )?);
            let parent = out.len() - 1;
            let mut walk = crate::branch_trails::TrailWalk::new(who.into(), canon);
            self.branch_trails(
                &script.block,
                parent,
                &Vec::new(),
                &mut out,
                &mut races,
                &mut walk,
            )?;
        }
        Ok((out, races))
    }

    #[allow(clippy::too_many_arguments)]
    fn trail(
        &self,
        name: String,
        trigger: Trigger,
        body: &'a ast::Body,
        when: Option<&'a ast::Expr>,
        origin: &'a Origin,
        binders: Vec<ast::LocalSlot>,
        facts: &ldh_check::EffectFacts,
    ) -> Result<TrailSrc<'a>, LowerError> {
        // An `every N` handler's trail is timed by its trigger whether or
        // not its body waits (06 ▸ Handlers; patterns.md §9), as the
        // checker counts it. One whose body waits keeps its phase in a
        // counter of its owner's (trail_code.rs ▸ every_phase).
        let own = body_waits(self.p, &body.block).map(|w| match trigger {
            Trigger::Every(_) => Waits::Timed,
            _ => w,
        });
        // The checker's fact for the same body, which the lowering asserts
        // (06 ▸ Trails): a disagreement is a compiler crash.
        let checker = facts
            .bodies
            .iter()
            .find(|(k, _)| {
                k.file == origin.file.0 as usize
                    && k.start == origin.span.start as usize
                    && k.end == origin.span.end as usize
            })
            .map(|(_, e)| e.waits);
        let waits = match (own, checker) {
            (Some(w), Some(c)) if w == c => w,
            // A construct the code lowering refuses by name: the checker's.
            (None, Some(c)) => c,
            (Some(w), Some(c)) => {
                return Err(LowerError::Internal(format!(
                    "{}: the checker's waits fact is {c:?}, the code's {w:?}",
                    self.at(origin)
                )));
            }
            (_, None) => {
                return Err(LowerError::Internal(format!(
                    "{}: the checker gave no waits fact for `{name}`",
                    self.at(origin)
                )));
            }
        };
        let first = first_waits(self.p, &body.block);
        // A construct `record_waits` cannot read: the whole trail's fact,
        // which is never less.
        let record_waits = crate::races::record_waits(self.p, &body.block).unwrap_or(waits);
        Ok(TrailSrc {
            name,
            trigger,
            block: &body.block,
            when,
            origin,
            binders,
            waits,
            record_waits,
            first,
        })
    }

    fn trigger(
        &self,
        t: &ast::Trigger,
        o: &Origin,
    ) -> Result<(String, Trigger, Vec<ast::LocalSlot>), LowerError> {
        let unsupported = |what: &str| LowerError::Unsupported {
            what: what.to_owned(),
            at: self.at(o),
        };
        Ok(match t {
            ast::Trigger::Press(b) => (
                format!("on press {}", button(*b)),
                Trigger::Press(*b),
                vec![],
            ),
            ast::Trigger::Release(b) => (
                format!("on release {}", button(*b)),
                Trigger::Release(*b),
                vec![],
            ),
            ast::Trigger::EveryFrame => ("every frame".into(), Trigger::EveryFrame, vec![]),
            // A T record's timer is 16 bits (patterns.md §8), and starts at
            // N + 1 (program.rs ▸ idle_and_end).
            ast::Trigger::Every(n) if *n >= u32::from(u16::MAX) => {
                return Err(unsupported("an `every` past 65,534 frames"));
            }
            ast::Trigger::Every(n) => (format!("every {n}"), Trigger::Every(*n), vec![]),
            // The payload's binders are bound at the handler's entry
            // (payloads.rs), not kept as `on hit`'s are.
            ast::Trigger::Event { event, .. } => {
                let name = &self.p.events[event.index()].name;
                (
                    format!("on {name}"),
                    Trigger::Event(self.event_ix(*event)),
                    vec![],
                )
            }
            ast::Trigger::Hit { target, binder } => {
                let ast::HitTarget::Kind(k) = target else {
                    return Err(unsupported("`on hit` of a protocol"));
                };
                let name = &self.p.kinds[k.index()].name;
                (
                    format!("on hit {name}"),
                    Trigger::Hit(self.kind_ix(*k)),
                    binder.iter().map(|b| b.slot).collect(),
                )
            }
            ast::Trigger::When(_) => (
                format!("when@{}", self.position(o).1),
                Trigger::When,
                Vec::new(),
            ),
        })
    }
}

/// A button's source name (`a`, `start`).
fn button(b: ldh_ir::Button) -> String {
    format!("{b:?}").to_lowercase()
}

/// A kind's collision box: the declared one at its `at`, or with no `at`
/// bottom-centered in the sprite, floor-divided; with no `hitbox`, the
/// sprite's own box (the interpreter's rule, ldh-interp model.rs ▸
/// hitbox).
pub(crate) fn hitbox(k: &ldh_ir::ast::KindDecl) -> ldh_ir::lir::Hitbox {
    let (w, h) = (i32::from(k.size.width), i32::from(k.size.height));
    let (x, y, bw, bh) = match &k.hitbox {
        None => (0, 0, w, h),
        Some(b) => {
            let (bw, bh) = (i32::from(b.size.width), i32::from(b.size.height));
            match b.at {
                Some((x, y)) => (i32::from(x), i32::from(y), bw, bh),
                None => ((w - bw).div_euclid(2), h - bh, bw, bh),
            }
        }
    };
    ldh_ir::lir::Hitbox {
        x: x as i16,
        y: y as i16,
        w: bw as u16,
        h: bh as u16,
    }
}
