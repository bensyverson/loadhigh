//! D-ORDER from the checker (02 ▸ owner bodies; 08 ▸ ldh fmt: "the
//! checker requires fields first"): a field of an actor or a scene after a
//! handler or a statement of its script, reported beside the program's
//! other errors (leaf gqE9yV).

fn diags(src: &str) -> Vec<ldh_diag::Diagnostic> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    ldh_check::check(&parses).diagnostics
}

fn codes(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect()
}

fn order(src: &str) -> Vec<ldh_diag::Diagnostic> {
    diags(src)
        .into_iter()
        .filter(|d| d.code.name() == "D-ORDER")
        .collect()
}

/// 08's example: the handler at line 12, the field at line 14.
const EXAMPLE: &str = "actor A 8x8 {
  speed: u8 = 1
  // 3
  // 4
  // 5
  // 6
  // 7
  // 8
  // 9
  // 10
  // 11
  on press a { hp = 1 }
  // 13
  hp: u8 = 0
  loop { yield }
}
";

#[test]
fn a_field_after_a_handler_is_08s_example() {
    let d = order(EXAMPLE);
    assert_eq!(d.len(), 1, "{:?}", codes(EXAMPLE));
    assert_eq!(
        d[0].message,
        "handler on press a at :12 comes before field hp at :14"
    );
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("move field hp above handler on press a: fields, then handlers, then the script")
    );
    assert_eq!((d[0].primary.line, d[0].primary.col), (14, 3));
    assert_eq!(d[0].item.as_deref(), Some("actor A"));
    assert_eq!(codes(EXAMPLE), ["D-ORDER"]);
    let parses = [ldh_syntax::check("t.ldh", EXAMPLE)];
    let checked = ldh_check::check(&parses);
    assert!(checked.runnable().is_none(), "the program is refused");
}

#[test]
fn the_remedys_order_is_clean() {
    let src = "actor A 8x8 {\n  speed: u8 = 1\n  hp: u8 = 0\n  on press a { hp = 1 }\n  loop { yield }\n}\n";
    assert!(codes(src).is_empty(), "{:?}", codes(src));
}

#[test]
fn a_field_after_the_script_names_the_script() {
    let src = "scene S {\n  n: u8 = 0\n  wait 4\n  k: u8 = 2\n  loop { yield }\n}\nstart S\n";
    let d = order(src);
    assert_eq!(d.len(), 1, "{:?}", codes(src));
    assert_eq!(d[0].message, "the script at :3 comes before field k at :4");
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("move field k above the script: fields, then handlers, then the script")
    );
    assert_eq!(d[0].item.as_deref(), Some("scene S"));
}

#[test]
fn each_late_field_is_reported_naming_the_first_member_before_it() {
    let src = "scene S {\n  on press a { wait 1 }\n  every frame { wait 1 }\n  a: u8 = 0\n  b: u8 = 0\n  loop { yield }\n}\nstart S\n";
    let got: Vec<String> = order(src).into_iter().map(|d| d.message).collect();
    assert_eq!(
        got,
        [
            "handler on press a at :2 comes before field a at :4",
            "handler on press a at :2 comes before field b at :5",
        ]
    );
}

/// A judge's error (D-TYPE-MISMATCH) and a CST pass's (D-COUNT-RANGE)
/// beside it: each is kept (owners.rs ▸ merge).
#[test]
fn it_is_reported_beside_other_errors() {
    let src = "scene S {\n  messages rows 2 at row 16\n  on press a { wait 1 }\n  n: u8 = 0\n  let x: u8 = true\n  await say \"x\" speed 0\n  loop { yield }\n}\nstart S\n";
    let got = codes(src);
    assert!(got.contains(&"D-ORDER".to_owned()), "{got:?}");
    assert!(got.contains(&"D-TYPE-MISMATCH".to_owned()), "{got:?}");
    assert!(got.contains(&"D-COUNT-RANGE".to_owned()), "{got:?}");
}

/// Through `ldh_check::check_sources`, as `ldh check` runs it: D-ORDER is
/// no syntax error, so the checker still runs and reports the rest.
#[test]
fn check_sources_reports_it_with_the_checkers_errors() {
    let sources = [ldh_check::SourceFile {
        name: "t.ldh".into(),
        text:
            "scene S {\n  wait 1\n  n: u8 = 0\n  let x: u8 = true\n  loop { yield }\n}\nstart S\n"
                .into(),
    }];
    let r = ldh_check::check_sources(&sources, &ldh_check::CheckOptions::default()).unwrap();
    let got: Vec<&str> = r.diagnostics.iter().map(|d| d.code.name()).collect();
    assert!(got.contains(&"D-ORDER"), "{got:?}");
    assert!(got.contains(&"D-TYPE-MISMATCH"), "{got:?}");
}
