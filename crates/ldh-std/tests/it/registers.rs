//! The register table (rulings ▸ Sixty-ninth round 1) is held to
//! `std/reg.ldh`, the declaration people read: the same names in the same
//! order, and each line's `$FFxx` comment the table's address.

use ldh_std::Module;
use ldh_std::reg::{Access, REGISTERS, find};

/// Each `var` line of `std/reg.ldh` as its name and the address its
/// comment gives.
fn declared() -> Vec<(&'static str, u16)> {
    Module::Reg
        .source()
        .lines()
        .filter_map(|line| line.strip_prefix("var "))
        .map(|rest| {
            let (name, rest) = rest.split_once(':').expect("var name: type");
            let (_, comment) = rest.split_once("// $").expect("an address comment");
            let hex: String = comment
                .chars()
                .take_while(|c| c.is_ascii_hexdigit())
                .collect();
            let address = u16::from_str_radix(&hex, 16).expect("a hex address");
            (name.trim(), address)
        })
        .collect()
}

#[test]
fn the_table_has_reg_ldhs_names_in_its_order() {
    let file: Vec<&str> = declared().iter().map(|(n, _)| *n).collect();
    let table: Vec<&str> = REGISTERS.iter().map(|r| r.name).collect();
    assert_eq!(table, file);
}

#[test]
fn each_address_is_the_one_its_line_comments() {
    for ((name, address), r) in declared().into_iter().zip(REGISTERS.iter()) {
        assert_eq!(r.address, address, "{name}: ${:04X}", r.address);
    }
}

#[test]
fn every_address_is_an_io_register() {
    for r in &REGISTERS {
        assert!(
            (0xFF00..=0xFF7F).contains(&r.address) || r.address == 0xFFFF,
            "{} at ${:04X}",
            r.name,
            r.address
        );
    }
}

#[test]
fn ly_is_the_one_read_only_register() {
    // Pan Docs: LY is read-only; every other register here has at least
    // one bit a program may write, so it stays read-write.
    let read_only: Vec<&str> = REGISTERS
        .iter()
        .filter(|r| r.access == Access::ReadOnly)
        .map(|r| r.name)
        .collect();
    assert_eq!(read_only, ["ly"]);
}

#[test]
fn div_is_the_one_register_a_write_clears() {
    let clears: Vec<&str> = REGISTERS
        .iter()
        .filter(|r| r.access == Access::WriteClears)
        .map(|r| r.name)
        .collect();
    assert_eq!(clears, ["div"]);
}

#[test]
fn a_register_is_found_by_its_name() {
    let ly = find("ly").expect("ly");
    assert_eq!(REGISTERS[ly].address, 0xFF44);
    assert_eq!(REGISTERS[find("ie").expect("ie")].address, 0xFFFF);
    assert_eq!(find("p1"), None);
    assert_eq!(find("LY"), None);
    assert_eq!(ldh_std::reg::qualified("reg.ly"), Some(ly));
    assert_eq!(ldh_std::reg::qualified("ly"), None);
    assert_eq!(ldh_std::reg::qualified("sound.ly"), None);
    assert_eq!(ldh_std::reg::qualified("regx.ly"), None);
}

#[test]
fn only_a_read_only_register_refuses_a_write() {
    assert!(!Access::ReadOnly.writable());
    assert!(Access::ReadWrite.writable());
    assert!(Access::WriteClears.writable());
}

#[test]
fn the_five_sound_registers_that_read_back_ff_are_write_only() {
    // Pan Docs: NR13, NR23 and NR33 (a voice's period low byte), NR31 and
    // NR41 (a length timer's initial value) read back $FF (rulings ▸
    // Seventieth round 3).
    let write_only: Vec<&str> = REGISTERS
        .iter()
        .filter(|r| r.access == Access::WriteOnly)
        .map(|r| r.name)
        .collect();
    assert_eq!(write_only, ["nr13", "nr23", "nr31", "nr33", "nr41"]);
}

#[test]
fn only_a_write_only_register_refuses_a_read() {
    assert!(!Access::WriteOnly.readable());
    assert!(Access::WriteOnly.writable());
    assert!(Access::ReadOnly.readable());
    assert!(Access::ReadWrite.readable());
    assert!(Access::WriteClears.readable());
}
