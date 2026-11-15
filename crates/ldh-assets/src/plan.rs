//! A game's asset declarations resolved to files, as the manifest gbcli's
//! `assets` op converts (09 ▸ Shared types across the seam): each `sprite`
//! and `tiles` an image named as a project would hold it under `assets/`
//! (`sprites/hero.16x16.png`, which sets a sheet's frame size; `tiles/
//! level.png`), each `fixed` font a font. A declaration without `from`
//! reads `assets/<kind>/<name>.png` (09 ▸ How the language references
//! assets). Paths resolve against the game's folder.
//!
//! The declarations are read from the parse, since the typed AST keeps no
//! file and no sprite size (`AssetDecl::path` is never filled; question
//! 541). A `variable` font is out of this leaf's scope and left out.

use std::path::Path;

use gbcli_protocol::{AssetManifest, ManifestFont, ManifestImage};
use ldh_syntax::Parse;
use ldh_syntax::TokenKind;
use ldh_syntax::ast::ItemKind;

/// The manifest, and which declaration each of its entries is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub manifest: AssetManifest,
    /// Each manifest image's declaration name, in the manifest's order.
    pub images: Vec<String>,
    /// Each manifest font's declaration name, in the manifest's order.
    pub fonts: Vec<String>,
}

impl Plan {
    /// Whether there is nothing to convert.
    pub fn is_empty(&self) -> bool {
        self.images.is_empty() && self.fonts.is_empty()
    }
}

/// The plan for the declarations of `parses`, a game in folder `root`.
pub fn plan(parses: &[Parse], root: &Path) -> Plan {
    let mut plan = Plan::default();
    for parse in parses {
        let file = parse.file();
        for item in file.items() {
            let Some(name) = item.name().map(|n| n.text.to_owned()) else {
                continue;
            };
            let source = item.source_text();
            // Every token, nested ones too: a `dmg "file"` sheet is a node of
            // its own (`SpriteOverride`).
            let tokens: Vec<_> = item
                .syntax()
                .tokens()
                .into_iter()
                .filter(|t| !t.kind.is_trivia())
                .collect();
            let text = |t: &ldh_syntax::Token| t.text(source);
            let string_after = |word: &str| {
                tokens
                    .iter()
                    .position(|t| t.kind != TokenKind::String && text(t) == word)
                    .and_then(|i| tokens.get(i + 1))
                    .filter(|t| t.kind == TokenKind::String)
                    .map(|t| unquote(text(t)))
            };
            let file_of = |dir: &str, ext: &str| {
                let rel =
                    string_after("from").unwrap_or_else(|| format!("assets/{dir}/{name}.{ext}"));
                root.join(rel).display().to_string()
            };
            match item.kind {
                ItemKind::Sprite => {
                    let Some(size) = tokens.iter().find(|t| t.kind == TokenKind::Size) else {
                        continue;
                    };
                    plan.manifest.images.push(ManifestImage {
                        image: format!("sprites/{name}.{}.png", text(size)),
                        file: file_of("sprites", "png"),
                        dmg: string_after("dmg").map(|d| root.join(d).display().to_string()),
                    });
                    plan.images.push(name);
                }
                ItemKind::Tiles => {
                    plan.manifest.images.push(ManifestImage {
                        image: format!("tiles/{name}.png"),
                        file: file_of("tiles", "png"),
                        dmg: None,
                    });
                    plan.images.push(name);
                }
                ItemKind::Font if tokens.iter().any(|t| text(t) == "fixed") => {
                    plan.manifest.fonts.push(ManifestFont {
                        font: format!("fonts/{name}.yaff"),
                        file: file_of("fonts", "yaff"),
                    });
                    plan.fonts.push(name);
                }
                _ => {}
            }
        }
    }
    plan
}

/// A string literal's text without its quotes; its escapes are not read,
/// since a path needs none.
fn unquote(s: &str) -> String {
    s.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(s)
        .to_owned()
}
