//! Code past the two banks the unbanked layout places in (06 ▸ Banking):
//! scripts and routines float in bank 1, which both cartridge layouts map
//! at `$4000` with nothing switched, and every other section in ROM0
//! (patterns.md Errata 44), so a program whose code and data pass them
//! does not link. An MBC5 program that does not is then banked (banks.rs;
//! Errata 100 to 102); one that cannot be, or a `rom: 32k` one, is refused. These read RGBDS's refusal of
//! such a build, make the measuring build that gives the size (the same
//! sections floating in any ROMX bank, which links where the two could
//! not), and read the size from that build's `.map`, so `ldh build`
//! refuses the program by name with its size and the limit. They hold the
//! decisions; the host only runs the builds.

/// ROM0's bytes: `$0000–$3FFF`.
pub const ROM0_BYTES: u32 = 0x4000;

/// The bytes the backend places in: ROM0 and bank 1, `$0000–$7FFF`.
pub const FIXED_BYTES: u32 = 2 * ROM0_BYTES;

/// A section's type in bank 1, where scripts and routines go.
pub const BANK1: &str = "ROMX, BANK[1]";

/// Why RGBDS refused a build for ROM0's size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rom0Overflow {
    /// rgblink could place section `section` nowhere in ROM0, or nowhere in
    /// bank 1: the sections together pass it. `in_rom0` tells the two apart,
    /// since a plan-packed bank 1 is an ordinary bank once the game is banked.
    Placement { section: String, in_rom0: bool },
    /// rgbasm stopped section `section` at `bytes`, past what any section
    /// may hold.
    Section { section: String, bytes: u32 },
    /// rgblink refused section `section`, of `bytes`, as bigger than one
    /// 16 KB bank, the most a ROM0 or ROMX section may hold.
    Bank { section: String, bytes: u32 },
}

/// The ROM0 overflow `message` (gbcli's build error, RGBDS's words in it)
/// reports, if it reports one.
pub fn rom0_overflow(message: &str) -> Option<Rom0Overflow> {
    let quoted = |m: &str| m.split('"').nth(1).map(str::to_owned);
    if let Some(at) = message.find("Unable to place \"") {
        let in_rom0 = message[at..].contains("(ROM0 section) anywhere");
        if in_rom0 || message[at..].contains("(ROMX section) in bank $01") {
            return Some(Rom0Overflow::Placement {
                section: quoted(&message[at..])?,
                in_rom0,
            });
        }
    }
    let at = message.find("Section \"")?;
    let rest = &message[at..];
    if let Some(big) = rest.find("is bigger than the max size for that type: $") {
        let hex: String = rest[big..]
            .split('$')
            .nth(1)?
            .chars()
            .take_while(char::is_ascii_hexdigit)
            .collect();
        return Some(Rom0Overflow::Bank {
            section: quoted(rest)?,
            bytes: u32::from_str_radix(&hex, 16).ok()?,
        });
    }
    let grew = rest.find("grew too big")?;
    let reached = rest[grew..].split("reached 0x").nth(1)?;
    let hex: String = reached
        .chars()
        .take_while(char::is_ascii_hexdigit)
        .collect();
    Some(Rom0Overflow::Section {
        section: quoted(rest)?,
        bytes: u32::from_str_radix(&hex, 16).ok()?,
    })
}

/// `asm` unchanged but for its header, which names no MBC, so gbcli links
/// it as one flat 32 KB bank (`rgblink -t`), where a section may pass
/// 16 KB: the build that measures a game with one section bigger than a
/// bank ([`Rom0Overflow::Bank`]), which [`measuring_asm`]'s ROMX banks
/// could not hold either.
pub fn flat_measuring_asm(asm: &str) -> String {
    asm.lines()
        .map(|line| crate::cartridge::flat_header(line).unwrap_or_else(|| line.to_owned()))
        .fold(String::with_capacity(asm.len()), |mut out, line| {
            out.push_str(&line);
            out.push('\n');
            out
        })
}

/// `asm` with every floating ROM0 or bank 1 section floating in any ROMX
/// bank instead, for the build that measures it, and its header naming
/// MBC5, which switches those banks, whatever the game's layout; sections
/// at a fixed address stay.
pub fn measuring_asm(asm: &str) -> String {
    let bank1 = format!(", {BANK1}");
    let mut out = String::with_capacity(asm.len());
    for line in asm.lines() {
        if let Some(header) = crate::cartridge::measuring_header(line) {
            out.push_str(&header);
            out.push('\n');
            continue;
        }
        match line
            .strip_suffix(", ROM0")
            .or_else(|| line.strip_suffix(bank1.as_str()))
        {
            Some(head) if line.starts_with("SECTION ") => {
                out.push_str(head);
                out.push_str(", ROMX");
            }
            _ => out.push_str(line),
        }
        out.push('\n');
    }
    out
}

/// The ROM bytes an rgblink `.map` says are used, ROM0's and every ROMX
/// bank's, from its SUMMARY; None for a map with no ROM line.
pub fn rom_bytes_used(map: &str) -> Option<u32> {
    let mut total = None;
    for line in map.lines() {
        let line = line.trim();
        let Some(rest) = line
            .strip_prefix("ROM0:")
            .or_else(|| line.strip_prefix("ROMX:"))
        else {
            continue;
        };
        let bytes = rest.split_whitespace().next()?.parse::<u32>().ok()?;
        *total.get_or_insert(0) += bytes;
    }
    total
}

/// What a measured size says against the limit of ROM0 and bank 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rom0Size {
    /// The whole game's bytes, past ROM0 and bank 1.
    Past(u32),
    /// The whole game's bytes, within ROM0 and bank 1: the build failed
    /// for where its sections fall, not for their size.
    Within(u32),
    /// At least these bytes, past ROM0 and bank 1 (one section RGBDS
    /// stopped).
    AtLeast(u32),
    /// One section's bytes, past the one 16 KB bank a section may fill
    /// but within ROM0 and bank 1 together: rgbasm gives a section's
    /// whole size when it passes its type's.
    PastBank(u32),
    /// No size that says the game passes them.
    Unknown,
}

/// `measured`, the bytes a measuring build found (`true`: the whole game;
/// `false`: at least that many), against [`FIXED_BYTES`].
pub fn rom0_size(measured: Option<(u32, bool)>) -> Rom0Size {
    match measured {
        Some((n, true)) if n > FIXED_BYTES => Rom0Size::Past(n),
        Some((n, true)) => Rom0Size::Within(n),
        Some((n, false)) if n > FIXED_BYTES => Rom0Size::AtLeast(n),
        Some((n, false)) if n > ROM0_BYTES => Rom0Size::PastBank(n),
        _ => Rom0Size::Unknown,
    }
}
