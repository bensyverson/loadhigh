//! Routing, near-name errors and rendering, pinned as golden text under
//! `tests/golden/`: a changed page is a changed expectation, reviewed in the
//! diff.

mod common;

use std::fs;
use std::path::Path;

use ldh_help::{HelpError, Layer, Page, USAGE_EXIT, help};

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

#[test]
fn bare_help_lists_the_topics() {
    assert_eq!(page(&[]).text(), golden("topics.txt"));
}

#[test]
fn a_topic_renders_its_title_body_example_and_codes() {
    assert_eq!(page(&["waiting"]).text(), golden("topic-waiting.txt"));
}

#[test]
fn exit_codes_is_the_house_table() {
    assert_eq!(page(&["exit-codes"]).text(), golden("exit-codes.txt"));
}

#[test]
fn recipes_lists_one_goal_per_line() {
    assert_eq!(page(&["recipes"]).text(), golden("recipes.txt"));
}

#[test]
fn a_recipe_word_prints_the_matching_recipes_in_full() {
    assert_eq!(
        page(&["recipes", "countdown"]).text(),
        golden("recipe-countdown.txt")
    );
}

#[test]
fn a_recipe_word_matches_its_words_and_goal_in_any_case() {
    for word in ["timer", "Count", "COUNTDOWN"] {
        let Page::RecipeMatches { recipes, .. } = page(&["recipes", word]) else {
            panic!("recipes {word}");
        };
        let names: Vec<&str> = recipes.iter().map(|d| d.name).collect();
        assert_eq!(names, ["countdown"], "recipes {word}");
    }
}

#[test]
fn a_code_page_renders_the_catalog_and_its_examples() {
    assert_eq!(
        page(&["D-LOOP-UNBOUNDED"]).text(),
        golden("code-D-LOOP-UNBOUNDED.txt")
    );
}

#[test]
fn a_code_page_without_examples_renders_the_catalog_alone() {
    assert_eq!(
        page(&["D-AWAIT-NOT-TASK"]).text(),
        golden("code-D-AWAIT-NOT-TASK.txt")
    );
}

#[test]
fn a_code_is_found_in_any_case() {
    assert_eq!(page(&["d-loop-unbounded"]), page(&["D-LOOP-UNBOUNDED"]));
}

#[test]
fn an_unknown_topic_names_the_nearest_and_lists_the_topics() {
    let e = error(&["trap"]);
    let HelpError::UnknownTopic { near, topics, .. } = &e else {
        panic!("{e:?}");
    };
    assert_eq!(near, &["traps"]);
    assert_eq!(topics.len(), 18);
    assert_eq!(e.text(), golden("error-unknown-topic.txt"));
}

#[test]
fn an_unknown_topic_with_nothing_near_still_lists_the_topics() {
    let e = error(&["zzzzzz"]);
    let HelpError::UnknownTopic { near, .. } = &e else {
        panic!("{e:?}");
    };
    assert!(near.is_empty());
    assert!(
        e.text().starts_with("unknown help topic `zzzzzz`\n"),
        "{}",
        e.text()
    );
}

#[test]
fn a_recipe_word_that_matches_none_is_an_error_never_an_empty_page() {
    let e = error(&["recipes", "countdwn"]);
    let HelpError::UnknownRecipeWord { near, goals, .. } = &e else {
        panic!("{e:?}");
    };
    assert_eq!(near, &["countdown", "count"]);
    assert_eq!(goals.len(), 3);
    assert_eq!(e.text(), golden("error-unknown-recipe.txt"));
}

#[test]
fn an_unknown_code_names_the_nearest_from_the_catalog() {
    let e = error(&["D-LOOP-UNBOUNDE"]);
    let HelpError::UnknownCode { near, codes, .. } = &e else {
        panic!("{e:?}");
    };
    assert_eq!(near, &["D-LOOP-UNBOUNDED"]);
    assert_eq!(codes.len(), ldh_diag::Code::ALL.len());
    assert_eq!(e.text(), golden("error-unknown-code.txt"));
}

#[test]
fn std_schema_and_verb_pages_are_not_built_yet() {
    for (words, layer) in [
        (&["std"][..], Layer::Std),
        (&["std", "math"][..], Layer::Std),
        (&["schema", "ir"][..], Layer::Schema),
        (&["check"][..], Layer::Verb { verb: "check" }),
    ] {
        assert_eq!(error(words), HelpError::NotBuilt { layer }, "{words:?}");
    }
    assert_eq!(error(&["std"]).text(), golden("error-not-built-std.txt"));
    assert_eq!(error(&["check"]).text(), golden("error-not-built-verb.txt"));
}

#[test]
fn extra_words_are_a_usage_error() {
    for words in [
        &["types", "more"][..],
        &["recipes", "wait", "more"][..],
        &["exit-codes", "more"][..],
        &["D-LOOP-UNBOUNDED", "more"][..],
    ] {
        assert!(
            matches!(error(words), HelpError::ExtraWords { .. }),
            "{words:?}"
        );
    }
    assert_eq!(
        error(&["types", "more"]).text(),
        golden("error-extra-words.txt")
    );
}

#[test]
fn json_tags_each_page_and_error_by_kind() {
    let v = serde_json::to_value(page(&["recipes"])).unwrap();
    assert_eq!(v["kind"], "recipes");
    assert_eq!(v["recipes"][0]["name"], "wait");
    let v = serde_json::to_value(page(&["D-LOOP-UNBOUNDED"])).unwrap();
    assert_eq!(v["kind"], "code");
    assert_eq!(v["code"], "D-LOOP-UNBOUNDED");
    assert_eq!(v["severity"], "error");
    assert_eq!(v["fix"], "never");
    assert_eq!(v["examples"][0]["role"]["role"], "failing");
    assert_eq!(v["examples"][0]["role"]["line"], 4);
    let v = serde_json::to_value(error(&["trap"])).unwrap();
    assert_eq!(v["kind"], "unknown-topic");
    assert_eq!(v["near"][0], "traps");
    let v = serde_json::to_value(error(&["check"])).unwrap();
    assert_eq!(v["layer"]["layer"], "verb");
}

#[test]
fn every_page_fits_its_layer_line_budget() {
    let mut problems = Vec::new();
    let mut over = |what: String, text: String, max: usize| {
        let n = text.lines().count();
        if n > max {
            problems.push(format!("{what}: {n} lines, over {max}"));
        }
    };
    for doc in common::topics() {
        over(format!("topic {}", doc.name), page(&[doc.name]).text(), 80);
    }
    for doc in common::recipes() {
        over(
            format!("recipe {}", doc.name),
            Page::RecipeMatches {
                word: doc.name.into(),
                recipes: vec![doc.clone()],
            }
            .text(),
            25,
        );
    }
    for p in common::code_pages() {
        over(p.code.name().into(), Page::Code(p.clone()).text(), 20);
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
