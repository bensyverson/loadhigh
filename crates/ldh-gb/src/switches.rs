//! The bank switches a banked game's ROM makes, as `ldh budget` reports
//! them (06 ▸ Banking: bank switching cost per call site): each scene
//! start's switch, each call of a routine through its trampoline, each
//! constant table read through `FarRead`, each block of one copied through
//! `FarCopy` (patterns.md Errata 466), and each map read that switches the
//! map's bank (patterns.md Errata 170), found in the assembly the ROM was
//! built from, with the cycles the switching code costs. The cycles are
//! counted from its instructions' timings, not measured: `ldh measure` is
//! the measured figure.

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

/// M-cycles a block copy through `FarCopy` costs past the same copy
/// unbanked: the caller's `ld a, BANK(..)` and `call`, and `FarCopy`'s
/// switch and restore (patterns.md Errata 466).
pub const FAR_COPY_M: u32 = 47;

/// M-cycles a block copy spends past its bytes, banked or not: the `dec b`
/// and `jr nz` after the last pass, less the `jr nz` that pass did not take.
const COPY_END_M: u32 = 2;

/// M-cycles a block copy spends a byte, banked or not: `ld a, [hl+]`,
/// `ld [de], a`, `inc de`, `dec c`, `jr nz`.
pub const FAR_COPY_BYTE_M: u32 = 10;

/// M-cycles a map routine's switch adds to its read (maps.asm ▸
/// MAP_IN_BANK, patterns.md Errata 168): the handle kept, the caller's
/// bank pushed, `MapBankIn` called (the bank byte looked up by handle and
/// mapped), the routine's body called, and the caller's bank popped and
/// mapped again, keeping A and the flags.
pub const MAP_READ_M: u32 = 59;

/// M-cycles the streamer's switch adds to a gathered line (stream.asm ▸
/// StreamGather): the caller's bank pushed, the map's handle loaded and
/// `MapBankIn` called, then the caller's bank mapped again.
pub const MAP_STREAM_M: u32 = 47;

/// M-cycles a switch emitted in place costs (maps.rs ▸ bank_in, bank_out):
/// the caller's bank pushed, the map's mapped by `BANK()`, then the
/// caller's popped and mapped again, A kept in C.
pub const MAP_INLINE_M: u32 = 28;

/// The routines that switch a map's bank in around their read of its
/// cells (maps.asm ▸ MAP_IN_BANK, stream.asm ▸ StreamGather), counted at
/// each call; MapCell's calls inside maps.asm are counted at their
/// callers'. A `settile` of a handle (MapSetTileAny) jumps to MapSetTile
/// or MapSetTile16 for a `ram` map, and is counted as the switch they
/// make, which it overstates for an `edits` map's, which reads no cell.
const MAP_READERS: [&str; 8] = [
    "MapPropsAt",
    "MapTileAt",
    "MapSetTile",
    "MapSetTile16",
    "MapSetTileAny",
    "MapSetTileRing",
    "MapClearEdits",
    "StreamGather",
];

/// A bank switch the ROM makes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Switch {
    /// Scene `scene`'s start maps its bank.
    SceneStart { scene: String },
    /// A call of routine `routine` through its trampoline.
    Trampoline { routine: String },
    /// A constant table read of `bytes` through `FarRead`.
    FarRead { bytes: u8 },
    /// A block of `bytes` of a constant table copied through `FarCopy`.
    FarCopy { bytes: u16 },
    /// A call of map routine `routine`, which switches the map's bank in
    /// around its read of the map's rows and cells (maps.asm ▸
    /// MAP_IN_BANK; the streamer's StreamGather).
    MapRead { routine: String },
    /// A map's bank switched in around a read emitted in place in ROM0
    /// code: a scene start's shadow load, a picture's or a seamless
    /// start's draw.
    MapInline,
}

impl Switch {
    /// M-cycles one pass costs, counted from its instructions.
    pub fn cost_m(&self) -> u32 {
        match self {
            Switch::SceneStart { .. } => SCENE_BANK_M,
            Switch::Trampoline { .. } => TRAMPOLINE_M,
            Switch::FarRead { bytes } => FAR_READ_M + u32::from(*bytes) * FAR_READ_BYTE_M,
            Switch::FarCopy { bytes } => {
                FAR_COPY_M + COPY_END_M + u32::from(*bytes) * FAR_COPY_BYTE_M
            }
            Switch::MapRead { routine } if routine == "StreamGather" => MAP_STREAM_M,
            Switch::MapRead { .. } => MAP_READ_M,
            Switch::MapInline => MAP_INLINE_M,
        }
    }

    /// M-cycles one pass costs beyond the same code unbanked: all of a
    /// scene start's switch and a trampoline, a far read less the direct
    /// read's bytes, and a far copy less the copy itself.
    pub fn over_m(&self) -> u32 {
        match self {
            Switch::FarRead { bytes } => self.cost_m() - u32::from(*bytes) * NEAR_READ_BYTE_M,
            Switch::FarCopy { .. } => FAR_COPY_M,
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
    // The `SceneStart_<s>` label the lines follow, the last `ld b, n`, and
    // the last `ld bc, $n`.
    let mut scene: Option<usize> = None;
    let mut width: Option<u8> = None;
    let mut count: Option<u16> = None;
    // Map reads switch only in a banked game, which embeds banks.asm.
    let banked = asm.contains("\nhCurBank::");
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
        if let Some(n) = op.strip_prefix("ld bc, $") {
            count = u16::from_str_radix(n, 16).ok();
            continue;
        }
        let switch = if banked && op.starts_with("ld a, BANK(MapRows") {
            Some(Switch::MapInline)
        } else if let Some(routine) = called(op).filter(|t| banked && MAP_READERS.contains(t)) {
            Some(Switch::MapRead {
                routine: routine.to_owned(),
            })
        } else if op == "ld [rROMB0], a" {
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
            } else if target == "FarCopy" {
                count.map(|counter| Switch::FarCopy {
                    bytes: crate::block_copy::bytes_of(counter),
                })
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
pub(crate) fn called(op: &str) -> Option<&str> {
    let rest = op
        .strip_prefix("call ")
        .or_else(|| op.strip_prefix("jp "))?;
    Some(rest.rsplit(", ").next().unwrap_or(rest).trim())
}
