//! The write queue's shaping function (04 §7 ▸ Commit groups; 06 ▸ The
//! target seam): how a background write becomes queue entries, and what a
//! tick's group is charged, on the `dmg` profile (B = 170, E = 5, H = 8,
//! pages of 256 bytes).

use ldh_target::{Entry, Record, Target, Write};

fn dmg() -> &'static ldh_target::WriteBudget {
    &Target::Dmg.profile().write_budget
}

#[test]
fn a_write_within_a_page_is_one_entry_charged_its_length_and_e() {
    let e = dmg().shape(Write {
        address: 0x9800,
        length: 1,
    });
    assert_eq!(
        e,
        [Entry {
            address: 0x9800,
            length: 1
        }]
    );
    assert_eq!(dmg().charge(e[0]), 6);
}

#[test]
fn a_write_that_ends_at_a_pages_end_is_not_split() {
    let e = dmg().shape(Write {
        address: 0x98F0,
        length: 16,
    });
    assert_eq!(e.len(), 1, "{e:?}");
}

#[test]
fn a_write_across_a_page_splits_at_the_boundary() {
    let e = dmg().shape(Write {
        address: 0x98F0,
        length: 20,
    });
    assert_eq!(
        e,
        [
            Entry {
                address: 0x98F0,
                length: 16
            },
            Entry {
                address: 0x9900,
                length: 4
            }
        ]
    );
    let charges: Vec<u32> = e.iter().map(|x| dmg().charge(*x)).collect();
    assert_eq!(charges, [21, 9]);
}

#[test]
fn a_write_over_several_pages_splits_at_each() {
    let e = dmg().shape(Write {
        address: 0x98FF,
        length: 300,
    });
    let lengths: Vec<u16> = e.iter().map(|x| x.length).collect();
    assert_eq!(lengths, [1, 256, 43]);
    assert_eq!(e[1].address, 0x9900);
    assert_eq!(e[2].address, 0x9A00);
}

#[test]
fn an_empty_write_makes_no_entry() {
    assert!(
        dmg()
            .shape(Write {
                address: 0x9800,
                length: 0
            })
            .is_empty()
    );
}

#[test]
fn a_write_at_the_top_of_memory_does_not_overflow() {
    let e = dmg().shape(Write {
        address: 0xFFFE,
        length: 2,
    });
    assert_eq!(
        e,
        [Entry {
            address: 0xFFFE,
            length: 2
        }]
    );
}

#[test]
fn a_group_is_its_header_then_each_entrys_charge() {
    let b = dmg();
    assert!(
        b.group(&[]).is_empty(),
        "a tick with no entry has no header"
    );
    let entries = [
        Entry {
            address: 0x9C00,
            length: 12,
        },
        Entry {
            address: 0x9800,
            length: 1,
        },
    ];
    assert_eq!(b.group(&entries), [8, 17, 6]);
}

#[test]
fn a_maps_cells_are_rows_of_its_width_from_its_base() {
    let maps = Target::Dmg.profile().maps;
    assert_eq!(maps.cell_address(0, 0, 0), Some(0x9800));
    assert_eq!(maps.cell_address(1, 3, 2), Some(0x9C00 + 2 * 32 + 3));
    assert_eq!(maps.cell_address(0, 31, 31), Some(0x9BFF));
    assert_eq!(maps.cell_address(0, 32, 0), None, "past a row");
    assert_eq!(maps.cell_address(0, 0, 32), None, "past the map");
    assert_eq!(maps.cell_address(2, 0, 0), None, "no third map");
}

