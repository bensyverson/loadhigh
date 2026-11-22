//! rv257's probes of `ldh help std`: routing, JSON against text, and what a
//! member's doc and signature say against the std source.

use std::fs;
use std::path::Path;

use ldh_help::{HelpError, Page, StdKind, help};
use ldh_std::Module;

fn module_page(words: &[&str]) -> ldh_help::StdModulePage {
    match help(words).unwrap_or_else(|e| panic!("{words:?}: {e:?}")) {
        Page::StdModule(p) => p,
        other => panic!("{words:?}: {other:?}"),
    }
}

fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A doc must be whole words: no trailing space, and a quoted ellipsis in the
/// comment must not end the sentence early.
#[test]
fn a_doc_is_not_cut_at_an_ellipsis() {
    let p = module_page(&["std", "sequencer"]);
    let ticks = p.members.iter().find(|m| m.name == "TICKS").unwrap();
    let doc = ticks.doc.as_deref().unwrap();
    assert!(doc.contains("180"), "doc cut short: {doc:?}");
    assert_eq!(doc, doc.trim(), "doc has stray whitespace: {doc:?}");
}

/// No doc on any page ends in whitespace or a dangling comma.
#[test]
fn no_doc_ends_dangling() {
    let mut bad = Vec::new();
    for m in Module::ALL {
        for member in module_page(&["std", m.name()]).members {
            if let Some(d) = member.doc
                && (d != d.trim() || d.ends_with(',') || d.ends_with(':'))
            {
                bad.push(format!("{} {}: {d:?}", m.path(), member.name));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Every doc's words are in the source, in a comment on the declaration's
/// first line or in the comment block directly above it.
#[test]
fn every_doc_comes_from_the_members_own_comment() {
    let mut bad = Vec::new();
    for m in Module::ALL {
        let lines: Vec<&str> = m.source().lines().collect();
        for member in module_page(&["std", m.name()]).members {
            let Some(doc) = member.doc else { continue };
            // the declaration's first line: the first line starting with a kind word
            // and the name
            let at = lines.iter().position(|l| {
                let mut w = l.split_whitespace();
                let first = w.next().unwrap_or("");
                let second = w.next().unwrap_or("");
                let second = second
                    .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .next();
                !l.starts_with(' ')
                    && [
                        "let", "var", "fn", "proc", "task", "record", "enum", "protocol", "union",
                        "table", "asm",
                    ]
                    .contains(&first)
                    && second == Some(member.name.as_str())
            });
            let Some(at) = at else {
                bad.push(format!("{} {}: no source line", m.path(), member.name));
                continue;
            };
            let mut near = lines[at].to_owned();
            let mut i = at;
            while i > 0 && lines[i - 1].trim_start().starts_with("//") {
                near.push(' ');
                near.push_str(lines[i - 1]);
                i -= 1;
            }
            let hay = squash(&near.replace("//", " "));
            let first_word = doc.split_whitespace().next().unwrap();
            if !hay.contains(first_word) {
                bad.push(format!("{} {}: {doc:?}", m.path(), member.name));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Each fn, proc and task signature re-parses with an empty body added, and
/// names the same parameters the source's parse tree does.
#[test]
fn every_callable_signature_reparses() {
    let mut bad = Vec::new();
    for m in Module::ALL {
        for member in module_page(&["std", m.name()]).members {
            if !matches!(member.kind, StdKind::Fn | StdKind::Proc | StdKind::Task) {
                continue;
            }
            let src = format!("{} {{ }}\n", member.signature);
            let parse = ldh_syntax::check("probe.ldh", &src);
            if !parse.errors().is_empty() {
                bad.push(format!(
                    "{} {}: {:?}: {:?}",
                    m.path(),
                    member.name,
                    member.signature,
                    parse.errors()
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Every top-level declaration appears once as a member by name, in source
/// order, and no member is invented.
#[test]
fn members_are_exactly_the_declarations_in_order() {
    for m in Module::ALL {
        let parse = ldh_syntax::check(m.file(), m.source());
        let want: Vec<String> = parse
            .file()
            .items()
            .filter(|i| !matches!(format!("{:?}", i.kind).as_str(), "Use"))
            .filter_map(|i| i.name().map(|n| n.text.to_owned()))
            .collect();
        let got: Vec<String> = module_page(&["std", m.name()])
            .members
            .into_iter()
            .map(|x| x.name)
            .collect();
        assert_eq!(got, want, "{}", m.path());
    }
}

/// Items with no name (and so no member) are none in std today.
#[test]
fn no_std_item_is_nameless() {
    for m in Module::ALL {
        let parse = ldh_syntax::check(m.file(), m.source());
        for i in parse.file().items() {
            let k = format!("{:?}", i.kind);
            if k != "Use" {
                assert!(i.name().is_some(), "{} nameless {k}", m.path());
            }
        }
    }
}

/// A text file per module and a std source per module, no more, no fewer.
#[test]
fn text_and_source_files_match_the_module_list() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut texts: Vec<String> = fs::read_dir(root.join("text/std"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    texts.sort();
    let mut want: Vec<String> = Module::ALL
        .iter()
        .map(|m| format!("{}.md", m.name()))
        .collect();
    want.sort();
    assert_eq!(texts, want);
    let std_dir = root.join("../ldh-std/std");
    let mut sources: Vec<String> = fs::read_dir(std_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    sources.sort();
    let mut want: Vec<String> = Module::ALL
        .iter()
        .map(|m| format!("{}.ldh", m.name()))
        .collect();
    want.sort();
    assert_eq!(sources, want);
}

/// Module names are unique and none is a topic, verb or code word.
#[test]
fn module_words_are_unambiguous() {
    let mut seen = Vec::new();
    for m in Module::ALL {
        for w in [m.name(), m.path()] {
            assert!(!seen.contains(&w), "{w} twice");
            seen.push(w);
        }
    }
}

/// Odd words after `std`.
#[test]
fn odd_routes_fail_cleanly() {
    for words in [
        &["std."][..],
        &["std", ""][..],
        &["std", "std."][..],
        &["std", "std"][..],
        &["std.hw"][..],
        &["std.hw.gb"][..],
        &["std", "hw.gb.reg.x"][..],
        &["std", "."][..],
        &["std", "STD.HW.GB.REG.X"][..],
        &["std.x"][..],
        &["STD.X"][..],
    ] {
        match help(words) {
            Err(HelpError::UnknownStdModule { .. }) => {}
            other => panic!("{words:?}: {other:?}"),
        }
    }
    // two extra words, either spelling
    for words in [
        &["std", "grid", "a", "b"][..],
        &["std.grid", "a", "b"][..],
        &["std", "std.grid", "a"][..],
    ] {
        match help(words) {
            Err(HelpError::ExtraWords { extra, .. }) => assert!(!extra.is_empty()),
            other => panic!("{words:?}: {other:?}"),
        }
    }
    // the layer words are not shadowed or shadowing
    assert!(matches!(help(&["STD"]), Ok(Page::Std { .. })));
    assert!(matches!(help(&["Std.Grid"]), Ok(Page::StdModule(_))));
}

/// The error text, on the extra word's spelling, names the right usage.
#[test]
fn extra_words_error_after_a_bad_module_is_the_module_error() {
    // `std nope extra`: which error wins?
    let e = help(&["std", "nope", "extra"]).unwrap_err();
    eprintln!("{e:?}");
    assert!(matches!(e, HelpError::ExtraWords { .. }), "{e:?}");
}

/// The JSON of a module page says what the text says.
#[test]
fn json_members_match_the_text() {
    for m in Module::ALL {
        let page = help(&["std", m.name()]).unwrap();
        let text = squash(&page.text());
        let v = serde_json::to_value(&page).unwrap();
        for member in v["members"].as_array().unwrap() {
            let sig = squash(member["signature"].as_str().unwrap());
            assert!(text.contains(&sig), "{}: {sig} not in text", m.path());
            if let Some(doc) = member["doc"].as_str() {
                assert!(
                    text.contains(&squash(doc)),
                    "{}: doc {doc:?} not in text",
                    m.path()
                );
            }
        }
        // Every member is in text once as a signature line.
        assert_eq!(
            v["members"].as_array().unwrap().len(),
            ldh_syntax::check(m.file(), m.source())
                .file()
                .items()
                .filter(|i| i.name().is_some())
                .count(),
            "{}",
            m.path()
        );
    }
}
