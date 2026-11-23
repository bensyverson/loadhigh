//! Which bands a scene shows (04 §7 ▸ Raster bands; rulings ▸ Twenty-sixth
//! round 2, Thirty-third round 4, question 70), what a band may move
//! (D-RASTER-TARGET) and its values' type (checker gap audit unit 4).
//!
//! A scene's `raster NAME` names a band declared at the top level; any
//! other name is D-UNKNOWN-NAME, as a `goto` naming no scene is. A scene may
//! name several bands, and several may move one target, but two that give
//! one target a value on the same line are D-RASTER-TARGET-TWICE: the
//! picture would depend on which setting came first. One band named twice
//! is the same code in its second wording, whatever its lines (review rv12
//! L2). A scene whose map is `double` may not show a `show` band,
//! D-SHOW-BESIDE-DOUBLE (04 §7 ▸ The `show` target; rulings ▸
//! Hundred-twenty-eighth round 3): a flip owns LCDC's map bit, which a
//! blank line's write would have to carry.

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{ItemKind, Node};
use ldh_syntax::{NodeKind, Parse, TokenKind};

use crate::expr::parse_int;
use crate::map_types::{Shown, listed_names};
use crate::nearest::closest;
use crate::program::CheckedProgram;
use crate::ty::{IntTy, Ty};

/// A top-level band: what it moves, as written (`scroll.x`), and the lines
/// of each `lines A..B` item, half-open.
struct Band {
    target: String,
    lines: Vec<(i64, i64)>,
}

/// What a band may move, and the type of the value it gives each line:
/// `scroll.x` and `scroll.y` a `u8` that wraps round the background
/// (05-kernel-racer ▸ Wrapping on purpose), `show` a `bool` (open question
/// 79, ruled in rulings ▸ Thirty-fourth round 2).
fn target_type(target: &str) -> Option<Ty> {
    match target {
        "scroll.x" | "scroll.y" => Some(Ty::Int(IntTy::U8)),
        "show" => Some(Ty::Bool),
        _ => None,
    }
}

/// D-TYPE-MISMATCH's remedy for a raster's name indexed: a band holds no
/// values, so a per-line value comes from a table (rulings ▸ Seventy-ninth
/// round 1). Shared with the elaborator (elab/chains.rs).
pub(crate) const INDEXED_REMEDY: &str =
    "a raster band holds no values; index a table instead (CURVE[line], with let CURVE: u8[144])";

/// D-TYPE-MISMATCH's holes for raster `name`, written `written`, indexed:
/// a raster's name is an ordinary top-level name and no array.
pub(crate) fn indexed_holes<'s>(name: &'s str, written: &'s str) -> [(&'static str, String); 4] {
    [
        ("want", "an array".to_owned()),
        ("place", "an index".to_owned()),
        ("got", format!("raster {name}")),
        ("expr", written.to_owned()),
    ]
}

/// The raster diagnostics of every band and scene in the program.
pub(crate) fn check(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
    let bands = bands(program.files);
    let arrays = map_arrays(program.files);
    let mut out = targets(program.files);
    for parse in program.files {
        for scene in parse.file().items().filter(|i| i.kind == ItemKind::Scene) {
            let scene_name = scene.name().map_or("", |n| n.text);
            let label = format!("scene {scene_name}");
            let double = double_map(program, &arrays, &scene);
            // Each setting that names a band: its name and line.
            let mut shown: Vec<(&str, u32)> = Vec::new();
            for setting in scene.raster_settings() {
                let Some(name) = setting.band() else { continue };
                let span = parse.span(name.token.start, name.token.end());
                let line = span.line;
                if !bands.contains_key(name.text) {
                    let near = closest(name.text, bands.keys().copied()).join(", ");
                    out.push(unknown(name.text, &near, span).with_item(label.clone()));
                    continue;
                }
                if let Some((_, at)) = shown.iter().find(|(earlier, _)| *earlier == name.text) {
                    out.push(
                        named_twice(scene_name, name.text, *at, span).with_item(label.clone()),
                    );
                    continue;
                }
                let band = &bands[name.text];
                if let (Some(map), "show") = (double, band.target.as_str()) {
                    let d = Diagnostic::from_catalog(
                        Code::ShowBesideDouble,
                        span.clone(),
                        &[("scene", scene_name), ("band", name.text), ("map", map)],
                    )
                    .expect("08's template, filled with its holes")
                    .with_item(label.clone());
                    out.push(d);
                }
                let clash = shown.iter().find_map(|(earlier, at)| {
                    let other = &bands[earlier];
                    (other.target == band.target)
                        .then(|| shared(&other.lines, &band.lines))
                        .flatten()
                        .map(|lines| (*earlier, *at, lines))
                });
                if let Some((earlier, at, (lo, hi))) = clash {
                    let d = Diagnostic::from_catalog(
                        Code::RasterTargetTwice,
                        span,
                        &[
                            ("scene", scene_name),
                            ("target", &band.target),
                            ("lines", &format!("{lo}..{hi}")),
                            ("first", earlier),
                            ("first_line", &at.to_string()),
                            ("second", name.text),
                            ("second_line", &line.to_string()),
                        ],
                    )
                    .expect("08's template, filled with its holes")
                    .with_item(label.clone());
                    out.push(d);
                }
                shown.push((name.text, line));
            }
        }
    }
    out
}

