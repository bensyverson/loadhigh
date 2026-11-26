//! Leaf qMT4Z1: how the ROM side of a line read (`show_at`, `scroll_x_at`,
//! `scroll_y_at`) finds its frame in gbcli's drawn lines and judges it
//! (ldh test_rom_lines.rs), on entries built by hand, so the cases a real
//! ROM seldom makes (a frame split by a stop, a partial first frame, an
//! old protocol's missing LCDC) are covered without one.

use gbcli_protocol::RasterFrameScroll;
use ldh::test_rom_lines::{Frames, Line};
use ldh_interp::{LineRead, RomOutcome};

/// Entries for lines `first..first + len`, each line's SCX its own number
/// plus `base`, SCY 7, and LCDC `lcdc` (bit 0 set shows the line).
fn entry(first: u8, len: usize, base: u8, lcdc: u8) -> RasterFrameScroll {
    RasterFrameScroll {
        frame: 0,
        first_line: first,
        scx: (0..len)
            .map(|i| (usize::from(first) + i) as u8 + base)
            .collect(),
        scy: vec![7; len],
        lcdc: vec![lcdc; len],
    }
}

fn whole(base: u8, lcdc: u8) -> RasterFrameScroll {
    entry(0, 144, base, lcdc)
}

/// The read of `read` at `line` with the interpreter's `value`, made at
/// tick 3 with nothing fed.
fn read(frames: &Frames, what: LineRead, line: u8, value: u8) -> Vec<Line> {
    vec![frames.wait(3, what, line, value)]
}

#[test]
fn the_second_frame_to_complete_after_the_stop_answers() {
    let mut f = Frames::default();
    let mut waiting = read(&f, LineRead::ScrollX, 10, 110);
    // The first frame completes (the stop's own), the second is the tick's.
    f.feed(&[whole(0, 0x91), whole(100, 0x91)], &waiting);
    assert_eq!(f.judge(&mut waiting), Ok(()));
    assert!(waiting.is_empty());
}

#[test]
fn a_read_waits_until_its_frame_completes() {
    let mut f = Frames::default();
    let mut waiting = read(&f, LineRead::ScrollX, 10, 110);
    f.feed(&[whole(100, 0x91)], &waiting);
    assert_eq!(f.judge(&mut waiting), Ok(()));
    assert_eq!(waiting.len(), 1, "the second frame has not completed");
    f.feed(&[whole(100, 0x91)], &waiting);
    assert_eq!(f.judge(&mut waiting), Ok(()));
    assert!(waiting.is_empty());
}

/// The first frame is not the answer even where it would match.
#[test]
fn the_first_frame_is_not_the_answer() {
    let mut f = Frames::default();
    let mut waiting = read(&f, LineRead::ScrollX, 10, 110);
    f.feed(&[whole(100, 0x91), whole(0, 0x91)], &waiting);
    match f.judge(&mut waiting) {
        Err(RomOutcome::Diverged {
            tick,
            path,
            interpreter,
            rom,
        }) => assert_eq!(
            (tick, path.as_str(), interpreter.as_str(), rom.as_str()),
            (3, "scroll_x_at(10)", "110", "10")
        ),
        other => panic!("{other:?}"),
    }
}

/// A stop in the middle of a frame lists it as two entries, one at the
/// end of a run and one at the start of the next.
#[test]
fn a_frame_split_by_a_stop_is_one_frame() {
    let mut f = Frames::default();
    let mut waiting = read(&f, LineRead::ScrollY, 120, 7);
    f.feed(&[entry(90, 54, 0, 0x91), entry(0, 100, 0, 0x91)], &waiting);
    f.feed(&[entry(100, 44, 0, 0x91)], &waiting);
    assert_eq!(f.judge(&mut waiting), Ok(()));
    assert!(waiting.is_empty(), "the split frame was the second");
}

