//! A ROM's `.sym` (RGBDS's symbol file, which gbcli reads too): names to
//! addresses for the layout, and code addresses back to labels for `at`.

use std::collections::BTreeMap;

use ldh_ir::{Address, AddressBase};

use super::HarnessError;

/// A `.sym` file's symbols.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Symbols {
    by_name: BTreeMap<String, u16>,
    /// Code labels (below $8000) by address, for [`Symbols::label`]; the
    /// first name read wins where two share an address.
    code: BTreeMap<u16, String>,
}

impl Symbols {
    /// Reads `.sym` text: `BB:AAAA Name` lines; `;` comments and other
    /// lines are skipped.
    pub fn parse(text: &str) -> Symbols {
        let mut s = Symbols::default();
        for line in text.lines() {
            let line = line.split(';').next().unwrap_or("");
            let mut parts = line.split_whitespace();
            let (Some(at), Some(name), None) = (parts.next(), parts.next(), parts.next()) else {
                continue;
            };
            let Some((_bank, addr)) = at.split_once(':') else {
                continue;
            };
            let Ok(addr) = u16::from_str_radix(addr, 16) else {
                continue;
            };
            s.by_name.insert(name.to_owned(), addr);
            if addr < 0x8000 {
                s.code.entry(addr).or_insert_with(|| name.to_owned());
            }
        }
        s
    }

    /// A layout address as a 16-bit address.
    pub fn resolve(&self, address: &Address) -> Result<u16, HarnessError> {
        let base = match &address.base {
            AddressBase::Absolute(n) => *n,
            AddressBase::Symbol(name) => *self
                .by_name
                .get(name)
                .ok_or_else(|| HarnessError::Layout(format!("the .sym has no symbol `{name}`")))?,
        };
        u16::try_from(u32::from(base) + address.offset)
            .map_err(|_| HarnessError::Layout(format!("`{}` is past $FFFF", address_text(address))))
    }

    /// A trail's resume point (hi, lo) as the nearest code label at or
    /// below it, `Label+N` past it; None for a null trail (hi 0).
    pub fn label(&self, hi: u8, lo: u8) -> Option<String> {
        if hi == 0 {
            return None;
        }
        let at = u16::from_be_bytes([hi, lo]);
        match self.code.range(..=at).next_back() {
            Some((&base, name)) if base == at => Some(name.clone()),
            Some((&base, name)) => Some(format!("{name}+{}", at - base)),
            None => Some(format!("${at:04X}")),
        }
    }
}

fn address_text(address: &Address) -> String {
    serde_json::to_value(address)
        .ok()
        .map_or_else(|| format!("{address:?}"), |v| v.to_string())
}
