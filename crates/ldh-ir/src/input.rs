//! A case's inputs: how many ticks to run, the buttons held, and pokes
//! (fixtures/README.md ▸ traces, `input.json`).

use serde::{Deserialize, Serialize};

use crate::json::{JsonError, compact};
use crate::trace::RawValue;

/// The key script and pokes of one run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub ticks: u32,
    /// The held set at each tick where it differs from the tick before;
    /// nothing is held before tick 0.
    pub keys: Vec<KeyChange>,
    /// Writes applied before a tick's phase 1.
    pub pokes: Vec<PokeGroup>,
}

/// A Game Boy button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Button {
    A,
    B,
    Select,
    Start,
    Right,
    Left,
    Up,
    Down,
}

/// From `tick` on, exactly `held` is held: `[tick, [buttons]]` in JSON.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "(u32, Vec<Button>)", into = "(u32, Vec<Button>)")]
pub struct KeyChange {
    pub tick: u32,
    pub held: Vec<Button>,
}

impl From<(u32, Vec<Button>)> for KeyChange {
    fn from((tick, held): (u32, Vec<Button>)) -> Self {
        KeyChange { tick, held }
    }
}

impl From<KeyChange> for (u32, Vec<Button>) {
    fn from(k: KeyChange) -> Self {
        (k.tick, k.held)
    }
}

/// The pokes applied before `tick`'s phase 1: `[tick, [[path, raw], …]]`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "(u32, Vec<Poke>)", into = "(u32, Vec<Poke>)")]
pub struct PokeGroup {
    pub tick: u32,
    pub pokes: Vec<Poke>,
}

impl From<(u32, Vec<Poke>)> for PokeGroup {
    fn from((tick, pokes): (u32, Vec<Poke>)) -> Self {
        PokeGroup { tick, pokes }
    }
}

impl From<PokeGroup> for (u32, Vec<Poke>) {
    fn from(g: PokeGroup) -> Self {
        (g.tick, g.pokes)
    }
}

/// One write: a trace path (`actors.Hero[0].pos.x`) and its raw value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "(String, RawValue)", into = "(String, RawValue)")]
pub struct Poke {
    pub path: String,
    pub raw: RawValue,
}

impl From<(String, RawValue)> for Poke {
    fn from((path, raw): (String, RawValue)) -> Self {
        Poke { path, raw }
    }
}

impl From<Poke> for (String, RawValue) {
    fn from(p: Poke) -> Self {
        (p.path, p.raw)
    }
}

impl Button {
    /// The button as 08 and the key grammar write it: `left`.
    pub fn word(self) -> &'static str {
        match self {
            Button::A => "a",
            Button::B => "b",
            Button::Select => "select",
            Button::Start => "start",
            Button::Right => "right",
            Button::Left => "left",
            Button::Up => "up",
            Button::Down => "down",
        }
    }
}

/// Two opposing directions held at one tick of a key script (04 ▸ 3,
/// D-KEYS-OPPOSING): `a` and `b` are `up` and `down`, or `left` and `right`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opposing {
    pub tick: u32,
    pub a: Button,
    pub b: Button,
}

/// The opposing pairs `held` holds, Up with Down first, then Left with
/// Right.
pub fn opposing_pairs(held: &[Button]) -> Vec<(Button, Button)> {
    [(Button::Up, Button::Down), (Button::Left, Button::Right)]
        .into_iter()
        .filter(|(a, b)| held.contains(a) && held.contains(b))
        .collect()
}

impl Input {
    /// Every tick below `ticks` at which the key script holds an opposing
    /// pair, in tick order.
    pub fn opposing_ticks(&self) -> Vec<Opposing> {
        // The held set at a tick is the last change at or before it, in
        // the list's order, as the interpreter reads it: the greatest
        // index among the changes due by then. One sweep over the changes
        // sorted by tick keeps that linear in the ticks (a scan per tick
        // was ticks times changes).
        let mut due: Vec<usize> = (0..self.keys.len()).collect();
        due.sort_by_key(|&i| self.keys[i].tick);
        let mut due = due.into_iter().peekable();
        let mut current: Option<usize> = None;
        let mut out = Vec::new();
        for tick in 0..self.ticks {
            while let Some(i) = due.next_if(|&i| self.keys[i].tick <= tick) {
                current = Some(current.map_or(i, |c| c.max(i)));
            }
            let held = current.map_or(&[][..], |i| &self.keys[i].held[..]);
            out.extend(
                opposing_pairs(held)
                    .into_iter()
                    .map(|(a, b)| Opposing { tick, a, b }),
            );
        }
        out
    }

    /// The first of [`Input::opposing_ticks`], found over the changes
    /// rather than the ticks: the held set changes only at a change's
    /// tick, so the first opposing tick is one of those. A script of
    /// 4,000,000,000 ticks is refused or cleared at once, where the sweep
    /// took minutes.
    pub fn first_opposing(&self) -> Option<Opposing> {
        let mut due: Vec<usize> = (0..self.keys.len()).collect();
        due.sort_by_key(|&i| self.keys[i].tick);
        let mut current: Option<usize> = None;
        let mut at = 0;
        while at < due.len() {
            let tick = self.keys[due[at]].tick;
            if tick >= self.ticks {
                return None;
            }
            while at < due.len() && self.keys[due[at]].tick == tick {
                current = Some(current.map_or(due[at], |c| c.max(due[at])));
                at += 1;
            }
            let held = current.map_or(&[][..], |i| &self.keys[i].held[..]);
            if let Some(&(a, b)) = opposing_pairs(held).first() {
                return Some(Opposing { tick, a, b });
            }
        }
        None
    }

    pub fn from_json(text: &str) -> Result<Self, JsonError> {
        Ok(serde_json::from_str(text)?)
    }

    /// The file's text, with its newline: an object of `ticks`, `keys` and
    /// `pokes` in that order, each list one element to a line.
    pub fn to_json(&self) -> String {
        let parts = [
            format!("  \"ticks\": {}", self.ticks),
            format!("  \"keys\": {}", rows(&self.keys)),
            format!("  \"pokes\": {}", rows(&self.pokes)),
        ];
        format!("{{\n{}\n}}\n", parts.join(",\n"))
    }
}

/// A list one compact element to a line, or `[]`.
fn rows<T: Serialize>(items: &[T]) -> String {
    if items.is_empty() {
        return "[]".to_owned();
    }
    let lines: Vec<String> = items
        .iter()
        .map(|x| format!("    {}", compact(x)))
        .collect();
    format!("[\n{}\n  ]", lines.join(",\n"))
}
