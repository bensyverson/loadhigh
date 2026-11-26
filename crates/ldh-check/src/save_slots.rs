//! D-SAVE-SLOTS (rulings ▸ Hundred-ninth round 1; question 770 (b); 05 ▸
//! Save/SRAM; 08 Revision 1710): the manifest's `save_slots: N` fixes the
//! save RAM's slot count, each slot the first bank past the header divided
//! by N, so a rebuild that keeps N keeps every slot where it was. Refused
//! at the setting's value: a count outside 1 to 255, and a saved set whose
//! records and end tag pass the stride. The saved set is every `saved`
//! var's record and every `saved` canvas's, the one list both executors
//! write (ldh-interp save.rs, ldh-lower saves.rs). With no `save_slots`
//! the build derives the count from that set (`sav::Layout::new`), so the
//! set must fit one slot of the first bank, refused at the game's name.
//! The sizes are ldh-ir's own (`sav::image_len`, `sav::Layout`,
//! `canvas::canvases`), so the checker's stride is the one both executors
//! lay out; a var with no record (a text, which the interpreter keeps
//! beside the image) counts nothing, and neither does a canvas whose size
//! D-CANVAS-SIZE refuses, nor one that alone passes a slot, which
//! D-CANVAS-SIZE reports in its own words. On the typed AST, which alone
//! holds every saved var's type; not under `rom: 32k`, whose saving
//! D-NO-SAVE-RAM refuses.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{Mutability, Program};
use ldh_ir::sav::{self, Layout};
use ldh_target::RomLayout;

use crate::check_sources::{field_closed, field_value};
use crate::program::CheckedProgram;

/// The remedy where a saved canvas is in the set.
const WITH_CANVASES: &str = "save fewer or smaller vars or canvases";

/// Whether `c`'s declared sides are ones a canvas may have (D-CANVAS-SIZE:
/// a multiple of 8 from 8 to 248), the one reading of `canvases` being
/// lenient about a side that is not a multiple.
fn possible_size(typed: &Program, c: &ldh_ir::canvas::Canvas) -> bool {
    let ldh_ir::ast::AssetData::Canvas { size, .. } = typed.assets[c.asset.0 as usize].data else {
        return false;
    };
    [size.width, size.height]
        .iter()
        .all(|&s| (8..=248).contains(&s) && s % 8 == 0)
}

/// The records' value bytes of the `saved` canvases D-CANVAS-SIZE
/// accepts alone in a slot of `slot` bytes, in declaration order.
fn canvas_lens(typed: &Program, slot: u16) -> Vec<u16> {
    if !typed
        .assets
        .iter()
        .any(|a| matches!(a.data, ldh_ir::ast::AssetData::Canvas { saved: true, .. }))
    {
        return Vec::new();
    }
    let set = ldh_ir::canvas::canvases(typed);
    set.list
        .iter()
        .filter(|c| c.saved && possible_size(typed, c))
        .filter_map(|c| u16::try_from(c.bytes()).ok())
        .filter(|&bytes| bytes <= slot)
        .collect()
}

pub(crate) fn check(program: &CheckedProgram<'_>, typed: &Program) -> Option<Diagnostic> {
    let (parse, game) = crate::save_ram::manifest(program.files)?;
    let rom = typed.game.as_ref().map_or(RomLayout::default(), |g| g.rom);
    if rom == RomLayout::Plain32k {
        return None;
    }
    let sram = (typed.game.as_ref())
        .and_then(|g| g.sram)
        .unwrap_or(sav::BANK);
    let label = format!("game {}", game.name().map_or("", |n| n.text));
    let Some(value) = field_value(&game, "save_slots") else {
        return derived(parse, &game, typed, sram, label);
    };
    if !field_closed(&game, "save_slots") {
        return None;
    }
    let written = value.text().trim();
    let (start, end) = value.range();
    let at = parse.span(start, end);
    let count = crate::expr::parse_int(written)
        .and_then(|n| u8::try_from(n).ok())
        .filter(|&n| n > 0);
    let stride = Layout::fixed_stride(sram, count.unwrap_or(1));
    let vars = var_lens(typed);
    let canvases = stride.map_or_else(Vec::new, |s| canvas_lens(typed, s));
    let lens: Vec<u16> = vars.iter().chain(&canvases).copied().collect();
    let most = Layout::most_slots(sram, &lens).to_string();
    let remedy = |d: Diagnostic| {
        let d = d.with_item(label.clone());
        match (canvases.is_empty(), most.as_str()) {
            (true, _) => d,
            (false, "0") => d.with_remedy(WITH_CANVASES),
            (false, m) => {
                d.with_remedy(format!("write save_slots as 1 to {m}, or {WITH_CANVASES}"))
            }
        }
    };
    let Some(slots) = count else {
        let d = Diagnostic::from_catalog_alternative(
            Code::SaveSlots,
            0,
            at,
            &[("value", written), ("most", &most)],
        );
        return Some(remedy(d.expect("08's template, filled with its holes")));
    };
    let stride = stride?;
    let need = Layout::used(&lens)?;
    if need <= stride {
        return None;
    }
    let args = [
        ("slots", slots.to_string()),
        ("stride", stride.to_string()),
        ("need", need.to_string()),
        ("most", most.clone()),
    ];
    let args: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let d = if canvases.is_empty() {
        Diagnostic::from_catalog(Code::SaveSlots, at, &args)
    } else {
        Diagnostic::from_catalog_alternative(Code::SaveSlots, 1, at, &args)
    };
    Some(remedy(d.expect("08's template, filled with its holes")))
}

/// With no `save_slots`, the build derives the slot count from the saved
/// set (`Layout::new`), which must fit one slot; refused at the game's
/// name, where the count would be written.
fn derived(
    parse: &ldh_syntax::Parse,
    game: &ldh_syntax::ast::Item<'_>,
    typed: &Program,
    sram: u32,
    label: String,
) -> Option<Diagnostic> {
    let stride = Layout::fixed_stride(sram, 1)?;
    let lens: Vec<u16> = var_lens(typed)
        .into_iter()
        .chain(canvas_lens(typed, stride))
        .collect();
    let need = Layout::used(&lens)?;
    if need <= stride {
        return None;
    }
    let token = game.name()?.token;
    let at = parse.span(token.start, token.end());
    let d = Diagnostic::from_catalog_alternative(
        Code::SaveSlots,
        2,
        at,
        &[
            ("need", &need.to_string()),
            ("stride", &stride.to_string()),
            ("most", "0"),
        ],
    );
    Some(
        d.expect("08's template, filled with its holes")
            .with_remedy(WITH_CANVASES)
            .with_item(label),
    )
}

/// The value bytes of each `saved` var's record, in declaration order.
fn var_lens(typed: &Program) -> Vec<u16> {
    (typed.globals.iter())
        .filter(|g| g.saved && g.mutability == Mutability::Var)
        .filter_map(|g| sav::image_len(typed, &g.ty).ok())
        .collect()
}
