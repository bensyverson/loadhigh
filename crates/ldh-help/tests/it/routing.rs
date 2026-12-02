//! Routing, near-name errors and rendering, pinned as golden text under
//! `tests/golden/`: a changed page is a changed expectation, reviewed in the
//! diff.

use crate::common;

use std::fs;
use std::path::Path;

use ldh_help::{ErrorCode, ExitCode, HelpError, Layer, Page, USAGE_EXIT, Verb, help, primer};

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

/// The page of a sprite part's `shift` code shows the shift syntax in its
/// fixed example (04 §7 ▸ Sprite parts, shifts).
#[test]
fn the_part_shift_page_shows_the_syntax() {
    assert_eq!(
        page(&["D-PART-SHIFT"]).text(),
        golden("code-D-PART-SHIFT.txt")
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
fn the_map_grid_codes_have_pages_with_examples() {
    for name in ["D-MAP-ROW-WIDTH", "D-MAP-CELL-CHARACTER"] {
        let Page::Code(p) = page(&[name]) else {
            panic!("ldh help {name}");
        };
        assert_eq!(p.examples.len(), 2, "{name}: failing and fixed");
    }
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
    assert_eq!(topics.len(), 20);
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
        e.text()
            .starts_with("ldh: bad_request: no help topic `zzzzzz`\nremedy: topics: types,"),
        "{}",
        e.text()
    );
}

#[test]
fn every_help_error_is_one_coded_line_and_a_remedy() {
    for words in [
        &["trap"][..],
        &["recipes", "countdwn"][..],
        &["D-NOPE"][..],
        &["std", "nope"][..],
        &["schema", "ir"][..],
        &["oracle"][..],
        &["types", "more"][..],
    ] {
        let e = error(words);
        let text = e.text();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "{text}");
        let code = e.code();
        assert_eq!(
            lines[0],
            format!("ldh: {}: {}", code.name(), e.message()),
            "{words:?}"
        );
        assert_eq!(lines[1], format!("remedy: {}", e.remedy()), "{words:?}");
        assert!(text.ends_with('\n'));
        assert_eq!(code.exit(), ExitCode::Usage, "{words:?}");
    }
    assert_eq!(error(&["oracle"]).code(), ErrorCode::NotBuilt);
    assert_eq!(error(&["schema"]).code(), ErrorCode::NotBuilt);
    assert_eq!(error(&["trap"]).code(), ErrorCode::BadRequest);
}

#[test]
fn every_error_code_is_listed_under_its_exit() {
    let Page::ExitCodes { rows } = page(&["exit-codes"]) else {
        panic!("exit-codes");
    };
    for code in ErrorCode::ALL {
        let row = rows
            .iter()
            .find(|r| r.code == code.exit().code())
            .expect("a row per exit");
        assert!(
            row.errors.iter().any(|e| e.code == code.name()),
            "{} under exit {}",
            code.name(),
            row.code
        );
    }
    let v = serde_json::to_value(page(&["exit-codes"])).unwrap();
    assert_eq!(v["rows"][2]["errors"][0]["code"], "bad_request");
}

#[test]
fn error_codes_are_snake_case_and_bad_request_is_gbclis() {
    for code in ErrorCode::ALL {
        let name = code.name();
        assert!(
            name.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
            "{name}"
        );
    }
    assert_eq!(ErrorCode::BadRequest.name(), "bad_request");
    assert_eq!(ErrorCode::BadRequest.exit(), ExitCode::Usage);
    assert_eq!(ErrorCode::SourceUnreadable.exit(), ExitCode::Unreadable);
}

#[test]
fn a_recipe_whose_command_is_not_built_says_so() {
    let text = page(&["recipes", "save"]).text();
    assert!(
        text.contains("(ldh run --sav is not built yet; ldh run runs without it)"),
        "{text}"
    );
}

