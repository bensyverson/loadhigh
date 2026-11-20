//! The facts the walk, the dispatches and the layout need from the lowered
//! code (06 ▸ Resume; patterns.md §8, §9, K8 raise): each trail's place in
//! the walk, who emits each event in each scene and from which place,
//! whether each entry raises, the final trail shapes (an R trail that a
//! raise can reach with a yield or a `wait press` is T), the raise links,
//! which trails can kill their own slot, and the suspend sites each trail
//! holds or reaches through an `emit`.

use ldh_check::Waits;
use ldh_ir::lir::{Raise, Shape, Trigger};

use crate::LowerError;
use crate::code::ScriptCode;
use crate::model::{Model, TrailSrc};
use crate::statics::Statics;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OwnerKey {
    Scene(usize),
    Kind(usize),
}

/// One trail with its code.
pub(crate) struct TrailRef<'s, 'a> {
    pub owner: OwnerKey,
    pub index: usize,
    pub src: &'s TrailSrc<'a>,
    pub script: usize,
    pub place: u8,
}

/// Who emits an event: the place of the turn it runs at (phase 4's after
/// every turn) and, for an actor's turn, its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Emitter {
    place: u8,
    kind: Option<usize>,
}

pub(crate) struct Facts {
    pub phase4: u8,
    /// Per (scene, owner, trail): the raise rule of an entry from that
    /// scene's dispatch.
    raises: Vec<(usize, OwnerKey, usize, Raise)>,
    pub kind_shapes: Vec<Vec<Shape>>,
    pub scene_shapes: Vec<Vec<Shape>>,
    pub kind_links: Vec<Vec<bool>>,
    pub scene_links: Vec<Vec<bool>>,
    /// Per scene: whether a suspend site can run there.
    pub scene_suspends: Vec<bool>,
    /// Per scene: the sites that can run there.
    pub scene_sites: Vec<Vec<usize>>,
    /// Per script: sites reachable only through an `emit`.
    pub sites_by_emit: Vec<Vec<usize>>,
    /// Per kind trail: whether it can kill its own slot.
    pub kind_kills: Vec<Vec<bool>>,
    /// Whether any entry compares the emitter's place.
    pub compares: bool,
}

impl Facts {
    pub fn raise(&self, scene: usize, owner: OwnerKey, trail: usize) -> Raise {
        self.raises
            .iter()
            .find(|(s, o, t, _)| *s == scene && *o == owner && *t == trail)
            .map_or(Raise::Never, |r| r.3.clone())
    }

    /// Whether some scene's dispatch can raise the trail's record.
    pub fn raisable_anywhere(&self, owner: OwnerKey, trail: usize) -> bool {
        self.raises
            .iter()
            .any(|(_, o, t, r)| *o == owner && *t == trail && *r != Raise::Never)
    }
}

/// Each kind's first trail's place: scene trails take the places below
/// the most any scene has, so a kind's places are one constant in every
/// scene its shared code runs in.
pub(crate) fn kind_bases(m: &Model<'_>) -> Result<Vec<u8>, LowerError> {
    let mut next = m.scene_trails.iter().map(Vec::len).max().unwrap_or(0);
    let mut bases = Vec::new();
    for ts in &m.kind_trails {
        bases.push(next as u8);
        next += ts.len();
    }
    if next >= usize::from(u8::MAX) {
        return Err(LowerError::Unsupported {
            what: "more than 254 trails of kinds and scenes".into(),
            at: String::new(),
        });
    }
    Ok(bases)
}

/// The kinds whose slots scene `s`'s arm holds.
pub(crate) fn kinds_in(statics: &Statics, s: usize) -> Vec<usize> {
    let mut ks: Vec<usize> = statics
        .groups
        .iter()
        .filter(|g| g.scenes.contains(&s))
        .map(|g| g.kind)
        .collect();
    ks.sort();
    ks.dedup();
    ks
}

