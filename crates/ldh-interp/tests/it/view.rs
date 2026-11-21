//! Phase 6's view state (leaf qNbiK8): the write queue's visible lane as
//! 04 §7 ▸ Commit groups gives it, shaped by ldh-target's shared function
//! (entries split at a page, charged `length + E` behind a header H), the
//! scene start's implicit cut (04 §7 ▸ Scene start), the tear a drain
//! leaves outside `allow tear` (04 §7 ▸ A group over B), and the camera
//! (04 §7 ▸ Camera; open question 452). Expected values are worked by hand
//! from 04 §7's figures on the `dmg` profile (B = 170, E = 5, H = 8) and
//! the drain of S2's retired interp.py ▸ Machine.drain, which this lane
//! follows; none was taken from a run of interp.py, whose camera is always
//! 0 and which has no page split, flush or tear error (questions 451 and
//! 453).

use ldh_interp::{DebugCheck, RunError, TraceShape};
use ldh_ir::{Poke, PokeGroup, TraceRecord};

use crate::support::{input, parse_clean, run, run_shaped};

const GAME: &str = "game G { target: dmg, edition: 1 }\ntiles ts (empty, wall)\n";

fn display() -> TraceShape {
    TraceShape {
        display: true,
        ..TraceShape::default()
    }
}

fn shaped(src: &str, ticks: u32, shape: TraceShape) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", src);
    run_shaped(&files, &input(ticks, &[]), shape)
}

/// `(backlog.visible, tear)` after each tick.
fn queue(src: &str, ticks: u32) -> Vec<(u32, u32)> {
    shaped(src, ticks, display())
        .unwrap()
        .iter()
        .map(|r| {
            let d = r.display.unwrap();
            (d.backlog.visible, d.tear)
        })
        .collect()
}

/// Three texts of 60 glyphs: entries of 65 behind a header of 8, so two
/// drain (138) and the third waits, the stop inside the group a tear.
fn three_texts() -> String {
    let long = "x".repeat(60);
    format!(
        "  text \"{long}\" at (0, 0)\n  text \"{long}\" at (0, 1)\n  text \"{long}\" at (0, 2)\n"
    )
}

mod queue {
    use super::*;

    #[test]
    fn a_scenes_first_tick_writes_go_straight_to_video_memory() {
        // The start scene's tick 0 runs with the display off, unbudgeted.
        let src = format!(
            "{GAME}scene Level {{\n{}  wait 9\n}}\nstart Level\n",
            three_texts()
        );
        assert_eq!(queue(&src, 2), [(0, 0), (0, 0)]);
    }

    #[test]
    fn a_tick_in_a_scene_that_allows_tear_tears_and_drains_on() {
        let src = format!(
            "{GAME}scene Level allow tear {{\n  wait 1\n{}  wait 9\n}}\nstart Level\n",
            three_texts()
        );
        assert_eq!(queue(&src, 3), [(0, 0), (65, 1), (0, 1)]);
    }

    #[test]
    fn a_tear_outside_allow_tear_stops_the_run_at_its_tick() {
        let src = format!(
            "{GAME}scene Level {{\n  wait 1\n{}  wait 9\n}}\nstart Level\n",
            three_texts()
        );
        match shaped(&src, 3, display()) {
            Err(RunError::Debug {
                tick: 1,
                check: DebugCheck::UnallowedTear,
            }) => {}
            other => panic!("expected the tear's debug check at tick 1, got {other:?}"),
        }
    }

    /// The check is the queue's, so a run that does not trace `display`
    /// stops there too.
    #[test]
    fn a_tear_outside_allow_tear_stops_a_run_without_display() {
        let src = format!(
            "{GAME}scene Level {{\n  wait 1\n{}  wait 9\n}}\nstart Level\n",
            three_texts()
        );
        let files = parse_clean("t.ldh", &src);
        assert!(matches!(
            run(&files, &input(3, &[])),
            Err(RunError::Debug {
                tick: 1,
                check: DebugCheck::UnallowedTear
            })
        ));
    }

    #[test]
    fn the_goto_ticks_frame_is_flushed_whole() {
        let src = format!(
            "{GAME}scene A allow tear {{\n  wait 1\n{}  goto B\n}}\nscene B {{\n  wait 9\n}}\nstart A\n",
            three_texts()
        );
        assert_eq!(queue(&src, 3), [(0, 0), (0, 0), (0, 0)]);
    }

    #[test]
    fn the_new_scenes_first_tick_is_flushed_too() {
        let src = format!(
            "{GAME}scene A {{\n  wait 1\n  goto B\n}}\nscene B {{\n{}  wait 9\n}}\nstart A\n",
            three_texts()
        );
        assert_eq!(queue(&src, 4), [(0, 0); 4]);
    }

