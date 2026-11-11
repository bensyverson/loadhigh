//! Leaf `W60lgB`, beside rv12_probes.rs: the wording for one band named
//! twice (04 §7 ▸ A scene shows a band by naming it), whatever its lines,
//! and what a body that reads `bg.pal` reads (04 §7 ▸ The background's
//! palette).

fn diags(src: &str) -> Vec<(String, u32, String)> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| (d.code.name().to_owned(), d.primary.line, d.message.clone()))
        .collect()
}

#[test]
fn one_band_named_twice_gets_its_own_wording_with_or_without_lines() {
    for band in [
        "raster a scroll.x {\n}\n",
        "raster a scroll.x {\n  lines 0..8: 1\n}\n",
    ] {
        let src = format!("{band}scene S {{\n  raster a\n  raster a\n  wait 1\n}}\nstart S\n");
        let got = diags(&src);
        let line = if band.contains("lines") { 6 } else { 5 };
        assert_eq!(
            got,
            vec![(
                "D-RASTER-TARGET-TWICE".to_owned(),
                line,
                format!("scene S names band a twice, at :{} and :{line}", line - 1),
            )],
            "{src}"
        );
    }
}

#[test]
fn a_fn_reading_bg_pal_reads_the_background() {
    let src = "palette plain (white, lightgray, darkgray, black)\nfn r() -> bool {\n  return bg.pal == plain\n}\n";
    let parses = [ldh_syntax::check("t.ldh", src)];
    let checked = ldh_check::check(&parses);
    let r = checked.program.effects.callable("r").unwrap();
    assert!(r.complete, "{r:?}");
    assert_eq!(
        r.reads.iter().map(ToString::to_string).collect::<Vec<_>>(),
        vec!["background".to_owned()],
        "{r:?}"
    );
}
