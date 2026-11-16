//! D-SCENE-NOT-CURRENT (03 ▸ Naming a scene's field; rulings ▸ Sixth round
//! 2, Forty-eighth round 6): outside its scene a scene's field
//! (`Level.won`, and `Level.map`, named under the same rule, 03 ▸ Asset
//! handles) is legal only while that scene is current, and scene fields
//! share the scene union's WRAM, so an actor that names one and can be
//! live in another scene is refused, and so is another scene naming it,
//! outright, since it can never be current there. Once per actor or scene
//! and field, at the first place it names it, counting the others (rulings
//! ▸ Forty-seventh round 5), naming the first such scene in declaration
//! order.
//!
//! A `proc`, `task` or `fn` names the fields its body names and those of
//! the callables it calls (question 222): each caller is judged at its
//! call by the scenes it can run in, the field's place in the callable
//! labeled. Tests stay free, since a test chooses its scene, and a
//! callable no actor or scene calls is not judged. A top-level `var`'s or
//! `let`'s initializer runs at power-on, when no scene is current, so one
//! that names a scene's field, directly or through a callable, is refused
//! outright (rulings ▸ Eighty-eighth round 8, question 523), except in a
//! template's hole, which is read where the template is shown (03 ▸
//! Templates; review rv104 F2), and that template's holes are named by
//! the code that reads it (review rv107 F3; scene_current_calls.rs). A
//! field default is named where it is evaluated: at a construction that
//! leaves its field out, at a top-level `var`'s start, its initializer's
//! or with none its type's (question 558 (b)), at an actor's or a scene's
//! field with no default, which starts at its type's defaults, and at a
//! table's rows, built at compile time, when no scene is current, with the
//! defaults its columns leave out (review rv108 F3, F4).
//!
//! Where a kind can be live is W-PARTS-SHARED's "can hold"
//! (parts_shared.rs ▸ Facts::held, computed once per scene): the kinds a
//! scene's body spawns, its `map NAME`'s legend spawns, and, transitively,
//! what those actors and the procs and tasks any of them calls spawn. A map
//! chosen from a set (`map LEVELS[i]`) is not followed, and a kind no scene
//! holds is not judged, so the rule can be missed there and never fires
//! falsely from a gap.

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Expr, FieldExpr, Item, ItemKind, MapOf, Node, Place, PlaceSeg};

use crate::global_writes::Writes;
use crate::parts_shared::Facts;
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::shown_params::ShownParams;
use crate::start_reach::Defaults;
use crate::symbols::Def;
use crate::tile_handles::label;

#[path = "scene_current_calls.rs"]
mod calls;
use calls::{Named, Uses};

/// The scene and field a node names from outside, `Level.won` as
/// (`Level`, `won`), when its base resolves to a scene that declares the
/// field. A field it does not declare is D-UNKNOWN-NAME's alone (08 style
/// rule 3; review rv21 F5).
fn scene_field<'a>(
    program: &CheckedProgram<'_>,
    file: usize,
    n: Node<'a>,
) -> Option<(&'a str, &'a str)> {
    let is_scene = |at: Node<'_>| {
        program.resolutions.get(&NodeKey::of(file, at)) == Some(&Resolution::Item(Def::Scene))
    };
    let declared = |scene: &str, field: &str| {
        program
            .symbols
            .scenes
            .get(scene)
            .is_some_and(|fs| fs.iter().any(|f| f.name == field))
    };
    match n.kind() {
        NodeKind::Place => {
            let p = Place(n);
            let field = match p.segments().first() {
                Some(PlaceSeg::Field(f)) => f.text,
                _ => return None,
            };
            is_scene(n).then_some(())?;
            let scene = n.words().next()?.text;
            declared(scene, field).then_some((scene, field))
        }
        NodeKind::FieldExpr => {
            let f = FieldExpr(n);
            let Some(Expr::Name(base)) = f.base() else {
                return None;
            };
            is_scene(base.0).then_some(())?;
            let (scene, field) = (base.name()?.text, f.name()?.text);
            declared(scene, field).then_some((scene, field))
        }
        NodeKind::MapOf => {
            let Some(Expr::Name(base)) = MapOf(n).base() else {
                return None;
            };
            is_scene(base.0).then_some(())?;
            Some((base.name()?.text, "map"))
        }
        _ => None,
    }
}

