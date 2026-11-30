//! Trail records and the scene union (06 ▸ Memory layout; patterns.md
//! §8): records in trail order after the fields, a 2-byte raise link
//! before a record a raise can mark, each scene's owner record at the
//! union's start, and each slot group first-fit at one address in every
//! scene that holds it, each owner on a 16-byte boundary and no slot across
//! a page (the pool stride rule of patterns.md §9), above every earlier
//! group of its kind that shares a scene with it, so a kind's slots rise
//! in walk order (K8 raise compares slot bases).

use ldh_ir::lir::{Shape, Symbol};

use crate::LowerError;
use crate::statics::Statics;

/// Where an owner's records sit: per trail, the record's offset (None for
/// D), and the record's end.
pub(crate) struct Records {
    pub offsets: Vec<Option<u16>>,
    pub end: u16,
}

/// Lays out records after `fields_end`.
pub(crate) fn records(fields_end: u16, shapes: &[Shape], links: &[bool]) -> Records {
    let mut at = fields_end;
    let mut offsets = Vec::new();
    for (shape, link) in shapes.iter().zip(links) {
        if *shape == Shape::D {
            offsets.push(None);
            continue;
        }
        if *link {
            at += 2;
        }
        offsets.push(Some(at));
        at += if *shape == Shape::T { 4 } else { 2 };
    }
    Records { offsets, end: at }
}

/// Whether a scene arm of `bytes` from `start` lies on one page.
pub(crate) fn arm_fits(start: u16, bytes: u16, page: u16) -> bool {
    u32::from(start % page) + u32::from(bytes) <= u32::from(page)
}

pub(crate) struct Union {
    pub start: u16,
    pub len: u16,
    /// Per group: each slot's address.
    pub slots: Vec<Vec<u16>>,
    /// Per scene: the bytes its arm takes from the union's start.
    pub arm_len: Vec<u16>,
    /// Per scene: its `ram` map shadow's address, on a page of its arm.
    pub shadows: Vec<Option<u16>>,
    /// Per scene-owned canvas, as `union`'s `canvases` lists them: its
    /// buffer's and its dirty bits' addresses.
    pub canvases: Vec<(u16, u16)>,
    pub symbols: Vec<Symbol>,
}

/// A canvas one scene owns, placed in its arm (canvases.rs): its scene,
/// its name and its buffer's and dirty bits' bytes.
pub(crate) struct ArmCanvas<'a> {
    pub scene: usize,
    pub name: &'a str,
    pub buffer: u16,
    pub dirty: u16,
}

pub(crate) const OWNER_ALIGN: u16 = 16;

