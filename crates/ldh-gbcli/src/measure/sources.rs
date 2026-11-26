//! Where a routine of a built ROM came from: the linker's map names each
//! section as ldh-gb emitted it, `FILE:LINE:WHAT` (`game.ldh:214:struck`
//! for a proc, `runtime.asm:584:phase 1` for the hardware layer), so an
//! address a profile found names the declaration it was lowered from.

/// A section of the map: where it lies, and what its name says.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Section {
    bank: u16,
    first: u16,
    last: u16,
    source: Source,
}

/// What a section's name says: the file, its line, and what it holds.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Source {
    pub file: String,
    pub line: u32,
    pub what: String,
}

/// The sections of a link's map, in the order it lists them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sections(Vec<Section>);

impl Sections {
    /// The map's sections: each `SECTION: $FIRST-$LAST (...) ["NAME"]`
    /// line under its `ROM0 bank #0:` or `ROMX bank #N:` heading. A section
    /// with no range (empty) or with a name that is not `FILE:LINE:WHAT`
    /// is left out.
    pub fn parse(map: &str) -> Sections {
        let mut bank = 0u16;
        let mut out = Vec::new();
        for line in map.lines() {
            let t = line.trim();
            if let Some(rest) = t
                .strip_prefix("ROMX bank #")
                .or_else(|| t.strip_prefix("ROM0 bank #"))
            {
                bank = rest.trim_end_matches(':').parse().unwrap_or(0);
                continue;
            }
            let Some(rest) = t.strip_prefix("SECTION: $") else {
                continue;
            };
            let Some((range, name)) = rest.split_once(" [\"") else {
                continue;
            };
            let Some((first, last)) = range
                .split_once(' ')
                .map_or(range, |(r, _)| r)
                .split_once("-$")
            else {
                continue;
            };
            let (Ok(first), Ok(last)) = (
                u16::from_str_radix(first, 16),
                u16::from_str_radix(last, 16),
            ) else {
                continue;
            };
            let Some(source) = name.strip_suffix("\"]").and_then(source_of) else {
                continue;
            };
            out.push(Section {
                bank,
                first,
                last,
                source,
            });
        }
        Sections(out)
    }

    /// The source of the section holding `addr`: in `bank` for an address
    /// in the switchable window, and in bank 0 for one below it, whatever
    /// bank a profile saw mapped.
    pub fn locate(&self, bank: u16, addr: u16) -> Option<&Source> {
        let bank = if addr < 0x4000 { 0 } else { bank };
        self.0
            .iter()
            .find(|s| s.bank == bank && (s.first..=s.last).contains(&addr))
            .map(|s| &s.source)
    }
}

/// `FILE:LINE:WHAT` read from a section's name: the first `:digits:` is
/// the line, so a `what` may hold a colon.
fn source_of(name: &str) -> Option<Source> {
    let bytes = name.as_bytes();
    for (i, _) in name.match_indices(':') {
        let digits = bytes[i + 1..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count();
        if digits > 0 && bytes.get(i + 1 + digits) == Some(&b':') {
            return Some(Source {
                file: name[..i].to_owned(),
                line: name[i + 1..i + 1 + digits].parse().ok()?,
                what: name[i + digits + 2..].to_owned(),
            });
        }
    }
    None
}
