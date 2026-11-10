//! A layout address: a symbol with an optional offset (`wEarly+2`,
//! `wUnion+0x2F`), an absolute address (`$C5A0`), or a JSON number. The
//! spelling read is the spelling written back while it still names the
//! address; once `base` or `offset` changes, the canonical one is.

use std::fmt;
use std::str::FromStr;

use serde::de::{Deserialize, Deserializer, Error, Visitor};
use serde::ser::{Error as _, Serialize, Serializer};

/// Where a value lives on the ROM side, resolved through the `.sym`. Two
/// addresses are equal when their base and offset are, however spelled.
#[derive(Clone, Debug)]
pub struct Address {
    pub base: AddressBase,
    /// Bytes past `base`.
    pub offset: u32,
    spelling: Spelling,
}

impl PartialEq for Address {
    fn eq(&self, other: &Self) -> bool {
        (&self.base, self.offset) == (&other.base, other.offset)
    }
}

impl Eq for Address {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AddressBase {
    Symbol(String),
    Absolute(u16),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Spelling {
    Text(String),
    Number,
}

/// Text that is not a layout address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadAddress(pub String);

impl fmt::Display for BadAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "`{}` is not a symbol, `symbol+N` or `$XXXX`", self.0)
    }
}

impl Address {
    /// `name`, or `name+offset` in decimal.
    pub fn symbol(name: &str, offset: u32) -> Self {
        let base = AddressBase::Symbol(name.to_owned());
        let text = canonical(&base, offset).expect("a symbol always has a spelling");
        Address {
            base,
            offset,
            spelling: Spelling::Text(text),
        }
    }

    /// `$XXXX`.
    pub fn absolute(address: u16) -> Self {
        Address {
            base: AddressBase::Absolute(address),
            offset: 0,
            spelling: Spelling::Text(format!("${address:04X}")),
        }
    }

    /// Whether the spelling read or built still names this address.
    fn spelling_names_it(&self) -> bool {
        match &self.spelling {
            Spelling::Text(t) => parts(t).is_ok_and(|(b, o)| (&b, o) == (&self.base, self.offset)),
            Spelling::Number => matches!(self.base, AddressBase::Absolute(_)) && self.offset == 0,
        }
    }
}

/// The spelling `Address::symbol` and `Address::absolute` build; None for
/// an absolute address whose offset carries it past $FFFF.
fn canonical(base: &AddressBase, offset: u32) -> Option<String> {
    match base {
        AddressBase::Symbol(name) if offset == 0 => Some(name.clone()),
        AddressBase::Symbol(name) => Some(format!("{name}+{offset}")),
        AddressBase::Absolute(n) => {
            let at = u16::try_from(u32::from(*n) + offset).ok()?;
            Some(format!("${at:04X}"))
        }
    }
}

impl FromStr for Address {
    type Err = BadAddress;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (base, offset) = parts(s)?;
        Ok(Address {
            base,
            offset,
            spelling: Spelling::Text(s.to_owned()),
        })
    }
}

/// The base and offset `s` names.
fn parts(s: &str) -> Result<(AddressBase, u32), BadAddress> {
    let bad = || BadAddress(s.to_owned());
    if let Some(hex) = s.strip_prefix('$') {
        let ok = (1..=4).contains(&hex.len()) && hex.bytes().all(|b| b.is_ascii_hexdigit());
        let n = u16::from_str_radix(hex, 16)
            .ok()
            .filter(|_| ok)
            .ok_or_else(bad)?;
        return Ok((AddressBase::Absolute(n), 0));
    }
    let (name, offset) = match s.split_once('+') {
        Some((name, n)) => (name, Some(n)),
        None => (s, None),
    };
    if !is_symbol(name) {
        return Err(bad());
    }
    let offset = match offset {
        None => 0,
        Some(n) => parse_offset(n).ok_or_else(bad)?,
    };
    Ok((AddressBase::Symbol(name.to_owned()), offset))
}

/// An RGBDS label: a letter, `_` or `.` first, then letters, digits, `_`,
/// `.`, `#` or `@`.
fn is_symbol(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_' || b == b'.')
        && bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'#' | b'@'))
}

/// A decimal or `0x` hexadecimal offset.
fn parse_offset(n: &str) -> Option<u32> {
    let (digits, radix) = match n.strip_prefix("0x") {
        Some(hex) => (hex, 16),
        None => (n, 10),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(digits, radix).ok()
}

impl Serialize for Address {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match (&self.spelling, &self.base) {
            (Spelling::Text(t), _) if self.spelling_names_it() => s.serialize_str(t),
            (Spelling::Number, AddressBase::Absolute(n)) if self.spelling_names_it() => {
                s.serialize_u16(*n)
            }
            _ => match canonical(&self.base, self.offset) {
                Some(t) => s.serialize_str(&t),
                None => Err(S::Error::custom(format!(
                    "address {:?} + {} is over $FFFF",
                    self.base, self.offset
                ))),
            },
        }
    }
}

