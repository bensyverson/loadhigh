use ldh::check::*;
use ldh::rev::rev;
use ldh_check::{CheckOptions, check_sources};
use ldh_check::{SourceFile, SourcesReport};
use ldh_diag::text::Color;
use ldh_help::ExitCode;

// A wider value stored narrower: `hp - dmg` on two `u8`s is a `u8` under
// the hard line (rulings ▸ Fifty-second round 1), so it no longer narrows.
const TYPE_ERROR: &str = "var hp: u8 = 30\nproc heal(total: u16) {\n  hp = total\n}\n";

fn checked(text: &str) -> (SourcesReport, Vec<FileRev>) {
    let sources = [SourceFile {
        name: "g.ldh".into(),
        text: text.into(),
    }];
    let report = check_sources(&sources, &CheckOptions::default()).unwrap();
    (report, revs(&sources))
}

#[test]
fn text_is_the_diagnostics_then_a_rev_row_per_file() {
    let (r, files) = checked(TYPE_ERROR);
    let out = text(&r, &files, Color::Never);
    assert!(out.starts_with("g.ldh:3:3 "), "{out}");
    assert!(out.ends_with(&format!("rev g.ldh {}\n", rev(TYPE_ERROR.as_bytes()))));
    assert_eq!(exit_code(&r), ExitCode::No);
}

#[test]
fn json_is_the_envelope_with_target_files_and_severity_groups() {
    let (r, files) = checked(TYPE_ERROR);
    let out = json(&r, &files);
    assert!(out.ends_with('\n') && out.lines().count() == 1, "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["ok"], true);
    assert_eq!(v["result"]["target"], "dmg");
    assert_eq!(v["result"]["files"][0]["file"], "g.ldh");
    assert_eq!(v["result"]["errors"][0]["code"], "D-NARROWING");
    assert!(v["result"]["warnings"].as_array().unwrap().is_empty());
}