pub(crate) fn analyze(
    m: &Model<'_>,
    statics: &Statics,
    trails: &[TrailRef<'_, '_>],
    code: &[ScriptCode],
) -> Result<Facts, LowerError> {
    let nk = m.kinds.len();
    let ns = m.scenes.len();
    let kind_trail = |k: usize, j: usize| {
        trails
            .iter()
            .find(|t| t.owner == OwnerKey::Kind(k) && t.index == j)
            .expect("every kind trail")
    };
    let kind_base = kind_bases(m)?;
    let phase4 = u8::MAX;

    // Sites each script holds, and those it reaches through an `emit`.
    let handlers_of = |e: usize| -> Vec<&TrailRef<'_, '_>> {
        trails
            .iter()
            .filter(|t| t.src.trigger == Trigger::Event(e))
            .collect()
    };
    let mut reach: Vec<Vec<usize>> = code.iter().map(|c| c.sites.clone()).collect();
    let mut kills: Vec<bool> = code.iter().map(|c| c.kills).collect();
    loop {
        let mut changed = false;
        for t in trails {
            for site in &code[t.script].emits {
                for h in handlers_of(site.event) {
                    let add: Vec<usize> = reach[h.script].clone();
                    for s in add {
                        if !reach[t.script].contains(&s) {
                            reach[t.script].push(s);
                            changed = true;
                        }
                    }
                    // A kill through an `emit` on the trail's own kind.
                    if h.owner == t.owner && kills[h.script] && !kills[t.script] {
                        kills[t.script] = true;
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    let sites_by_emit: Vec<Vec<usize>> = code
        .iter()
        .zip(&reach)
        .map(|(c, r)| r.iter().copied().filter(|s| !c.sites.contains(s)).collect())
        .collect();

    // The scripts that run in each scene.
    let living = |s: usize| -> Vec<&TrailRef<'_, '_>> {
        let ks = kinds_in(statics, s);
        trails
            .iter()
            .filter(|t| match t.owner {
                OwnerKey::Scene(x) => x == s,
                OwnerKey::Kind(k) => ks.contains(&k),
            })
            .collect()
    };
    let mut scene_sites = vec![Vec::new(); ns];
    for (s, sites) in scene_sites.iter_mut().enumerate() {
        for t in living(s) {
            sites.extend(code[t.script].sites.iter().copied());
        }
    }
    let scene_suspends: Vec<bool> = scene_sites.iter().map(|v| !v.is_empty()).collect();

    // Emitters per scene and event, to a fixpoint through nested emits.
    let mut raises = Vec::new();
    for s in 0..ns {
        let live = living(s);
        let mut emitters: Vec<Vec<Emitter>> = vec![Vec::new(); m.events.len()];
        loop {
            let mut changed = false;
            for t in &live {
                for site in &code[t.script].emits {
                    let mut from: Vec<Emitter> = Vec::new();
                    if site.own {
                        let kind = match t.owner {
                            OwnerKey::Kind(k) => Some(k),
                            OwnerKey::Scene(_) => None,
                        };
                        from.push(Emitter {
                            place: t.place,
                            kind,
                        });
                    }
                    if site.nested {
                        match t.src.trigger {
                            Trigger::Event(e2) => from.extend(emitters[e2].iter().copied()),
                            _ => from.push(Emitter {
                                place: phase4,
                                kind: None,
                            }),
                        }
                    }
                    for em in from {
                        if !emitters[site.event].contains(&em) {
                            emitters[site.event].push(em);
                            changed = true;
                        }
                    }
                }
            }
            if !changed {
                break;
            }
        }
        for t in &live {
            let Trigger::Event(e) = t.src.trigger else {
                continue;
            };
            if t.src.is_d() || !t.src.first.raisable() || emitters[e].is_empty() {
                continue;
            }
            let (single_slot, range) = match t.owner {
                OwnerKey::Kind(k) => {
                    let slots: u16 = statics
                        .groups
                        .iter()
                        .filter(|g| g.kind == k && g.scenes.contains(&s))
                        .map(|g| g.capacity)
                        .sum();
                    let last = kind_base[k] as usize + m.kind_trails[k].len() - 1;
                    (slots <= 1, Some((k, (kind_base[k], last as u8))))
                }
                OwnerKey::Scene(_) => (true, None),
            };
            let mut ahead = 0;
            let mut same = false;
            for em in &emitters[e] {
                match range {
                    Some((k, _)) if em.kind == Some(k) && !single_slot => same = true,
                    _ if em.place < t.place => ahead += 1,
                    _ => {}
                }
            }
            let rule = if !same && ahead == emitters[e].len() {
                Raise::Always
            } else if !same && ahead == 0 {
                Raise::Never
            } else {
                Raise::Compare {
                    place: t.place,
                    kind_places: if same { range.map(|r| r.1) } else { None },
                }
            };
            // A raise adds 1 to the timer, which a count of 65,535 (a
            // constant, or a computed two-byte count's largest) would wrap
            // (patterns.md Errata 156).
            if rule != Raise::Never && code[t.script].wait_ns.iter().any(|&n| n > 0xFFFE) {
                return Err(LowerError::Unsupported {
                    what: "a `wait` that can pass 65,534 ticks (a constant, or a computed \
                           two-byte count) in a handler a raise can reach"
                        .into(),
                    at: m.at(t.src.origin),
                });
            }
            raises.push((s, t.owner, t.index, rule));
        }
    }
    let compares = raises.iter().any(|r| matches!(r.3, Raise::Compare { .. }));

    let raisable_anywhere = |o: OwnerKey, j: usize| {
        raises
            .iter()
            .any(|(_, ro, rj, r)| *ro == o && *rj == j && *r != Raise::Never)
    };
    let linked_anywhere = |o: OwnerKey, j: usize| {
        raises
            .iter()
            .any(|(s, ro, rj, r)| *ro == o && *rj == j && *r != Raise::Never && scene_suspends[*s])
    };
    let shape = |o: OwnerKey, j: usize, t: &TrailSrc<'_>| {
        if t.is_d() {
            Shape::D
        } else if t.record_waits == Waits::Timed
            || matches!(t.trigger, Trigger::Every(_))
            // The raise needs a timer to lift a yield or a `wait press`.
            || (raisable_anywhere(o, j) && (t.first.yields || t.first.edge))
        {
            Shape::T
        } else {
            Shape::R
        }
    };
    let kind_shapes = (0..nk)
        .map(|k| {
            let ts = &m.kind_trails[k];
            ts.iter()
                .enumerate()
                .map(|(j, t)| shape(OwnerKey::Kind(k), j, t))
                .collect()
        })
        .collect();
    let scene_shapes = (0..ns)
        .map(|s| {
            let ts = &m.scene_trails[s];
            ts.iter()
                .enumerate()
                .map(|(j, t)| shape(OwnerKey::Scene(s), j, t))
                .collect()
        })
        .collect();
    let kind_links = (0..nk)
        .map(|k| {
            (0..m.kind_trails[k].len())
                .map(|j| linked_anywhere(OwnerKey::Kind(k), j))
                .collect()
        })
        .collect();
    let scene_links = (0..ns)
        .map(|s| {
            (0..m.scene_trails[s].len())
                .map(|j| linked_anywhere(OwnerKey::Scene(s), j))
                .collect()
        })
        .collect();
    let kind_kills = (0..nk)
        .map(|k| {
            (0..m.kind_trails[k].len())
                .map(|j| kills[kind_trail(k, j).script])
                .collect()
        })
        .collect();
    Ok(Facts {
        phase4,
        raises,
        kind_shapes,
        scene_shapes,
        kind_links,
        scene_links,
        scene_suspends,
        scene_sites,
        sites_by_emit,
        kind_kills,
        compares,
    })
}
