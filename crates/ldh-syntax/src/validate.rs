//! The structural checks that follow the parse (02 ▸ Notes on the grammar:
//! "checked, not parsed"). Each needs only the tree of one file, so they
//! live here rather than in ldh-check: a scene setting in an actor, frame
//! lists of unequal length, a target named twice, and bare `map` outside a
//! scene. Each reports every site, not only the first.

use ldh_diag::{Code, Diagnostic, Span};

use crate::Parse;
use crate::ast::{Item, ItemKind, MemberKind};
use crate::error::LineIndex;
use crate::syntax_kind::NodeKind;
use crate::token::Token;

pub(crate) fn validate(file: &str, parse: &Parse) -> Vec<Diagnostic> {
    let source = parse.source();
    let v = Validator {
        file,
        source,
        lines: LineIndex::new(source),
    };
    let mut out = Vec::new();
    let items: Vec<Item> = parse.file().items().collect();
    // An item with a syntax error in it is not checked: its tree is a
    // recovery's guess, and a count or placement read from it could be wrong.
    // The item runs to where the next one starts, since what recovery skipped
    // after an error lies outside the item's node (an Error node beside it).
    // The parse's errors are in order of where they start (lib.rs `parse`),
    // so each item looks up its first error rather than scanning them all,
    // which cost items times errors (review rv15 M1).
    let start = |item: &Item| item.syntax().first_token().map(|t| t.start);
    let errors = parse.errors();
    let broken = |i: usize| {
        let Some(a) = start(&items[i]) else {
            return true;
        };
        let b = items[i + 1..].iter().find_map(start).unwrap_or(usize::MAX);
        let first = errors.partition_point(|e| e.primary.start < a);
        errors.get(first).is_some_and(|e| e.primary.start < b)
    };
    for item in (0..items.len()).filter(|&i| !broken(i)).map(|i| &items[i]) {
        match item.kind {
            ItemKind::Actor => v.scene_settings_in_actor(item, &mut out),
            ItemKind::Animtiles => v.unequal_lists(item, &mut out),
            ItemKind::Asm => v.asm_target_twice(item, &mut out),
            ItemKind::Sprite => v.sprite_target_twice(item, &mut out),
            _ => {}
        }
        if item.kind != ItemKind::Scene {
            v.map_outside_scene(item, &mut out);
        }
    }
    out
}

struct Validator<'a> {
    file: &'a str,
    source: &'a str,
    lines: LineIndex,
}

/// The longest frame list D-ANIMTILES-UNEQUAL-LISTS's suggestion writes.
const MAX_COMMON: usize = 32;

/// The greatest common divisor of `a` and `b`.
fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

