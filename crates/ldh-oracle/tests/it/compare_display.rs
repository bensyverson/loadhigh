//! Comparison of what the platformer's layout adds, gbcli-free: `display`
//! (compared, an `empty` field by emptiness alone), `$scoped` paths
//! (compared only while both sides are in the scene), and `measured`
//! (reported; `tear_unallowed > 0` fails the run, 06 ▸ Trace format).

use ldh_ir::{Backlog, Display, Measured, TraceRecord};
use ldh_oracle::{FieldValue, Scope, compare, flatten};

const BASE: &str = r#"{"actors": [], "at": {}, "budget": null, "camera": {"x": 0, "y": 0}, "display": {"backlog": {"double": 0, "visible": 0}, "pending": 0, "shown": 0, "tear": 0}, "measured": null, "pools": {}, "rng": {}, "scene": "Level", "scene_fields": {"won": 0}, "tick": 1, "vars": {}}"#;

fn run(n: u32) -> Vec<TraceRecord> {
    (1..=n)
        .map(|k| {
            let mut r = TraceRecord::from_json_line(BASE).unwrap();
            r.tick = k;
            r
        })
        .collect()
}

fn display(r: &mut TraceRecord) -> &mut Display {
    r.display.as_mut().unwrap()
}

fn scope(fields: &[&str]) -> Scope {
    Scope {
        fields: fields.iter().map(|s| s.to_string()).collect(),
        ..Scope::default()
    }
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_flatten_names_the_display_fields() {
    let mut r = run(1).remove(0);
    *display(&mut r) = Display {
        backlog: Backlog {
            double: 1,
            visible: 2,
        },
        blocked: 5,
        pending: 3,
        shown: 1,
        tear: 4,
    };
    let f = flatten(&r);
    let got: Vec<(&str, &FieldValue)> = f
        .iter()
        .filter(|(k, _)| k.starts_with("display."))
        .map(|(k, v)| (k.as_str(), v))
        .collect();
    let int = FieldValue::Int;
    assert_eq!(
        got,
        [
            ("display.backlog.double", &int(1)),
            ("display.backlog.visible", &int(2)),
            ("display.blocked", &int(5)),
            ("display.pending", &int(3)),
            ("display.shown", &int(1)),
            ("display.tear", &int(4)),
        ]
    );
    r.display = None;
    assert!(!flatten(&r).keys().any(|k| k.starts_with("display.")));
}

#[test]
fn a_display_field_differs_where_its_values_do() {
    let (a, mut b) = (run(4), run(4));
    display(&mut b[2]).tear = 1;
    let c = compare(&a, &b, &scope(&["display.tear"]), "rom");
    assert!(!c.agrees());
    let d = c.first().unwrap();
    assert_eq!((d.tick, d.path.as_str()), (3, "display.tear"));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_empty_field_is_compared_by_emptiness_alone() {
    let (mut a, mut b) = (run(4), run(4));
    // The interpreter counts bytes, the ROM records: both non-empty agree.
    display(&mut a[1]).backlog.visible = 25;
    display(&mut b[1]).backlog.visible = 2;
    // Empty on one side only differs, named as `.empty`, 1 for empty.
    display(&mut b[3]).backlog.visible = 1;
    let mut s = scope(&["display.backlog.visible"]);
    s.empty.insert("display.backlog.visible".into());
    let c = compare(&a, &b, &s, "rom");
    assert_eq!(c.divergences, 1, "{c}");
    let d = c.first().unwrap();
    assert_eq!(
        (
            d.tick,
            d.path.as_str(),
            d.interpreter.clone(),
            d.other.clone()
        ),
        (
            4,
            "display.backlog.visible.empty",
            Some(FieldValue::Int(1)),
            Some(FieldValue::Int(0))
        )
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_scoped_path_is_compared_only_while_both_sides_are_in_its_scene() {
    let (mut a, mut b) = (run(5), run(5));
    // Record 2: the ROM has left Level; record 3: both have.
    b[1].scene = "GameOver".into();
    b[1].scene_fields.insert("won".into(), 1);
    for r in [&mut a[2], &mut b[2]] {
        r.scene = "GameOver".into();
    }
    a[2].scene_fields.clear();
    // Record 4: both in Level, a real difference.
    b[3].scene_fields.insert("won".into(), 1);
    let mut s = scope(&["scene", "scene_fields.won"]);
    s.scoped.push(("scene_fields.won".into(), "Level".into()));
    let c = compare(&a, &b, &s, "rom");
    let paths: Vec<(&str, u32)> = c
        .paths
        .iter()
        .map(|p| (p.first.path.as_str(), p.first.tick))
        .collect();
    assert_eq!(paths, [("scene", 2), ("scene_fields.won", 4)], "{c}");
    assert_eq!(c.divergences, 2);
    // A prefix ending in `.` scopes every path under it.
    let mut s = scope(&["scene_fields.won"]);
    s.scoped.push(("scene_fields.".into(), "Level".into()));
    assert_eq!(compare(&a, &b, &s, "rom").divergences, 1);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_unallowed_tear_on_the_other_side_fails_the_run_by_its_first_tick() {
    let (a, mut b) = (run(5), run(5));
    for (k, r) in b.iter_mut().enumerate() {
        r.measured = Some(Measured {
            lag: k as u32,
            lcd_off: 0,
            tear_unallowed: u32::from(k >= 2),
        });
    }
    let s = scope(&["ticks"]);
    let c = compare(&a, &b, &s, "rom");
    assert_eq!(c.divergences, 0);
    assert_eq!(c.tear_unallowed, Some(3));
    assert_eq!(c.lag, Some(4));
    assert!(!c.agrees());
    let report = c.to_string();
    assert!(
        report.contains("tear_unallowed: first at tick 3"),
        "{report}"
    );
    assert!(report.contains("lag frames 4"), "{report}");
    for r in &mut b {
        r.measured.as_mut().unwrap().tear_unallowed = 0;
    }
    let c = compare(&a, &b, &s, "rom");
    assert!(c.agrees(), "{c}");
    assert_eq!(c.tear_unallowed, None);
}
