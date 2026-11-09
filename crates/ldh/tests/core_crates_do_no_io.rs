//! The core crates do no I/O, spawn no processes, and assume no threads and no
//! wall clock, so they compile to `wasm32` unchanged (design part 07 ▸
//! Portability). This test enforces that by reading their sources: every crate
//! under `crates/` is core unless it is named in [`HOST_CRATES`], so a new
//! crate is held to the rule until someone decides otherwise.
//!
//! It scans each core crate's `src/` for paths into the forbidden `std`
//! modules, ignoring comments and string literals, and checks that no core
//! crate depends on a host crate. Being a text scan, it misses: a `std` alias
//! (`use std as s;` then `s::fs`), paths built inside a macro from separate
//! tokens, I/O reached through a third-party dependency, and the `std` modules
//! it does not name (`std::env`, `std::io`'s stdin and stdout). A core crate's
//! `tests/` and `build.rs` run only on the host and are not scanned.

use std::fs;
use std::path::{Path, PathBuf};

/// The crates allowed to touch files, gbcli and the clock.
const HOST_CRATES: [&str; 3] = ["ldh", "ldh-assets", "ldh-oracle"];

/// The `std` modules a core crate must not name.
const FORBIDDEN: [&str; 5] = ["fs", "process", "net", "thread", "time"];

/// One forbidden path found in a source file; `module` is `*` for a glob
/// import of all of `std`.
#[derive(Debug, PartialEq, Eq)]
struct Finding {
    line: usize,
    module: String,
}

/// Every forbidden `std` path in `source`, outside comments and strings.
fn forbidden_uses(source: &str) -> Vec<Finding> {
    let tokens = tokens(&blank_comments_and_strings(source));
    let mut findings = Vec::new();
    let mut flag = |line: usize, text: &str| {
        if text == "*" || FORBIDDEN.contains(&text) {
            findings.push(Finding {
                line,
                module: text.to_string(),
            });
        }
    };
    for i in 0..tokens.len() {
        if tokens[i].1 != "std" || tokens.get(i + 1).map(|t| t.1.as_str()) != Some("::") {
            continue;
        }
        let Some((line, next)) = tokens.get(i + 2) else {
            continue;
        };
        if next != "{" {
            flag(*line, next);
            continue;
        }
        // Inside a use group, the first segment of each item names a module.
        let mut depth = 0;
        let mut item_start = false;
        for (line, text) in &tokens[i + 2..] {
            match text.as_str() {
                "{" => {
                    depth += 1;
                    item_start = depth == 1;
                }
                "}" => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                "," => item_start = depth == 1,
                _ => {
                    if item_start {
                        flag(*line, text);
                    }
                    item_start = false;
                }
            }
        }
    }
    findings
}

