//! Routing the words after `ldh help` to a page.

use ldh_diag::Code;

use crate::code_page;
use crate::error::{HelpError, Layer};
use crate::exit_codes;
use crate::near::near;
use crate::page::Page;
use crate::recipe;
use crate::topic::Topic;
use crate::verb::Verb;

/// The words after `help` that are layers rather than topics.
const RECIPES: &str = "recipes";
const CODES: &str = "codes";
const STD: &str = "std";
const SCHEMA: &str = "schema";

/// The page `ldh help <words…>` shows: the topic list, a topic, the recipe
/// goals or the recipes a word matches, the code list, a code page, or the
/// exit codes. Every name is read without case.
pub fn help(words: &[&str]) -> Result<Page, HelpError> {
    let Some((&typed, rest)) = words.split_first() else {
        let topics = Topic::ALL.iter().map(|t| t.row()).collect();
        return Ok(Page::Topics { topics });
    };
    let lower = typed.to_lowercase();
    let first = lower.as_str();
    match first {
        RECIPES => return recipes(rest),
        CODES => {
            no_more(rest, "ldh help codes")?;
            return Ok(Page::Codes {
                codes: code_page::rows(),
            });
        }
        STD => return Err(HelpError::NotBuilt { layer: Layer::Std }),
        SCHEMA => {
            return Err(HelpError::NotBuilt {
                layer: Layer::Schema,
            });
        }
        _ => {}
    }
    if let Some(verb) = Verb::from_name(first) {
        no_more(rest, "ldh help <verb>")?;
        return match verb.page() {
            Some(page) => Ok(Page::Verb(page)),
            None => Err(HelpError::NotBuilt {
                layer: Layer::Verb { verb: verb.name() },
            }),
        };
    }
    if let Some(word) = code_page::code_word(typed) {
        no_more(rest, "ldh help <CODE>")?;
        return code(typed, &word);
    }
    let Some(topic) = Topic::from_name(first) else {
        return Err(unknown_topic(typed, first));
    };
    no_more(rest, "ldh help <topic>")?;
    Ok(match topic.doc() {
        Some(doc) => Page::Topic(doc),
        None => Page::ExitCodes {
            rows: exit_codes::rows(),
        },
    })
}

fn no_more(rest: &[&str], usage: &'static str) -> Result<(), HelpError> {
    if rest.is_empty() {
        return Ok(());
    }
    Err(HelpError::ExtraWords {
        extra: rest.iter().map(|w| w.to_string()).collect(),
        usage,
    })
}

fn recipes(rest: &[&str]) -> Result<Page, HelpError> {
    let Some((&word, extra)) = rest.split_first() else {
        return Ok(Page::Recipes {
            recipes: recipe::rows(),
        });
    };
    no_more(extra, "ldh help recipes [<word>]")?;
    let matches = recipe::matching(word);
    if !matches.is_empty() {
        return Ok(Page::RecipeMatches {
            word: word.to_owned(),
            recipes: matches,
        });
    }
    let vocabulary = recipe::vocabulary();
    let candidates: Vec<&str> = vocabulary.iter().map(String::as_str).collect();
    Err(HelpError::UnknownRecipeWord {
        word: word.to_owned(),
        near: near(&word.to_lowercase(), &candidates)
            .into_iter()
            .map(str::to_owned)
            .collect(),
        goals: recipe::rows(),
    })
}

/// The page of the code `name` (`typed` uppercased).
fn code(typed: &str, name: &str) -> Result<Page, HelpError> {
    match Code::from_name(name) {
        Some(code) => Ok(Page::Code(code_page::page(code))),
        None => {
            let codes = code_page::names();
            Err(HelpError::UnknownCode {
                word: typed.to_owned(),
                near: near(name, &codes),
                codes,
            })
        }
    }
}

/// The error for a word (`typed`, `lower` lowercased) that names nothing;
/// near names come from every word `ldh help` takes first, the list from
/// the topics.
fn unknown_topic(typed: &str, lower: &str) -> HelpError {
    let topics = Topic::names();
    let mut candidates = topics.clone();
    candidates.extend([RECIPES, CODES, STD, SCHEMA]);
    candidates.extend(Verb::ALL.iter().map(|v| v.name()));
    HelpError::UnknownTopic {
        word: typed.to_owned(),
        near: near(lower, &candidates),
        topics,
    }
}