    #[test]
    fn a_seamless_goto_drains_the_first_tick_whole_without_a_tear() {
        // This asserted [(0, 0), (0, 0), (65, 1), (0, 1)], a tear in B's
        // first tick, against 04 §7 ▸ Tile data under `seamless` ▸ The
        // order: that tick's group is the map draw (B has no map, so the
        // hardware map cleared, 32 × 37) ahead of its texts, and it drains
        // over as many ticks as it takes counting no tear (review rv86b F1;
        // tests/it/seamless.rs). Leaf iceFHK: it drew the hardware map's
        // clear first, 32 × 37, `[.., (1231, 0), (1083, 0)]`; a scene with
        // no map now draws nothing (question 456 (b)), so the group is 8 +
        // 3 × 65, still exempt: 8 + 2 × 65 drains, then the last 65.
        let src = format!(
            "{GAME}scene A {{\n  wait 1\n  goto B seamless\n}}\nscene B allow tear {{\n{}  wait 9\n}}\nstart A\n",
            three_texts()
        );
        assert_eq!(queue(&src, 4), [(0, 0), (0, 0), (65, 0), (0, 0)]);
    }

    #[test]
    fn a_write_charged_past_the_budget_stops_the_run() {
        // 170 glyphs would be charged 175, which no drain of B = 170
        // reaches; a text drawn whole stops past 128 glyphs first, with
        // `text_too_long` (leaf xYDHN2, question 862 (b); this asserted
        // `WriteOverBudget`, which no text reaches now).
        let long = "x".repeat(170);
        let src = format!(
            "{GAME}scene Level allow tear {{\n  wait 1\n  text \"{long}\" at (0, 0)\n  wait 9\n}}\nstart Level\n"
        );
        match shaped(&src, 3, display()) {
            Err(RunError::Debug {
                tick: 1,
                check: DebugCheck::DrawnTooLong { glyphs: 170, .. },
            }) => {}
            other => panic!("expected the write's debug check at tick 1, got {other:?}"),
        }
    }

    /// Two texts of 75 glyphs fill a drain to 168 with their header; a text
    /// of 4 glyphs at row 7, column 30 of the background map runs from
    /// $98FE across the page at $9900, so it is two entries of 2, charged 7
    /// each, and both wait (an unsplit entry would leave 9).
    #[test]
    fn a_text_across_a_page_is_two_entries() {
        let long = "x".repeat(75);
        let src = format!(
            "{GAME}scene Level allow tear {{\n  wait 1\n  text \"{long}\" at (0, 0)\n  text \"{long}\" at (0, 3)\n  text \"abcd\" at (30, 7)\n  wait 9\n}}\nstart Level\n"
        );
        assert_eq!(queue(&src, 2)[1], (14, 1));
    }

    /// A `cell 16` map's cell is two rows of two tiles: two entries of 2,
    /// charged 7 each (open question 451).
    #[test]
    fn a_settile_on_a_cell_16_map_is_two_entries_of_two() {
        let long = "x".repeat(75);
        let src = format!(
            "{GAME}map big cell 16 ram legend {{ '.': empty }} \"\"\"\n..\n\"\"\"\nscene Level allow tear {{\n  map big\n  wait 1\n  text \"{long}\" at (0, 4)\n  text \"{long}\" at (0, 8)\n  settile(big, 1, 0, ts.wall)\n  wait 9\n}}\nstart Level\n"
        );
        assert_eq!(queue(&src, 2)[1], (14, 1));
    }

    /// A `cell 8` map's `settile` is one entry of one byte, charged 6.
    #[test]
    fn a_settile_on_a_cell_8_map_is_one_entry_of_one() {
        let long = "x".repeat(75);
        let src = format!(
            "{GAME}map m cell 8 ram legend {{ '.': empty }} \"\"\"\n..\n\"\"\"\nscene Level allow tear {{\n  map m\n  wait 1\n  text \"{long}\" at (0, 4)\n  text \"{long}\" at (0, 8)\n  settile(m, 1, 0, ts.wall)\n  wait 9\n}}\nstart Level\n"
        );
        assert_eq!(queue(&src, 2)[1], (6, 1));
    }
}

mod camera {
    use super::*;

    /// A map `w` cells wide and `h` tall, every cell empty.
    fn map(w: usize, h: usize) -> String {
        let row = ".".repeat(w);
        let rows = vec![row; h].join("\n");
        format!("map m cell 8 ram legend {{ '.': empty }} \"\"\"\n{rows}\n\"\"\"\n")
    }

    fn cameras(src: &str, ticks: u32) -> Vec<(i64, i64)> {
        let files = parse_clean("t.ldh", src);
        run(&files, &input(ticks, &[]))
            .unwrap()
            .iter()
            .map(|r| (r.camera.x, r.camera.y))
            .collect()
    }

