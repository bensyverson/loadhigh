//! The statements the Core keeps as forms (core_lang/stmt.rs ▸
//! `StmtKind::Form`): `goto`, `cut`, `play`, `music`, `anim`, `text … at`
//! and a test's statements but `set`, read through their CST node, each
//! operand named by the word before it (forms.rs ▸ word_before). Their
//! positions (part 12 ▸ Positions): a text `Exactly(text)`, `at` a pair of
//! tile coordinates, `speed` and a test's frame counts `Unsigned`, a test's
//! conditions `Bool`.

use ldh_ir::ast::{
    AnimIx, AssetKind, Layer, Mask, Music, SceneId, Seamless, StmtKind as SK, TestStmt, TextStmt,
    Type,
};
use ldh_syntax::TokenKind;
use ldh_syntax::ast::{Node, StmtKind as Syn};

use super::super::resolve::Res;
use super::super::stmt::{Block, played_name, played_origin};
use super::super::tree::{Expr, Ident};
use super::stmts::parser;
use super::{Elab, Reported, Site, Val, Want};
use crate::symbols::Def;

impl<'a> Elab<'a, '_> {
    #[inline(never)]
    pub(super) fn form_stmt(
        &mut self,
        node: Node<'a>,
        operands: &[Expr<'a>],
        blocks: &[Block<'a>],
    ) -> Result<SK, Reported> {
        let at = self.form_origin(node);
        let words: Vec<Ident<'a>> = node.words().map(Ident::of).collect();
        let word = |i: usize| words.get(i).map_or("", |w| w.text);
        match Syn::of(node.kind()) {
            Some(Syn::Goto) => {
                let scene = self.scene_named(word(1), at)?;
                let seamless = node.has_word("seamless").then(|| Seamless {
                    fade: fade_count(node),
                });
                Ok(SK::Goto { scene, seamless })
            }
            Some(Syn::Cut) => {
                let fade = fade_count(node);
                let body = blocks.first().ok_or_else(parser)?;
                Ok(SK::Cut {
                    fade,
                    body: self.block(body),
                })
            }
            Some(Syn::Play) => self.played(node, AssetKind::Sfx, at).map(SK::Play),
            Some(Syn::Music) => match word(1) {
                "stop" => Ok(SK::Music(Music::Stop)),
                "pause" => Ok(SK::Music(Music::Pause)),
                "rewind" => Ok(SK::Music(Music::Rewind)),
                _ => self
                    .played(node, AssetKind::Song, at)
                    .map(|e| SK::Music(Music::Play(e))),
            },
            Some(Syn::Anim) => match word(1) {
                "none" => Ok(SK::Anim(None)),
                n => match self.anim_ix(n) {
                    Some(ix) => Ok(SK::Anim(Some(ix))),
                    None => Err(self.elsewhere(at, "anim of a name the sprite lacks")),
                },
            },
            Some(Syn::Text) => self.text_stmt(node, operands).map(SK::Text),
            Some(Syn::Test) => self.test_form(node, &words, operands).map(SK::Test),
            _ => Err(self.defect(at, format!("not yet elaborated: the statement {}", word(0)))),
        }
    }

    /// The handle a `play` (`kind` `sfx`) or `music` (`song`) form plays: a
    /// sound's or song's name, or a local, parameter, field or global
    /// holding one (09 ▸ Handles are run-time values). A name of anything
    /// else is today's checker's (asset_names.rs: D-UNKNOWN-NAME, or a
    /// mismatch naming what it names), so it is reported there alone.
    fn played(
        &mut self,
        node: Node<'a>,
        kind: AssetKind,
        at: ldh_ir::ast::Origin,
    ) -> Result<ldh_ir::ast::Expr, Reported> {
        let what = match kind {
            AssetKind::Sfx => "play of a name that is no sound",
            _ => "music of a name that is no song",
        };
        let name = played_name(node).ok_or_else(parser)?;
        let origin = played_origin(self.frame.file, name);
        let value = matches!(
            self.names.by_origin.get(&origin),
            Some(
                Res::Local(_)
                    | Res::Param(_)
                    | Res::OwnerField
                    | Res::Item(Def::Var | Def::Const | Def::Asset(_) | Def::Imported)
            )
        );
        let want = Type::Asset(kind);
        let place = if kind == AssetKind::Sfx {
            "play"
        } else {
            "music"
        };
        let wanted = self.decls.name(&want);
        let remedy = format!("write a value of {wanted}, or change the declaration");
        let wording = (wanted.as_str(), place, remedy.as_str());
        let item = matches!(
            self.names.by_origin.get(&origin),
            Some(Res::Item(Def::Asset(_)))
        );
        let got = if value {
            match self.name(name.text, origin) {
                Val::Typed(e) if e.ty == want => {
                    if item && kind == AssetKind::Sfx {
                        self.tone_on_owned_voice(name.text, at);
                    }
                    return Ok(e);
                }
                Val::Unknown { why, .. } => return Err(why),
                Val::Typed(e) => Some(e.ty),
                _ => return Err(self.elsewhere(at, what)),
            }
        } else if self.names.by_origin.contains_key(&origin) {
            None
        } else {
            return Err(self.elsewhere(at, what));
        };
        match self.wrong_kind_rule((origin, name.text), got.as_ref(), wording) {
            Some(why) => Err(why),
            None => Err(self.elsewhere(at, what)),
        }
    }

    fn scene_named(&mut self, name: &str, at: ldh_ir::ast::Origin) -> Result<SceneId, Reported> {
        match self.decls.scenes.id(name) {
            Some(s) => Ok(SceneId(s)),
            None => Err(self.elsewhere(at, "goto of a name that is no scene")),
        }
    }

    /// Animation `name` of the frame's actor's sprite, by its index among
    /// the sprite's animations in name order (program.rs ▸ assets).
    pub(super) fn anim_ix(&self, name: &str) -> Option<AnimIx> {
        let Some(ldh_ir::ast::Owner::Kind(k)) = self.frame.owner else {
            return None;
        };
        let sprite = self
            .decls
            .syms
            .kinds
            .get(self.decls.kinds.name(k.0))?
            .sprite?;
        self.decls.member_index.anim(sprite, name)
    }

    /// `text e at (x, y)` and its options.
    fn text_stmt(&mut self, node: Node<'a>, operands: &[Expr<'a>]) -> Result<TextStmt, Reported> {
        let text = self.operand_after(operands, &["text"]).ok_or_else(parser)?;
        let text = self.shown(text, "text");
        let pos = self.position(node, operands);
        let speed = self.speed(node, operands);
        let words: Vec<&str> = node.words().map(|w| w.text).collect();
        let after = |w: &str| {
            words
                .iter()
                .position(|x| *x == w)
                .and_then(|i| words.get(i + 1))
                .copied()
        };
        let layer = match after("on") {
            Some("bg") => Some(Layer::Bg),
            Some("fixed") => Some(Layer::Fixed),
            _ => None,
        };
        let font_word = node
            .words()
            .skip_while(|w| w.text != "font")
            .nth(1)
            .map(Ident::of);
        let font = match font_word {
            Some(w) => match self.font_named(w, ldh_ir::ast::FileId(self.frame.file))? {
                Some(a) => Some(a),
                None => {
                    return Err(self.elsewhere(self.form_origin(node), "a font that is no font"));
                }
            },
            None => None,
        };
        let (x, y) = pos?;
        let text = text?;
        self.text_bounds(&text, &x, &y)?;
        self.text_fixed_row(&text, &x, &y, layer)?;
        let speed = speed?;
        self.text_font_rules(&super::font_rules::TextParts {
            node,
            text: &text,
            x: &x,
            y: &y,
            layer,
            font: font_word.map(|w| w.text),
            speed: speed.as_ref(),
        })?;
        Ok(TextStmt {
            text,
            x,
            y,
            layer,
            font,
            speed,
        })
    }

    /// The font `word` names in file `file` (05 ▸ Text and font), or None
    /// when it names something else; D-UNKNOWN-NAME at it when it names
    /// nothing (rulings ▸ Sixty-fourth round 2).
    pub(super) fn font_named(
        &mut self,
        word: Ident<'_>,
        file: ldh_ir::ast::FileId,
    ) -> Result<Option<ldh_ir::ast::AssetId>, Reported> {
        if self.decls.syms.def(word.text).is_none() {
            let at = ldh_ir::ast::Origin::hidden(file, word.span, ldh_ir::ast::Hidden::Implied);
            let d = self.catalog_also(ldh_diag::Code::UnknownName, at, &[("name", word.text)]);
            return Err(self.report(d));
        }
        Ok(match self.decls.asset(word.text) {
            Some((a, ldh_ir::ast::AssetKind::Font)) => Some(a),
            _ => None,
        })
    }

    /// A count of frames in a test (07: `Unsigned`).
    fn frames(&mut self, e: Option<&Expr<'a>>, of: &str) -> Result<ldh_ir::ast::Expr, Reported> {
        let e = e.ok_or_else(parser)?;
        self.checked(e, Want::Unsigned(Site::count(of)))
    }

    fn test_form(
        &mut self,
        node: Node<'a>,
        words: &[Ident<'a>],
        operands: &[Expr<'a>],
    ) -> Result<TestStmt, Reported> {
        let at = self.form_origin(node);
        let first = words.first().map_or("", |w| w.text);
        match first {
            "press" => {
                let mut out = Vec::new();
                for b in &words[1..] {
                    out.push(self.button_named(*b)?);
                }
                Ok(TestStmt::Press(out))
            }
            "release" => {
                let b = words.get(1).copied().ok_or_else(parser)?;
                Ok(TestStmt::Release(self.button_named(b)?))
            }
            "hold" => {
                let b = words.get(1).copied().ok_or_else(parser)?;
                let button = self.button_named(b)?;
                if node.has_word("until") {
                    let cond = self.operand_after(operands, &["until"]).ok_or_else(parser);
                    let cond = cond.and_then(|c| self.condition(c, "hold … until"));
                    let within = self.frames(self.operand_after(operands, &["within"]), "within");
                    Ok(TestStmt::HoldUntil {
                        button,
                        cond: cond?,
                        within: within?,
                    })
                } else {
                    let frames =
                        self.frames(self.operand_after(operands, &["for"]), "hold … for")?;
                    Ok(TestStmt::HoldFor { button, frames })
                }
            }
            "tick" => Ok(TestStmt::Tick(self.frames(operands.first(), "tick")?)),
            "expect" if node.has_word("within") => {
                let frames =
                    self.frames(self.operand_after(operands, &["within"]), "expect within");
                let cond = operands.get(1).ok_or_else(parser);
                let cond = cond.and_then(|c| self.condition(c, "expect within"));
                Ok(TestStmt::ExpectWithin {
                    frames: frames?,
                    cond: cond?,
                })
            }
            "expect" => {
                let c = operands.first().ok_or_else(parser)?;
                Ok(TestStmt::Expect(self.condition(c, "expect")?))
            }
            "screen" => {
                let path = token_string(node);
                let masks = words[1..]
                    .iter()
                    .filter(|w| w.text != "masking")
                    .map(|w| match w.text {
                        "hud" => Mask::Hud,
                        n => Mask::Named(n.to_owned()),
                    })
                    .collect();
                Ok(TestStmt::Screen { path, masks })
            }
            // The parser takes `seed`'s integer and `sav`'s and `screen`'s
            // strings as tokens, not expressions, so no operand holds them.
            "seed" => match token_of(node, TokenKind::Int).map(crate::expr::parse_int) {
                Some(Some(0)) => Err(self.test_seed_zero(node)),
                Some(Some(n)) => match u16::try_from(n) {
                    Ok(n) => Ok(TestStmt::Seed(n)),
                    Err(_) => Err(self.seed_past_u16(node, at)),
                },
                // An integer past what any integer holds (review rv63 F9).
                Some(None) => Err(self.seed_past_u16(node, at)),
                None => Err(parser()),
            },
            "sav" => {
                let path = token_string(node);
                match self.sav_absolute(node, &path) {
                    Some(r) => Err(r),
                    None => Ok(TestStmt::Sav(path)),
                }
            }
            "power_cycle" => Ok(TestStmt::PowerCycle),
            _ => Err(self.defect(
                at,
                format!("not yet elaborated: the test statement {first}"),
            )),
        }
    }

    /// D-SAV-ABSOLUTE at `node`'s `sav` string, the path `path`, where it
    /// is absolute (rulings ▸ Hundred-twenty-eighth round 4).
    #[inline(never)]
    fn sav_absolute(&mut self, node: Node<'a>, path: &str) -> Option<Reported> {
        let t = node.tokens().find(|t| t.kind == TokenKind::String)?;
        let at = self.token_origin(ldh_ir::ast::Span {
            start: t.start as u32,
            end: t.end() as u32,
        });
        let span = self.span(at.file.0, at.span);
        let d = crate::sav_absolute::diagnostic(span, path)?;
        Some(self.report(d))
    }

    /// D-RNG-SEED-ZERO at a test's `seed 0` (rulings ▸ Seventy-first round
    /// 2), with today's checker's words (test_seed_zero.rs).
    #[inline(never)]
    fn test_seed_zero(&mut self, node: Node<'a>) -> Reported {
        let Some(t) = node.tokens().find(|t| t.kind == TokenKind::Int) else {
            return parser();
        };
        let at = self.token_origin(ldh_ir::ast::Span {
            start: t.start as u32,
            end: t.end() as u32,
        });
        let span = self.span(at.file.0, at.span);
        self.report(crate::test_seed_zero::diagnostic(span, t.text(node.source)))
    }
}

impl<'a> Elab<'a, '_> {
    /// D-LITERAL-RANGE at `node`'s seed, past a `u16`, as today's checker
    /// words it (test_seeds.rs; review rv62 S3).
    fn seed_past_u16(&mut self, node: Node<'a>, at: ldh_ir::ast::Origin) -> Reported {
        let parse = &self.files[at.file.0 as usize];
        match crate::test_seeds::seed_past_u16(parse, node) {
            Some(d) => self.report(d),
            None => self.defect(at, "a seed past a u16 with no diagnostic".to_owned()),
        }
    }

    /// D-LITERAL-RANGE at rng `item`'s seed, past a `u16`, as today's
    /// checker words it (test_seeds.rs; review rv63 F9): the declaration is
    /// refused, so its seed's gap is no defect (program.rs). A seed of 0 is
    /// D-RNG-SEED-ZERO, today's checker's alone.
    pub(super) fn rng_seed_range(
        &mut self,
        item: &super::super::stmt::Item<'a>,
    ) -> Result<(), Reported> {
        let Some(cst) = self.cst_item(item.origin, ldh_syntax::ast::ItemKind::Rng) else {
            return Ok(());
        };
        let parse = &self.files[item.origin.file.0 as usize];
        let Some(d) = crate::test_seeds::rng_seed_past_u16(parse, &cst) else {
            return Ok(());
        };
        self.refused_decls_at
            .insert((item.origin.file, item.origin.span));
        self.label = format!("rng {}", item.name.map_or("", |n| n.text));
        Err(self.report(d))
    }
}

/// The animations of sprite `sprite`, in name order.
pub(super) fn anim_names<'a>(syms: &crate::symbols::Symbols<'a>, sprite: &str) -> Vec<&'a str> {
    let mut out: Vec<&'a str> = syms
        .sprite_looks
        .get(sprite)
        .map(|looks| {
            looks
                .iter()
                .filter(|(_, l)| matches!(l, crate::parts::Look::Anim))
                .map(|(n, _)| *n)
                .collect()
        })
        .unwrap_or_default();
    out.sort_unstable();
    out
}

/// The `fade N` count of a `goto … seamless fade N` or a `cut fade N`, a
/// token the parser keeps in the statement's own node, not an operand;
/// None past a `u16`, which D-COUNT-RANGE refuses.
fn fade_count(node: Node<'_>) -> Option<u16> {
    token_of(node, TokenKind::Int)
        .and_then(crate::expr::parse_int)
        .and_then(|v| u16::try_from(v).ok())
}

/// The text of the node's own first token of `kind`.
fn token_of<'a>(node: Node<'a>, kind: TokenKind) -> Option<&'a str> {
    node.tokens()
        .find(|t| t.kind == kind)
        .map(|t| t.text(node.source))
}

/// The node's own string token's value: its quotes taken off and its
/// escapes read (review rv62 F4: `"dir\\one.sav"` is the path `dir\one.sav`,
/// and `"a\""` ends in a quote).
fn token_string(node: Node<'_>) -> String {
    crate::sav_absolute::value(token_of(node, TokenKind::String).unwrap_or_default())
}
