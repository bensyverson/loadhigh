//! Each tick's cost folded into the worst tick per scene against the frame
//! (06 ▸ Budgets): a scene-change tick behind the cut, a display-off tick
//! and a `cut`'s between-ticks wait reported apart and never gated, a tick over the frame counted as
//! an overrun, a warning and never an error (rulings ▸ Twelfth round 25).
//! Pure: no gbcli.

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
/// own) behind the display-off cut: reported, never gated. A seamless
/// change is a gated tick.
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
    /// The gated ticks it ran: every tick in it but its exempt scene
    /// changes and its display-off ticks.
    pub ticks: u32,
    pub worst: Option<TickFigure>,
    pub changes: Vec<SceneChange>,
    /// Its ticks that ran with the display off (power-on's first, a cut
    /// scene start's first): reported, never gated (question 640 (a)).
    pub display_off: Vec<TickFigure>,
    /// Each `cut`'s between-ticks wait in it, by the tick it ran before:
    /// reported, never gated (06 ▸ Budgets, Revision 615).
    pub cut_waits: Vec<TickFigure>,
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
    let classes = classes(costs);
    let scenes = keys
        .into_iter()
        .map(|key| scene(costs, &classes, key, names, frame_m))
        .collect();
    Report { frame_m, scenes }
}

/// How a tick counts against the budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Gated,
    /// A scene change behind the display-off cut.
    Change,
    /// A tick that ran with the display off.
    DisplayOff,
}

/// Each tick's class. A scene change is exempt unless it ran with the
/// display on and the ROM shows the tick after it with the display on: a
/// `goto X seamless`, whose change 06 charges to its tick. A ROM that
/// keeps no `hTickOff` turns the display off for no tick, so every change
/// it makes stays exempt, and so does a change on the last tick measured,
/// which no later tick shows.
fn classes(costs: &[TickCost]) -> Vec<Class> {
    costs
        .iter()
        .enumerate()
        .map(|(i, c)| {
            // A change on a tick that ran with the display off is behind
            // a cut whatever the next tick shows (question 640 (a)).
            let seamless = c.display_off == Some(false)
                && costs
                    .get(i + 1)
                    .is_some_and(|n| n.display_off == Some(false));
            match (c.scene_started, c.display_off) {
                (true, _) if seamless => Class::Gated,
                (true, _) => Class::Change,
                (false, Some(true)) => Class::DisplayOff,
                (false, _) => Class::Gated,
            }
        })
        .collect()
}

fn scene(
    costs: &[TickCost],
    classes: &[Class],
    key: Option<u8>,
    names: &[String],
    frame_m: u64,
) -> SceneReport {
    let mut s = SceneReport {
        scene: scene_name(key, names),
        ticks: 0,
        worst: None,
        changes: Vec::new(),
        display_off: Vec::new(),
        cut_waits: Vec::new(),
        overran: 0,
    };
    for (c, class) in costs.iter().zip(classes).filter(|(c, _)| c.scene == key) {
        if c.cut_wait > 0 {
            s.cut_waits.push(TickFigure {
                tick: c.tick,
                m: c.cut_wait,
                per_mille: per_mille(c.cut_wait, frame_m),
            });
        }
        let figure = TickFigure {
            tick: c.tick,
            m: c.m,
            per_mille: per_mille(c.m, frame_m),
        };
        match class {
            Class::Change => {
                s.changes.push(SceneChange {
                    tick: c.tick,
                    m: c.m,
                    per_mille: figure.per_mille,
                    to: scene_name(c.next, names),
                });
                continue;
            }
            Class::DisplayOff => {
                s.display_off.push(figure);
                continue;
            }
            Class::Gated => {}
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
