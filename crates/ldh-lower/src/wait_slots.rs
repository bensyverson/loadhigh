//! Where the text waits' work RAM lies (06 ▸ Memory layout ▸ The text
//! waits): one symbol `wTextWaits` holding the step's scratch block, a
//! state for each trail with a site, the stored says' latches, the
//! wrapped says' buffers (dyn_says.rs), a `menu targets` block for each
//! trail with one, and the variable-font typer's buffer. Split from
//! text_waits.rs.
//!
//! A trail's record holds one resume, so a trail waits at one text site at
//! a time, and nothing reads a site's state or block once its wait has
//! ended but the `Choice` read right after it (text_waits.rs ▸
//! wait_result): the sites of one (owner, trail) share one slot, a state
//! and a block as big as their largest. Sites of two trails, which may wait
//! at once, never do.

use ldh_ir::ast::Origin;
use ldh_ir::lir::{
    MenuWait, ScriptOwner, StoredSay, Symbol, TEXT_WAIT_STATE, TextWait, TextWaitRun,
    VAR_TYPE_BYTES,
};
use ldh_target::Profile;

use crate::LowerError;

/// The bytes before the states: the step's own copy of the state it runs
/// and its pointers (ldh-gb textwait.asm ▸ the scratch block).
const SCRATCH: u16 = 40;

/// The trail whose code holds a site, and the site's origin.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WaitKey {
    pub owner: ScriptOwner,
    pub trail: usize,
    pub origin: Origin,
}

impl WaitKey {
    fn trail(&self) -> (ScriptOwner, usize) {
        (self.owner, self.trail)
    }
}

/// Each site's slot, the trails numbered in the order met, and the slots'
/// count.
fn slots(keys: &[WaitKey]) -> (Vec<usize>, usize) {
    let mut trails: Vec<(ScriptOwner, usize)> = Vec::new();
    let of = keys
        .iter()
        .map(|k| {
            trails
                .iter()
                .position(|&t| t == k.trail())
                .unwrap_or_else(|| {
                    trails.push(k.trail());
                    trails.len() - 1
                })
        })
        .collect();
    (of, trails.len())
}