impl<'de> Deserialize<'de> for Address {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(AddressVisitor)
    }
}

struct AddressVisitor;

impl Visitor<'_> for AddressVisitor {
    type Value = Address;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a layout address: `symbol`, `symbol+N`, `$XXXX` or a number")
    }

    fn visit_str<E: Error>(self, v: &str) -> Result<Address, E> {
        v.parse().map_err(|e: BadAddress| E::custom(e))
    }

    fn visit_u64<E: Error>(self, v: u64) -> Result<Address, E> {
        let n = u16::try_from(v).map_err(|_| E::custom(format!("address {v} is over $FFFF")))?;
        Ok(Address {
            base: AddressBase::Absolute(n),
            offset: 0,
            spelling: Spelling::Number,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Address {
        s.parse().unwrap_or_else(|e| panic!("{e}"))
    }

    fn symbol(name: &str) -> AddressBase {
        AddressBase::Symbol(name.into())
    }

    #[test]
    fn symbols_offsets_and_absolute_addresses_parse() {
        let a = parse("wEarly");
        assert_eq!((a.base, a.offset), (symbol("wEarly"), 0));
        let a = parse("wEarly+14");
        assert_eq!((a.base, a.offset), (symbol("wEarly"), 14));
        let a = parse("wUnion+0x2F");
        assert_eq!((a.base, a.offset), (symbol("wUnion"), 0x2F));
        let a = parse("$D011");
        assert_eq!((a.base, a.offset), (AddressBase::Absolute(0xD011), 0));
    }

    #[test]
    fn malformed_addresses_are_refused() {
        let bad = [
            "", "+1", "w+", "w+0x", "w+0xZZ", "w+-1", "$", "$12345", "$G0", "1w", "w x",
        ];
        for text in bad {
            assert_eq!(
                text.parse::<Address>(),
                Err(BadAddress(text.into())),
                "{text:?}"
            );
        }
    }

    #[test]
    fn the_spelling_read_is_the_spelling_written() {
        for text in [r#""wUnion+0x01""#, r#""wMs+17""#, r#""$D01F""#, "49152"] {
            let a: Address = serde_json::from_str(text).unwrap();
            assert_eq!(serde_json::to_string(&a).unwrap(), text);
        }
        let n: Address = serde_json::from_str("49152").unwrap();
        assert_eq!(n.base, AddressBase::Absolute(0xC000));
        assert!(serde_json::from_str::<Address>("65536").is_err());
    }

    #[test]
    fn equality_is_by_base_and_offset_not_spelling() {
        assert_eq!(parse("wX+3"), parse("wX+0x03"));
        assert_eq!(parse("wX"), parse("wX+0"));
        let n: Address = serde_json::from_str("49152").unwrap();
        assert_eq!(n, parse("$C000"));
        assert_ne!(parse("wX+3"), parse("wX+4"));
    }

    /// The spelling read is kept only while it still names the address;
    /// after a field changes, the address writes its canonical spelling.
    #[test]
    fn a_changed_field_writes_the_new_address() {
        let json = |a: &Address| serde_json::to_string(a).unwrap();
        let mut a = parse("wUnion+0x01");
        a.offset = 5;
        assert_eq!(json(&a), r#""wUnion+5""#);
        a.offset = 1;
        assert_eq!(json(&a), r#""wUnion+0x01""#, "the spelling names it again");
        let mut n: Address = serde_json::from_str("49152").unwrap();
        n.base = AddressBase::Symbol("wX".into());
        assert_eq!(json(&n), r#""wX""#);
        let mut abs = Address::absolute(0xC000);
        abs.offset = 3;
        assert_eq!(json(&abs), r#""$C003""#);
        let mut over = Address::absolute(0xFFFF);
        over.offset = 1;
        let err = serde_json::to_string(&over).unwrap_err();
        assert!(err.to_string().contains("over $FFFF"), "{err}");
    }

    #[test]
    fn built_addresses_have_a_canonical_spelling() {
        let json = |a: Address| serde_json::to_string(&a).unwrap();
        assert_eq!(json(Address::symbol("wX", 0)), r#""wX""#);
        assert_eq!(json(Address::symbol("wX", 3)), r#""wX+3""#);
        assert_eq!(json(Address::absolute(0xC5A0)), r#""$C5A0""#);
        assert_eq!(Address::symbol("wX", 3), parse("wX+3"));
    }
}