/// `source` with every comment and string or char literal replaced by
/// spaces, newlines kept so line numbers still hold.
fn blank_comments_and_strings(source: &str) -> Vec<char> {
    let src: Vec<char> = source.chars().collect();
    let mut out = src.clone();
    let is_ident = |c: char| c.is_alphanumeric() || c == '_';
    let blank = |out: &mut Vec<char>, from: usize, to: usize| {
        for c in &mut out[from..to.min(src.len())] {
            if *c != '\n' {
                *c = ' ';
            }
        }
    };
    let mut i = 0;
    while i < src.len() {
        let at = |k: usize| src.get(k).copied();
        let start = i;
        if at(i) == Some('/') && at(i + 1) == Some('/') {
            while i < src.len() && src[i] != '\n' {
                i += 1;
            }
            blank(&mut out, start, i);
        } else if at(i) == Some('/') && at(i + 1) == Some('*') {
            let mut depth = 0;
            while i < src.len() {
                if at(i) == Some('/') && at(i + 1) == Some('*') {
                    depth += 1;
                    i += 2;
                } else if at(i) == Some('*') && at(i + 1) == Some('/') {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            blank(&mut out, start, i);
        } else if at(i) == Some('r')
            && (i == 0
                || !is_ident(src[i - 1])
                || (src[i - 1] == 'b' && (i < 2 || !is_ident(src[i - 2]))))
            && matches!(at(i + 1), Some('#' | '"'))
        {
            let mut hashes = 0;
            let mut j = i + 1;
            while at(j) == Some('#') {
                hashes += 1;
                j += 1;
            }
            if at(j) != Some('"') {
                i += 1;
                continue;
            }
            j += 1;
            loop {
                match at(j) {
                    None => break,
                    Some('"') if (1..=hashes).all(|h| at(j + h) == Some('#')) => {
                        j += 1 + hashes;
                        break;
                    }
                    _ => j += 1,
                }
            }
            i = j;
            blank(&mut out, start, i);
        } else if at(i) == Some('"') {
            i += 1;
            while let Some(c) = at(i) {
                i += if c == '\\' { 2 } else { 1 };
                if c == '"' {
                    break;
                }
            }
            blank(&mut out, start, i);
        } else if at(i) == Some('\'') && at(i + 1) == Some('\\') {
            i += 2;
            while let Some(c) = at(i) {
                i += 1;
                if c == '\'' {
                    break;
                }
            }
            blank(&mut out, start, i);
        } else if at(i) == Some('\'') && at(i + 2) == Some('\'') {
            i += 3;
            blank(&mut out, start, i);
        } else {
            i += 1;
        }
    }
    out
}

/// The identifiers, `::` and single punctuation of `chars`, each with its
/// 1-based line.
fn tokens(chars: &[char]) -> Vec<(usize, String)> {
    let mut tokens = Vec::new();
    let mut line = 1;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\n' {
            line += 1;
            i += 1;
        } else if c.is_whitespace() {
            i += 1;
        } else if c.is_alphanumeric() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            tokens.push((line, chars[start..i].iter().collect()));
        } else if c == ':' && chars.get(i + 1) == Some(&':') {
            tokens.push((line, "::".to_string()));
            i += 2;
        } else {
            tokens.push((line, c.to_string()));
            i += 1;
        }
    }
    tokens
}

fn crates_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates/ldh has a parent")
        .to_path_buf()
}

fn core_crates() -> Vec<PathBuf> {
    let mut crates: Vec<PathBuf> = fs::read_dir(crates_dir())
        .expect("crates/ is readable")
        .map(|entry| entry.expect("a readable entry").path())
        .filter(|path| path.join("Cargo.toml").is_file())
        .filter(|path| {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            !HOST_CRATES.contains(&name)
        })
        .collect();
    crates.sort();
    crates
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("a readable source directory") {
        let path = entry.expect("a readable entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn core_crates_name_no_forbidden_std_module() {
    let crates = core_crates();
    assert_eq!(crates.len(), 13, "the 13 core crates of design part 07");
    let mut problems = Vec::new();
    for krate in crates {
        let mut files = Vec::new();
        rust_files(&krate.join("src"), &mut files);
        for file in files {
            let source = fs::read_to_string(&file).expect("readable source");
            for finding in forbidden_uses(&source) {
                problems.push(format!(
                    "{}:{}: std::{}",
                    file.display(),
                    finding.line,
                    finding.module
                ));
            }
        }
    }
    assert!(
        problems.is_empty(),
        "core crates must do no I/O (design part 07 ▸ Portability):\n{}",
        problems.join("\n")
    );
}

#[test]
fn core_crates_depend_on_no_host_crate() {
    let mut problems = Vec::new();
    for krate in core_crates() {
        let manifest = fs::read_to_string(krate.join("Cargo.toml")).expect("readable manifest");
        for line in manifest.lines() {
            let key = line.split(['.', '=', ' ']).next().unwrap_or("");
            if HOST_CRATES.contains(&key) {
                problems.push(format!("{}: {}", krate.display(), line.trim()));
            }
        }
    }
    assert!(
        problems.is_empty(),
        "a core crate depends on a host crate:\n{}",
        problems.join("\n")
    );
}

/// The findings in `source` as `line:module` strings.
fn found(source: &str) -> Vec<String> {
    forbidden_uses(source)
        .into_iter()
        .map(|f| format!("{}:{}", f.line, f.module))
        .collect()
}

#[test]
fn finds_each_forbidden_module_by_plain_path() {
    let source = "use std::fs;\nuse std::process::Command;\nuse std::net::TcpStream;\nuse std::thread;\nuse std::time::Instant;\n";
    assert_eq!(
        found(source),
        ["1:fs", "2:process", "3:net", "4:thread", "5:time"]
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
    assert_eq!(found(source), ["3:fs", "5:time"]);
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
