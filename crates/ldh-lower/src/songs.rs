//! The program's `song` declarations as LIR's [`lir::Song`]s, in
//! declaration order (the typed AST lists assets by name; gotchas
//! 2026-11-13), which hUGEDriver's linking reads (ldh-gb hugedriver.rs),
//! and the `music` statements (04 §7a ▸ Music, Revision 1369), each one
//! `Op::Music` (ldh-gb music.rs). A song as a value is its number, its
//! place among the declarations from 1, one byte as a `sfx` handle is
//! (sfx_handles.rs). In a program with no `song`, `music stop`, `pause`
//! and `rewind` have nothing to act on and lower to nothing, so its code
//! is as it was.

use ldh_ir::ast::Origin;
use ldh_ir::lir::{MusicOp, Op, Operand};
use ldh_ir::{ast, lir};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;

/// Every `song` `p` declares, in declaration order.
pub(crate) fn songs(p: &ast::Program) -> Vec<lir::Song> {
    let mut songs: Vec<&ast::AssetDecl> = p
        .assets
        .iter()
        .filter(|a| a.kind == ast::AssetKind::Song)
        .collect();
    songs.sort_by_key(|a| (a.origin.file, a.origin.span.start));
    songs
        .into_iter()
        .map(|a| lir::Song {
            name: a.name.clone(),
        })
        .collect()
}

/// Reserves hUGEDriver's WRAM in a program with a song (06 ▸ Memory
/// layout, Revision 1430): [`lir::Song::DRIVER_WRAM`] of
/// [`lir::Song::DRIVER_WRAM_BYTES`] at the memory's end, past the state
/// and before the kernels' words, on one side of WRAM's half (ldh-gb pins
/// the driver's section there, as WRAM0 or WRAMX), and moves the end past
/// it. The driver needs no page of its own. A reserve that leaves the
/// stack too little room is refused as an overrun at `at`, the first
/// song's place.
pub(crate) fn place_driver(
    p: &mut lir::Program,
    profile: &ldh_target::Profile,
    at: String,
) -> Result<(), LowerError> {
    if p.songs.is_empty() {
        return Ok(());
    }
    let bytes = lir::Song::DRIVER_WRAM_BYTES;
    let half = crate::statics::Pages::of(profile.ram_page, profile.wram).half;
    let start = crate::statics::off_half(u32::from(p.memory.end), u32::from(bytes), half);
    let limit = u32::from(profile.wram.end()) + 1 - u32::from(profile.stack_bytes);
    if start + u32::from(bytes) > limit {
        return Err(crate::overrun::error(
            crate::overrun::Failed {
                what: "a program whose state and music driver overrun WRAM",
                region: "music driver",
                need: u32::from(bytes),
                start,
                end: u32::from(p.memory.end),
                symbols: &p.memory.symbols,
                at,
            },
            profile,
        ));
    }
    p.memory.symbols.push(lir::Symbol {
        name: lir::Song::DRIVER_WRAM.into(),
        address: start as u16,
        bytes,
    });
    p.memory.end = (start + u32::from(bytes)) as u16;
    Ok(())
}

/// Where `p`'s first `song` is declared, as [`Model::at`] names it.
pub(crate) fn first_at(m: &crate::model::Model<'_>) -> String {
    m.p.assets
        .iter()
        .filter(|a| a.kind == ast::AssetKind::Song)
        .min_by_key(|a| (a.origin.file, a.origin.span.start))
        .map_or_else(String::new, |a| m.at(&a.origin))
}

/// Song `id`'s number: its place among the declared songs, from 1.
pub(crate) fn number(p: &ast::Program, id: ast::AssetId) -> Option<usize> {
    let name = &p.assets[id.index()].name;
    songs(p).iter().position(|s| &s.name == name).map(|i| i + 1)
}

impl Lower<'_> {
    /// Song `id` as a value: its number.
    pub(crate) fn song_value(&self, id: ast::AssetId, o: &Origin) -> Result<Operand, LowerError> {
        let n = number(self.m.p, id)
            .and_then(|n| u8::try_from(n).ok())
            .ok_or_else(|| self.unsupported("a 256th song", o))?;
        Ok(Operand::Imm {
            value: i64::from(n),
            ty: Scalar::U8,
        })
    }

    /// `music e`, `music pause`, `music rewind` or `music stop`.
    pub(crate) fn music_stmt(&mut self, o: &Origin, m: &ast::Music) -> Result<(), LowerError> {
        let op = match m {
            ast::Music::Play(e) => MusicOp::Play(self.expr(e)?),
            _ if songs(self.m.p).is_empty() => return Ok(()),
            ast::Music::Pause => MusicOp::Pause,
            ast::Music::Rewind => MusicOp::Rewind,
            ast::Music::Stop => MusicOp::Stop,
        };
        self.op(o, Op::Music(op));
        Ok(())
    }
}
