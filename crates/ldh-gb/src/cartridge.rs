//! The cartridge (06 ▸ Banking; rulings ▸ Eighty-fourth round 6,
//! Eighty-fifth round 1): the header bytes that name its layout and save
//! RAM, and the ROM's bytes by class, which `ldh build` gives when a game
//! does not fit.
//!
//! The header names MBC5 alone by default, MBC5 with RAM and battery only
//! for a program that declares `sram:`, and ROM only for `rom: 32k`; Ben's
//! 512 KB MBC5 boards carry no RAM, so none is assumed. The title is the
//! LIR's, at `$0134` to `$0142`, `$0143` (the CGB flag) left zero. rgbfix, which
//! gbcli's build runs with `-v -p`, writes the logo, the checksums and the
//! ROM size; gbcli links a header with no MBC as one flat 32 KB when the
//! split link spills (gbcli's crates/build/src/project.rs).

use ldh_ir::lir::{Program, RomLayout};

use crate::EmitError;
use crate::asm::Asm;

/// The constant runtime.asm's header writes at `$0147`.
const CART_TYPE: &str = "CART_TYPE";

/// Pan Docs ▸ The Cartridge Header ▸ 0147: cartridge type.
const ROM_ONLY: u8 = 0x00;
const MBC5: u8 = 0x19;
const MBC5_RAM_BATTERY: u8 = 0x1B;

/// The header's cartridge type and RAM size bytes (`$0147`, `$0149`).
fn header(p: &Program) -> Result<(u8, u8), EmitError> {
    let c = p.cartridge;
    match (c.layout, c.save_ram) {
        (RomLayout::Plain32k, None) => Ok((ROM_ONLY, 0)),
        (RomLayout::Mbc5, None) => Ok((MBC5, 0)),
        // Pan Docs ▸ 0149: $02 is one 8 KiB bank, $03 four.
        (RomLayout::Mbc5, Some(0x2000)) => Ok((MBC5_RAM_BATTERY, 0x02)),
        (RomLayout::Mbc5, Some(0x8000)) => Ok((MBC5_RAM_BATTERY, 0x03)),
        (layout, Some(bytes)) => Err(EmitError::Lir(format!(
            "save RAM of {bytes} bytes on a {layout:?} cartridge"
        ))),
    }
}

/// The header's constants, which runtime.asm's header section writes.
pub(crate) fn constants(a: &mut Asm, p: &Program) -> Result<(), EmitError> {
    let (kind, ram) = header(p)?;
    a.text.push_str(&format!(
        "DEF {CART_TYPE} EQU ${kind:02X}\nDEF CART_RAM EQU ${ram:02X}\n"
    ));
    // The title as numbers, which no charmap or string syntax reads.
    let title = p.cartridge.title.bytes().map(|b| format!("${b:02X}"));
    a.text
        .push_str(&format!("DEF CART_TITLE EQUS \"{}\"\n", title.join(", ")));
    Ok(())
}

/// `asm`'s header made to name MBC5, for the measuring build, whose
/// sections float in ROMX banks that only a mapper switches: under a
/// header with no MBC, gbcli would link it as one 32 KB bank and fail.
pub(crate) fn measuring_header(line: &str) -> Option<String> {
    line.starts_with(&format!("DEF {CART_TYPE} EQU "))
        .then(|| format!("DEF {CART_TYPE} EQU ${MBC5:02X}"))
}

/// `asm`'s header made to name no MBC, for the flat measuring build
/// (rom0.rs ▸ flat_measuring_asm).
pub(crate) fn flat_header(line: &str) -> Option<String> {
    line.starts_with(&format!("DEF {CART_TYPE} EQU "))
        .then(|| format!("DEF {CART_TYPE} EQU ${ROM_ONLY:02X}"))
}

/// What a ROM section holds, as a refusal counts it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RomClass {
    /// The hardware layer, scripts, routines, lifecycles and walks, the
    /// header and the vectors' guards.
    Code,
    /// Constant arrays and records, ring descriptors, text, each sprite
    /// sheet's frame tables, and the maps' table and flags, the streamer's
    /// table and the camera's bounds.
    Tables,
    /// The sprites' tiles.
    Tiles,
}

/// The class of the section named `name` (`file:line:owner`, as ldh-gb
/// names every section), by its owner: the data sections are the ones
/// emitted at line 1 under these owners.
pub fn rom_class(name: &str) -> RomClass {
    let mut parts = name.splitn(3, ':');
    let (Some(_), Some(line), Some(owner)) = (parts.next(), parts.next(), parts.next()) else {
        return RomClass::Code;
    };
    if line != "1" {
        return RomClass::Code;
    }
    // A second section of one owner on one line gets `#n` (asm.rs).
    let owner = owner.split('#').next().unwrap_or(owner);
    match owner {
        "sprite tiles" => RomClass::Tiles,
        "constant arrays" | "constant records" | "ring descriptors" | "text" | "map table"
        | "animation tables" | "camera bounds" | "stream maps" | "save record" => RomClass::Tables,
        crate::var_waits::VAR_FONTS => RomClass::Tables,
        // A banked program's constant arrays, one section each (banks.rs).
        o if o.starts_with("map flags ") || o.starts_with("sprite ") || o.starts_with("table ") => {
            RomClass::Tables
        }
        _ => RomClass::Code,
    }
}

/// A ROM's bytes by class.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RomUse {
    pub code: u32,
    pub tables: u32,
    pub tiles: u32,
}

impl RomUse {
    pub fn total(&self) -> u32 {
        self.code + self.tables + self.tiles
    }
}

/// The bytes of every ROM0 and ROMX section an rgblink `.map` lists, by
/// class; None for a map that lists no ROM bank.
pub fn rom_use(map: &str) -> Option<RomUse> {
    let mut used: Option<RomUse> = None;
    let mut in_rom = false;
    for line in map.lines() {
        let line = line.trim();
        if line.ends_with(':') && line.contains(" bank #") {
            in_rom = line.starts_with("ROM0 ") || line.starts_with("ROMX ");
            if in_rom {
                used.get_or_insert_default();
            }
            continue;
        }
        let Some(rest) = line.strip_prefix("SECTION: ").filter(|_| in_rom) else {
            continue;
        };
        let bytes = rest
            .split_once("($")
            .and_then(|(_, r)| r.split_once(' '))
            .and_then(|(hex, _)| u32::from_str_radix(hex, 16).ok());
        let name = rest.split('"').nth(1);
        let (Some(bytes), Some(name), Some(u)) = (bytes, name, used.as_mut()) else {
            continue;
        };
        match rom_class(name) {
            RomClass::Code => u.code += bytes,
            RomClass::Tables => u.tables += bytes,
            RomClass::Tiles => u.tiles += bytes,
        }
    }
    used
}
