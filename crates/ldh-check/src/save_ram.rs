//! D-NO-SAVE-RAM: under the program's manifest's `rom: 32k`, a cartridge
//! with no mapper and no RAM (rulings ▸ Eighty-fourth round 6; 06 ▸
//! Banking), every request for save memory is refused at its own place:
//! the manifest's `sram:`, each `var … saved` in any file, and each call
//! of `save`, `restore` or `has_save`, whose slot such a board cannot keep
//! while the interpreter would. The manifest is the program's first
//! `game`, files in order (game_decl.rs); a later one is D-MEMBER-TWICE.
//!
//! D-SAVE-NEEDS-SRAM: an MBC5 game, or a program with no `game` at all,
//! that saves (a `saved` var or one of those calls) declares its save RAM with `sram:`, so the header names
//! exactly what the program asked for and no board's RAM is assumed
//! (rulings ▸ Hundred-second round 1). A `saved` canvas saves too (04 §8:
//! its pixels join the save record), at its name, as a `saved` var does.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Item, ItemKind, Node};
use ldh_syntax::{NodeKind, Parse};
use ldh_target::RomLayout;

use crate::check_sources::{field_closed, field_value};
use crate::program::{CheckedProgram, NodeKey, Resolution};

/// The built-ins that read or write save memory (05 ▸ Save/SRAM).
const SAVE_CALLS: [&str; 3] = ["save", "restore", "has_save"];

/// Every D-NO-SAVE-RAM of `program`, or its one D-SAVE-NEEDS-SRAM.
pub(crate) fn check(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let Some((parse, game)) = manifest(program.files) else {
        out.extend(no_game(program));
        return out;
    };
    let game_label = format!("game {}", game.name().map_or("", |n| n.text));
    match layout(&game) {
        Some(RomLayout::Plain32k) => {}
        Some(RomLayout::Mbc5) if field_value(&game, "sram").is_none() => {
            out.extend(needs_sram(program, parse, &game, game_label));
            return out;
        }
        _ => return out,
    }
    let start = out.len();
    if let Some(value) = field_value(&game, "sram")
        && field_closed(&game, "sram")
    {
        let (start, end) = value.range();
        out.push(
            Diagnostic::from_catalog_alternative(
                Code::NoSaveRam,
                0,
                parse.span(start, end),
                &[("value", value.text().trim())],
            )
            .expect("08's template, filled with its holes")
            .with_item(game_label),
        );
    }
    out.extend(save_sites(program));
    // Each report asks for the same edit, which `ldh fix` makes once.
    if let Some((at, old, new)) = board_edit(parse, &game) {
        for d in &mut out[start..] {
            if let Ok(with) = d
                .clone()
                .with_suggestion(parse.span(at.0, at.1), &old, &new)
            {
                *d = with;
            }
        }
    }
    out
}

/// The smallest save RAM the default target's cartridges offer, which the
/// suggestions declare.
fn least_sram() -> u32 {
    crate::check_sources::DEFAULT_TARGET
        .profile()
        .sram_sizes
        .iter()
        .copied()
        .min()
        .unwrap_or(8192)
}

/// The byte range of manifest `game`'s field initializer `field`.
fn field_range(game: &Item<'_>, field: &str) -> Option<(usize, usize)> {
    let source = game.source_text();
    game.syntax()
        .nodes()
        .filter(|n| n.kind == NodeKind::FieldInit)
        .find(|n| n.significant_tokens().next().map(|t| t.text(source)) == Some(field))
        .map(|n| Node::new(n, source).range())
}

