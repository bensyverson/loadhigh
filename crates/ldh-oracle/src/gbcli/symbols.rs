//! A ROM's `.sym` (RGBDS's symbol file, which gbcli reads too): names to
//! addresses for the layout, and code addresses back to labels for `at`.
//! A banked ROM has labels at the same address in several banks, so code
//! labels are keyed by bank too (review rv160 F2).

use std::collections::BTreeMap;

use ldh_ir::{Address, AddressBase};

use super::HarnessError;

/// A `.sym` file's symbols.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Symbols {
    by_name: BTreeMap<String, u16>,
    /// Code labels (below $8000) by bank and address, for
    /// [`Symbols::label_in`]; the first name read wins where two share
    /// both.
    code: BTreeMap<(u16, u16), String>,
}

/// The first byte of the switchable bank's window.
const ROMX: u16 = 0x4000;

/// The bank register's shadow in a banked ROM (ldh-gb's banks.asm).
pub(super) const CUR_BANK: &str = "hCurBank";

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
            let Some((bank, addr)) = at.split_once(':') else {
                continue;
            };
            let (Ok(bank), Ok(addr)) =
                (u16::from_str_radix(bank, 16), u16::from_str_radix(addr, 16))
            else {
                continue;
            };
            s.by_name.insert(name.to_owned(), addr);
            if addr < 0x8000 {
                s.code
                    .entry((bank, addr))
                    .or_insert_with(|| name.to_owned());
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

    /// The address of `name`, if the `.sym` has it.
    pub(super) fn address(&self, name: &str) -> Option<u16> {
        self.by_name.get(name).copied()
    }

    /// A trail's resume point (hi, lo) as [`Symbols::label_in`] names it
    /// with the mapped bank unknown.
    pub fn label(&self, hi: u8, lo: u8) -> Option<String> {
        self.label_in(None, hi, lo)
    }

    /// A trail's resume point (hi, lo) as the nearest code label at or
    /// below it, `Label+N` past it; None for a null trail (hi 0). Below
    /// `$4000` that is ROM0's; at or past it, the label in `bank`, the
    /// bank mapped there. Unknown, the bank is the one switchable bank
    /// holding labels, and where several do the point is named by its
    /// address alone: another bank's label would mislead.
    pub fn label_in(&self, bank: Option<u16>, hi: u8, lo: u8) -> Option<String> {
        if hi == 0 {
            return None;
        }
        let at = u16::from_be_bytes([hi, lo]);
        let (bank, from) = if at < ROMX {
            (0, 0)
        } else {
            let bank = match bank {
                Some(b) => b,
                None => match self.switchable_banks().as_slice() {
                    [only] => *only,
                    [] => return Some(format!("${at:04X}")),
                    _ => return Some(format!("${at:04X} (bank unknown)")),
                },
            };
            (bank, ROMX)
        };
        match self.code.range((bank, from)..=(bank, at)).next_back() {
            Some((&(_, base), name)) if base == at => Some(name.clone()),
            Some((&(_, base), name)) => Some(format!("{name}+{}", at - base)),
            None if at >= ROMX => Some(format!("${at:04X} in bank {bank}")),
            None => Some(format!("${at:04X}")),
        }
    }

    /// The banks with code labels at or past `$4000`, ascending.
    fn switchable_banks(&self) -> Vec<u16> {
        let mut banks: Vec<u16> = self
            .code
            .keys()
            .filter(|(_, a)| *a >= ROMX)
            .map(|(b, _)| *b)
            .collect();
        banks.dedup();
        banks
    }
}

fn address_text(address: &Address) -> String {
    serde_json::to_value(address)
        .ok()
        .map_or_else(|| format!("{address:?}"), |v| v.to_string())
}