/// 04 §7 ▸ Tile data under `seamless` ▸ The order: max(0, ⌊(B − w) ÷ 21⌋)
/// tiles a tick, a tile 16 bytes charged with E; with nothing else
/// written w is the header alone, 7 tiles [I: ⌊(170 − 8) ÷ 21⌋]. The
/// tileset stream's share is that at most `stream_limit` (4), since a
/// note-start tick has room for four; the parts keep the raw share.
#[test]
fn the_stream_takes_the_room_the_ticks_other_writes_leave() {
    let p = Target::Dmg.profile();
    assert_eq!(p.vram.tile_bytes, 16);
    assert_eq!(p.vram.tile_address(3), Some(0x8030));
    assert_eq!(p.vram.tile_address(384), None, "no slot 384");
    let b = &p.write_budget;
    assert_eq!(b.stream_share(p.vram.tile_bytes, 8), 7);
    assert_eq!(b.stream_share(p.vram.tile_bytes, 8 + 96), 3);
    assert_eq!(b.stream_share(p.vram.tile_bytes, 158), 0);
    assert_eq!(b.stream_share(p.vram.tile_bytes, 458), 0, "w past B");
    assert_eq!(b.stream_limit, 4);
    assert_eq!(b.tiles_share(p.vram.tile_bytes, 8), 4, "capped");
    assert_eq!(b.tiles_share(p.vram.tile_bytes, 8 + 96), 3, "under the cap");
    assert_eq!(b.tiles_share(p.vram.tile_bytes, 158), 0);
}

/// 04 §7 ▸ Sprite parts: a part's stream is queued a unit (two tiles,
/// 32 contiguous bytes from the store) at a time, a record of its own that
/// names the art to copy rather than carrying it. A unit charges 50, which
/// covers its handler too: a banked drain's unit measured 222 M-cycles, 50
/// charged bytes at the drain's 4.5, so with nothing else written the room
/// is 3 units [I: floor((170 - 8) / 50)]. A tick queues at most
/// `parts_limit` (1), since the scan that finds each unit costs more than a
/// free tick has left. The record takes 8 bytes of the ring, its data in
/// ROM.
#[test]
fn a_part_unit_is_one_record_charged_its_handler() {
    let p = Target::Dmg.profile();
    let b = &p.write_budget;
    assert_eq!(
        b.ring.unit, 8,
        "dw handler; db charge, bank; dw dest; dw src"
    );
    assert_eq!(b.ring.size(Record::Unit), 8);
    assert_eq!(b.part_charge, 50, "222 M-cycles a unit at 4.5 a byte");
    assert_eq!(b.part_share(8), 3, "a unit room from the header alone");
    assert_eq!(b.part_share(8 + 100), 1);
    assert_eq!(b.part_share(8 + 148), 0);
    assert_eq!(b.part_share(458), 0, "w past B");
    assert_eq!(b.parts_limit, 1, "a free tick queues one unit");
    assert_eq!(b.parts_share(8), 1, "the room capped");
    assert_eq!(b.parts_share(8 + 100), 1, "under the cap");
    assert_eq!(b.parts_share(8 + 148), 0);
    // A tileset tile's charge is untouched: its own limit still bounds it.
    assert_eq!(b.stream_limit, 4);
    assert_eq!(b.tiles_share(p.vram.tile_bytes, 8), 4);
}

/// Question 812 (b): a fill is shaped as a copy is, split at a page, and
/// also into runs of at most the ring's `fill_max`; each piece is charged
/// its length + E, as a copy's.
#[test]
fn a_fill_splits_at_a_page_and_at_the_longest_run() {
    let b = dmg();
    let row = b.shape_fill(Write {
        address: 0x9800,
        length: 32,
    });
    assert_eq!(
        row,
        [Entry {
            address: 0x9800,
            length: 32
        }]
    );
    assert_eq!(b.charge(row[0]), 37);
    let across = b.shape_fill(Write {
        address: 0x98F0,
        length: 40,
    });
    assert_eq!(
        across,
        [
            Entry {
                address: 0x98F0,
                length: 16
            },
            Entry {
                address: 0x9900,
                length: 24
            }
        ]
    );
    let long: Vec<u16> = b
        .shape_fill(Write {
            address: 0x9800,
            length: 100,
        })
        .iter()
        .map(|e| e.length)
        .collect();
    assert_eq!(long, [32, 32, 32, 4]);
    assert!(
        b.shape_fill(Write {
            address: 0x9800,
            length: 0
        })
        .is_empty()
    );
}