impl Validator<'_> {
    fn span(&self, t: Token) -> Span {
        self.lines.span(self.file, self.source, t.start, t.end())
    }

    fn name<'b>(&self, item: &Item<'b>) -> &'b str {
        item.name().map_or("", |n| n.text)
    }

    /// `map`, `hud` and `messages` parse in any owner body; in an actor each
    /// is D-SCENE-SETTING-IN-ACTOR (rulings ▸ Twelfth round 19).
    fn scene_settings_in_actor(&self, actor: &Item, out: &mut Vec<Diagnostic>) {
        for m in actor.members() {
            let MemberKind::SceneSetting(_) = m.kind else {
                continue;
            };
            let Some(first) = m.node.first_token() else {
                continue;
            };
            let setting = m.node.text(self.source);
            let d = Diagnostic::from_catalog(
                Code::SceneSettingInActor,
                self.span(first),
                &[("setting", setting), ("actor", self.name(actor))],
            )
            .expect("08's template");
            out.push(d);
        }
    }

    /// Every list of one `animtiles` steps on the same tick, so each needs
    /// as many frames as the first (rulings ▸ Twelfth round 26).
    fn unequal_lists(&self, item: &Item, out: &mut Vec<Diagnostic>) {
        let lists = item.frame_lists();
        let Some((_, first)) = lists.first() else {
            return;
        };
        let common = self.common_lists(&lists);
        for (node, names) in &lists[1..] {
            let (Some(open), Some(a), Some(b)) = (node.first_token(), first.first(), names.first())
            else {
                continue;
            };
            if names.len() == first.len() {
                continue;
            }
            let (a_n, b_n) = (first.len().to_string(), names.len().to_string());
            let d = Diagnostic::from_catalog(
                Code::AnimtilesUnequalLists,
                self.span(open),
                &[
                    ("name", self.name(item)),
                    ("a_head", a.text),
                    ("a_n", &a_n),
                    ("b_head", b.text),
                    ("b_n", &b_n),
                ],
            )
            .expect("08's template");
            let d = common
                .iter()
                .try_fold(d.clone(), |d, (span, old, new)| {
                    d.with_suggestion(span.clone(), old.clone(), new.clone())
                })
                .unwrap_or(d);
            out.push(d);
        }
    }

    /// The edits that write every list of `lists` out to their common
    /// length, each repeated as it cycles, `(a, b)` beside `(c, d, e)`
    /// giving `(a, b, a, b, a, b)` and `(c, d, e, c, d, e)`: each list then
    /// shows its frames in the order it did, all stepping together, and
    /// spends more ROM on frames, so a suggestion (diagnostics audit ▸
    /// Part 1). None past [`MAX_COMMON`] frames, where the author is
    /// better served by two declarations.
    fn common_lists(
        &self,
        lists: &[(&crate::SyntaxNode, Vec<crate::ast::Name<'_>>)],
    ) -> Vec<(Span, String, String)> {
        let common = lists
            .iter()
            .map(|(_, names)| names.len())
            .try_fold(1usize, |l, n| (n > 0).then(|| l / gcd(l, n) * n));
        let Some(common) = common.filter(|&n| n <= MAX_COMMON) else {
            return Vec::new();
        };
        let mut edits = Vec::new();
        for (node, names) in lists {
            let (Some(open), Some(close)) = (node.first_token(), node.last_token()) else {
                return Vec::new();
            };
            if names.len() == common {
                continue;
            }
            let written: Vec<&str> = names.iter().map(|n| n.text).cycle().take(common).collect();
            let (start, end) = (open.start, close.end());
            edits.push((
                self.lines.span(self.file, self.source, start, end),
                self.source[start..end].to_owned(),
                format!("({})", written.join(", ")),
            ));
        }
        edits
    }

    /// One raw body per target (08 ▸ D-ASM-TARGET-TWICE).
    fn asm_target_twice(&self, item: &Item, out: &mut Vec<Diagnostic>) {
        let targets = item.asm_targets();
        let kind = item
            .syntax()
            .significant_tokens()
            .nth(1)
            .map_or("", |t| t.text(self.source));
        for (i, t) in targets.iter().enumerate() {
            let Some(first) = targets[..i].iter().find(|f| f.text == t.text) else {
                continue;
            };
            let line = self.span(first.token).line;
            out.push(
                Diagnostic::new(
                    Code::AsmTargetTwice,
                    self.span(t.token),
                    format!(
                        "asm {kind} {} has two {} bodies (the first at line {line})",
                        self.name(item),
                        t.text
                    ),
                )
                .with_remedy("delete one, or tag it for its own target"),
            );
        }
    }

    /// One override per target (08 ▸ D-SPRITE-TARGET-TWICE).
    fn sprite_target_twice(&self, item: &Item, out: &mut Vec<Diagnostic>) {
        let overrides = item.sprite_overrides();
        for (i, (t, file)) in overrides.iter().enumerate() {
            let Some((_, first_file)) = overrides[..i].iter().find(|(f, _)| f.text == t.text)
            else {
                continue;
            };
            let paths = format!("{first_file}, {file}");
            let d = Diagnostic::from_catalog(
                Code::SpriteTargetTwice,
                self.span(t.token),
                &[
                    ("sprite", self.name(item)),
                    ("target", t.text),
                    ("paths", &paths),
                ],
            )
            .expect("08's template");
            out.push(d);
        }
    }

    /// Bare `map` is the current scene's map, so outside a scene's body it
    /// names nothing (03 ▸ Asset handles; rulings ▸ Twelfth round 3).
    fn map_outside_scene(&self, item: &Item, out: &mut Vec<Diagnostic>) {
        let keyword = item
            .syntax()
            .first_token()
            .map_or("", |t| t.text(self.source));
        let owner = format!("{keyword} {}", self.name(item));
        for node in item.syntax().descendants() {
            if node.kind != NodeKind::SceneMap {
                continue;
            }
            let Some(t) = node.first_token() else {
                continue;
            };
            let d = Diagnostic::from_catalog(
                Code::MapOutsideScene,
                self.span(t),
                &[("owner", owner.trim_end())],
            )
            .expect("08's template");
            out.push(d);
        }
    }
}
