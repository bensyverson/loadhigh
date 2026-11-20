//! The bank switches a banked game's ROM makes, as `ldh budget` reports
//! them (06 ▸ Banking: bank switching cost per call site): each scene
//! start's switch, each call of a routine through its trampoline, and
//! each constant table read through `FarRead`, found in the assembly the
//! ROM was built from, with the cycles the switching code costs. The
//! cycles are counted from its instructions' timings, not measured: `ldh
//! measure` is the measured figure.

use ldh_ir::lir::Program;

/// M-cycles a trampoline adds to a call of a routine outside ROM0: its
/// own instructions, its call of the routine and its `ret` included
/// (patterns.md Errata 100).
pub const TRAMPOLINE_M: u32 = 36;

/// M-cycles a scene start spends mapping its scene's bank: `ld a, n`,
/// `ldh [hCurBank], a`, `ld [rROMB0], a`.
pub const SCENE_BANK_M: u32 = 9;

/// M-cycles a constant table read through `FarRead` costs past the
/// element's address, beside [`FAR_READ_BYTE_M`] a byte: the caller's
/// `ld a, BANK(..)`, `ld b, w` and `call`, and `FarRead`'s switch and
/// restore (patterns.md Errata 101).
pub const FAR_READ_M: u32 = 41;

/// M-cycles `FarRead` and its caller spend a byte: the copy loop's pass
/// and the caller's `ldh a, [hFar + i]`.
pub const FAR_READ_BYTE_M: u32 = 12;

/// M-cycles an unbanked table read spends a byte: `ld a, [hl+]`.
pub const NEAR_READ_BYTE_M: u32 = 2;

/// A bank switch the ROM makes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Switch {
    /// Scene `scene`'s start maps its bank.
    SceneStart { scene: String },
    /// A call of routine `routine` through its trampoline.
    Trampoline { routine: String },
    /// A constant table read of `bytes` through `FarRead`.
    FarRead { bytes: u8 },
}

impl Switch {
    /// M-cycles one pass costs, counted from its instructions.
    pub fn cost_m(&self) -> u32 {
        match self {
            Switch::SceneStart { .. } => SCENE_BANK_M,
            Switch::Trampoline { .. } => TRAMPOLINE_M,
            Switch::FarRead { bytes } => FAR_READ_M + u32::from(*bytes) * FAR_READ_BYTE_M,
        }
    }

    /// M-cycles one pass costs beyond the same code unbanked: all of a
    /// scene start's switch and a trampoline, and a far read less the
    /// direct read's bytes.
    pub fn over_m(&self) -> u32 {
        match self {
            Switch::FarRead { bytes } => self.cost_m() - u32::from(*bytes) * NEAR_READ_BYTE_M,
            _ => self.cost_m(),
        }
    }
}

/// The switches of one kind in one section: `sites` of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwitchSite {
    /// The section, `file:line:owner`.
    pub section: String,
    pub switch: Switch,
    pub sites: u32,
}

/// The bank switches `asm`, program `p`'s assembly as ldh-gb emitted it,
/// makes, in the order their sections come; none in an unbanked program.
pub fn switch_sites(p: &Program, asm: &str) -> Vec<SwitchSite> {
    let mut out: Vec<SwitchSite> = Vec::new();
    let mut section = String::new();
    // The `SceneStart_<s>` label the lines follow, and the last `ld b, n`.
    let mut scene: Option<usize> = None;
    let mut width: Option<u8> = None;
    for line in asm.lines() {
        if let Some(rest) = line.strip_prefix("SECTION ") {
            section = rest.split('"').nth(1).unwrap_or_default().to_owned();
            scene = None;
            continue;
        }
        if let Some(label) = line.strip_suffix(':') {
            scene = label
                .strip_prefix("SceneStart_")
                .and_then(|s| s.parse().ok());
            continue;
        }
        let op = line.split(';').next().unwrap_or_default().trim();
        if let Some(n) = op.strip_prefix("ld b, ") {
            width = n.parse().ok();
            continue;
        }
        let switch = if op == "ld [rROMB0], a" {
            // A scene start's own switch; the trampolines' and FarRead's
            // are counted at their call sites.
            scene
                .take()
                .and_then(|s| p.scenes.get(s))
                .map(|s| Switch::SceneStart {
                    scene: s.name.clone(),
                })
        } else if let Some(target) = called(op) {
            if target == "FarRead" {
                width.map(|bytes| Switch::FarRead { bytes })
            } else {
                target
                    .strip_prefix("Far")
                    .and_then(|ri| ri.parse::<usize>().ok())
                    .and_then(|ri| p.routines.get(ri))
                    .map(|r| Switch::Trampoline {
                        routine: r.name.clone(),
                    })
            }
        } else {
            None
        };
        let Some(switch) = switch else { continue };
        match out
            .iter_mut()
            .find(|s| s.section == section && s.switch == switch)
        {
            Some(s) => s.sites += 1,
            None => out.push(SwitchSite {
                section: section.clone(),
                switch,
                sites: 1,
            }),
        }
    }
    out
}

/// The label `op` calls or jumps to, under a condition or not.
fn called(op: &str) -> Option<&str> {
    let rest = op
        .strip_prefix("call ")
        .or_else(|| op.strip_prefix("jp "))?;
    Some(rest.rsplit(", ").next().unwrap_or(rest).trim())
}
