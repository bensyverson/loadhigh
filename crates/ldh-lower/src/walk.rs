//! Each kind's walk and each scene's phase 3, dispatches and phase-4
//! entries (06 ▸ Resume, ▸ Events; patterns.md §9, K8).

use ldh_ir::lir::{Dispatch, Entry, HitEntry, KindStep, OwnerAt, Raise, Shape, Trigger, WalkStep};

use crate::analysis::{Facts, OwnerKey, TrailRef, kinds_in};
use crate::code::ScriptCode;
use crate::model::Model;
use crate::statics::Statics;

/// Whether a trail is in its owner's walk: an event or `on hit` handler
/// that never waits is entered only by `emit` or phase 4.
fn walked(shape: Shape, trigger: &Trigger) -> bool {
    !(shape == Shape::D && matches!(trigger, Trigger::Event(_) | Trigger::Hit(_)))
}

pub(crate) struct Walks<'x, 'a> {
    pub m: &'x Model<'a>,
    pub statics: &'x Statics,
    pub facts: &'x Facts,
    pub trails: &'x [TrailRef<'x, 'a>],
    pub code: &'x [ScriptCode],
    /// Per group: each slot's address.
    pub slots: &'x [Vec<u16>],
}

impl Walks<'_, '_> {
    fn trail(&self, owner: OwnerKey, j: usize) -> &TrailRef<'_, '_> {
        self.trails
            .iter()
            .find(|t| t.owner == owner && t.index == j)
            .expect("every trail")
    }

    /// Every named site, with the kinds it freezes (named_sites.rs).
    fn named(&self) -> Vec<(usize, Vec<usize>)> {
        self.code
            .iter()
            .flat_map(|c| c.named_sites.iter().cloned())
            .collect()
    }

    /// Whether some of `sites` is named: a trail after its issuer in the
    /// walk may not be frozen by it, so its freeze test goes on into the
    /// second walk rather than end the walk.
    fn any_named(&self, sites: &[usize]) -> bool {
        let named = self.named();
        sites
            .iter()
            .any(|&s| crate::named_sites::freezes(&named, s).is_some())
    }

    /// Those of the scene's `sites` that freeze an owner of `kind` (None:
    /// the scene).
    fn freezing(&self, sites: &[usize], kind: Option<usize>) -> Vec<usize> {
        let named = self.named();
        sites
            .iter()
            .copied()
            .filter(|&s| crate::named_sites::freezes_owner(&named, s, kind))
            .collect()
    }

    fn shape(&self, owner: OwnerKey, j: usize) -> Shape {
        match owner {
            OwnerKey::Kind(k) => self.facts.kind_shapes[k][j],
            OwnerKey::Scene(s) => self.facts.scene_shapes[s][j],
        }
    }

    /// The sites a trail holds, then those it reaches only by `emit`.
    fn sites(&self, owner: OwnerKey, j: usize) -> (Vec<usize>, Vec<usize>) {
        let t = self.trail(owner, j);
        // A `race` branch's sites are its parent trail's, tested there,
        // but for those its own code issues at its own record's turn
        // (branch_sites.rs).
        if t.src.is_branch() {
            let own = self.code[t.script]
                .branch_sites
                .iter()
                .filter(|&&(trail, _)| trail == j)
                .map(|&(_, site)| site)
                .collect();
            return (own, Vec::new());
        }
        (
            self.code[t.script].sites.clone(),
            self.facts.sites_by_emit[t.script].clone(),
        )
    }

    /// Whether `race` branch records of trail `j`'s script follow it: the
    /// suspension `j` issues does not freeze them, so a freeze test after
    /// `j` must go into the second walk rather than end the walk.
    fn branches_after(&self, owner: OwnerKey, j: usize, len: usize) -> bool {
        let script = self.trail(owner, j).script;
        (j + 1..len).any(|x| {
            let t = self.trail(owner, x);
            t.src.is_branch() && t.script == script
        })
    }

    pub fn kind_walk(&self, k: usize) -> Vec<KindStep> {
        let owner = OwnerKey::Kind(k);
        let ts = &self.m.kind_trails[k];
        let mut steps = Vec::new();
        for (j, t) in ts.iter().enumerate() {
            if !walked(self.shape(owner, j), &t.trigger) {
                continue;
            }
            steps.push(KindStep::Trail(j));
            if self.facts.kind_kills[k][j] {
                steps.push(KindStep::KillTest);
            }
            let (own, by_emit) = self.sites(owner, j);
            if !own.is_empty() || !by_emit.is_empty() {
                let later = (j + 1..ts.len()).any(|x| self.facts.raisable_anywhere(owner, x));
                let mut sites = own.clone();
                sites.extend(by_emit);
                steps.push(KindStep::FreezeTest {
                    into_second: own.is_empty()
                        || later
                        || self.branches_after(owner, j, ts.len())
                        || self.any_named(&sites),
                    sites,
                });
            }
        }
        steps
    }

