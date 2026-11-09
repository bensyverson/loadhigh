//! The textual scan of a core crate's sources: forbidden `std` paths and
//! the lint forbids its `lib.rs` must carry.

use crate::lexer::{blank_comments_and_strings, tokens};

/// The `std` modules a core crate must not name at all.
const FORBIDDEN: [&str; 6] = ["fs", "process", "net", "thread", "env", "os"];

/// The items of `std::time` a core crate may name: neither reads a clock.
pub(crate) const PURE_TIME: [&str; 2] = ["Duration", "TryFromFloatSecsError"];

/// The items of `std::io` that reach the process's standard streams; the rest
/// of `std::io` (`Read`, `Write`, `Cursor`, ...) works over memory.
pub(crate) const IO_HANDLES: [&str; 9] = [
    "stdin",
    "stdout",
    "stderr",
    "Stdin",
    "Stdout",
    "Stderr",
    "StdinLock",
    "StdoutLock",
    "StderrLock",
];

/// The clippy lints each core crate's `lib.rs` forbids.
pub(crate) const IO_LINTS: [&str; 5] = [
    "clippy::print_stdout",
    "clippy::print_stderr",
    "clippy::dbg_macro",
    "clippy::disallowed_methods",
    "clippy::disallowed_types",
];

/// One forbidden path found in a source file: `path` is what follows `std::`,
/// cut to the part that is forbidden (`fs`, `time::Instant`, `io::stdin`), or
/// `*` for a glob import of all of `std`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Finding {
    pub(crate) line: usize,
    pub(crate) path: String,
}

/// Every forbidden `std` path in `source`, outside comments and strings.
pub(crate) fn forbidden_uses(source: &str) -> Vec<Finding> {
    let tokens = tokens(&blank_comments_and_strings(source));
    let mut paths = Vec::new();
    for i in 0..tokens.len() {
        if tokens[i].1 == "std" && tokens.get(i + 1).map(|t| t.1.as_str()) == Some("::") {
            use_tree(&tokens, i + 2, &[], &mut paths);
        }
    }
    paths
        .into_iter()
        .filter_map(|(line, path)| forbidden_part(&path).map(|path| Finding { line, path }))
        .collect()
}

/// The forbidden part of `path`, the segments after `std::`, if any.
fn forbidden_part(path: &[String]) -> Option<String> {
    let first = path.first()?.as_str();
    let second = path.get(1).map(String::as_str);
    match first {
        "*" => Some("*".to_string()),
        m if FORBIDDEN.contains(&m) => Some(m.to_string()),
        "time" => match second {
            Some(item) if PURE_TIME.contains(&item) => None,
            Some(item) if item != "self" => Some(format!("time::{item}")),
            _ => Some("time".to_string()),
        },
        "io" => match second {
            Some(item) if item == "*" || IO_HANDLES.contains(&item) => Some(format!("io::{item}")),
            _ => None,
        },
        _ => None,
    }
}

/// Reads the path or use tree starting at `tokens[at]`, below `prefix`,
/// pushing each full path with the line of its last segment; returns the
/// index just past it.
fn use_tree(
    tokens: &[(usize, String)],
    mut at: usize,
    prefix: &[String],
    out: &mut Vec<(usize, Vec<String>)>,
) -> usize {
    let text = |k: usize| tokens.get(k).map(|t| t.1.as_str());
    let is_ident =
        |k: usize| text(k).is_some_and(|t| t.chars().all(|c| c.is_alphanumeric() || c == '_'));
    match text(at) {
        Some("{") => {
            at += 1;
            while let Some(t) = text(at) {
                match t {
                    "}" => return at + 1,
                    "," => at += 1,
                    _ => {
                        let next = use_tree(tokens, at, prefix, out);
                        if next == at {
                            return at;
                        }
                        at = next;
                    }
                }
            }
            at
        }
        Some("*") => {
            let mut path = prefix.to_vec();
            path.push("*".to_string());
            out.push((tokens[at].0, path));
            at + 1
        }
        Some(segment) if is_ident(at) => {
            let mut path = prefix.to_vec();
            path.push(segment.to_string());
            let continues = text(at + 1) == Some("::")
                && (is_ident(at + 2) || matches!(text(at + 2), Some("{" | "*")));
            if continues {
                return use_tree(tokens, at + 2, &path, out);
            }
            out.push((tokens[at].0, path));
            if text(at + 1) == Some("as") {
                at + 3
            } else {
                at + 1
            }
        }
        _ => at,
    }
}

