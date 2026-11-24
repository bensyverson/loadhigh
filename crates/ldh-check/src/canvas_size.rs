//! D-CANVAS-SIZE (08 Revision 1546; 04 §7 ▸ Canvases ▸ What may be
//! declared): a canvas declared beyond what is possible, at its size, once
//! per cause and scene, in 08's three wordings:
//!
//! - a side that is not a multiple of 8 from 8 to 248 (a `u8` holds the
//!   width), judged on every declaration;
//! - more tiles than the background has left in a scene that names the
//!   canvas, beside that scene's other background tiles (09 ▸ Budgets:
//!   the 256 one background map addresses). A scene names a canvas where
//!   its start or code, an actor it can hold (held.rs's capacity, ldh-ir
//!   spawns.rs), or a callable or default any of those reaches names the
//!   canvas, spelling its name in any position (04 Revision 1661): a
//!   canvas reached only through a handle is not named there, and a
//!   canvas whose handle flows (program state, 04 Revision 1660) is
//!   counted in every scene that names it. The other tiles counted here
//!   are the other canvases the scene names, each its own tiles with no
//!   dedup; a tileset's, a picture's and a font's come from their art
//!   after dedup, which the checker does not read, so `ldh budget --vram`
//!   counts those;
//! - for a `saved` canvas, more bytes, 16 a tile, than one save slot holds:
//!   the stride `save_slots` gives, or with none the first bank less its
//!   header (ldh-ir `sav::Layout::fixed_stride`). Not under `rom: 32k`,
//!   which has no save RAM to hold a slot (save_ram.rs).
//!
//! On the typed AST, which alone knows what each scene can run (what each
//! scene names is ldh-ir's `canvas::Naming`, the executors' own reading,
//! solved once for all scenes); the sides and the `saved` word are read
//! from the declarations.

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{self, AssetId, AssetKind, Link, Program, SceneId};
use ldh_ir::canvas::Naming;
use ldh_ir::sav::{self, Layout};
use ldh_syntax::Parse;
use ldh_syntax::ast::Item;
use ldh_target::RomLayout;

use crate::check_sources::{DEFAULT_TARGET, field_closed, field_value};
use crate::program::CheckedProgram;

/// The widest side a canvas may have: the most a `u8` width holds in
/// whole tiles.
const MAX_SIDE: u32 = 248;

/// A canvas declaration as written.
struct Declared<'a> {
    parse: &'a Parse,
    name: &'a str,
    /// Where its size is written, the place each report stands.
    at: (usize, usize),
    size: Option<(u32, u32)>,
    saved: bool,
}

impl Declared<'_> {
    /// Its tiles, where its sides are ones a canvas may have.
    fn tiles(&self) -> Option<u32> {
        let (w, h) = self.size.filter(|&(w, h)| side_ok(w) && side_ok(h))?;
        Some((w / 8) * (h / 8))
    }

    /// D-CANVAS-SIZE at its size: 08's first wording, or with `also` its
    /// later one of that index.
    fn report(&self, also: Option<usize>, args: &[(&str, &str)]) -> Diagnostic {
        let at = self.parse.span(self.at.0, self.at.1);
        match also {
            None => Diagnostic::from_catalog(Code::CanvasSize, at, args),
            Some(n) => Diagnostic::from_catalog_alternative(Code::CanvasSize, n, at, args),
        }
        .expect("08's template, filled with its holes")
        .with_item(format!("canvas {}", self.name))
    }
}

fn side_ok(n: u32) -> bool {
    (8..=MAX_SIDE).contains(&n) && n.is_multiple_of(8)
}

/// Every D-CANVAS-SIZE of `program`, whose typed AST is `typed`.
pub(crate) fn check(program: &CheckedProgram<'_>, typed: &Program) -> Vec<Diagnostic> {
    let declared = declarations(program.files);
    if declared.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for d in &declared {
        if d.tiles().is_none() {
            let written = d.parse.source()[d.at.0..d.at.1].to_owned();
            out.push(d.report(None, &[("name", d.name), ("size", &written)]));
        }
    }
    // A name declared twice means its first declaration (03).
    let mut first: HashMap<&str, &Declared<'_>> = HashMap::new();
    for d in &declared {
        first.entry(d.name).or_insert(d);
    }
    out.extend(tiles(typed, &first));
    out.extend(saved(program, typed, &declared, &first));
    out
}

/// Each canvas declaration, files in order, each top to bottom.
fn declarations(files: &[Parse]) -> Vec<Declared<'_>> {
    let mut out = Vec::new();
    for parse in files {
        for item in parse.file().items() {
            if let Some(d) = declared(parse, &item) {
                out.push(d);
            }
        }
    }
    out
}

