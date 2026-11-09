//! What the help tests share: every embedded page, reached through
//! [`ldh_help::help`] alone, so a page routing cannot reach is never tested.

#![allow(dead_code)]

use ldh_diag::Code;
use ldh_help::{CodePage, Doc, Page, help};

/// Every topic page, by name; `exit-codes` is generated and has no text.
pub fn topics() -> Vec<Doc> {
    let Ok(Page::Topics { topics }) = help(&[]) else {
        panic!("ldh help lists the topics");
    };
    topics
        .iter()
        .filter_map(|row| match help(&[row.name]) {
            Ok(Page::Topic(doc)) => Some(doc),
            Ok(Page::ExitCodes { .. }) => None,
            other => panic!("ldh help {}: {other:?}", row.name),
        })
        .collect()
}

/// Every recipe, by the name its list row gives.
pub fn recipes() -> Vec<Doc> {
    let Ok(Page::Recipes { recipes }) = help(&["recipes"]) else {
        panic!("ldh help recipes lists the goals");
    };
    recipes
        .iter()
        .map(|row| match help(&["recipes", row.name]) {
            Ok(Page::RecipeMatches { recipes, .. }) => recipes
                .into_iter()
                .find(|d| d.name == row.name)
                .unwrap_or_else(|| panic!("recipes {} matches itself", row.name)),
            other => panic!("ldh help recipes {}: {other:?}", row.name),
        })
        .collect()
}

/// Every code page in the catalog.
pub fn code_pages() -> Vec<CodePage> {
    Code::ALL
        .iter()
        .map(|code| match help(&[code.name()]) {
            Ok(Page::Code(page)) => page,
            other => panic!("ldh help {}: {other:?}", code.name()),
        })
        .collect()
}
