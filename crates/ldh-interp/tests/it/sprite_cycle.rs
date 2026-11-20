//! `sprites cycle`'s order (04 §7 ▸ Sprites; 05-kernel-shmup ▸ Sprite
//! cycling; question 875): [`Cycle::order`] against the sequences
//! scripts/sprite_cycle_sim.py's `Cycle.order` gives, frozen in
//! sprite_cycle/sequences.json (`python3 -B -I scripts/sprite_cycle_sim.py
//! --fixture`; scripts/test_sprite_cycle_sim.py fails while it is stale).

use ldh_interp::Cycle;
use serde_json::Value;

const SEQUENCES: &str = include_str!("sprite_cycle/sequences.json");

fn num(v: &Value) -> usize {
    v.as_u64().expect("a count") as usize
}

#[test]
fn the_order_is_the_models_tick_by_tick() {
    let doc: Value = serde_json::from_str(SEQUENCES).unwrap();
    let table = num(&doc["table"]);
    let scenarios = doc["scenarios"].as_array().unwrap();
    assert!(scenarios.len() >= 10);
    for s in scenarios {
        let name = s["name"].as_str().unwrap();
        let q = num(&s["q"]);
        let mut cycle = Cycle::new(q);
        assert_eq!(cycle.step(), num(&s["d"]), "{name}: D");
        let mut objects = vec![None; q];
        for (t, tick) in s["ticks"].as_array().unwrap().iter().enumerate() {
            if let Some(actors) = tick["actors"].as_array() {
                objects = vec![None; q];
                for a in actors {
                    objects[num(&a[0])] = Some(num(&a[1]));
                }
            }
            let got = cycle.order(table, num(&tick["kept"]), &objects);
            let want = tick["placed"]
                .as_array()
                .map(|p| p.iter().map(num).collect::<Vec<_>>());
            assert_eq!(got, want, "{name}, tick {t}: the ordinals placed");
            let state: Vec<usize> = tick["state"].as_array().unwrap().iter().map(num).collect();
            assert_eq!(cycle.state().to_vec(), state, "{name}, tick {t}: the state");
        }
    }
}

#[test]
fn the_step_is_the_largest_up_to_eight_coprime_to_the_walk() {
    for (q, d) in [
        (1, 8),
        (2, 7),
        (12, 7),
        (16, 7),
        (23, 8),
        (40, 7),
        (105, 8),
        (210, 1),
    ] {
        assert_eq!(Cycle::new(q).step(), d, "Q = {q}");
    }
}

#[test]
fn a_walk_of_no_ordinals_places_the_kept_alone_and_keeps_its_state() {
    let mut cycle = Cycle::new(0);
    assert_eq!(cycle.order(40, 6, &[]), Some(Vec::new()));
    assert_eq!(cycle.state(), [0, 0, 0, 0]);
}