/// The [`IO_LINTS`] that no crate-level `#![forbid(...)]` in `source` names,
/// comments and strings ignored.
pub(crate) fn lint_forbids_missing(source: &str) -> Vec<&'static str> {
    let tokens = tokens(&blank_comments_and_strings(source));
    let text: Vec<&str> = tokens.iter().map(|t| t.1.as_str()).collect();
    let mut forbidden = Vec::new();
    for i in 0..text.len() {
        if text[i..].starts_with(&["#", "!", "[", "forbid", "("]) {
            for item in text[i + 5..].split(|t| *t == ",") {
                let end = item.iter().position(|t| *t == ")").unwrap_or(item.len());
                forbidden.push(item[..end].concat());
                if end < item.len() {
                    break;
                }
            }
        }
    }
    IO_LINTS
        .into_iter()
        .filter(|lint| !forbidden.iter().any(|f| f == lint))
        .collect()
}

/// The findings in `source` as `line:path` strings.
fn found(source: &str) -> Vec<String> {
    forbidden_uses(source)
        .into_iter()
        .map(|f| format!("{}:{}", f.line, f.path))
        .collect()
}

#[test]
fn finds_each_forbidden_module_by_plain_path() {
    let source = "use std::fs;\nuse std::process::Command;\nuse std::net::TcpStream;\nuse std::thread;\nuse std::time::Instant;\n";
    assert_eq!(
        found(source),
        ["1:fs", "2:process", "3:net", "4:thread", "5:time::Instant"]
    );
}

#[test]
fn finds_absolute_and_spaced_paths_in_expressions() {
    let source =
        "fn f() {\n    let _ = ::std::fs::read(\"x\");\n    std :: thread :: sleep(d);\n}\n";
    assert_eq!(found(source), ["2:fs", "3:thread"]);
}

#[test]
fn finds_modules_inside_nested_use_groups() {
    let source = "use std::{\n    collections::{HashMap, BTreeMap},\n    fs,\n    io::{self, Read},\n    time::Duration,\n};\n";
    assert_eq!(found(source), ["3:fs"]);
}

#[test]
fn finds_a_glob_import_of_std() {
    assert_eq!(found("use std::*;\n"), ["1:*"]);
}

#[test]
fn ignores_comments_strings_and_lookalike_names() {
    let source = concat!(
        "// std::fs is mentioned here\n",
        "/* std::process\n   /* nested std::net */ */\n",
        "const A: &str = \"std::thread\";\n",
        "const B: &str = r#\"std::time \"quoted\"\"#;\n",
        "const C: char = '\"';\n",
        "use std::fsx; use mystd::fs; use std::collections::HashMap;\n",
        "fn f<'a>(x: &'a str) { std::fs::write(x, b\"\"); }\n",
    );
    assert_eq!(found(source), ["8:fs"]);
}

#[test]
fn finds_the_environment_stdio_and_os_modules() {
    let source = concat!(
        "fn f() {\n",
        "    let _ = std::env::var(\"HOME\");\n",
        "    let _ = std::io::stdin();\n",
        "    #[cfg(unix)]\n",
        "    std::os::unix::fs::symlink(\"a\", \"b\");\n",
        "}\n",
        "use std::io::{self, Read, Stdout, stderr};\n",
        "use std::{env, io::Write};\n",
    );
    assert_eq!(
        found(source),
        [
            "2:env",
            "3:io::stdin",
            "5:os",
            "7:io::Stdout",
            "7:io::stderr",
            "8:env"
        ]
    );
}

#[test]
fn allows_duration_but_no_clock_from_std_time() {
    let source = concat!(
        "use std::time::Duration;\n",
        "use std::time::{Duration as D, Instant};\n",
        "fn f() -> std::time::Duration { std::time::SystemTime::now(); todo!() }\n",
        "use std::time;\n",
    );
    assert_eq!(
        found(source),
        ["2:time::Instant", "3:time::SystemTime", "4:time"]
    );
}

#[test]
fn a_lib_without_the_lint_forbids_is_missing_all_of_them() {
    assert_eq!(lint_forbids_missing("//! Docs.\n"), IO_LINTS);
}

#[test]
fn lint_forbids_in_comments_strings_or_allow_do_not_count() {
    let source = concat!(
        "// #![forbid(clippy::print_stdout)]\n",
        "#![allow(clippy::print_stderr)]\n",
        "#![forbid(clippy::dbg_macro, clippy::disallowed_methods)]\n",
        "const S: &str = \"#![forbid(clippy::disallowed_types)]\";\n",
    );
    assert_eq!(
        lint_forbids_missing(source),
        [
            "clippy::print_stdout",
            "clippy::print_stderr",
            "clippy::disallowed_types"
        ]
    );
}