    #[test]
    fn the_camera_is_traced_in_px_raw() {
        let src = format!(
            "{GAME}{}scene Level {{\n  map m\n  wait 1\n  camera.x = 40\n  wait 1\n  camera = (8.5, 4)\n  wait 9\n}}\nstart Level\n",
            map(32, 32)
        );
        assert_eq!(
            cameras(&src, 3),
            [(0, 0), (40 << 8, 0), (8 * 256 + 128, 4 << 8)]
        );
    }

    /// A map 32 cells wide and 20 tall is 256 × 160 px against a screen of
    /// 160 × 144, so the camera reaches 96 across and 16 down.
    #[test]
    fn the_camera_is_clamped_to_the_map_and_reads_back_clamped() {
        let src = format!(
            "{GAME}{}var seen: v2 = (0, 0)\nscene Level {{\n  map m\n  camera = (200, 50)\n  seen = camera\n  wait 1\n  camera.x -= 300\n  camera.y = -3\n  seen = camera\n  wait 9\n}}\nstart Level\n",
            map(32, 20)
        );
        let files = parse_clean("t.ldh", &src);
        let r = run(&files, &input(2, &[])).unwrap();
        assert_eq!((r[0].camera.x, r[0].camera.y), (96 << 8, 16 << 8));
        assert_eq!(
            (r[0].vars["seen.x"], r[0].vars["seen.y"]),
            (96 << 8, 16 << 8)
        );
        assert_eq!((r[1].camera.x, r[1].camera.y), (0, 0));
        assert_eq!((r[1].vars["seen.x"], r[1].vars["seen.y"]), (0, 0));
    }

    /// A map no larger than the screen holds the camera at 0.
    #[test]
    fn a_map_the_size_of_the_screen_holds_the_camera_at_zero() {
        let src = format!(
            "{GAME}{}scene Level {{\n  map m\n  camera = (5, 5)\n  wait 9\n}}\nstart Level\n",
            map(20, 18)
        );
        assert_eq!(cameras(&src, 1), [(0, 0)]);
    }

    /// With no map the camera ranges over the hardware's background map,
    /// 256 × 256 px: 96 across, 112 down.
    #[test]
    fn a_scene_with_no_map_clamps_to_the_hardware_map() {
        let src =
            format!("{GAME}scene Level {{\n  camera = (200, 200)\n  wait 9\n}}\nstart Level\n");
        assert_eq!(cameras(&src, 1), [(96 << 8, 112 << 8)]);
    }

    #[test]
    fn a_scene_start_puts_the_camera_at_zero() {
        let src = format!(
            "{GAME}scene A {{\n  camera = (10, 10)\n  wait 1\n  goto B\n}}\nscene B {{\n  wait 9\n}}\nstart A\n"
        );
        assert_eq!(cameras(&src, 2), [(10 << 8, 10 << 8), (0, 0)]);
    }

    /// A map wider than the hardware's 32 columns needs the camera
    /// streamer, which is not built: a camera write there stops the run.
    #[test]
    fn a_camera_write_in_a_map_past_the_hardware_map_is_not_run() {
        let src = format!(
            "{GAME}{}scene Level {{\n  map m\n  camera.x = 8\n  wait 9\n}}\nstart Level\n",
            map(40, 18)
        );
        let files = parse_clean("t.ldh", &src);
        match run(&files, &input(1, &[])) {
            Err(RunError::Unsupported(u)) => assert!(u.what.contains("streamer"), "{u:?}"),
            other => panic!("expected Unsupported, got {other:?}"),
        }
    }

    #[test]
    fn a_camera_write_is_logged_by_component() {
        let src = format!(
            "{GAME}scene Level {{\n  wait 1\n  camera = (1, 2)\n  wait 9\n}}\nstart Level\n"
        );
        let shape = TraceShape {
            lines: true,
            ..TraceShape::default()
        };
        let r = shaped(&src, 2, shape).unwrap();
        let wrote: Vec<&str> = r[1]
            .wrote
            .as_ref()
            .unwrap()
            .iter()
            .map(|w| w.path.as_str())
            .collect();
        assert_eq!(wrote, ["camera.x", "camera.y"]);
    }

    /// A poke writes the camera's raw value as the ROM's write would,
    /// unclamped.
    #[test]
    fn a_poke_sets_the_cameras_raw_value() {
        let src = format!("{GAME}scene Level {{\n  wait 9\n}}\nstart Level\n");
        let files = parse_clean("t.ldh", &src);
        let mut inp = input(2, &[]);
        inp.pokes = vec![PokeGroup {
            tick: 1,
            pokes: vec![Poke {
                path: "camera.x".into(),
                raw: 7 << 8,
            }],
        }];
        let r = run(&files, &inp).unwrap();
        assert_eq!(r[1].camera.x, 7 << 8);
    }
}