/// An entry that does not continue the frame before (the LCD went off) drops
/// it, and a dropped frame is not one that completed.
#[test]
fn a_frame_the_display_cut_short_does_not_count() {
    let mut f = Frames::default();
    let mut waiting = read(&f, LineRead::ScrollX, 0, 100);
    f.feed(
        &[whole(0, 0x91), entry(0, 40, 0, 0x91), whole(100, 0x91)],
        &waiting,
    );
    assert_eq!(f.judge(&mut waiting), Ok(()));
    assert!(waiting.is_empty());
}

/// A line the answering frame has no entry for (the run began after it)
/// is skipped by name, not read from another frame.
#[test]
fn a_line_the_frame_lacks_is_skipped_with_the_reason() {
    let mut f = Frames::default();
    let mut waiting = read(&f, LineRead::Show, 10, 1);
    f.feed(&[entry(100, 44, 0, 0x91), entry(50, 94, 0, 0x91)], &waiting);
    match f.judge(&mut waiting) {
        Err(RomOutcome::Skipped { why, .. }) => {
            assert!(
                why.contains("show_at(10)") && why.contains("tick 3"),
                "{why}"
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn show_at_is_lcdcs_background_bit() {
    let mut f = Frames::default();
    let mut waiting = vec![
        f.wait(3, LineRead::Show, 5, 0),
        f.wait(3, LineRead::Show, 6, 1),
    ];
    // 0x90 has the background bit clear, 0x91 set; the window bit (0x20)
    // and the objects (0x02) do not count.
    let mut blank = whole(0, 0x90);
    blank.lcdc[6] = 0x93;
    f.feed(&[whole(0, 0x91), blank], &waiting);
    assert_eq!(f.judge(&mut waiting), Ok(()));
    assert!(waiting.is_empty());
}

#[test]
fn a_wrong_show_at_names_both_sides() {
    let mut f = Frames::default();
    let mut waiting = read(&f, LineRead::Show, 8, 0);
    f.feed(&[whole(0, 0x91), whole(0, 0x91)], &waiting);
    match f.judge(&mut waiting) {
        Err(RomOutcome::Diverged {
            path,
            interpreter,
            rom,
            ..
        }) => assert_eq!(
            (path.as_str(), interpreter.as_str(), rom.as_str()),
            ("show_at(8)", "false", "true")
        ),
        other => panic!("{other:?}"),
    }
}

/// A document from before protocol 13 has no LCDC: `show_at` is an error
/// naming the protocol, never read as shown; the scroll reads still work.
#[test]
fn a_raster_result_with_no_lcdc_is_an_error_for_show_at_only() {
    let old = |base| RasterFrameScroll {
        lcdc: Vec::new(),
        ..whole(base, 0)
    };
    let mut f = Frames::default();
    let mut waiting = vec![
        f.wait(3, LineRead::Show, 8, 1),
        f.wait(3, LineRead::ScrollX, 8, 8),
    ];
    f.feed(&[old(0), old(0)], &waiting);
    match f.judge(&mut waiting) {
        Err(RomOutcome::Error(why)) => assert!(why.contains("protocol"), "{why}"),
        other => panic!("{other:?}"),
    }
    let mut f = Frames::default();
    let mut waiting = read(&f, LineRead::ScrollX, 8, 8);
    f.feed(&[old(0), old(0)], &waiting);
    assert_eq!(f.judge(&mut waiting), Ok(()));
}

/// Reads made later wait for a frame past the ones already fed.
#[test]
fn a_read_made_after_frames_were_fed_waits_for_the_second_after_them() {
    let mut f = Frames::default();
    let mut first = read(&f, LineRead::ScrollX, 10, 110);
    f.feed(&[whole(0, 0x91)], &first);
    let mut second = vec![f.wait(4, LineRead::ScrollX, 10, 50)];
    let mut both = Vec::new();
    both.append(&mut first);
    both.append(&mut second);
    f.feed(&[whole(100, 0x91), whole(40, 0x91)], &both);
    assert_eq!(f.judge(&mut both), Ok(()));
    assert!(both.is_empty());
}
