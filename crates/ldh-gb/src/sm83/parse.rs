//! Emitted lines into [`Item`]s and back. A line that does not print back
//! as it was written stays [`Item::Opaque`], so a round trip is exact by
//! construction and what the parser could not read is countable.

use super::{Cond, DataKind, Expr, Ind, Insn, Item, Mnemonic, Operand, R8, R16};

/// One line as an item.
pub fn parse_line(line: &str) -> Item {
    let item = typed(line);
    if item.to_string() == line {
        item
    } else {
        Item::Opaque(line.to_owned())
    }
}

fn typed(line: &str) -> Item {
    let t = line.trim();
    if t.is_empty() {
        return Item::Blank;
    }
    if t.starts_with(';') {
        return Item::Comment(line.to_owned());
    }
    if t.starts_with("DEF ") {
        return Item::Define(line.to_owned());
    }
    if !line.starts_with(['\t', ' ']) {
        if line.starts_with("SECTION ") {
            return Item::Section(line.to_owned());
        }
        return match line.strip_suffix(':') {
            Some(rest) => match rest.strip_suffix(':') {
                Some(name) => Item::Label {
                    name: name.to_owned(),
                    exported: true,
                },
                None => Item::Label {
                    name: rest.to_owned(),
                    exported: false,
                },
            },
            None => Item::Opaque(line.to_owned()),
        };
    }
    if let Some(rest) = t.strip_prefix("ASSERT ") {
        return Item::Assert(rest.to_owned());
    }
    let (word, rest) = t.split_once(' ').unwrap_or((t, ""));
    let rest = rest.trim();
    if let Some(kind) = match word {
        "db" => Some(DataKind::Db),
        "dw" => Some(DataKind::Dw),
        "ds" => Some(DataKind::Ds),
        _ => None,
    } {
        let values = if rest.is_empty() {
            Vec::new()
        } else {
            rest.split(", ").map(|v| Expr(v.to_owned())).collect()
        };
        return Item::Data(kind, values);
    }
    let Some(op) = Mnemonic::from_name(word) else {
        return Item::Opaque(line.to_owned());
    };
    let (x, y) = match rest.split_once(", ") {
        _ if rest.is_empty() => (None, None),
        Some((x, y)) => (Some(x), Some(y)),
        None => (Some(rest), None),
    };
    let branch = matches!(
        op,
        Mnemonic::Jp | Mnemonic::Jr | Mnemonic::Call | Mnemonic::Ret
    );
    // A trailing comment would be read into an operand.
    if rest.contains(';') {
        return Item::Opaque(line.to_owned());
    }
    let x = x.map(|s| operand(s, branch));
    let y = y.map(|s| operand(s, false));
    if x == Some(None) || y == Some(None) {
        return Item::Opaque(line.to_owned());
    }
    Item::Insn(Insn {
        op,
        x: x.flatten(),
        y: y.flatten(),
    })
}

/// The operand `s` is; None for a spelling of a register form that is not
/// the canonical one (`sp+2`, `[hli]`), which no typed form may stand for.
fn operand(s: &str, may_be_cond: bool) -> Option<Operand> {
    if may_be_cond && let Some(c) = cond(s) {
        return Some(Operand::Cond(c));
    }
    operand_form(s)
}

fn operand_form(s: &str) -> Option<Operand> {
    if let Some(r) = R8::ALL.iter().find(|r| r.name() == s) {
        return Some(Operand::R8(*r));
    }
    if let Some(r) = [R16::Bc, R16::De, R16::Hl, R16::Sp, R16::Af]
        .into_iter()
        .find(|r| r.name() == s)
    {
        return Some(Operand::R16(r));
    }
    if let Some(i) = [Ind::Hl, Ind::HlInc, Ind::HlDec, Ind::Bc, Ind::De, Ind::C]
        .into_iter()
        .find(|i| i.name() == s)
    {
        return Some(Operand::Ind(i));
    }
    if let Some(inner) = s.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
        // `[hli]`, `[ff00+c]` and the like name registers, not addresses.
        let register_like = inner
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|w| REGISTER_WORDS.contains(&w.to_ascii_lowercase().as_str()));
        return (!register_like).then(|| Operand::Mem(Expr(inner.to_owned())));
    }
    if let Some(off) = s.strip_prefix("sp + ") {
        return Some(Operand::SpPlus(Expr(off.to_owned())));
    }
    if s.strip_prefix("sp")
        .is_some_and(|r| r.starts_with([' ', '+', '-']))
    {
        return None;
    }
    if let Some(rest) = s.strip_prefix('@') {
        let n = if rest.is_empty() {
            Some(0)
        } else {
            rest.parse().ok()
        };
        if let Some(n) = n {
            return Some(Operand::Here(n));
        }
    }
    Some(Operand::Imm(Expr(s.to_owned())))
}

/// Words that, inside `[...]`, name a register.
const REGISTER_WORDS: &[&str] = &[
    "a", "b", "c", "d", "e", "h", "l", "hl", "bc", "de", "sp", "af", "hli", "hld",
];

fn cond(s: &str) -> Option<Cond> {
    [Cond::Nz, Cond::Z, Cond::Nc, Cond::C]
        .into_iter()
        .find(|c| c.name() == s)
}

/// Every line of `text`, and whether it ended in a newline.
pub fn parse_text(text: &str) -> (Vec<Item>, bool) {
    (text.lines().map(parse_line).collect(), text.ends_with('\n'))
}

/// The text of `items`, one line each.
pub fn print_text(items: &[Item], final_newline: bool) -> String {
    let mut s = items
        .iter()
        .map(Item::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    if final_newline {
        s.push('\n');
    }
    s
}
