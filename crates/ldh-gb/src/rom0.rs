//! Code past ROM0 (06 ▸ Banking), until the backend banks (leaf `U88aro`):
//! every section ldh-gb emits floats in ROM0, the cartridge's fixed 16 KB,
//! so a program whose code and data pass it does not link. These read
//! RGBDS's refusal of such a build, make the measuring build that gives
//! the size (the same sections floating in ROMX, which links where ROM0
//! could not), and read the size from that build's `.map`, so `ldh build`
//! refuses the program by name with its size and the limit. They hold the
//! decisions; the host only runs the builds.

/// ROM0's bytes: `$0000–$3FFF`, the one bank the backend places in.
pub const ROM0_BYTES: u32 = 0x4000;

/// Why RGBDS refused a build for ROM0's size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rom0Overflow {
    /// rgblink could place section `section` nowhere in ROM0: the sections
    /// together pass it.
    Placement { section: String },
    /// rgbasm stopped section `section` at `bytes`, past what any section
    /// may hold.
    Section { section: String, bytes: u32 },
}

/// The ROM0 overflow `message` (gbcli's build error, RGBDS's words in it)
/// reports, if it reports one.
pub fn rom0_overflow(message: &str) -> Option<Rom0Overflow> {
    let quoted = |m: &str| m.split('"').nth(1).map(str::to_owned);
    if let Some(at) = message.find("Unable to place \"")
        && message[at..].contains("(ROM0 section) anywhere")
    {
        return Some(Rom0Overflow::Placement {
            section: quoted(&message[at..])?,
        });
    }
    let at = message.find("Section \"")?;
    let rest = &message[at..];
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

/// `asm` with every floating ROM0 section floating in ROMX instead, for
/// the build that measures it; sections at a fixed address stay.
pub fn measuring_asm(asm: &str) -> String {
    let mut out = String::with_capacity(asm.len());
    for line in asm.lines() {
        match line.strip_suffix(", ROM0") {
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

/// What a measured size says against ROM0's limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rom0Size {
    /// The whole game's bytes, past ROM0.
    Past(u32),
    /// The whole game's bytes, within ROM0: the build failed for where
    /// its sections fall, not for their size.
    Within(u32),
    /// At least these bytes, past ROM0 (one section RGBDS stopped).
    AtLeast(u32),
    /// No size that says the game passes ROM0.
    Unknown,
}

/// `measured`, the bytes a measuring build found (`true`: the whole game;
/// `false`: at least that many), against [`ROM0_BYTES`].
pub fn rom0_size(measured: Option<(u32, bool)>) -> Rom0Size {
    match measured {
        Some((n, true)) if n > ROM0_BYTES => Rom0Size::Past(n),
        Some((n, true)) => Rom0Size::Within(n),
        Some((n, false)) if n > ROM0_BYTES => Rom0Size::AtLeast(n),
        _ => Rom0Size::Unknown,
    }
}