/// Places each scene's owner record, every slot group, then each scene's
/// `ram` map shadow (`shadows`, its bytes per scene) on a page of its arm
/// (06 ▸ Memory layout ▸ Placement inside the scene union), then each
/// scene-owned canvas's buffer on a page of its scene's arm, its dirty
/// bits right after it, on one side of WRAM's half (06 ▸ Memory layout ▸
/// Canvases), below `wram_end` (the last WRAM byte).
#[allow(clippy::too_many_arguments)]
pub(crate) fn union(
    statics: &Statics,
    scene_sizes: &[u16],
    shadows: &[Option<u16>],
    canvases: &[ArmCanvas<'_>],
    half: u16,
    kind_sizes: &[u16],
    kind_names: &[String],
    page: u16,
    wram_end: u16,
) -> Result<Union, LowerError> {
    let limit = u32::from(wram_end) + 1;
    let start = statics.union_start;
    let biggest = scene_sizes.iter().copied().max().unwrap_or(1);
    // A union that would end past WRAM is the state before it overrunning
    // WRAM, whatever page its record would cross.
    if u32::from(start) + u32::from(biggest) > limit {
        return Err(crate::statics::overrun());
    }
    if !arm_fits(start, biggest, page) {
        return Err(LowerError::Internal(format!(
            "a scene arm of {biggest} bytes from {start:#06x} crosses a page"
        )));
    }
    // Per scene, the intervals its arm uses.
    let mut used: Vec<Vec<(u32, u32)>> = scene_sizes
        .iter()
        .map(|&n| vec![(u32::from(start), u32::from(start) + u32::from(n))])
        .collect();
    let mut slots: Vec<Vec<u16>> = Vec::new();
    let mut symbols = Vec::new();
    for (gi, g) in statics.groups.iter().enumerate() {
        let size = kind_sizes[g.kind];
        if size > page {
            return Err(LowerError::Unsupported {
                what: format!("an actor record of {size} bytes, past a page"),
                at: String::new(),
            });
        }
        let cap = g.capacity;
        let (stride, align) = if u32::from(cap) * u32::from(size) <= u32::from(page) {
            (size, OWNER_ALIGN)
        } else {
            let s = size.next_power_of_two();
            (s, s.max(OWNER_ALIGN))
        };
        let extent = u32::from(stride) * u32::from(cap - 1) + u32::from(size);
        let fits = |a: u32| {
            let one_page = u32::from(cap) * u32::from(size) <= u32::from(page);
            let page_ok = !one_page || a % u32::from(page) + extent <= u32::from(page);
            page_ok
                && g.scenes
                    .iter()
                    .all(|&s| used[s].iter().all(|&(lo, hi)| a + extent <= lo || a >= hi))
        };
        // Past the last slot of every earlier group of the kind that shares
        // a scene with this one: groups are in walk order.
        let floor = statics.groups[..gi]
            .iter()
            .zip(&slots)
            .filter(|(e, _)| e.kind == g.kind && e.scenes.iter().any(|s| g.scenes.contains(s)))
            .filter_map(|(_, addrs)| addrs.last())
            .map(|&last| u32::from(last) + u32::from(size))
            .max()
            .unwrap_or(0)
            .max(u32::from(start));
        let mut a = floor.div_ceil(u32::from(align)) * u32::from(align);
        loop {
            if a + extent > limit {
                return Err(LowerError::Unsupported {
                    what: "a scene union past WRAM".into(),
                    at: String::new(),
                });
            }
            if fits(a) {
                break;
            }
            a += u32::from(align);
        }
        for &s in &g.scenes {
            used[s].push((a, a + extent));
        }
        let addrs: Vec<u16> = (0..cap)
            .map(|i| (a + u32::from(stride) * u32::from(i)) as u16)
            .collect();
        for (i, &addr) in addrs.iter().enumerate() {
            symbols.push(Symbol {
                name: format!("wSlot_{}_{}", kind_names[g.kind], g.first_index + i),
                address: addr,
                bytes: size,
            });
        }
        slots.push(addrs);
    }
    let mut placed = Vec::new();
    for (si, bytes) in shadows.iter().enumerate() {
        let Some(bytes) = bytes else {
            placed.push(None);
            continue;
        };
        let bytes = u32::from(*bytes);
        let h = u32::from(half);
        let mut a = u32::from(start).div_ceil(u32::from(page)) * u32::from(page);
        // On one side of WRAM's half, as one symbol is (a shadow of a map
        // past the hardware map's size can be a bank long).
        while used[si].iter().any(|&(lo, hi)| a < hi && a + bytes > lo) || (a < h && a + bytes > h)
        {
            a += u32::from(page);
        }
        if a + bytes > limit {
            return Err(LowerError::Unsupported {
                what: "a `ram` map shadow past WRAM".into(),
                at: String::new(),
            });
        }
        used[si].push((a, a + bytes));
        symbols.push(Symbol {
            name: format!("{}{si}", crate::scene_maps::SHADOW),
            address: a as u16,
            bytes: bytes as u16,
        });
        placed.push(Some(a as u16));
    }
    let mut canvas_at = Vec::new();
    for c in canvases {
        let bytes = u32::from(c.buffer) + u32::from(c.dirty);
        let si = c.scene;
        let mut a = u32::from(start).div_ceil(u32::from(page)) * u32::from(page);
        let h = u32::from(half);
        while used[si].iter().any(|&(lo, hi)| a < hi && a + bytes > lo) || (a < h && a + bytes > h)
        {
            a += u32::from(page);
        }
        if a + bytes > limit {
            return Err(LowerError::Unsupported {
                what: format!("canvas `{}`'s buffer past WRAM", c.name),
                at: String::new(),
            });
        }
        used[si].push((a, a + bytes));
        let dirty = a + u32::from(c.buffer);
        symbols.push(Symbol {
            name: format!("{}{}", crate::canvases::BUFFER, c.name),
            address: a as u16,
            bytes: c.buffer,
        });
        symbols.push(Symbol {
            name: format!("{}{}", crate::canvases::DIRTY, c.name),
            address: dirty as u16,
            bytes: c.dirty,
        });
        canvas_at.push((a as u16, dirty as u16));
    }
    let arm_len: Vec<u16> = used
        .iter()
        .map(|v| (v.iter().map(|&(_, hi)| hi).max().unwrap_or(0) - u32::from(start)) as u16)
        .collect();
    let len = arm_len.iter().copied().max().unwrap_or(0);
    symbols.sort_by_key(|s| s.address);
    Ok(Union {
        start,
        len,
        slots,
        arm_len,
        shadows: placed,
        canvases: canvas_at,
        symbols,
    })
}

/// K7: each single kind's field at its one slot, placed only once the
/// union is (`slots`, per group).
pub(crate) fn place_singles(code: &mut [crate::code::ScriptCode], slots: &[Vec<u16>]) {
    for c in code {
        for b in &mut c.blocks {
            b.operands_mut(&mut |o| {
                if let ldh_ir::lir::Operand::Single { group, offset, ty } = *o {
                    let address = slots[group][0] + offset;
                    *o = ldh_ir::lir::Operand::Abs { address, ty };
                }
            });
        }
    }
}
