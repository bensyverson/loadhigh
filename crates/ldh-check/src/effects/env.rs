//! What every body's walk needs to know about the whole program: the
//! fonts whose `text` waits, the vars `save` and `restore` copy, and the
//! defaults each construction and spawn runs.

use std::collections::HashSet;

use ldh_syntax::ast::ItemKind;

use super::starts::Starts;
use crate::program::CheckedProgram;

pub(crate) struct Env<'a> {
    /// The fonts declared `variable` (02 ▸ Fonts), whose `text` is a
    /// primitive wait (04 §7 ▸ Fonts in text).
    pub variable_fonts: HashSet<&'a str>,
    /// The vars declared `saved` (04 ▸ Power-on).
    pub saved: Vec<String>,
    /// Whether a canvas is declared `saved`: its pixels join the save
    /// record (04 §8).
    pub saved_canvas: bool,
    /// The defaults a construction, a call or a spawn leaves out, each a
    /// body (starts.rs).
    pub starts: Starts<'a>,
}

impl<'a> Env<'a> {
    pub fn of(program: &CheckedProgram<'a>, starts: Starts<'a>) -> Self {
        let mut env = Env {
            variable_fonts: HashSet::new(),
            saved: Vec::new(),
            saved_canvas: false,
            starts,
        };
        for parse in program.files {
            for item in parse.file().items() {
                let words = item.item_words();
                let Some(name) = item.name().map(|n| n.text) else {
                    continue;
                };
                match item.kind {
                    // The width word, never the name (review rv107 F2).
                    ItemKind::Font if item.font_width().is_some_and(|w| w.text == "variable") => {
                        env.variable_fonts.insert(name);
                    }
                    ItemKind::Var if words.iter().any(|w| w.text == "saved") => {
                        env.saved.push(name.to_owned());
                    }
                    ItemKind::Canvas if item.canvas().is_some_and(|c| c.is_saved()) => {
                        env.saved_canvas = true;
                    }
                    _ => {}
                }
            }
        }
        env
    }
}