/// The first `double` map scene `scene` can show: its `map NAME`, or an
/// element of its `map LETARRAY[i]`'s array. None where it shows none.
fn double_map<'a>(
    program: &CheckedProgram<'a>,
    arrays: &HashMap<&'a str, Vec<&'a str>>,
    scene: &ldh_syntax::ast::Item<'a>,
) -> Option<&'a str> {
    let doubles = &program.symbols.double_maps;
    match crate::map_types::scene_shows(scene)? {
        Shown::Map(m) => doubles.contains(m).then_some(m),
        Shown::Element(a) => arrays.get(a)?.iter().copied().find(|m| doubles.contains(m)),
    }
}

/// Every top-level `let` whose value is an array literal of bare names,
/// by name: a scene's `map LETARRAY[i]` shows one of them.
fn map_arrays(files: &[Parse]) -> HashMap<&str, Vec<&str>> {
    let mut out = HashMap::new();
    for parse in files {
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Const) {
            let Some(name) = item.name() else { continue };
            let names = item.binding().and_then(|b| b.init()).and_then(listed_names);
            if let Some(names) = names {
                out.entry(name.text).or_insert(names);
            }
        }
    }
    out
}

/// D-RASTER-TARGET for each band whose target is not one a band may move
/// (04 §7 ▸ Raster bands); a band whose target is missing is a syntax error
/// already.
fn targets(files: &[Parse]) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for parse in files {
        let source = parse.source();
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Raster) {
            let Some(name) = item.name() else { continue };
            let Some(path) = item.syntax().nodes().find(|n| n.kind == NodeKind::Path) else {
                continue;
            };
            let target: String = path.significant_tokens().map(|t| t.text(source)).collect();
            if target.is_empty() || target_type(&target).is_some() {
                continue;
            }
            let (start, end) = Node::new(path, source).range();
            let span = parse.span(start, end);
            let d = Diagnostic::from_catalog(
                Code::RasterTarget,
                span.clone(),
                &[("raster", name.text), ("target", &target)],
            )
            .expect("08's template for D-RASTER-TARGET")
            .with_item(format!("raster {}", name.text));
            // The written text, which may hold blanks the target's
            // tokens do not (`scroll . z`), is the edit's old text.
            let written = &source[start..end];
            let targets = ["scroll.x", "scroll.y", "show"].into_iter();
            out.push(if written == target {
                crate::nearest::with_nearest(d, span, written, targets)
            } else {
                d
            });
        }
    }
    out
}

/// D-RASTER-TARGET-TWICE's second wording: band `band`, first named at
/// `first`, named again at `span` (review rv12 L2), whatever its lines.
fn named_twice(scene: &str, band: &str, first: u32, span: ldh_diag::Span) -> Diagnostic {
    let second = span.line.to_string();
    Diagnostic::from_catalog_also(
        Code::RasterTargetTwice,
        span,
        &[
            ("scene", scene),
            ("band", band),
            ("first_line", &first.to_string()),
            ("second_line", &second),
        ],
    )
    .expect("08's second wording for D-RASTER-TARGET-TWICE")
    .with_remedy(format!("delete one of the two raster {band} settings"))
}

/// D-UNKNOWN-NAME for `name`, with the nearest band names when any is near.
pub(crate) fn unknown(name: &str, nearest: &str, span: ldh_diag::Span) -> Diagnostic {
    let d = if nearest.is_empty() {
        Diagnostic::from_catalog_also(Code::UnknownName, span, &[("name", name)])
    } else {
        Diagnostic::from_catalog(
            Code::UnknownName,
            span,
            &[("name", name), ("nearest", nearest)],
        )
    };
    d.expect("08's template for D-UNKNOWN-NAME")
}

/// The first range of lines two bands both give a value on, if any.
fn shared(a: &[(i64, i64)], b: &[(i64, i64)]) -> Option<(i64, i64)> {
    a.iter()
        .flat_map(|x| b.iter().map(move |y| (x.0.max(y.0), x.1.min(y.1))))
        .filter(|(lo, hi)| lo < hi)
        .min()
}

/// Every top-level band, by name. A band whose lines are not literals
/// (a malformed one, already a syntax error) holds the lines that are.
fn bands(files: &[Parse]) -> HashMap<&str, Band> {
    let mut out = HashMap::new();
    for parse in files {
        let source = parse.source();
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Raster) {
            let Some(name) = item.name() else { continue };
            let node = item.syntax();
            let target = node
                .nodes()
                .find(|n| n.kind == NodeKind::Path)
                .map_or(String::new(), |p| {
                    p.significant_tokens().map(|t| t.text(source)).collect()
                });
            let lines = node
                .nodes()
                .filter(|n| n.kind == NodeKind::Band)
                .filter_map(|b| {
                    let ints: Vec<i64> = b
                        .significant_tokens()
                        .filter(|t| t.kind == TokenKind::Int)
                        .filter_map(|t| parse_int(t.text(source)))
                        .collect();
                    match ints.as_slice() {
                        [lo, hi, ..] => Some((*lo, *hi)),
                        _ => None,
                    }
                })
                .collect();
            out.insert(name.text, Band { target, lines });
        }
    }
    out
}
