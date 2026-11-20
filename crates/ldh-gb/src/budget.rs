//! What `ldh budget` reports of a built ROM's bytes (07 ▸ Verbs; 06 ▸
//! Budgets): its bytes by bank and by class, and its WRAM and HRAM, read
//! from rgblink's `.map`, so every figure is the linker's. The bank
//! switches its assembly makes are switches.rs's.

use std::collections::{BTreeMap, HashMap};

use ldh_ir::lir::RomLayout;

use crate::banks::{BANK_BYTES, MAX_BANK};
use crate::cartridge::{RomClass, rom_class};

/// What a ROM section holds, as `ldh budget` counts it: [`RomClass`]'s
/// tables split into text, maps and the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BudgetClass {
    /// [`RomClass::Code`]: the hardware layer, scripts, routines, walks,
    /// the header and the vectors' guards, and the spawn points' section,
    /// which holds their routines beside their tables.
    Code,
    /// Constant arrays and records, ring descriptors, animation tables and
    /// each sprite sheet's frame tables.
    Tables,
    /// The sprites' tiles.
    Tiles,
    /// The text's bytes.
    Text,
    /// The maps' table (descriptors, rows and cells), their flags, the
    /// streamer's table and the camera's bounds by map.
    Maps,
}

/// The class of the section named `name` (`file:line:owner`, as ldh-gb
/// names every section).
pub fn budget_class(name: &str) -> BudgetClass {
    match rom_class(name) {
        RomClass::Code => BudgetClass::Code,
        RomClass::Tiles => BudgetClass::Tiles,
        RomClass::Tables => {
            // rom_class found a data section at line 1; its owner says which.
            let owner = name.splitn(3, ':').nth(2).unwrap_or_default();
            let owner = owner.split('#').next().unwrap_or(owner);
            match owner {
                "text" => BudgetClass::Text,
                "map table" | "stream maps" | "camera bounds" => BudgetClass::Maps,
                o if o.starts_with("map flags ") => BudgetClass::Maps,
                _ => BudgetClass::Tables,
            }
        }
    }
}

/// ROM bytes by class.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClassBytes {
    pub code: u32,
    pub tables: u32,
    pub tiles: u32,
    pub text: u32,
    pub maps: u32,
}

impl ClassBytes {
    pub fn total(&self) -> u32 {
        self.code + self.tables + self.tiles + self.text + self.maps
    }

    fn add(&mut self, class: BudgetClass, bytes: u32) {
        let slot = match class {
            BudgetClass::Code => &mut self.code,
            BudgetClass::Tables => &mut self.tables,
            BudgetClass::Tiles => &mut self.tiles,
            BudgetClass::Text => &mut self.text,
            BudgetClass::Maps => &mut self.maps,
        };
        *slot += bytes;
    }

    fn sum(&mut self, other: &ClassBytes) {
        self.code += other.code;
        self.tables += other.tables;
        self.tiles += other.tiles;
        self.text += other.text;
        self.maps += other.maps;
    }
}

/// One ROM bank's bytes: ROM0 is bank 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BankUse {
    pub bank: u16,
    pub used: u32,
    /// The bank's bytes, used and free, as the map gives them (a flat
    /// 32 KB link's ROM0 is 32 KB).
    pub capacity: u32,
    pub classes: ClassBytes,
}

/// A RAM region's bytes, and its sections, largest first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RamUse {
    pub used: u32,
    pub capacity: u32,
    pub sections: Vec<(String, u32)>,
}

/// Everything a `.map` says the ROM and RAM hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapUse {
    /// Each bank the map lists, by number.
    pub rom: Vec<BankUse>,
    pub wram: RamUse,
    pub hram: RamUse,
}

/// The banks a cartridge layout holds as the backend builds for it: ROM0
/// and the 255 banks the plan may use under MBC5 (it never writes the
/// ninth bank bit), or `rom: 32k`'s two.
pub fn layout_banks(layout: RomLayout) -> u32 {
    match layout.max_bytes() {
        Some(bytes) => bytes / BANK_BYTES,
        None => u32::from(MAX_BANK) + 1,
    }
}

impl MapUse {
    /// The ROM's bytes, every bank's.
    pub fn rom_used(&self) -> u32 {
        self.rom.iter().map(|b| b.used).sum()
    }

    /// Whether a bank, the WRAM with `stack` bytes for the stack at its
    /// top, or the HRAM, holds more than it can.
    pub fn over(&self, stack: u32) -> bool {
        self.rom.iter().any(|b| b.used > b.capacity)
            || self.wram.used + stack > self.wram.capacity
            || self.hram.used > self.hram.capacity
    }

