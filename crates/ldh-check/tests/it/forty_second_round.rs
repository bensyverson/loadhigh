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
            "D-SRAM-SIZE: sram: 8000 is no size a dmg cartridge offers | write sram: 8192 (8 KiB) or sram: 32768 (32 KiB) :1:41"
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

/// A second `sram:` was silently ignored, the first one read; like any
/// member an owner names twice, the later one is D-MEMBER-TWICE (review
/// rv15 H1). So is every other manifest field written twice.
#[test]
fn a_manifest_field_written_twice_is_refused_at_the_later_one() {
    let src = "game G { target: dmg, edition: 1, sram: 8192, sram: 32768 }\n";
    assert_eq!(
        all(src),
        vec!["D-MEMBER-TWICE: sram is named twice in game G | delete one, or rename it :1:47"]
    );
    let src = "game G { target: dmg, target: dmg, edition: 1 }\n";
    assert_eq!(
        all(src),
        vec!["D-MEMBER-TWICE: target is named twice in game G | delete one, or rename it :1:23"]
    );
}

/// `sram: 8 k` is a syntax error at `k`; the checker, run on that tree,
/// must not add `sram: 8 is no size` for the half it parsed (review rv15
/// H1). This was `sram: 8k` until `8k` became one token (leaf U88aro,
/// rulings ▸ Eighty-fifth round 1), which the checker now judges whole
/// (cartridge.rs ▸ sram_8k_is_no_size).
#[test]
fn a_size_the_parser_refused_gets_no_second_diagnostic() {
    let parse = ldh_syntax::check("t.ldh", "game G { target: dmg, edition: 1, sram: 8 k }\n");
    assert!(!parse.errors().is_empty());
    let parses = [parse];
    let got: Vec<String> = ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect();
    assert!(
        got.iter().all(|d| !d.starts_with("D-SRAM-SIZE")),
        "{got:#?}"
    );
}

#[test]
fn has_save_is_a_read_in_any_expression() {
    let src = "game G { target: dmg, edition: 1, sram: 8192 }\nscene Title {\n  if has_save(0) {\n    let ok = restore(0)\n  }\n  let both: bool = has_save(0) && has_save(1)\n  wait 1\n}\nstart Title\n";
    assert_eq!(all(src), Vec::<String>::new());
}
