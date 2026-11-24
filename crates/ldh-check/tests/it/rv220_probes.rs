//! Review rv220 probes of the bg.pal/palette story (c6eee6b1, 7a4c81a4):
//! the lexer's color edges against palette_shape.rs (a 7-digit color, a
//! 2-digit color, a trailing comma), the `+=` boundary 08's row names, and
//! the legal uses beside the read refusal (`on bg`, `clear(bg)`).

use ldh_diag::Diagnostic;

fn diags(src: &str) -> (Vec<String>, Vec<Diagnostic>) {
    let parses = [ldh_syntax::check("t.ldh", src)];
    let parse_errors: Vec<String> = parses[0]
        .errors()
        .iter()
        .map(|e| format!("{e:?}"))
        .collect();
    let checked = ldh_check::check(&parses);
    (parse_errors, checked.diagnostics)
}

fn shown(src: &str) -> String {
    let (parse, d) = diags(src);
    let codes: Vec<String> = d.iter().map(|d| d.code.name().to_owned()).collect();
    format!("parse={parse:?} codes={codes:?}")
}

const PALS: &str = "palette normal (white, lightgray, darkgray, black)\npalette inverted (black, darkgray, lightgray, white)\n";

/// What the lexer and palette_shape.rs do with colors at the edges of the
/// COLOR token's 3-to-6 digits, and with a trailing comma. Each prints
/// what the toolchain says; the assertion is only that neither crashes.
#[test]
fn colors_at_the_lexers_edges() {
    for (label, colors) in [
        ("seven", "(white, #1234567, darkgray, black)"),
        ("two", "(white, #12, darkgray, black)"),
        ("six", "(white, #123456, darkgray, black)"),
        ("trail", "(white, #123456, darkgray, black,)"),
        ("upper", "(white, #ABC, darkgray, black)"),
    ] {
        let src = format!("{PALS}palette p {colors}\nscene S {{\n  wait 1\n}}\nstart S\n");
        eprintln!("{label}: {}", shown(&src));
    }
}

/// 08's D-PALETTE-WRITE-ONLY row says "`bg.pal += …` stays
/// D-TYPE-MISMATCH, which no palette takes" — but the checker reports the
/// read's own code: the compound write reads the place, and that read is
/// D-PALETTE-WRITE-ONLY, one fault, one error. The refusal stands; the
/// row's code is what is wrong.
#[test]
fn a_compound_write_is_the_read_refusal_not_the_operators() {
    let src = format!("{PALS}scene S {{\n  bg.pal += 1\n  wait 1\n}}\nstart S\n");
    let (_, d) = diags(&src);
    let codes: Vec<&str> = d.iter().map(|d| d.code.name()).collect();
    assert_eq!(codes, vec!["D-PALETTE-WRITE-ONLY"], "{src}");
}

/// `bg.pal = none` is D-TYPE-MISMATCH (04 Revision 117), not the read
/// refusal.
#[test]
fn a_write_of_none_is_a_type_mismatch() {
    let src = format!("{PALS}scene S {{\n  bg.pal = none\n  wait 1\n}}\nstart S\n");
    let (_, d) = diags(&src);
    let codes: Vec<&str> = d.iter().map(|d| d.code.name()).collect();
    assert_eq!(codes, vec!["D-TYPE-MISMATCH"], "{src}");
}

/// What must stay clean beside the read refusal: `on bg` names the layer,
/// `clear(bg)` clears it, and a camera comparison is unaffected.
#[test]
fn the_layers_uses_stay_clean() {
    let src = format!(
        "{PALS}scene S {{\n  text \"HI\" at (0, 17) on bg\n  clear(bg)\n  if camera.x == 0 {{ bg.pal = inverted }}\n  wait 1\n}}\nstart S\n"
    );
    let (parse, d) = diags(&src);
    assert!(parse.is_empty(), "{parse:?}\n{src}");
    assert!(d.is_empty(), "{:?}\n{src}", d);
}