fn declared<'a>(parse: &'a Parse, item: &Item<'a>) -> Option<Declared<'a>> {
    let c = item.canvas()?;
    let name = item.name()?.text;
    let t = c.size_token()?;
    Some(Declared {
        parse,
        name,
        at: (t.start, t.end()),
        size: c.size(),
        saved: c.is_saved(),
    })
}

/// The tile cause: per scene in declaration order, each canvas it names
/// whose tiles pass what the background has left beside the others.
fn tiles(typed: &Program, first: &HashMap<&str, &Declared<'_>>) -> Vec<Diagnostic> {
    // The typed AST's canvases, by id, with their declarations' tiles.
    let canvases: HashMap<AssetId, (&Declared<'_>, u32)> = typed
        .assets
        .iter()
        .enumerate()
        .filter(|(_, a)| a.kind == AssetKind::Canvas)
        .filter_map(|(i, a)| {
            let d = *first.get(a.name.as_str())?;
            Some((AssetId(i as u32), (d, d.tiles()?)))
        })
        .collect();
    if canvases.is_empty() {
        return Vec::new();
    }
    let room = u32::from(DEFAULT_TARGET.profile().vram.tiles_per_map);
    let ids: HashSet<AssetId> = canvases.keys().copied().collect();
    let naming = Naming::new(typed, &ids);
    let mut scenes: Vec<(usize, &ast::SceneDecl)> = typed
        .scenes
        .iter()
        .enumerate()
        .filter(|(_, s)| matches!(s.origin.link, Link::Cst(_)))
        .collect();
    // The typed AST lists scenes by name (project/gotchas.md).
    scenes.sort_by_key(|(_, s)| (s.origin.file.0, s.origin.span.start));
    let mut out = Vec::new();
    for (i, scene) in scenes {
        let named: Vec<AssetId> = naming.named_by(SceneId(i as u32)).collect();
        let all: u32 = named.iter().map(|id| canvases[id].1).sum();
        for id in &named {
            let (d, need) = canvases[id];
            let left = room.saturating_sub(all - need);
            if need > left {
                out.push(d.report(
                    Some(0),
                    &[
                        ("name", d.name),
                        ("need", &need.to_string()),
                        ("scene", &scene.name),
                        ("left", &left.to_string()),
                    ],
                ));
            }
        }
    }
    // Scene by scene: the checker's stable sort by place then puts each
    // canvas's reports together, its scenes in declaration order.
    out
}

/// The save cause: each first declaration of a `saved` canvas whose bytes
/// pass one slot.
fn saved(
    program: &CheckedProgram<'_>,
    typed: &Program,
    declared: &[Declared<'_>],
    first: &HashMap<&str, &Declared<'_>>,
) -> Vec<Diagnostic> {
    if !declared.iter().any(|d| d.saved) {
        return Vec::new();
    }
    let rom = typed.game.as_ref().map_or(RomLayout::default(), |g| g.rom);
    if rom == RomLayout::Plain32k {
        return Vec::new();
    }
    let Some(slot) = slot_bytes(program, typed) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for d in declared {
        let is_first = first.get(d.name).is_some_and(|f| std::ptr::eq(*f, d));
        let Some(tiles) = d.tiles().filter(|_| d.saved && is_first) else {
            continue;
        };
        let bytes = tiles * 16;
        if bytes > u32::from(slot) {
            out.push(d.report(
                Some(1),
                &[
                    ("name", d.name),
                    ("bytes", &grouped(bytes)),
                    ("slot", &grouped(u32::from(slot))),
                ],
            ));
        }
    }
    out
}

/// One save slot's bytes: the first bank past the header divided by the
/// manifest's `save_slots`, or by 1 with none. None where the count is
/// not one D-SAVE-SLOTS accepts, which that rule reports.
fn slot_bytes(program: &CheckedProgram<'_>, typed: &Program) -> Option<u16> {
    let sram = typed
        .game
        .as_ref()
        .and_then(|g| g.sram)
        .unwrap_or(sav::BANK);
    let slots = match crate::save_ram::manifest(program.files) {
        Some((_, game)) => match field_value(&game, "save_slots") {
            Some(value) if field_closed(&game, "save_slots") => {
                let n = crate::expr::parse_int(value.text().trim())?;
                u8::try_from(n).ok().filter(|&n| n > 0)?
            }
            Some(_) => return None,
            None => 1,
        },
        None => 1,
    };
    Layout::fixed_stride(sram, slots)
}

/// `n` with its thousands grouped, as 08 writes a byte count: `3,072`.
fn grouped(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}