#[test]
fn a_recipe_word_that_matches_none_is_an_error_never_an_empty_page() {
    let e = error(&["recipes", "countdwn"]);
    let HelpError::UnknownRecipeWord { near, goals, .. } = &e else {
        panic!("{e:?}");
    };
    assert_eq!(near, &["countdown", "count"]);
    assert_eq!(goals.len(), 22);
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
fn schema_and_verb_pages_are_not_built_yet() {
    for (words, layer) in [
        (&["schema", "ir"][..], Layer::Schema),
        (&["oracle"][..], Layer::Verb { verb: "oracle" }),
    ] {
        assert_eq!(error(words), HelpError::NotBuilt { layer }, "{words:?}");
    }
    assert_eq!(
        error(&["oracle"]).text(),
        golden("error-not-built-verb.txt")
    );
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
    // 07 ▸ Documentation layers ▸ Recipes: the agent loop comes first.
    assert_eq!(v["recipes"][0]["name"], "loop");
    let v = serde_json::to_value(page(&["D-LOOP-UNBOUNDED"])).unwrap();
    assert_eq!(v["kind"], "code");
    assert_eq!(v["code"], "D-LOOP-UNBOUNDED");
    assert_eq!(v["severity"], "error");
    assert_eq!(v["fix"], "sometimes");
    assert_eq!(v["examples"][0]["role"]["role"], "failing");
    assert_eq!(v["examples"][0]["role"]["line"], 4);
    let v = serde_json::to_value(error(&["trap"])).unwrap();
    assert_eq!(v["kind"], "unknown-topic");
    assert_eq!(v["near"][0], "traps");
    let v = serde_json::to_value(error(&["oracle"])).unwrap();
    assert_eq!(v["layer"]["layer"], "verb");
}

#[test]
fn a_topic_alias_opens_its_page() {
    // `ldh help maps` is the newcomer's guess for map syntax, which lives
    // in the drawing page (DeepSeek DX, item 8 of 7MQ6DO).
    assert_eq!(page(&["maps"]).text(), page(&["drawing"]).text());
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

#[test]
fn codes_lists_every_code_one_row_each() {
    let Page::Codes { codes } = page(&["codes"]) else {
        panic!("ldh help codes");
    };
    let names: Vec<&str> = codes.iter().map(|r| r.code.name()).collect();
    let all: Vec<&str> = ldh_diag::Code::ALL.iter().map(|c| c.name()).collect();
    assert_eq!(names, all);
    assert_eq!(page(&["codes"]).text(), golden("codes.txt"));
    assert!(matches!(
        error(&["codes", "more"]),
        HelpError::ExtraWords { .. }
    ));
    let v = serde_json::to_value(page(&["codes"])).unwrap();
    assert_eq!(v["kind"], "codes");
    assert_eq!(v["codes"][0]["code"], "D-TASK-NEVER-WAITS");
    assert_eq!(v["codes"][0]["severity"], "error");
}

#[test]
fn the_unknown_code_remedy_is_a_page() {
    let text = error(&["D-NOPE"]).text();
    assert!(text.contains("ldh help codes"), "{text}");
    assert!(page(&["codes"]).text().contains("D-LOOP-UNBOUNDED"));
}

#[test]
fn recipe_goal_stop_words_match_nothing() {
    for word in ["and", "for", "from", "show", "down", "AND"] {
        assert!(
            matches!(
                error(&["recipes", word]),
                HelpError::UnknownRecipeWord { .. }
            ),
            "recipes {word}"
        );
    }
    let Page::RecipeMatches { recipes, .. } = page(&["recipes", "button"]) else {
        panic!("recipes button");
    };
    assert_eq!(recipes[0].name, "wait");
}

#[test]
fn topics_and_layers_are_read_in_any_case() {
    assert_eq!(page(&["WAITING"]), page(&["waiting"]));
    assert_eq!(page(&["Waiting"]), page(&["waiting"]));
    assert_eq!(page(&["EXIT-CODES"]), page(&["exit-codes"]));
    assert_eq!(page(&["RECIPES"]), page(&["recipes"]));
    assert_eq!(page(&["Codes"]), page(&["codes"]));
    let HelpError::UnknownTopic { near, .. } = error(&["TRAP"]) else {
        panic!("TRAP");
    };
    assert_eq!(near, ["traps"]);
}

#[test]
fn an_empty_word_is_shown_as_empty_quotes() {
    let text = error(&["types", ""]).text();
    assert!(!text.contains("``"), "{text}");
    assert!(text.contains("`\"\"`"), "{text}");
    let text = error(&[""]).text();
    assert!(!text.contains("``"), "{text}");
}

#[test]
fn a_built_verb_has_a_page_with_usage_flags_exits_and_an_example() {
    assert_eq!(page(&["check"]).text(), golden("verb-check.txt"));
    assert_eq!(page(&["help"]).text(), golden("verb-help.txt"));
    assert_eq!(page(&["CHECK"]), page(&["check"]));
    let v = serde_json::to_value(page(&["check"])).unwrap();
    assert_eq!(v["kind"], "verb");
    assert_eq!(v["verb"], "check");
    assert_eq!(v["class"], "read");
    assert_eq!(v["flags"][0]["name"], "--target T");
}

#[test]
fn run_trace_and_test_have_pages_with_one_worked_example() {
    assert_eq!(page(&["run"]).text(), golden("verb-run.txt"));
    assert_eq!(page(&["trace"]).text(), golden("verb-trace.txt"));
    assert_eq!(page(&["test"]).text(), golden("verb-test.txt"));
    for (verb, class) in [("run", "act"), ("trace", "act"), ("test", "act")] {
        let v = serde_json::to_value(page(&[verb])).unwrap();
        assert_eq!(
            (v["verb"].as_str(), v["class"].as_str()),
            (Some(verb), Some(class))
        );
        let example = v["example"]["command"].as_str().unwrap();
        assert!(example.starts_with(&format!("ldh {verb} ")), "{example}");
    }
}

/// `ldh play --help` (leaf UtnZJv): the live window, and the key map.
#[test]
fn play_has_a_page_with_the_key_map_and_one_worked_example() {
    assert!(Verb::Play.is_built());
    assert!(Verb::Play.flags_not_built().is_empty());
    assert_eq!(page(&["play"]).text(), golden("verb-play.txt"));
    let v = serde_json::to_value(page(&["play"])).unwrap();
    assert_eq!(v["class"], "act");
    assert_eq!(v["verb"], "play");
    assert!(
        v["example"]["command"]
            .as_str()
            .unwrap()
            .starts_with("ldh play ")
    );
    // Every button's key is named, and the quit key.
    let text = page(&["play"]).text();
    for needle in [
        "Up, Down, Left, Right",
        "X is A",
        "Z is B",
        "Enter is Start",
        "Backspace is Select",
        "Escape",
        "--scale N",
        "--fps",
    ] {
        assert!(text.contains(needle), "{needle}: {text}");
    }
}

/// `ldh help` lists the verb, in the act class and among those built.
#[test]
fn the_primer_lists_play_as_a_built_act_verb() {
    let text = primer();
    let built = text
        .lines()
        .find(|l| l.starts_with("Built so far:"))
        .unwrap();
    assert!(built.contains("play"), "{built}");
    let act = text
        .lines()
        .find(|l| l.trim_start().starts_with("act"))
        .unwrap();
    assert!(act.contains("play"), "{act}");
    assert!(!text.contains("play (not built)"), "{text}");
}

/// `ldh ir --help`: the compiler's one Read verb so far.
#[test]
fn ir_has_a_page_with_one_worked_example() {
    assert_eq!(page(&["ir"]).text(), golden("verb-ir.txt"));
    let v = serde_json::to_value(page(&["ir"])).unwrap();
    assert_eq!(v["class"], "read");
    assert!(
        v["example"]["command"]
            .as_str()
            .unwrap()
            .starts_with("ldh ir ")
    );
}

#[test]
fn every_verb_is_built_or_says_it_is_not() {
    for verb in Verb::ALL {
        match help(&[verb.name()]) {
            Ok(Page::Verb(p)) => assert!(verb.is_built(), "{p:?}"),
            Err(HelpError::NotBuilt { .. }) => assert!(!verb.is_built(), "{verb:?}"),
            other => panic!("ldh help {}: {other:?}", verb.name()),
        }
    }
}

#[test]
fn the_primer_follows_gbclis_layout_in_forty_lines() {
    let text = primer();
    assert_eq!(text, golden("primer.txt"));
    assert!(text.lines().count() <= 40, "{} lines", text.lines().count());
    for verb in Verb::ALL {
        assert!(
            text.contains(verb.name()),
            "the primer names {}",
            verb.name()
        );
    }
    for label in ["First:", "Learn:", "Help:", "Exit:"] {
        assert!(text.contains(label), "{label}");
    }
}

#[test]
fn the_primer_marks_every_unbuilt_verb_in_its_class_list() {
    let text = primer();
    for verb in Verb::ALL.iter().filter(|v| !v.is_built()) {
        let name = match verb {
            Verb::Assets => "assets show",
            v => v.name(),
        };
        assert!(
            text.contains(&format!("{name} (not built)")),
            "the primer does not mark {name}: {text}"
        );
    }
}

#[test]
fn exit_codes_render_from_the_exit_code_type() {
    let Page::ExitCodes { rows } = page(&["exit-codes"]) else {
        panic!("exit-codes");
    };
    let codes: Vec<u8> = ExitCode::ALL.iter().map(|c| c.code()).collect();
    assert_eq!(rows.iter().map(|r| r.code).collect::<Vec<_>>(), codes);
    assert_eq!(ExitCode::Usage.code(), USAGE_EXIT);
}

/// `ldh build --help`: the compiler's first Act verb (leaf emtvDw).
#[test]
fn build_has_a_page_with_one_worked_example() {
    assert_eq!(page(&["build"]).text(), golden("verb-build.txt"));
    let v = serde_json::to_value(page(&["build"])).unwrap();
    assert_eq!(v["class"], "act");
}

/// `ldh budget --help`: a built ROM's bytes against its layout (leaf
/// NL5BTy).
#[test]
fn budget_has_a_page_with_one_worked_example() {
    assert_eq!(page(&["budget"]).text(), golden("verb-budget.txt"));
    let v = serde_json::to_value(page(&["budget"])).unwrap();
    assert_eq!(v["class"], "read");
    assert_eq!(
        Verb::Budget.flags_not_built(),
        ["--oam", "--vram", "--writes", "--cycles"]
    );
}

/// `ldh fmt --help`: the canonical form, and `--check` (leaf scRfQd).
#[test]
fn fmt_has_a_page_with_one_worked_example() {
    assert_eq!(page(&["fmt"]).text(), golden("verb-fmt.txt"));
    let v = serde_json::to_value(page(&["fmt"])).unwrap();
    assert_eq!(v["class"], "act");
    assert_eq!(Verb::Fmt.flags_not_built(), ["--rev"]);
}

/// `ldh fix --help`: fixes, `--all`'s suggestions, `--dry-run` and
/// `--rev` (leaf RMwCla).
#[test]
fn fix_has_a_page_with_one_worked_example() {
    assert_eq!(page(&["fix"]).text(), golden("verb-fix.txt"));
    let v = serde_json::to_value(page(&["fix"])).unwrap();
    assert_eq!(v["class"], "act");
    assert!(Verb::Fix.flags_not_built().is_empty());
}

/// `ldh lint --help`: the lint catalog, `--only` and `--deny` (leaf bFbVNK).
#[test]
fn lint_has_a_page_with_one_worked_example() {
    assert_eq!(page(&["lint"]).text(), golden("verb-lint.txt"));
    let v = serde_json::to_value(page(&["lint"])).unwrap();
    assert_eq!(v["class"], "read");
    assert!(Verb::Lint.is_built());
    assert!(Verb::Lint.flags_not_built().is_empty());
}

/// `ldh measure --help`: the cycle figure on a built ROM (leaf IWNaTi).
#[test]
fn measure_has_a_page_with_one_worked_example() {
    assert_eq!(page(&["measure"]).text(), golden("verb-measure.txt"));
    let v = serde_json::to_value(page(&["measure"])).unwrap();
    assert_eq!(v["class"], "act");
}
