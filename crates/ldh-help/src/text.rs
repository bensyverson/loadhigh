//! Reading one embedded help text: a small Markdown subset.
//!
//! ~~~text
//! # Title                       the first line, on topics and recipes
//! Prose, kept line for line.
//! ```ldh                        a program that checks clean
//! ```ldh failing 7:3            a code page's failing program, position optional
//! ```ldh fixed                  a code page's fixed program
//! Codes: D-A, D-B               labeled lines, outside code blocks
//! See also: topic, recipe
//! Run: ldh run …                a recipe's command
//! Words: jump, hop              a recipe's extra match words
//! ~~~
//!
//! The texts are compiled in and the tests read every one, so a malformed
//! text is a bug in this crate: parsing panics, naming the text.

use crate::page::{Example, Role};

/// One text, parsed.
#[derive(Debug, Default)]
pub(crate) struct Parsed {
    pub(crate) title: Option<&'static str>,
    pub(crate) body: String,
    pub(crate) examples: Vec<Example>,
    pub(crate) codes: Vec<&'static str>,
    pub(crate) see_also: Vec<&'static str>,
    pub(crate) run: Option<&'static str>,
    pub(crate) words: Vec<&'static str>,
}

const FENCE: &str = "```";

/// Parses `text`, which `name` names in a panic.
pub(crate) fn parse(name: &str, text: &'static str) -> Parsed {
    let mut out = Parsed::default();
    let mut body: Vec<&str> = Vec::new();
    let mut lines = text.split_inclusive('\n');
    let mut offset = 0;
    let mut first = true;
    while let Some(raw) = lines.next() {
        let start = offset;
        offset += raw.len();
        let line = raw.trim_end_matches(['\n', '\r']);
        if first {
            first = false;
            if let Some(title) = line.strip_prefix("# ") {
                out.title = Some(title);
                continue;
            }
        }
        let trimmed = line.trim_start();
        if !line.starts_with(FENCE) && (trimmed.starts_with(FENCE) || trimmed.starts_with("~~~")) {
            // Read as prose, such a block would escape the example check.
            panic!("{name}: a fence must start its line with ``` (byte {start})");
        }
        if let Some(info) = line.strip_prefix(FENCE) {
            let role = role(name, info);
            let code_start = offset;
            let mut code_end = None;
            for raw in lines.by_ref() {
                let at = offset;
                offset += raw.len();
                if raw.trim_end() == FENCE {
                    code_end = Some(at);
                    break;
                }
            }
            let end = code_end.unwrap_or_else(|| panic!("{name}: unclosed block at byte {start}"));
            let source = &text[code_start..end];
            out.examples.push(Example { role, source });
            continue;
        }
        if let Some(v) = line.strip_prefix("Codes: ") {
            out.codes = list(v);
        } else if let Some(v) = line.strip_prefix("See also: ") {
            out.see_also = list(v);
        } else if let Some(v) = line.strip_prefix("Words: ") {
            out.words = list(v);
        } else if let Some(v) = line.strip_prefix("Run: ") {
            out.run = Some(v);
        } else {
            body.push(line);
        }
    }
    out.body = body.join("\n").trim().to_owned();
    out
}

fn list(v: &'static str) -> Vec<&'static str> {
    v.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

/// The role a fence's info string (after the backticks) gives its block.
fn role(name: &str, info: &str) -> Role {
    let words: Vec<&str> = info.split_whitespace().collect();
    match words.as_slice() {
        ["ldh"] => Role::Clean,
        ["ldh", "fixed"] => Role::Fixed,
        ["ldh", "failing"] => Role::Failing {
            line: None,
            col: None,
        },
        ["ldh", "failing", at] => {
            let (line, col) = at
                .split_once(':')
                .and_then(|(l, c)| Some((l.parse().ok()?, c.parse().ok()?)))
                .unwrap_or_else(|| panic!("{name}: `{at}` is not line:col"));
            Role::Failing {
                line: Some(line),
                col: Some(col),
            }
        }
        _ => panic!("{name}: unknown block ```{info}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_title_body_blocks_and_labels() {
        let p = parse(
            "t",
            "# A title\n\nOne line.\nTwo.\n\n```ldh\ngame G {}\n```\n\nCodes: D-A, D-B\nSee also: x\nRun: ldh run g.ldh\nWords: hop, jump\n",
        );
        assert_eq!(p.title, Some("A title"));
        assert_eq!(p.body, "One line.\nTwo.");
        assert_eq!(p.examples.len(), 1);
        assert_eq!(p.examples[0].role, Role::Clean);
        assert_eq!(p.examples[0].source, "game G {}\n");
        assert_eq!(p.codes, ["D-A", "D-B"]);
        assert_eq!(p.see_also, ["x"]);
        assert_eq!(p.run, Some("ldh run g.ldh"));
        assert_eq!(p.words, ["hop", "jump"]);
    }

    #[test]
    fn reads_failing_and_fixed_roles() {
        let p = parse(
            "c",
            "```ldh failing 7:3\na\n```\n```ldh failing\nb\n```\n```ldh fixed\nc\n```\n",
        );
        let roles: Vec<Role> = p.examples.iter().map(|e| e.role).collect();
        assert_eq!(
            roles,
            [
                Role::Failing {
                    line: Some(7),
                    col: Some(3)
                },
                Role::Failing {
                    line: None,
                    col: None
                },
                Role::Fixed
            ]
        );
        assert_eq!(p.title, None);
    }

    #[test]
    #[should_panic(expected = "unknown block")]
    fn refuses_an_unknown_block_language() {
        parse("x", "```sh\nls\n```\n");
    }

    #[test]
    #[should_panic(expected = "fence")]
    fn refuses_an_indented_fence() {
        parse("x", "Prose.\n  ```ldh\n  game G {}\n  ```\n");
    }

    #[test]
    #[should_panic(expected = "fence")]
    fn refuses_a_tilde_fence() {
        parse("x", "~~~ldh\ngame G {}\n~~~\n");
    }

    #[test]
    #[should_panic(expected = "unclosed block")]
    fn refuses_an_unclosed_block() {
        parse("x", "```ldh\ngame G {}\n");
    }
}
