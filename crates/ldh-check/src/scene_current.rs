//! D-SCENE-NOT-CURRENT (03 ▸ Naming a scene's field; rulings ▸ Sixth round
//! 2): outside its scene a scene's field (`Level.won`, and `Level.map`,
//! named under the same rule, 03 ▸ Asset handles) is legal only while that
//! scene is current, and scene fields share the scene union's WRAM, so an
//! actor that names one and can be live in another scene is refused, once
//! per actor and field at the first place it names it, counting the
//! others (rulings ▸ Forty-seventh round 5), naming the first such scene
//! in declaration order.
//!
//! Where a kind can be live is W-PARTS-SHARED's "can hold"
//! (parts_shared.rs ▸ Facts::held, computed once per scene): the kinds a
//! scene's body spawns, its `map NAME`'s legend spawns, and, transitively,
//! what those actors and the procs and tasks any of them calls spawn. A map
//! chosen from a set (`map LEVELS[i]`) is not followed, and a kind no scene
//! holds is not judged, so the rule can be missed there and never fires
//! falsely from a gap. Only an actor's own body is judged: a proc it calls,
//! a test, and another scene's body naming the field are not (question
//! 222).

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Expr, FieldExpr, Item, ItemKind, MapOf, Node, Place, PlaceSeg};

use crate::parts_shared::Facts;
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;
use crate::tile_handles::label;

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

/// D-SCENE-NOT-CURRENT at each place an actor names a field of a scene
/// other than every scene it can be live in.
pub(crate) fn check(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
    // Most programs name no scene's field from an actor: look first.
    let mut uses = Vec::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Actor) {
            let node = Node::new(item.syntax(), item.source_text());
            for d in node.node.descendants() {
                let n = Node::new(d, node.source);
                if let Some((scene, field)) = scene_field(program, file, n) {
                    uses.push((file, item, n, scene, field));
                }
            }
        }
    }
    if uses.is_empty() {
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
    // Once per actor and field, at its first place in source order, the
    // others counted (rulings ▸ Forty-seventh round 5): one change, where
    // the actor is spawned or where the field lives, cures them all.
    let mut causes: Vec<Cause<'_>> = Vec::new();
    let mut index: HashMap<(&str, &str, &str), usize> = HashMap::new();
    for (file, item, n, scene, field) in uses {
        let Some(actor) = item.name().map(|n| n.text) else {
            continue;
        };
        let Some(other) = live
            .get(actor)
            .and_then(|scenes| scenes.iter().find(|s| **s != scene))
        else {
            continue;
        };
        match index.get(&(actor, scene, field)) {
            Some(&i) => causes[i].more += 1,
            None => {
                index.insert((actor, scene, field), causes.len());
                causes.push(Cause {
                    file,
                    item,
                    n,
                    actor,
                    scene,
                    field,
                    other,
                    more: 0,
                });
            }
        }
    }
    causes.into_iter().map(|c| c.diagnostic(program)).collect()
}

/// One actor naming one scene's field: its first place and how many more.
struct Cause<'a> {
    file: usize,
    item: Item<'a>,
    n: Node<'a>,
    actor: &'a str,
    scene: &'a str,
    field: &'a str,
    other: &'a str,
    more: usize,
}

impl Cause<'_> {
    fn diagnostic(&self, program: &CheckedProgram<'_>) -> Diagnostic {
        let (start, end) = self.n.range();
        let named = format!("{}.{}", self.scene, self.field);
        let span = program.files[self.file].span(start, end);
        let args = [
            ("actor", self.actor),
            ("scene", self.other),
            ("field", named.as_str()),
            ("owner", self.scene),
        ];
        let d = if self.more == 0 {
            Diagnostic::from_catalog(Code::SceneNotCurrent, span, &args)
        } else {
            let (more, item) = (more_places(self.more), format!("actor {}", self.actor));
            let mut all = args.to_vec();
            all.extend([("more", more.as_str()), ("item", item.as_str())]);
            Diagnostic::from_catalog_also(Code::SceneNotCurrent, span, &all)
        };
        d.expect("08's template, filled with its holes")
            .with_item(label(&self.item, start))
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