/// Places `wTextWaits` from `end` and gives each site its state, latch,
/// buffer and block; returns the new end. Past WRAM's end, less the
/// stack, the refusal names the site whose bytes first pass it (`at_of`
/// writes an origin as a refusal's `at`).
pub(crate) fn place(
    waits: &mut [TextWait],
    keys: &[WaitKey],
    profile: &Profile,
    symbols: &mut Vec<Symbol>,
    end: u16,
    at_of: &dyn Fn(&Origin) -> String,
) -> Result<u16, LowerError> {
    if waits.is_empty() {
        return Ok(end);
    }
    if keys.len() != waits.len() {
        return Err(LowerError::Internal("a text wait with no trail".into()));
    }
    let (slot_of, slot_count) = slots(keys);
    let first_in = |slot: usize, pick: &dyn Fn(&TextWait) -> bool| -> Origin {
        let i = (0..waits.len())
            .find(|&i| slot_of[i] == slot && pick(&waits[i]))
            .unwrap_or(0);
        keys[i].origin
    };
    let mut slot_targets = vec![0u16; slot_count];
    for (w, &s) in waits.iter().zip(&slot_of) {
        if let Some(n) = targets_bytes(w) {
            slot_targets[s] = slot_targets[s].max(n);
        }
    }
    let stored: Vec<usize> = (0..waits.len())
        .filter(|&i| stored_say(&waits[i]).is_some())
        .collect();
    let trails = crate::dyn_says::trails(waits);
    let var = waits
        .iter()
        .position(|w| matches!(w.run, TextWaitRun::VarSay(_)));
    // Each part's bytes, in address order, and the site it is named by.
    let mut parts: Vec<(u16, Origin)> = vec![(SCRATCH, keys[0].origin)];
    parts.extend((0..slot_count).map(|s| (TEXT_WAIT_STATE, first_in(s, &|_| true))));
    parts.extend(stored.iter().map(|&i| (2, keys[i].origin)));
    parts.extend(trails.iter().map(|t| {
        let i = (0..waits.len())
            .find(|&i| {
                keys[i].trail() == t.key() && crate::dyn_says::dynamic_of(&waits[i]).is_some()
            })
            .unwrap_or(0);
        (t.bytes(), keys[i].origin)
    }));
    // A `menu targets` builds its descriptor in its trail's block when it
    // opens (text_targets.rs); a say in a variable font types through one
    // line buffer (ldh-gb textvar.asm ▸ wVarType), the symbol's last bytes
    // (ldh_ir::lir::var_type_address).
    let targeted = |w: &TextWait| targets_bytes(w).is_some();
    parts.extend(
        (slot_targets.iter().enumerate())
            .filter(|(_, n)| **n > 0)
            .map(|(s, &n)| (n, first_in(s, &targeted))),
    );
    parts.extend(var.map(|i| (VAR_TYPE_BYTES, keys[i].origin)));
    let total: u32 = parts.iter().map(|p| u32::from(p.0)).sum();
    // One side of WRAM's second 4 KB, as the queue keeps (glyphs.rs).
    let half = profile.wram.start() + profile.wram.len() / 2;
    let at = crate::statics::off_half(u32::from(end), total, half);
    let limit = (u32::from(profile.wram.end()) + 1).saturating_sub(u32::from(profile.stack_bytes));
    if at + total > limit {
        let mut part_end = at;
        let origin = parts
            .iter()
            .find_map(|&(n, o)| {
                part_end += u32::from(n);
                (part_end > limit).then_some(o)
            })
            .unwrap_or(keys[0].origin);
        return Err(crate::overrun::error(
            crate::overrun::Failed {
                what: "a program whose state, write queue and text waits overrun WRAM",
                region: "text waits",
                need: total,
                start: at,
                end: u32::from(end),
                symbols,
                at: at_of(&origin),
            },
            profile,
        ));
    }
    // Within WRAM, so within a u16.
    let (at, bytes) = (at as u16, total as u16);
    symbols.push(Symbol {
        name: "wTextWaits".into(),
        address: at,
        bytes,
    });
    let states = at + SCRATCH;
    let mut latch = states + TEXT_WAIT_STATE * slot_count as u16;
    let placed = crate::dyn_says::place_trails(&trails, latch + 2 * stored.len() as u16);
    let var_bytes = if var.is_some() { VAR_TYPE_BYTES } else { 0 };
    let target_bytes: u16 = slot_targets.iter().sum();
    let mut block = at + bytes - var_bytes - target_bytes;
    let blocks: Vec<u16> = slot_targets
        .iter()
        .map(|&n| {
            let b = block;
            block += n;
            b
        })
        .collect();
    for (w, &s) in waits.iter_mut().zip(&slot_of) {
        w.state = states + TEXT_WAIT_STATE * s as u16;
        match &mut w.run {
            TextWaitRun::Menu(MenuWait {
                targets: Some(t), ..
            }) => t.block = blocks[s],
            TextWaitRun::Say(say) => {
                if let Some(st) = &mut say.stored {
                    st.latch = latch;
                    latch += 2;
                }
                if let Some(d) = &mut say.dynamic {
                    crate::dyn_says::assign(d, &trails, &placed)?;
                }
            }
            TextWaitRun::Menu(_) | TextWaitRun::VarSay(_) => {}
        }
    }
    Ok(at + bytes)
}

/// A `menu targets` site's block's bytes.
fn targets_bytes(w: &TextWait) -> Option<u16> {
    match &w.run {
        TextWaitRun::Menu(m) => m.targets.as_ref().map(|t| t.bytes(m.across)),
        _ => None,
    }
}

fn stored_say(w: &TextWait) -> Option<&StoredSay> {
    match &w.run {
        TextWaitRun::Say(s) => s.stored.as_ref(),
        TextWaitRun::Menu(_) | TextWaitRun::VarSay(_) => None,
    }
}
