//! Rulings ▸ Eighty-fifth round 1 (leaf U88aro), syntax side: a program
//! asks for a 32 KB cartridge with no mapper by `rom: 32k` in its `game`
//! manifest. `32k` is one token, a byte count in kibibytes (02 ▸
//! Literals), which only a manifest setting's value takes; an expression
//! does not.

use ldh_syntax::{NodeKind, TokenKind as K, check, lex};

fn kinds(src: &str) -> Vec<K> {
    lex(src)
        .0
        .into_iter()
        .map(|t| t.kind)
        .filter(|k| *k != K::Whitespace)
        .collect()
}

#[test]
fn a_count_of_kibibytes_is_one_token() {
    assert_eq!(kinds("32k"), [K::Kilobytes]);
    assert_eq!(kinds("8k 512k"), [K::Kilobytes, K::Kilobytes]);
}

#[test]
fn a_k_that_starts_a_longer_word_is_a_word() {
    assert_eq!(kinds("32kb"), [K::Int, K::Ident]);
    assert_eq!(kinds("32k_x"), [K::Int, K::Ident]);
    assert_eq!(kinds("32 k"), [K::Int, K::Ident]);
    assert_eq!(kinds("0x20k"), [K::Hex, K::Ident]);
}

#[test]
fn the_manifest_takes_rom_32k() {
    let src = "game G { target: dmg, edition: 1, rom: 32k }\n";
    let parse = check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:#?}", parse.errors());
    let root = parse.root();
    let init = root
        .descendants()
        .into_iter()
        .filter(|n| n.kind == NodeKind::FieldInit)
        .find(|n| n.text(src).starts_with("rom"))
        .expect("the rom: field");
    let value = init.nodes().next().expect("its value");
    assert_eq!(value.kind, NodeKind::Kilobytes);
    assert_eq!(value.text(src), "32k");
    assert_eq!(parse.reprint(), src);
}

/// Any manifest setting's value may be one, so `sram: 8k` parses and the
/// checker judges it (D-SRAM-SIZE), where it was a syntax error at `k`.
#[test]
fn any_manifest_setting_takes_one() {
    let parse = check("t.ldh", "game G { target: dmg, edition: 1, sram: 8k }\n");
    assert!(parse.errors().is_empty(), "{:#?}", parse.errors());
}

#[test]
fn an_expression_does_not_take_one() {
    let parse = check("t.ldh", "let n = 32k\n");
    assert!(!parse.errors().is_empty());
    let parse = check("t.ldh", "scene S {\n  wait 32k\n}\nstart S\n");
    assert!(!parse.errors().is_empty());
}