    pub fn scene_walk(&self, s: usize, groups: &[usize]) -> Vec<WalkStep> {
        let owner = OwnerKey::Scene(s);
        let in_scene = &self.facts.scene_sites[s];
        let reach = |own: &[usize], by: &[usize]| -> (Vec<usize>, bool) {
            let own: Vec<usize> = own
                .iter()
                .copied()
                .filter(|x| in_scene.contains(x))
                .collect();
            let by: Vec<usize> = by
                .iter()
                .copied()
                .filter(|x| in_scene.contains(x))
                .collect();
            let only_by_emit = own.is_empty() && !by.is_empty();
            let mut all = own;
            all.extend(by);
            (all, only_by_emit)
        };
        // Whether a raisable record lies at or after walk position `from`
        // (scene trails first, then the groups).
        let raisable_from = |trail: usize, group: usize| -> bool {
            (trail..self.m.scene_trails[s].len())
                .any(|j| self.facts.raise(s, owner, j) != Raise::Never)
                || groups[group.min(groups.len())..].iter().any(|&g| {
                    let k = self.statics.groups[g].kind;
                    (0..self.m.kind_trails[k].len())
                        .any(|j| self.facts.raise(s, OwnerKey::Kind(k), j) != Raise::Never)
                })
        };
        let mut steps = Vec::new();
        let len = self.m.scene_trails[s].len();
        for j in 0..len {
            steps.push(WalkStep::SceneTrail(j));
            let (own, by) = self.sites(owner, j);
            let (sites, only_by_emit) = reach(&own, &by);
            if !sites.is_empty() {
                steps.push(WalkStep::FreezeTest {
                    into_second: only_by_emit
                        || raisable_from(j + 1, 0)
                        || self.branches_after(owner, j, len)
                        || self.any_named(&sites),
                    sites,
                });
            }
        }
        for (gi, &g) in groups.iter().enumerate() {
            steps.push(WalkStep::Slots(g));
            let k = self.statics.groups[g].kind;
            let mut sites = Vec::new();
            let mut only_by_emit = false;
            for j in 0..self.m.kind_trails[k].len() {
                let (own, by) = self.sites(OwnerKey::Kind(k), j);
                let (all, only) = reach(&own, &by);
                sites.extend(all);
                only_by_emit |= only;
            }
            if !sites.is_empty() {
                sites.sort();
                sites.dedup();
                // A test after each slot: the kind's own later slots count.
                let later = if self.statics.groups[g].capacity > 1 {
                    gi
                } else {
                    gi + 1
                };
                let last = self.m.scene_trails[s].len();
                steps.push(WalkStep::FreezeTest {
                    into_second: only_by_emit
                        || raisable_from(last, later)
                        || self.any_named(&sites),
                    sites,
                });
            }
        }
        steps
    }

    fn entry(&self, s: usize, owner: OwnerKey, at: OwnerAt, j: usize) -> Entry {
        let t = self.trail(owner, j);
        let suspends = self.facts.scene_suspends[s];
        let raise = self.facts.raise(s, owner, j);
        Entry {
            owner: at,
            trail: j,
            script: t.script,
            freeze: if suspends {
                let kind = match owner {
                    OwnerKey::Kind(k) => Some(k),
                    OwnerKey::Scene(_) => None,
                };
                self.freezing(&self.facts.scene_sites[s], kind)
            } else {
                Vec::new()
            },
            mark: suspends && raise != Raise::Never,
            until_blocks: if raise != Raise::Never && t.src.first.mixed() {
                self.code[t.script].until_blocks.clone()
            } else {
                Vec::new()
            },
            raise,
        }
    }

    pub fn dispatches(&self, s: usize, groups: &[usize]) -> Vec<Dispatch> {
        let mut out = Vec::new();
        for e in 0..self.m.events.len() {
            let mut entries = Vec::new();
            for (j, t) in self.m.scene_trails[s].iter().enumerate() {
                if t.trigger == Trigger::Event(e) {
                    entries.push(self.entry(s, OwnerKey::Scene(s), OwnerAt::Scene, j));
                }
            }
            for &g in groups {
                let k = self.statics.groups[g].kind;
                for &address in &self.slots[g] {
                    for (j, t) in self.m.kind_trails[k].iter().enumerate() {
                        if t.trigger == Trigger::Event(e) {
                            let at = OwnerAt::Slot { kind: k, address };
                            entries.push(self.entry(s, OwnerKey::Kind(k), at, j));
                        }
                    }
                }
            }
            if !entries.is_empty() {
                out.push(Dispatch { event: e, entries });
            }
        }
        out
    }

    pub fn hits(&self, s: usize) -> Vec<HitEntry> {
        let ks = kinds_in(self.statics, s);
        let mut out = Vec::new();
        for &k in &ks {
            for (j, t) in self.m.kind_trails[k].iter().enumerate() {
                if let Trigger::Hit(target) = t.trigger
                    && ks.contains(&target)
                {
                    out.push(HitEntry {
                        kind: k,
                        trail: j,
                        target,
                        freeze: if self.facts.scene_suspends[s] {
                            self.freezing(&self.facts.scene_sites[s], Some(k))
                        } else {
                            Vec::new()
                        },
                    });
                }
            }
        }
        out
    }
}
