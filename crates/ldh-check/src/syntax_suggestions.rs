//! Suggestions for the parser's own reports that need the whole game, not
//! one file (diagnostics audit ▸ Part 1 §6): a reserved word written as a
//! name is renamed at every place it is so written, and bare `map` outside
//! a scene names the game's one scene. The parser sees one file at a
//! time, so these are attached where the files' syntax errors are
//! gathered (check_sources.rs).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::Parse;
use ldh_syntax::ast::ItemKind;

use crate::renames::numbered;

/// Adds the suggestions to `diags`, the syntax errors of `parses`.
pub(crate) fn attach(parses: &[Parse], diags: &mut [Diagnostic]) {
    reserved_renames(parses, diags);
    one_scenes_map(parses, diags);
}

/// The text `d`'s primary span covers in its file of `parses`.
fn written<'p>(parses: &'p [Parse], d: &Diagnostic) -> Option<&'p str> {
    let parse = parses.iter().find(|p| p.file_name() == d.primary.file)?;
    parse.source().get(d.primary.start..d.primary.end)
}

/// Each reserved word written as a name, D-RESERVED-NAME at each place,
/// renamed by the first report of it to a name no file holds, `song2`, at
/// every place reported (rulings ▸ Hundred-twenty-first round 3): a
/// reserved word never parses as a name, so each place it is written as
/// one is reported, and those places are the name's.
fn reserved_renames(parses: &[Parse], diags: &mut [Diagnostic]) {
    let renamed = |d: &Diagnostic| {
        d.code == Code::ReservedName
            && d.fixes.is_empty()
            && d.suggestions.is_empty()
            && written(parses, d)
                .is_some_and(|w| d.message.starts_with(&format!("`{w}` is a reserved word")))
    };
    let mut done: Vec<String> = Vec::new();
    for i in 0..diags.len() {
        if !renamed(&diags[i]) {
            continue;
        }
        let word = written(parses, &diags[i]).unwrap_or_default().to_owned();
        if done.contains(&word) {
            continue;
        }
        let new = numbered(parses.iter().map(Parse::source), &word);
        let places: Vec<ldh_diag::Span> = diags
            .iter()
            .filter(|d| renamed(d) && written(parses, d) == Some(word.as_str()))
            .map(|d| d.primary.clone())
            .collect();
        let mut with = Some(diags[i].clone());
        for span in places {
            with = with.and_then(|d| d.with_suggestion(span, &word, &new).ok());
        }
        if let Some(with) = with {
            diags[i] = with;
        }
        done.push(word);
    }
}

/// D-MAP-OUTSIDE-SCENE where the game declares one scene: bare `map` can
/// only mean that scene's, so the suggestion names it, `Level.map`.
fn one_scenes_map(parses: &[Parse], diags: &mut [Diagnostic]) {
    let scenes: Vec<String> = parses
        .iter()
        .flat_map(|p| {
            p.file()
                .items()
                .filter(|i| i.kind == ItemKind::Scene)
                .filter_map(|i| i.name().map(|n| n.text.to_owned()))
                .collect::<Vec<_>>()
        })
        .collect();
    let [scene] = scenes.as_slice() else {
        return;
    };
    for d in diags.iter_mut() {
        if d.code != Code::MapOutsideScene
            || !d.suggestions.is_empty()
            || written(parses, d) != Some("map")
        {
            continue;
        }
        let span = d.primary.clone();
        if let Ok(with) = d
            .clone()
            .with_suggestion(span, "map", format!("{scene}.map"))
        {
            *d = with;
        }
    }
}
