//! Every name a help text cites resolves (07 ▸ Documentation layers, rule
//! 2): codes in the catalog, topics and recipes in their lists, and every
//! `ldh help …` a rendered page or a catalog remedy (`(ldh help D-…)`, 07 ▸
//! Documentation layers ▸ Codes) tells the reader to type. And every text file under
//! `text/` is reachable through routing, so none sits unembedded or untested.
//! A module page's own text is read from `text/std/`, one file a module.

use crate::common;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use ldh_diag::Code;
use ldh_help::{Doc, Page, help};

/// The words of `text` shaped like a diagnostic code: `D-`, `W-` or `L-`
/// then capitals, digits and hyphens.
fn code_like(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .filter(|w| {
            let b = w.as_bytes();
            b.len() > 2 && matches!(b[0], b'D' | b'W' | b'L') && b[1] == b'-'
        })
        .map(|w| w.trim_end_matches('-').to_owned())
        .collect()
}

/// Every `ldh help …` command in `text`, as its words after `help`, up to
/// the end of the line, a closing backtick or punctuation, and before the
/// first placeholder (`<topic>`, `[<word>]`), which names no page.
fn help_commands(text: &str) -> Vec<Vec<String>> {
    text.match_indices("ldh help")
        .map(|(i, m)| {
            let rest = &text[i + m.len()..];
            let end = rest
                .find(['\n', '`', ')', ',', ';', ':'])
                .unwrap_or(rest.len());
            rest[..end]
                .split_whitespace()
                .take_while(|w| !w.starts_with(['<', '[']))
                .map(str::to_owned)
                .collect()
        })
        .collect()
}

/// Every page as the reader sees it, rendered, with the name it is
/// reported under: the lists, every topic, recipe and code page.
fn rendered_pages() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for words in [&[][..], &["recipes"][..], &["codes"][..], &["std"][..]] {
        let page = help(words).unwrap_or_else(|e| panic!("ldh help {words:?}: {e:?}"));
        out.push((format!("ldh help {}", words.join(" ")), page.text()));
    }
    for doc in common::topics() {
        out.push((doc.name.to_owned(), help(&[doc.name]).unwrap().text()));
    }
    for doc in common::recipes() {
        let page = help(&["recipes", doc.name]).unwrap();
        out.push((format!("recipe {}", doc.name), page.text()));
    }
    for page in common::code_pages() {
        out.push((page.code.name().to_owned(), Page::Code(page).text()));
    }
    for m in ldh_std::Module::ALL {
        let page = help(&["std", m.name()]).unwrap();
        out.push((format!("std {}", m.name()), page.text()));
    }
    out
}

fn all_text(doc: &Doc) -> String {
    let mut text = format!("{}\n{}\n", doc.title, doc.body);
    for ex in &doc.examples {
        text.push_str(ex.source);
        text.push('\n');
    }
    text.push_str(doc.run.unwrap_or(""));
    text
}

fn docs() -> Vec<Doc> {
    let mut docs = common::topics();
    docs.extend(common::recipes());
    docs
}

#[test]
fn every_cited_code_is_in_the_catalog() {
    let mut problems = Vec::new();
    let mut cited = 0;
    for doc in docs() {
        let mut names: Vec<String> = doc.codes.iter().map(|c| c.to_string()).collect();
        names.extend(code_like(&all_text(&doc)));
        for name in names {
            cited += 1;
            if Code::from_name(&name).is_none() {
                problems.push(format!("{}: {name} is not a code", doc.name));
            }
        }
    }
    assert!(cited > 0, "the stubs cite codes");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn every_see_also_names_a_topic_or_recipe() {
    let mut problems = Vec::new();
    let topics: BTreeSet<&str> = common::topics().iter().map(|d| d.name).collect();
    let recipes: BTreeSet<&str> = common::recipes().iter().map(|d| d.name).collect();
    for doc in docs() {
        for name in &doc.see_also {
            if !topics.contains(name) && !recipes.contains(name) {
                problems.push(format!("{}: see also {name} names nothing", doc.name));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn every_help_command_a_page_or_remedy_cites_routes_to_a_page() {
    let mut problems = Vec::new();
    let mut checked = 0;
    let mut sources = rendered_pages();
    for code in Code::ALL {
        sources.push((code.name().to_owned(), code.remedy_template().to_owned()));
    }
    for (name, text) in sources {
        for words in help_commands(&text) {
            checked += 1;
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            if let Err(e) = help(&words) {
                problems.push(format!("{name}: ldh help {words:?}: {e:?}"));
            }
        }
    }
    assert!(
        checked > 0,
        "no `ldh help` command found: the check is vacuous"
    );
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

fn stems(dir: &str) -> BTreeSet<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("text").join(dir);
    fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.expect("a readable entry").path())
        .map(|p| {
            assert_eq!(p.extension().and_then(|x| x.to_str()), Some("md"), "{p:?}");
            p.file_stem().unwrap().to_string_lossy().into_owned()
        })
        .collect()
}

#[test]
fn every_text_file_is_a_routed_page() {
    let topics: BTreeSet<String> = common::topics().iter().map(|d| d.name.into()).collect();
    assert_eq!(stems("topics"), topics);
    let recipes: BTreeSet<String> = common::recipes().iter().map(|d| d.name.into()).collect();
    assert_eq!(stems("recipes"), recipes);
    let codes: BTreeSet<String> = common::code_pages()
        .iter()
        .filter(|p| !p.examples.is_empty())
        .map(|p| p.code.name().into())
        .collect();
    assert_eq!(stems("codes"), codes);
    let std: BTreeSet<String> = ldh_std::Module::ALL
        .iter()
        .map(|m| m.name().into())
        .collect();
    assert_eq!(stems("std"), std);
}
