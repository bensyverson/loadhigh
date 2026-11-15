//! Each tick's cost folded into the worst tick per scene against the frame
//! (06 ▸ Budgets): a scene-change tick reported apart and never gated, a
//! tick over the frame counted as an overrun, a warning and never an error
//! (rulings ▸ Twelfth round 25). Pure: no gbcli.

use serde::Serialize;

use super::TickCost;

/// A tick's cost and its share of the frame, in tenths of a percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct TickFigure {
    pub tick: u32,
    pub m: u64,
    pub per_mille: u64,
}

/// A tick in which a scene started (a `goto`, to another scene or to its
/// own): reported, never gated.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SceneChange {
    pub tick: u32,
    pub m: u64,
    pub per_mille: u64,
    pub to: String,
}

/// One scene's figures.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SceneReport {
    pub scene: String,
    /// The gated ticks it ran: every tick in it but its scene changes.
    pub ticks: u32,
    pub worst: Option<TickFigure>,
    pub changes: Vec<SceneChange>,
    /// Its gated ticks over the frame.
    pub overran: u32,
}

/// The worst tick per scene against the frame.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Report {
    pub frame_m: u64,
    pub scenes: Vec<SceneReport>,
}

/// `m`'s share of the frame in tenths of a percent, rounded half up.
fn per_mille(m: u64, frame_m: u64) -> u64 {
    (m * 1000 + frame_m / 2) / frame_m.max(1)
}

fn scene_name(id: Option<u8>, names: &[String]) -> String {
    match id {
        None => "game".to_owned(),
        Some(i) => names
            .get(usize::from(i))
            .cloned()
            .unwrap_or_else(|| format!("#{i}")),
    }
}

/// Each scene's worst gated tick (the first, on a tie), its scene changes
/// and its overruns: the scenes in `names`' order, a scene never entered
/// included with no ticks, and any byte past the names after them by
/// number. With no scene byte read, the game is one scene, `game`.
pub fn report(costs: &[TickCost], names: &[String], frame_m: u64) -> Report {
    let mut keys: Vec<Option<u8>> = if !names.is_empty() || costs.iter().any(|c| c.scene.is_some())
    {
        (0..names.len()).map(|i| Some(i as u8)).collect()
    } else {
        vec![None]
    };
    for c in costs {
        if !keys.contains(&c.scene) {
            keys.push(c.scene);
        }
    }
    let scenes = keys
        .into_iter()
        .map(|key| scene(costs, key, names, frame_m))
        .collect();
    Report { frame_m, scenes }
}

fn scene(costs: &[TickCost], key: Option<u8>, names: &[String], frame_m: u64) -> SceneReport {
    let mut s = SceneReport {
        scene: scene_name(key, names),
        ticks: 0,
        worst: None,
        changes: Vec::new(),
        overran: 0,
    };
    for c in costs.iter().filter(|c| c.scene == key) {
        let figure = TickFigure {
            tick: c.tick,
            m: c.m,
            per_mille: per_mille(c.m, frame_m),
        };
        if c.scene_started {
            s.changes.push(SceneChange {
                tick: c.tick,
                m: c.m,
                per_mille: figure.per_mille,
                to: scene_name(c.next, names),
            });
            continue;
        }
        s.ticks += 1;
        if c.m > frame_m {
            s.overran += 1;
        }
        if s.worst.is_none_or(|w| c.m > w.m) {
            s.worst = Some(figure);
        }
    }
    s
}

impl Report {
    /// Each scene that overran, with its worst tick: one warning each.
    pub fn overruns(&self) -> Vec<(&str, TickFigure)> {
        self.scenes
            .iter()
            .filter(|s| s.overran > 0)
            .filter_map(|s| s.worst.map(|w| (s.scene.as_str(), w)))
            .collect()
    }
}
