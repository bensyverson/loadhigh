//! `clear(fixed)` and `clear(bg)`'s writes (rulings ▸ Eighty-eighth round
//! 7 (c), question 520 (c)): the fixed layer's declared rows, a `hud`'s, the
//! message box's and a second window segment's, each the screen's width;
//! the background's whole hardware map. On the `dmg` profile (B = 170,
//! E = 5, H = 8; maps of 32 by 32 tiles from $9800, the second at $9C00).

use ldh_target::{FixedLayer, Target, Write};

fn charge(writes: &[Write]) -> u32 {
    let b = &Target::Dmg.profile().write_budget;
    let entries: Vec<_> = writes.iter().flat_map(|w| b.shape(*w)).collect();
    b.group(&entries).iter().sum()
}

fn rows(layer: &FixedLayer) -> Vec<u16> {
    layer.rows(&Target::Dmg.profile().screen)
}

/// The shmup's PAUSE: a one-row top HUD and its overlay row, 2 × 25 + 8.
#[test]
fn a_top_hud_and_its_overlay_row_are_two_rows() {
    let layer = FixedLayer {
        hud_top: 1,
        texts: vec![9, 0, 9],
        ..FixedLayer::default()
    };
    assert_eq!(rows(&layer), [0, 9]);
    let w = Target::Dmg.profile().clear_fixed(&rows(&layer));
    assert_eq!(
        w,
        [
            Write {
                address: 0x9C00,
                length: 20
            },
            Write {
                address: 0x9C00 + 9 * 32,
                length: 20
            }
        ]
    );
    assert_eq!(charge(&w), 58);
}

/// A message box's rows; a text in it adds none, and with a box the top
/// HUD is not the only fixed layer, so no text opens a second segment.
#[test]
fn a_message_box_is_its_rows() {
    let layer = FixedLayer {
        messages: Some((13, 5)),
        texts: vec![16, 3],
        ..FixedLayer::default()
    };
    assert_eq!(rows(&layer), [13, 14, 15, 16, 17]);
    let both = FixedLayer {
        hud_top: 2,
        messages: Some((14, 4)),
        texts: vec![9],
        ..FixedLayer::default()
    };
    assert_eq!(rows(&both), [0, 1, 14, 15, 16, 17]);
}

/// A bottom HUD's N rows are the screen's last N.
#[test]
fn a_bottom_hud_is_the_screens_last_rows() {
    let layer = FixedLayer {
        hud_bottom: 4,
        texts: vec![2],
        ..FixedLayer::default()
    };
    assert_eq!(rows(&layer), [14, 15, 16, 17]);
}

/// With no fixed layer declared there is nothing to clear, and a text's
/// row past the screen opens no segment.
#[test]
fn no_fixed_layer_is_no_rows() {
    let layer = FixedLayer {
        texts: vec![4],
        ..FixedLayer::default()
    };
    assert_eq!(rows(&layer), Vec::<u16>::new());
    let past = FixedLayer {
        hud_top: 1,
        texts: vec![18, 40],
        ..FixedLayer::default()
    };
    assert_eq!(rows(&past), [0]);
}

/// `clear(bg)` is the whole first hardware map: 32 rows of 32, 32 × 37 + 8.
#[test]
fn clearing_the_background_is_the_whole_hardware_map() {
    let w = Target::Dmg.profile().clear_bg();
    assert_eq!(w.len(), 32);
    assert_eq!(
        w[0],
        Write {
            address: 0x9800,
            length: 32
        }
    );
    assert_eq!(
        w[31],
        Write {
            address: 0x9800 + 31 * 32,
            length: 32
        }
    );
    assert_eq!(charge(&w), 1192);
}
