//! Rulings ▸ Hundred-eighteenth round 1 (question 925 (a), applying
//! question 247 (a)): an array's leaves join the trace, so the layout map
//! places each at its address under the lowering's leaf path
//! (`vars.tracks[0].note`, `vars.piece.patterns[0].parts[1].resting`):
//! a `var`'s, a scene field's and an actor field's, an array of scalars,
//! of records and of unions (whose payload the trace sees through its
//! variant, 06 ▸ Trace format ▸ Unions), nested. What the trace leaves out
//! elsewhere it leaves out in an array too: a reference, a text, a map;
//! and a ring stays untraced.

use ldh_ir::{AddressBase, FieldType, Layout, LayoutItem};
use ldh_tables::Scalar;

use crate::support::lower_text;

const ARRAYS: &str = "game A { target: dmg, edition: 1 }
record Step { note: u8 = 0, len: u8 = 0 }
record Part { steps: Step[2], resting: bool = false }
record Pattern { parts: Part[2], own: bool = false }
record Song { tempo: u8 = 6, lineup: u8[3], patterns: Pattern[2] }
union U { A(x: u8 = 4), B(y: u16 = 0) }
var log: u8[4]
var piece: Song
var spots: v2[2]
var us: U[2]
var q: ring<u8, 4>
actor Hero 8x8 {
  bag: u8[2] = [0, 0]
  every frame { bag[1] += 1 }
}
actor Shot 8x8 { }
var aims: Shot?[2]
scene S {
  grid: i8[3] = [0, 0, 0]
  spawn Hero(pos: (8, 8))
  every frame {
    log[1] += 1
    piece.patterns[1].parts[0].steps[1].note += 1
    grid[2] -= 1
    us[1] = U.B(y: 300)
    q.push(1)
  }
  loop { yield }
}
start S
";

fn layout() -> Layout {
    let p = lower_text("a", ARRAYS).unwrap_or_else(|e| panic!("refused: {e}"));
    ldh_lower::layout_map(&p)
}

/// A placed path, its type, the tag it waits on and its address.
type Placed = (String, FieldType, Option<(String, u8)>, u16);

/// Each placed path, in the layout's order.
fn fields(l: &Layout) -> Vec<Placed> {
    l.items
        .iter()
        .filter_map(|i| match i {
            LayoutItem::Field { path, spec } => Some((
                path.clone(),
                spec.ty.clone(),
                spec.when.as_ref().map(|w| (w.field.clone(), w.is)),
                match spec.address.base {
                    AddressBase::Absolute(a) => a + spec.address.offset as u16,
                    AddressBase::Symbol(_) => 0,
                },
            )),
            _ => None,
        })
        .collect()
}

fn placed(l: &Layout, path: &str) -> bool {
    fields(l).iter().any(|(p, ..)| p == path)
}

fn address(l: &Layout, path: &str) -> u16 {
    fields(l)
        .into_iter()
        .find(|(p, ..)| p == path)
        .unwrap_or_else(|| panic!("{path} not placed"))
        .3
}

#[test]
fn an_array_vars_elements_are_placed_one_after_another() {
    let l = layout();
    for i in 0..4 {
        assert!(placed(&l, &format!("vars.log[{i}]")), "vars.log[{i}]");
    }
    assert!(!placed(&l, "vars.log[4]"));
    assert_eq!(address(&l, "vars.log[3]") - address(&l, "vars.log[0]"), 3);
    for axis in ["x", "y"] {
        assert!(placed(&l, &format!("vars.spots[1].{axis}")), "{axis}");
    }
}

#[test]
fn nested_arrays_of_records_are_placed_by_the_lowerings_leaf_paths() {
    let l = layout();
    for path in [
        "vars.piece.tempo",
        "vars.piece.lineup[2]",
        "vars.piece.patterns[0].own",
        "vars.piece.patterns[0].parts[1].resting",
        "vars.piece.patterns[1].parts[1].steps[1].len",
    ] {
        assert!(placed(&l, path), "{path}");
    }
    // A Step is two bytes, a Part two Steps and a bool: five.
    assert_eq!(
        address(&l, "vars.piece.patterns[0].parts[1].steps[0].note")
            - address(&l, "vars.piece.patterns[0].parts[0].steps[0].note"),
        5
    );
}

#[test]
fn a_scene_fields_and_an_actor_fields_elements_are_placed() {
    let l = layout();
    assert!(placed(&l, "scene_fields.grid[2]"));
    assert!(placed(&l, "actors.Hero[0].bag[1]"));
    let grid = fields(&l)
        .into_iter()
        .find(|(p, ..)| p == "scene_fields.grid[0]")
        .unwrap();
    assert_eq!(grid.1, FieldType::Scalar(Scalar::I8));
}

/// An array of unions: each element's tag, and its payload's fields seen
/// through the variant that tag names, as a union outside an array is.
#[test]
fn an_array_of_unions_places_each_tag_and_its_payload_through_its_variant() {
    let l = layout();
    let f = fields(&l);
    let get = |path: &str| {
        f.iter()
            .find(|(p, ..)| p == path)
            .unwrap_or_else(|| panic!("{path} not placed in {f:?}"))
            .clone()
    };
    assert_eq!(get("vars.us[1]").2, None);
    assert_eq!(get("vars.us[1].x").2, Some(("vars.us[1]".into(), 0)));
    assert_eq!(get("vars.us[1].y").2, Some(("vars.us[1]".into(), 1)));
    // The payload's raw bytes are not compared.
    assert!(
        !f.iter().any(|(p, ..)| p.starts_with("vars.us[1].#")),
        "{f:?}"
    );
}

/// What the trace leaves out of a value it leaves out of an element: a
/// reference; and a ring is still untraced.
#[test]
fn an_array_of_references_and_a_ring_are_not_placed() {
    let l = layout();
    let f = fields(&l);
    assert!(!f.iter().any(|(p, ..)| p.starts_with("vars.aims")), "{f:?}");
    assert!(!f.iter().any(|(p, ..)| p.starts_with("vars.q")), "{f:?}");
}
