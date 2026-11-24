//! A boundary reads a long run of adjacent fields as one block of memory
//! (gbcli's `view memory`) instead of a read expression a byte (rulings ▸
//! Hundred-eighteenth round 1: an array's elements join the trace, and
//! the music app's song alone is 1,211 bytes), and decodes the same
//! record from it.

use ldh_ir::Layout;
use ldh_oracle::gbcli::{Plan, Symbols};

const SYM: &str = "00:c000 wTicks\n";

/// `ticks`, then `n` adjacent `u8` elements at $C100, then one `u16` at
/// $C200 apart from them.
fn layout(n: u16) -> String {
    let mut s = String::from(r#"{ "ticks": {"address": "wTicks", "type": "u16"}"#);
    for i in 0..n {
        s.push_str(&format!(
            r#", "vars.log[{i}]": {{"address": "${:04X}", "type": "u8"}}"#,
            0xC100 + i
        ));
    }
    s.push_str(r#", "vars.apart": {"address": "$C200", "type": "u16"} }"#);
    s
}

fn plan(n: u16) -> Plan {
    Plan::new(
        &Layout::from_json(&layout(n)).unwrap(),
        &Symbols::parse(SYM),
    )
    .unwrap()
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_long_run_of_adjacent_fields_is_read_as_one_block() {
    let p = plan(100);
    assert_eq!(p.blocks(), [(0xC100, 100)]);
    let reads = p.boundary(0, Vec::new(), &[]).unwrap().read;
    // The tick counter's two bytes and `apart`'s two, each an expression.
    assert_eq!(reads, ["[$C000]", "[$C001]", "[$C200]", "[$C201]"]);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_short_run_is_read_a_byte_at_a_time() {
    let p = plan(4);
    assert!(p.blocks().is_empty(), "{:?}", p.blocks());
    assert_eq!(p.boundary(0, Vec::new(), &[]).unwrap().read.len(), 8);
}

/// The block's bytes spliced among the expressions' values decode to the
/// record the bytes read one by one give.
#[test]
fn a_blocks_bytes_decode_as_the_bytes_read_one_by_one() {
    let p = plan(100);
    let block: Vec<u8> = (0..100).map(|i| (i * 3) as u8).collect();
    let exprs = [7, 0, 0x34, 0x12];
    let mut each = vec![7, 0];
    each.extend(block.iter().map(|&b| i64::from(b)));
    each.extend([0x34, 0x12]);
    let spliced = p.splice(&exprs, &[block]).unwrap();
    assert_eq!(spliced, each);
    let r = p.decode(&spliced).unwrap();
    assert_eq!(r.tick, 7);
    assert_eq!(r.vars["log[99]"], 297 % 256);
    assert_eq!(r.vars["apart"], 0x1234);
    // A block of the wrong length is the pipe's error, not a record.
    assert!(p.splice(&exprs, &[vec![0; 99]]).is_err());
}
