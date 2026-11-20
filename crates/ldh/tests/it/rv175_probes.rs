//! Review rv175's probes of commit c07f8f12 (every sprite sheet drawn in
//! its art's shades, question 886 (a)): sheets converted through gbcli
//! and ldh-assets. Each probe asserts what the language requires, so a
//! red probe is a finding.

use std::fs;
use std::path::{Path, PathBuf};

use crate::rv102_probes::gbcli;

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv175")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// An 8 x 16 sheet whose every row is `row`, `.` clear and each other
/// character one of `colors` (char, hex).
fn pixels(row: &str, colors: &[(char, &str)]) -> String {
    let rows: String = (0..16).map(|_| format!("{row}\n")).collect();
    let legend: String = colors
        .iter()
        .map(|(c, hex)| format!("color {c} {hex}\n"))
        .collect();
    format!("format gbcli-pixels 1\nsize 8 16\ncolor . clear\n{legend}rows 0 0\n{rows}")
}

/// `src`'s art converted, the files written first; None without gbcli.
fn convert(
    name: &str,
    src: &str,
    files: &[(&str, String)],
) -> Option<Result<ldh_interp::Art, String>> {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return None;
    };
    let dir = scratch(name);
    for (f, body) in files {
        fs::write(dir.join(f), body).unwrap();
    }
    let parses = vec![ldh_syntax::check("g.ldh", src)];
    let checked = ldh_check::check(&parses);
    assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
    let program = checked.runnable().expect("accepted");
    let plan = ldh_assets::plan(program, &dir);
    Some(ldh_assets::convert(&gbcli, &plan, &dir.join("work")).map_err(|e| format!("{e:?}")))
}

/// A sprite drawn in mid gray (#808080) and black on clear, the game's
/// only art: it paints no white, yet gbcli's stretched shade rule (no
/// known palette holds #808080) makes the project's lightest color shade
/// 0, and ldh-assets refuses the sheet as painting opaque white.
#[test]
#[ignore = "rv175 red probe"]
fn rv175_a_sheet_with_no_white_pixel_is_not_refused_as_opaque_white() {
    let src = "game G { target: dmg, edition: 1 }
sprite hero 8x16 from \"hero.pixels\" (rest)
scene S {
  wait 1
}
start S
";
    let body = pixels("..1122..", &[('1', "#808080"), ('2', "#000000")]);
    let Some(got) = convert("no-white", src, &[("hero.pixels", body)]) else {
        return;
    };
    assert!(
        got.is_ok(),
        "refused a sheet painting no white: {}",
        got.err().unwrap()
    );
}

/// The same sheet beside a tileset holding white: white is the lightest
/// color, so mid gray is not shade 0 and the sheet converts (the control
/// for the probe above).
#[test]
fn rv175_the_same_sheet_beside_white_art_converts() {
    let src = "game G { target: dmg, edition: 1 }
sprite hero 8x16 from \"hero.pixels\" (rest)
tiles ts from \"ts.pixels\" (a, b)
scene S {
  wait 1
}
start S
";
    let body = pixels("..1122..", &[('1', "#808080"), ('2', "#000000")]);
    let rows: String = (0..8).map(|_| "0000000011111111\n").collect();
    let ts = format!(
        "format gbcli-pixels 1\nsize 16 8\ncolor 0 #ffffff\ncolor 1 #000000\nrows 0 0\n{rows}"
    );
    let Some(got) = convert(
        "beside-white",
        src,
        &[("hero.pixels", body), ("ts.pixels", ts)],
    ) else {
        return;
    };
    assert!(got.is_ok(), "{}", got.err().unwrap());
}
