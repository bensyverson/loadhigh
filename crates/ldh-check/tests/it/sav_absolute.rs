//! A test's `sav` path may not be absolute; `..` is allowed (rulings ▸
//! Hundred-twenty-eighth round 4, amending 07 Revision 1536): a test that
//! passes on one machine only is no checked-in test. D-SAV-ABSOLUTE, at the
//! string.

fn diags(src: &str) -> Vec<(String, u32, u32, String, Option<String>)> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    ldh_check::check(&[parse])
        .diagnostics
        .into_iter()
        .filter(|d| d.code.name() != "D-SAVE-NEEDS-SRAM")
        .map(|d| {
            let (l, c) = (d.primary.line, d.primary.col);
            (d.code.name().to_owned(), l, c, d.message, d.remedy)
        })
        .collect()
}

fn test_with(sav: &str) -> String {
    format!("test T \"t\" {{\n  sav {sav}\n  tick 1\n}}\n")
}

fn absolute(got: &[(String, u32, u32, String, Option<String>)]) -> usize {
    got.iter().filter(|d| d.0 == "D-SAV-ABSOLUTE").count()
}

#[test]
fn a_rooted_path_is_refused_at_the_string() {
    let got = diags(&test_with("\"/tmp/slot0.sav\""));
    let found: Vec<_> = got.iter().filter(|d| d.0 == "D-SAV-ABSOLUTE").collect();
    assert_eq!(found.len(), 1, "{got:#?}");
    let (_, line, col, message, remedy) = found[0];
    assert_eq!((*line, *col), (2, 7));
    assert_eq!(
        message,
        "sav \"/tmp/slot0.sav\" is an absolute path, which only one machine has"
    );
    assert_eq!(
        remedy.as_deref(),
        Some(
            "write the path from this file's folder, such as sav \"saves/slot0.sav\"; .. reaches a folder games share"
        )
    );
}

#[test]
fn a_backslash_root_and_a_drive_are_refused_too() {
    // A backslash is written `\\` in a string, so these decode to `\server\share`
    // and `C:\saves`.
    for p in [
        r#""\\\\server\\share\\a.sav""#,
        r#""\\a.sav""#,
        r#""C:\\saves\\a.sav""#,
        r#""c:/saves/a.sav""#,
    ] {
        let got = diags(&test_with(p));
        assert_eq!(absolute(&got), 1, "{p}: {got:#?}");
    }
}

#[test]
fn relative_paths_and_dotdot_stay_accepted() {
    for p in [
        "\"slot0.sav\"",
        "\"saves/slot0.sav\"",
        "\"../fixtures/slot0.sav\"",
        "\"./slot0.sav\"",
        "\"a:b.sav\"",
    ] {
        let got = diags(&test_with(p));
        assert_eq!(absolute(&got), 0, "{p}: {got:#?}");
    }
}

#[test]
fn each_absolute_sav_in_a_test_is_refused() {
    let src = "test T \"t\" {\n  sav \"/a.sav\"\n  tick 1\n  sav \"/b.sav\"\n}\n";
    assert_eq!(absolute(&diags(src)), 2);
}

#[test]
fn the_other_test_statements_are_untouched() {
    let src = "test T \"t\" {\n  screen \"/x.png\"\n  tick 1\n}\n";
    assert_eq!(absolute(&diags(src)), 0);
}
