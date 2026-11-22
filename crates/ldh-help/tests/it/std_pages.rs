//! `ldh help std [<module>]` (07 ▸ Documentation layers, rule 3): generated
//! from the embedded std sources, so these tests read the sources through
//! `ldh-syntax` themselves and compare. The goldens under `tests/golden/std*`
//! are regenerated, after std changes, by `scripts/help_std_goldens.sh`.

use std::fs;
use std::path::Path;

use ldh_help::{HelpError, Page, Role, USAGE_EXIT, help};
use ldh_std::Module;

fn golden(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn page(words: &[&str]) -> Page {
    help(words).unwrap_or_else(|e| panic!("ldh help {words:?}: {e:?}"))
}

fn error(words: &[&str]) -> HelpError {
    let e = help(words).expect_err("a usage error");
    assert_eq!(e.exit_code(), USAGE_EXIT, "{e:?}");
    e
}

/// The top-level names `module`'s source declares, read independently.
fn declared(module: Module) -> Vec<String> {
    let parse = ldh_syntax::check(module.file(), module.source());
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    parse
        .file()
        .items()
        .filter_map(|i| i.name().map(|n| n.text.to_owned()))
        .collect()
}

#[test]
fn std_lists_every_embedded_module_with_a_summary() {
    let text = page(&["std"]).text();
    assert_eq!(text, golden("std.txt"));
    for m in Module::ALL {
        assert!(text.contains(m.path()), "{} missing:\n{text}", m.path());
    }
}

#[test]
fn every_module_has_a_page_matching_its_golden() {
    for m in Module::ALL {
        assert_eq!(
            page(&["std", m.name()]).text(),
            golden(&format!("std-{}.txt", m.name())),
            "{}",
            m.path()
        );
    }
}

#[test]
fn a_page_names_every_member_the_source_declares() {
    for m in Module::ALL {
        let text = page(&["std", m.name()]).text();
        let names = declared(m);
        assert!(!names.is_empty(), "{}", m.path());
        for name in names {
            assert!(
                text.contains(&name),
                "{}: member {name} missing:\n{text}",
                m.path()
            );
        }
    }
}

#[test]
fn the_json_page_carries_typed_members() {
    let v = serde_json::to_value(page(&["std", "sound"])).unwrap();
    assert_eq!(v["kind"], "std-module");
    assert_eq!(v["path"], "std.sound");
    let members = v["members"].as_array().unwrap();
    let pitch = members.iter().find(|m| m["name"] == "pitch").unwrap();
    assert_eq!(pitch["kind"], "fn");
    assert_eq!(
        pitch["signature"],
        "fn pitch(note: u8, fine: u8 = 0) -> u16"
    );
    let stop = members.iter().find(|m| m["name"] == "stop").unwrap();
    assert_eq!(stop["kind"], "proc");
    let v = serde_json::to_value(page(&["std"])).unwrap();
    assert_eq!(v["kind"], "std");
    assert_eq!(v["modules"].as_array().unwrap().len(), Module::ALL.len());
}

#[test]
fn a_trailing_comment_is_the_members_doc_and_none_is_none() {
    let Page::StdModule(p) = page(&["std", "sound"]) else {
        panic!("std sound");
    };
    let find = |name: &str| p.members.iter().find(|m| m.name == name).unwrap();
    assert_eq!(
        find("Duty").doc.as_deref(),
        Some("12.5%, 25%, 50%, 75% of the cycle high")
    );
    assert_eq!(find("pitch").doc, None);
}

#[test]
fn a_module_is_found_by_name_path_or_dotted_word_in_any_case() {
    let want = page(&["std", "platformer"]);
    for words in [
        &["std", "std.platformer"][..],
        &["std", "Platformer"][..],
        &["STD", "PLATFORMER"][..],
        &["std.platformer"][..],
        &["std.Platformer"][..],
    ] {
        assert_eq!(page(words), want, "{words:?}");
    }
    let reg = page(&["std", "reg"]);
    for words in [
        &["std", "std.hw.gb.reg"][..],
        &["std", "hw.gb.reg"][..],
        &["std.hw.gb.reg"][..],
    ] {
        assert_eq!(page(words), reg, "{words:?}");
    }
}

#[test]
fn an_unknown_module_names_the_nearest_and_lists_the_modules() {
    let e = error(&["std", "platfromer"]);
    let HelpError::UnknownStdModule { near, modules, .. } = &e else {
        panic!("{e:?}");
    };
    assert_eq!(near, &["platformer"]);
    assert_eq!(modules.len(), Module::ALL.len());
    assert_eq!(e.text(), golden("error-unknown-std-module.txt"));
    assert_eq!(
        serde_json::to_value(&e).unwrap()["kind"],
        "unknown-std-module"
    );
    assert!(matches!(
        error(&["std", "platformer", "more"]),
        HelpError::ExtraWords { .. }
    ));
    assert!(matches!(
        error(&["std.nope"]),
        HelpError::UnknownStdModule { .. }
    ));
}

#[test]
fn a_misspelled_std_is_one_near_name_of_the_topic_error() {
    let HelpError::UnknownTopic { near, .. } = error(&["stdd"]) else {
        panic!("stdd");
    };
    assert_eq!(near, ["std"]);
}

#[test]
fn every_module_page_has_a_summary_and_one_clean_example_that_uses_it() {
    for m in Module::ALL {
        let Page::StdModule(p) = page(&["std", m.name()]) else {
            panic!("std {}", m.name());
        };
        assert!(!p.summary.is_empty(), "{}", m.path());
        assert_eq!(p.example.role, Role::Clean, "{}", m.path());
        assert!(
            p.example.source.contains(&format!("use {}", m.path())),
            "{} example never uses it",
            m.path()
        );
    }
}