/// D-NO-SAVE-RAM's suggestion: the board with save RAM, MBC5, by deleting
/// `rom: 32k` with its comma, or, where the manifest declares no `sram:`,
/// writing `sram: 8192` in its place, which D-SAVE-NEEDS-SRAM would ask
/// for next. Another cartridge, so a suggestion (rulings ▸
/// Hundred-twenty-first round 4).
fn board_edit(parse: &Parse, game: &Item<'_>) -> Option<((usize, usize), String, String)> {
    let (start, end) = field_range(game, "rom")?;
    let src = parse.source();
    if field_value(game, "sram").is_none() {
        let sram = format!("sram: {}", least_sram());
        return Some(((start, end), src[start..end].to_owned(), sram));
    }
    let after = &src[end..];
    let gap = after.len() - after.trim_start_matches([' ', '\t']).len();
    let (from, to) = if after[gap..].starts_with(',') {
        let rest = &after[gap + 1..];
        let blank = rest.len() - rest.trim_start_matches([' ', '\t']).len();
        (start, end + gap + 1 + blank)
    } else {
        let before = src[..start].trim_end_matches([' ', '\t', '\n', '\r']);
        if !before.ends_with(',') {
            return None;
        }
        (before.len() - 1, end)
    };
    Some(((from, to), src[from..to].to_owned(), String::new()))
}

/// D-SAVE-NEEDS-SRAM's suggestion: `, sram: 8192` after manifest `game`'s
/// last field, where it has one. More save RAM in the header, so a
/// suggestion (rulings ▸ Hundred-twenty-first round 4).
fn declared_sram(d: Diagnostic, parse: &Parse, game: &Item<'_>) -> Diagnostic {
    let source = game.source_text();
    let last = game
        .syntax()
        .nodes()
        .filter(|n| n.kind == NodeKind::FieldInit)
        .last()
        .map(|n| Node::new(n, source).range().1);
    let Some(at) = last else {
        return d;
    };
    d.clone()
        .with_suggestion(parse.span(at, at), "", format!(", sram: {}", least_sram()))
        .unwrap_or(d)
}

/// D-NO-SAVE-RAM at every place that asks for save memory, in source
/// order: files in order, each top to bottom.
fn save_sites(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            saved_var(parse, &item, &mut out);
            saved_canvas(parse, &item, &mut out);
            save_calls(program, file, parse, &item, &mut out);
        }
    }
    out
}

/// D-SAVE-NEEDS-SRAM (rulings ▸ Hundred-second round 1): an MBC5 game that
/// saves but declares no `sram:`, so its header would name no save RAM. One
/// per program, at the manifest's name, naming the first place that saves.
fn needs_sram(
    program: &CheckedProgram<'_>,
    parse: &Parse,
    game: &Item<'_>,
    label: String,
) -> Option<Diagnostic> {
    let first = save_sites(program).into_iter().next()?;
    let name = game.name()?;
    let place = &first.primary;
    let at = if place.file == parse.file_name() {
        format!(":{}", place.line)
    } else {
        format!("{}:{}", place.file, place.line)
    };
    let d = Diagnostic::from_catalog(
        Code::SaveNeedsSram,
        parse.span(name.token.start, name.token.end()),
        &[("game", name.text), ("at", &at)],
    )
    .expect("08's template, filled with its holes")
    .with_item(label);
    Some(declared_sram(d, parse, game))
}

/// D-SAVE-NEEDS-SRAM for a program with no `game` at all, which builds for
/// MBC5 with a header naming no save RAM: at the first place that saves.
fn no_game(program: &CheckedProgram<'_>) -> Option<Diagnostic> {
    let first = save_sites(program).into_iter().next()?;
    let mut d =
        Diagnostic::from_catalog_alternative(Code::SaveNeedsSram, 0, first.primary.clone(), &[])
            .expect("08's template, filled with its holes");
    d.item = first.item;
    Some(d)
}

/// The program's manifest: its first `game`, files in order.
pub(crate) fn manifest(files: &[Parse]) -> Option<(&Parse, Item<'_>)> {
    files.iter().find_map(|p| {
        p.file()
            .items()
            .find(|i| i.kind == ItemKind::Game)
            .map(|g| (p, g))
    })
}