/// D-SCENE-NOT-CURRENT at each actor or scene naming a field of a scene
/// it can run outside of.
pub(crate) fn check<'a>(
    program: &CheckedProgram<'a>,
    defaults: &Defaults<'a>,
    shown: &ShownParams<'a>,
    writes: &Writes<'a>,
) -> Vec<Diagnostic> {
    let uses = Uses::collect(program, defaults, shown, writes);
    if !uses.any() {
        return Vec::new();
    }
    let facts = Facts::collect(program);
    // Each kind's scenes, in declaration order.
    let mut live: HashMap<&str, Vec<&str>> = HashMap::new();
    for parse in program.files {
        for scene in parse.file().items().filter(|i| i.kind == ItemKind::Scene) {
            let Some(name) = scene.name().map(|n| n.text) else {
                continue;
            };
            for kind in facts.held(&scene) {
                live.entry(kind).or_default().push(name);
            }
        }
    }
    // Once per caller and field, at its first place in source order, the
    // others counted (rulings ▸ Forty-seventh round 5): one change, where
    // the actor is spawned or where the field lives, cures them all.
    let mut causes: Vec<Cause<'_>> = Vec::new();
    let mut index: HashMap<(ItemKind, &str, &str, &str), usize> = HashMap::new();
    for u in uses.places() {
        let Some(caller) = u.item.name().map(|n| n.text) else {
            continue;
        };
        let (scene, field) = (u.named.scene, u.named.field);
        let other = match u.item.kind {
            ItemKind::Scene if caller != scene => Other::Current,
            ItemKind::Var if u.item.binding().and_then(|b| b.init()).is_none() => Other::Start,
            ItemKind::Var => Other::Initializer("var"),
            ItemKind::Const => Other::Initializer("let"),
            ItemKind::Table => Other::Table,
            ItemKind::Actor => match live
                .get(caller)
                .and_then(|scenes| scenes.iter().find(|s| **s != scene))
            {
                Some(other) => Other::Spawned(other),
                None => continue,
            },
            _ => continue,
        };
        let key = (u.item.kind, caller, scene, field);
        match index.get(&key) {
            Some(&i) => causes[i].more += 1,
            None => {
                index.insert(key, causes.len());
                causes.push(Cause {
                    file: u.file,
                    item: u.item,
                    at: u.at,
                    caller,
                    named: u.named,
                    other,
                    more: 0,
                });
            }
        }
    }
    causes
        .into_iter()
        .map(|c| c.diagnostic(program, uses.defaults()))
        .collect()
}

/// Where the field does not exist for the caller.
#[derive(Clone, Copy)]
enum Other<'a> {
    /// An actor can be spawned in this scene.
    Spawned(&'a str),
    /// A scene names another's field, which exists only while that one is
    /// current.
    Current,
    /// A top-level `var`'s or `let`'s initializer (its keyword) names one:
    /// it runs at power-on, when no scene is current (question 523).
    Initializer(&'static str),
    /// A top-level `var` with no initializer starts at its type's defaults,
    /// at power-on too (question 558).
    Start,
    /// A table is built at compile time, its rows taking the defaults its
    /// columns leave out (review rv108 F3).
    Table,
}

/// One actor or scene naming one scene's field: its first place and how
/// many more.
struct Cause<'a> {
    file: usize,
    item: Item<'a>,
    at: (usize, usize),
    caller: &'a str,
    named: Named<'a>,
    other: Other<'a>,
    more: usize,
}

impl Cause<'_> {
    fn diagnostic(&self, program: &CheckedProgram<'_>, defaults: &Defaults<'_>) -> Diagnostic {
        let (start, end) = self.at;
        let (scene, field) = (self.named.scene, self.named.field);
        let named = format!("{scene}.{field}");
        let span = program.files[self.file].span(start, end);
        let d = match self.other {
            Other::Spawned(other) => self.spawned(span, other, &named),
            Other::Current | Other::Initializer(_) | Other::Start | Other::Table => {
                // 08's second wording for this code (question 222), with
                // the row's remedy.
                let (who, place) = match self.other {
                    Other::Initializer(word) => {
                        let who = format!("the initializer of {word} {}", self.caller);
                        (who.clone(), who)
                    }
                    Other::Start => {
                        let who = format!("the start of var {}", self.caller);
                        (who.clone(), who)
                    }
                    Other::Table => {
                        let who = format!("table {}", self.caller);
                        (who.clone(), who)
                    }
                    _ => (self.caller.to_owned(), format!("scene {}", self.caller)),
                };
                let mut message =
                    format!("{who} names {named}, which exists only while {scene} is current");
                if self.more > 0 {
                    let more = more_places(self.more);
                    message.push_str(&format!("; and {more} in {place}"));
                }
                let remedy = Code::SceneNotCurrent
                    .remedy_template()
                    .replace("{owner}", scene);
                Diagnostic::new(Code::SceneNotCurrent, span, message).with_remedy(remedy)
            }
        };
        let d = d.with_item(label(&self.item, start));
        match self.named.via {
            Some(via) => {
                let (s, e) = via.at;
                let at = program.files[via.file].span(s, e);
                d.with_label(at, format!("{} names {named}", via.who.describe(defaults)))
            }
            None => d,
        }
    }

    fn spawned(&self, span: ldh_diag::Span, other: &str, named: &str) -> Diagnostic {
        let args = [
            ("actor", self.caller),
            ("scene", other),
            ("field", named),
            ("owner", self.named.scene),
        ];
        let d = if self.more == 0 {
            Diagnostic::from_catalog(Code::SceneNotCurrent, span, &args)
        } else {
            let (more, item) = (more_places(self.more), format!("actor {}", self.caller));
            let mut all = args.to_vec();
            all.extend([("more", more.as_str()), ("item", item.as_str())]);
            Diagnostic::from_catalog_also(Code::SceneNotCurrent, span, &all)
        };
        d.expect("08's template, filled with its holes")
    }
}

/// "1 more place", "2 more places": the others a once-per-cause
/// diagnostic counts (rulings ▸ Forty-seventh round 5).
pub(crate) fn more_places(n: usize) -> String {
    if n == 1 {
        "1 more place".to_owned()
    } else {
        format!("{n} more places")
    }
}
