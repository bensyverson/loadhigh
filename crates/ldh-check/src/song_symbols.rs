//! D-SONG-SYMBOL (08 Revision 1389; review rv245 F1): gbcli's song source
//! exports a song's descriptor and two constants beside it (ldh-ir's
//! `Song::symbols_of`), so song `a` defines `song_a_TIMER`, song
//! `a_TIMER`'s descriptor, and rgblink would stop the build on the symbol
//! defined twice. Each song is judged in declaration order against the
//! songs before it, at its name, the other song labeled; two songs of one
//! name are the duplicate name's alone.

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{AssetDecl, AssetKind, Program, declaration_order};
use ldh_ir::lir::Song;

use crate::palette_labels::name_span;
use crate::program::CheckedProgram;

pub(crate) fn check(program: &CheckedProgram<'_>, typed: &Program) -> Vec<Diagnostic> {
    let songs: Vec<_> = declaration_order(typed)
        .into_iter()
        .filter(|a| a.kind == AssetKind::Song)
        .collect();
    // Each symbol a song before defines, with that song.
    let mut defined: HashMap<String, &AssetDecl> = HashMap::new();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for song in songs {
        if !seen.insert(song.name.as_str()) {
            continue;
        }
        let symbols = Song::symbols_of(&song.name);
        let met = symbols
            .iter()
            .find_map(|s| defined.get(s.as_str()).map(|&other| (s, other)));
        if let Some((symbol, other)) = met
            && let Some(at) = name_span(program, song)
        {
            let mut d = Diagnostic::from_catalog(
                Code::SongSymbol,
                at,
                &[
                    ("name", &song.name),
                    ("symbol", symbol),
                    ("other", &other.name),
                ],
            )
            .expect("08's template, filled with its holes")
            .with_item(format!("song {}", song.name));
            if let Some(span) = name_span(program, other) {
                d = d.with_label(span, format!("song {} defines {symbol}", other.name));
            }
            out.push(d);
        }
        for s in symbols {
            defined.entry(s).or_insert(song);
        }
    }
    out
}