/// The layout manifest `game` names by `rom:`: MBC5 where it names none,
/// None where its value is no layout (D-ROM-LAYOUT's) or the parser
/// stopped inside it.
fn layout(game: &Item<'_>) -> Option<RomLayout> {
    match field_value(game, "rom") {
        None => Some(RomLayout::default()),
        Some(_) if !field_closed(game, "rom") => None,
        Some(v) => RomLayout::from_spelling(v.text().trim()),
    }
}

/// D-NO-SAVE-RAM at the name of `item`, a `var … saved`.
fn saved_var(parse: &Parse, item: &Item<'_>, out: &mut Vec<Diagnostic>) {
    if item.kind != ItemKind::Var {
        return;
    }
    let Some(binding) = item.binding() else {
        return;
    };
    let Some(name) = binding.name().filter(|_| binding.is_saved()) else {
        return;
    };
    out.push(
        Diagnostic::from_catalog(
            Code::NoSaveRam,
            parse.span(name.token.start, name.token.end()),
            &[("name", name.text)],
        )
        .expect("08's template, filled with its holes")
        .with_item(format!("var {}", name.text)),
    );
}

/// D-NO-SAVE-RAM at `item`'s name where it is a `saved` canvas (08
/// Revision 1597).
fn saved_canvas(parse: &Parse, item: &Item<'_>, out: &mut Vec<Diagnostic>) {
    let saved = item.canvas().is_some_and(|c| c.is_saved());
    let Some(name) = item.name().filter(|_| saved) else {
        return;
    };
    out.push(
        Diagnostic::from_catalog_alternative(
            Code::NoSaveRam,
            2,
            parse.span(name.token.start, name.token.end()),
            &[("name", name.text)],
        )
        .expect("08's template, filled with its holes")
        .with_item(format!("canvas {}", name.text)),
    );
}

/// D-NO-SAVE-RAM at each call in `item` of a built-in that reads or
/// writes save memory. The checker records every such call as a built-in
/// (a statement's, an expression's, in a test, a `fn` or a default alike:
/// save_calls_anywhere_in_an_item_count); a user callable so named is
/// D-SHADOWS-BUILTIN's and resolves to its item, a local to itself.
fn save_calls(
    program: &CheckedProgram<'_>,
    file: usize,
    parse: &Parse,
    item: &Item<'_>,
    out: &mut Vec<Diagnostic>,
) {
    let source = item.source_text();
    let label = item_label(item);
    for n in item.syntax().descendants() {
        // `let ok = restore(0)` is an expression's call, its callee a
        // name; `save(0)` a statement's, its callee a place.
        if !matches!(n.kind, NodeKind::CallExpr | NodeKind::CallStmt) {
            continue;
        }
        let call = Node::new(n, source);
        let Some(callee) = call.children().next() else {
            continue;
        };
        if !matches!(callee.kind(), NodeKind::NameRef | NodeKind::Place)
            || !SAVE_CALLS.contains(&callee.text().trim())
        {
            continue;
        }
        if !matches!(
            program.resolutions.get(&NodeKey::of(file, callee)),
            Some(Resolution::Builtin)
        ) {
            continue;
        }
        let (start, end) = call.range();
        out.push(
            Diagnostic::from_catalog_alternative(
                Code::NoSaveRam,
                1,
                parse.span(start, end),
                &[("call", call.text())],
            )
            .expect("08's template, filled with its holes")
            .with_item(label.clone()),
        );
    }
}

/// The item as a diagnostic names it: its keyword and name, `scene S`.
pub(crate) fn item_label(item: &Item<'_>) -> String {
    let keyword = item
        .syntax()
        .significant_tokens()
        .next()
        .map_or("", |t| t.text(item.source_text()));
    match item.name() {
        Some(n) => format!("{keyword} {}", n.text),
        None => keyword.to_owned(),
    }
}
