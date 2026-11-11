//! Rulings ▸ Forty-second round 2 and 3 (questions 128 and 129):
//! `game { sram: N }` takes a byte count from the sizes a cartridge offers,
//! anything else D-SRAM-SIZE; `has_save` is a read, legal in any
//! expression. Item 1 (question 126) is in tests/rv9_fixes.rs ▸ F3.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| {
            format!(
                "{}: {} | {} :{}:{}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or(""),
                d.primary.line,
                d.primary.col
            )
        })
        .collect()
}

#[test]
fn sram_takes_a_size_a_cartridge_offers() {
    for n in ["8192", "32768"] {
        let src = format!("game G {{ target: dmg, edition: 1, sram: {n} }}\n");
        assert_eq!(all(&src), Vec::<String>::new(), "sram: {n}");
    }
}

#[test]
fn any_other_sram_size_is_refused_at_the_value() {
    let src = "game G { target: dmg, edition: 1, sram: 8000 }\n";
    assert_eq!(
        all(src),
        vec![
            "D-SRAM-SIZE: sram: 8000 is no size a dmg cartridge offers | write one of 8192, 32768, a byte count :1:41"
        ]
    );
    let src = "game G { target: dmg, edition: 1, sram: true }\n";
    let got = all(src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-SRAM-SIZE: sram: true is no size"),
        "{got:#?}"
    );
}

#[test]
fn has_save_is_a_read_in_any_expression() {
    let src = "game G { target: dmg, edition: 1, sram: 8192 }\nscene Title {\n  if has_save(0) {\n    let ok = restore(0)\n  }\n  let both: bool = has_save(0) && has_save(1)\n  wait 1\n}\nstart Title\n";
    assert_eq!(all(src), Vec::<String>::new());
}
