//! D-SAVE-SLOTS (rulings ▸ Hundred-ninth round 1; question 770 (b); 05 ▸
//! Save/SRAM): the manifest's `save_slots: N` fixes the save RAM's slot
//! count, each slot the first bank past the header divided by N, so a
//! rebuild that keeps N keeps every slot where it was. Refused at the
//! setting's value: a count outside 1 to 255, and a saved set whose
//! records and end tag pass the stride. The sizes are ldh-ir's own
//! (`sav::image_len`, `sav::Layout`), so the checker's stride is the one
//! both executors lay out; a var with no record (a text, which the
//! interpreter keeps beside the image) counts nothing. On the typed AST,
//! which alone holds every saved var's type; not under `rom: 32k`, whose
//! saving D-NO-SAVE-RAM refuses.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{Mutability, Program};
use ldh_ir::sav::{self, Layout};
use ldh_target::RomLayout;

use crate::check_sources::{field_closed, field_value};
use crate::program::CheckedProgram;

pub(crate) fn check(program: &CheckedProgram<'_>, typed: &Program) -> Option<Diagnostic> {
    let (parse, game) = crate::save_ram::manifest(program.files)?;
    let value = field_value(&game, "save_slots")?;
    if !field_closed(&game, "save_slots") {
        return None;
    }
    let rom = typed.game.as_ref().map_or(RomLayout::default(), |g| g.rom);
    if rom == RomLayout::Plain32k {
        return None;
    }
    let sram = (typed.game.as_ref())
        .and_then(|g| g.sram)
        .unwrap_or(sav::BANK);
    let lens: Vec<u16> = (typed.globals.iter())
        .filter(|g| g.saved && g.mutability == Mutability::Var)
        .filter_map(|g| sav::image_len(typed, &g.ty).ok())
        .collect();
    let most = Layout::most_slots(sram, &lens).to_string();
    let written = value.text().trim();
    let (start, end) = value.range();
    let at = parse.span(start, end);
    let label = format!("game {}", game.name().map_or("", |n| n.text));
    let count = crate::expr::parse_int(written)
        .and_then(|n| u8::try_from(n).ok())
        .filter(|&n| n > 0);
    let Some(slots) = count else {
        let d = Diagnostic::from_catalog_alternative(
            Code::SaveSlots,
            0,
            at,
            &[("value", written), ("most", &most)],
        );
        return Some(
            d.expect("08's template, filled with its holes")
                .with_item(label),
        );
    };
    let stride = Layout::fixed_stride(sram, slots)?;
    let need = Layout::used(&lens)?;
    if need <= stride {
        return None;
    }
    let d = Diagnostic::from_catalog(
        Code::SaveSlots,
        at,
        &[
            ("slots", &slots.to_string()),
            ("stride", &stride.to_string()),
            ("need", &need.to_string()),
            ("most", &most),
        ],
    );
    Some(
        d.expect("08's template, filled with its holes")
            .with_item(label),
    )
}
