//! Rulings ▸ Eighty-first round 5, through the whole checker: an `event`
//! declaration or an `emit` naming `press`, `release` or `hit` is
//! D-RESERVED-NAME, reported by the parser, so both checkers see it alike
//! and nothing else is said of the event; the three stay ordinary names.

use ldh_check::{CheckOptions, SourceFile, check_sources};

const HEAD: &str = "game G { target: dmg, edition: 1 }\nsprite dot 8x8 (d)\n";

/// Each diagnostic `ldh check` gives on `files`, as `file:line:col CODE`.
fn check(files: &[(&str, &str)]) -> Vec<String> {
    let sources: Vec<SourceFile> = files
        .iter()
        .map(|(name, text)| SourceFile {
            name: (*name).to_owned(),
            text: (*text).to_owned(),
        })
        .collect();
    let r = check_sources(&sources, &CheckOptions::default()).expect("a target");
    r.diagnostics
        .iter()
        .map(|d| {
            format!(
                "{}:{}:{} {}",
                d.primary.file,
                d.primary.line,
                d.primary.col,
                d.code.name()
            )
        })
        .collect()
}

#[test]
fn a_declaration_and_an_emit_in_another_file_are_each_refused_in_their_own() {
    let main = format!("{HEAD}scene S {{\n  emit hit(3)\n  loop {{ yield }}\n}}\nstart S\n");
    let r = check(&[("main.ldh", &main), ("events.ldh", "event hit(d: u8)\n")]);
    assert_eq!(
        r,
        [
            "main.ldh:4:8 D-RESERVED-NAME",
            "events.ldh:1:7 D-RESERVED-NAME"
        ]
    );
}

/// An undeclared `emit hit(3)` is not also told to declare `event hit(…)`,
/// a declaration that would itself be refused.
#[test]
fn an_undeclared_emit_of_a_system_event_is_refused_only_by_name() {
    let main = format!(
        "{HEAD}actor A 8x8 sprite dot {{\n  on press a {{ emit release(1) }}\n}}\nscene S {{\n  loop {{ yield }}\n}}\nstart S\n"
    );
    assert_eq!(
        check(&[("main.ldh", &main)]),
        ["main.ldh:4:21 D-RESERVED-NAME"]
    );
}

#[test]
fn the_three_names_stay_ordinary_vars_fields_and_parameters() {
    let main = format!(
        "{HEAD}var hit: u8 = 0\nrecord R {{ release: u8 }}\n\
         actor A 8x8 sprite dot {{\n  press: u8 = 0\n  on press a {{ press += 1; emit Hit }}\n}}\n\
         proc p(release: u8) {{\n  hit = release\n}}\n\
         event Hit\n\
         scene S {{\n  on Hit {{ p(1) }}\n  spawn A(pos: (8, 8))\n  loop {{ yield }}\n}}\nstart S\n"
    );
    assert_eq!(check(&[("main.ldh", &main)]), Vec::<String>::new());
}
