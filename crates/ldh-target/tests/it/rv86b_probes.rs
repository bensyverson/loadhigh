//! Review rv86b's probes of commit af74f4cd's shaping function. Each one
//! here held: they record what was checked.

use ldh_target::{Entry, Target, Write};

fn dmg() -> &'static ldh_target::WriteBudget {
    &Target::Dmg.profile().write_budget
}

fn e(address: u16, length: u16) -> Entry {
    Entry { address, length }
}

#[test]
#[ignore = "rv86b: sound — a write ending exactly at a page boundary is one entry"]
fn rv86b_write_ending_at_a_page_is_one_entry() {
    let s = dmg().shape(Write {
        address: 0x98F0,
        length: 16,
    });
    assert_eq!(s, [e(0x98F0, 16)]);
}

#[test]
#[ignore = "rv86b: sound — a write longer than a page splits at each page"]
fn rv86b_write_longer_than_a_page() {
    let s = dmg().shape(Write {
        address: 0x9880,
        length: 0x200,
    });
    assert_eq!(s, [e(0x9880, 0x80), e(0x9900, 0x100), e(0x9A00, 0x80)]);
}

#[test]
#[ignore = "rv86b: sound — an address past $FFFF wraps to $0000"]
fn rv86b_address_wraps() {
    let s = dmg().shape(Write {
        address: 0xFFFF,
        length: 3,
    });
    assert_eq!(s, [e(0xFFFF, 1), e(0x0000, 2)]);
}

#[test]
#[ignore = "rv86b: sound — the last cell of the second map, and no third map"]
fn rv86b_cell_address_edges() {
    let m = Target::Dmg.profile().maps;
    assert_eq!(m.cell_address(1, 31, 31), Some(0x9FFF));
    assert_eq!(m.cell_address(0, 31, 31), Some(0x9BFF));
    assert_eq!(m.cell_address(2, 0, 0), None);
    assert_eq!(m.cell_address(0, 32, 0), None);
    assert_eq!(m.cell_address(0, 0, 32), None);
}

#[test]
#[ignore = "rv86b: sound — a group is H then each entry's length + E"]
fn rv86b_group_charges() {
    assert_eq!(dmg().group(&[e(0x9800, 165)]), [8, 170]);
    assert!(dmg().group(&[]).is_empty());
}