    /// The whole ROM's bytes by class.
    pub fn rom_classes(&self) -> ClassBytes {
        let mut all = ClassBytes::default();
        for b in &self.rom {
            all.sum(&b.classes);
        }
        all
    }
}

/// The regions of a `.map` `ldh budget` reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Region {
    Rom,
    Wram,
    Hram,
}

impl Region {
    fn named(name: &str) -> Option<Region> {
        match name {
            "ROM0" | "ROMX" => Some(Region::Rom),
            "WRAM0" | "WRAMX" => Some(Region::Wram),
            "HRAM" => Some(Region::Hram),
            _ => None,
        }
    }
}

/// The ROM and RAM use the `.map` `map` lists, against WRAM of
/// `wram_bytes` and HRAM of `hram_bytes` (the target's); None for a map
/// that lists no ROM bank.
pub fn map_use(map: &str, wram_bytes: u32, hram_bytes: u32) -> Option<MapUse> {
    let mut rom: BTreeMap<u16, BankUse> = BTreeMap::new();
    let mut wram = Vec::new();
    let mut hram = Vec::new();
    // The region and bank of the lines being read.
    let mut at: Option<(Region, u16)> = None;
    for line in map.lines().map(str::trim) {
        if let Some((region, bank)) = line
            .strip_suffix(':')
            .and_then(|head| head.split_once(" bank #"))
        {
            let bank = bank.parse().unwrap_or(0);
            at = Region::named(region).map(|r| (r, bank));
            if let Some((Region::Rom, b)) = at {
                rom.entry(b).or_insert_with(|| BankUse {
                    bank: b,
                    used: 0,
                    capacity: 0,
                    classes: ClassBytes::default(),
                });
            }
            continue;
        }
        let Some((region, bank)) = at else { continue };
        if let Some(empty) = line
            .strip_prefix("TOTAL EMPTY: $")
            .and_then(byte_count)
            .and_then(|hex| u32::from_str_radix(hex, 16).ok())
        {
            if let (Region::Rom, Some(b)) = (region, rom.get_mut(&bank)) {
                b.capacity = b.used + empty;
            }
            continue;
        }
        let Some((name, bytes)) = section_line(line) else {
            continue;
        };
        match region {
            Region::Rom => {
                if let Some(b) = rom.get_mut(&bank) {
                    b.used += bytes;
                    b.classes.add(budget_class(name), bytes);
                }
            }
            Region::Wram => wram.push((name.to_owned(), bytes)),
            Region::Hram => hram.push((name.to_owned(), bytes)),
        }
    }
    if rom.is_empty() {
        return None;
    }
    let mut rom: Vec<BankUse> = rom.into_values().collect();
    for b in &mut rom {
        // A bank the map gives no free bytes for is a full bank.
        if b.capacity == 0 {
            b.capacity = b.used.max(BANK_BYTES);
        }
    }
    Some(MapUse {
        rom,
        wram: ram(wram, wram_bytes),
        hram: ram(hram, hram_bytes),
    })
}

/// The count before rgblink's ` byte%s`: it writes `byte` for one.
fn byte_count(rest: &str) -> Option<&str> {
    rest.strip_suffix(" bytes")
        .or_else(|| rest.strip_suffix(" byte"))
}

/// A `SECTION:` line's name and bytes.
fn section_line(line: &str) -> Option<(&str, u32)> {
    let rest = line.strip_prefix("SECTION: ")?;
    let bytes = rest
        .split_once("($")
        .and_then(|(_, r)| r.split_once(' '))
        .and_then(|(hex, _)| u32::from_str_radix(hex, 16).ok())?;
    Some((rest.split('"').nth(1)?, bytes))
}

/// A RAM region of `capacity` bytes holding `sections`.
fn ram(mut sections: Vec<(String, u32)>, capacity: u32) -> RamUse {
    sections.retain(|(_, b)| *b > 0);
    sections.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    RamUse {
        used: sections.iter().map(|(_, b)| b).sum(),
        capacity,
        sections,
    }
}

/// rgblink's SUMMARY: each region's bytes used (`ROM0`, `ROMX` over every
/// bank, `WRAM0`, `WRAMX`, `HRAM`).
pub fn map_summary(map: &str) -> HashMap<String, u32> {
    map.lines()
        .map(str::trim)
        .take_while(|l| !l.contains(" bank #"))
        .filter_map(|l| {
            let (region, rest) = l.split_once(": ")?;
            let (used, _) = rest
                .split_once(" bytes used / ")
                .or_else(|| rest.split_once(" byte used / "))?;
            Some((region.to_owned(), used.parse().ok()?))
        })
        .collect()
}
