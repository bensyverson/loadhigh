//! The recipes: a goal, the smallest program that meets it, and the command
//! that shows it working (07 ▸ Documentation layers ▸ Recipes).

use crate::page::{Doc, Row};
use crate::text;

/// Every recipe as `(name, text)`, in the list's order.
const RECIPES: &[(&str, &str)] = &[
    ("wait", include_str!("../text/recipes/wait.md")),
    ("countdown", include_str!("../text/recipes/countdown.md")),
    ("pool", include_str!("../text/recipes/pool.md")),
];

/// The shortest goal word a recipe matches on: shorter ones (`a`, `an`,
/// `to`) would match half the list.
const MIN_GOAL_WORD: usize = 3;

/// Goal words that say nothing about a goal: function words, and verbs so
/// general (`show`, `make`) that they would match most of the list. A word
/// a recipe should still match on goes in its `Words:` line.
const STOP_WORDS: &[&str] = &[
    "and", "the", "for", "from", "with", "into", "onto", "its", "then", "when", "out", "off",
    "down", "show", "make", "get", "use", "let",
];

/// One recipe: its page and the lowercase words it matches on.
struct Recipe {
    doc: Doc,
    words: Vec<String>,
}

fn all() -> Vec<Recipe> {
    RECIPES
        .iter()
        .map(|&(name, source)| {
            let p = text::parse(name, source);
            let title = p
                .title
                .unwrap_or_else(|| panic!("recipe {name} has no goal"));
            let goal_words = title
                .split(|c: char| !c.is_alphanumeric())
                .map(str::to_lowercase)
                .filter(|w| w.chars().count() >= MIN_GOAL_WORD)
                .filter(|w| !STOP_WORDS.contains(&w.as_str()));
            let mut words: Vec<String> = Vec::new();
            let listed = std::iter::once(name).chain(p.words).map(str::to_lowercase);
            for w in listed.chain(goal_words) {
                if !words.contains(&w) {
                    words.push(w);
                }
            }
            let doc = Doc {
                name,
                title,
                body: p.body,
                examples: p.examples,
                codes: p.codes,
                see_also: p.see_also,
                run: p.run,
            };
            Recipe { doc, words }
        })
        .collect()
}

/// The goal list of `ldh help recipes`.
pub(crate) fn rows() -> Vec<Row> {
    all()
        .iter()
        .map(|r| Row {
            name: r.doc.name,
            title: r.doc.title,
        })
        .collect()
}

/// The recipes `word` matches, compared without case: by name, by a word
/// its text lists, or by a content word of its goal of three letters or
/// more (never a [`STOP_WORDS`] word).
pub(crate) fn matching(word: &str) -> Vec<Doc> {
    let word = word.to_lowercase();
    all()
        .into_iter()
        .filter(|r| r.words.contains(&word))
        .map(|r| r.doc)
        .collect()
}

/// Every word some recipe matches, lowercase and each once, for near-name
/// suggestions.
pub(crate) fn vocabulary() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in all() {
        for w in r.words {
            if !out.contains(&w) {
                out.push(w);
            }
        }
    }
    out
}
