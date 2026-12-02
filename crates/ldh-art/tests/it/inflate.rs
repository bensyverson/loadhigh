//! zlib's three block kinds, and a stream that does not check out.

use ldh_art::inflate::zlib;

use crate::support::hex;

#[test]
fn a_stored_block_is_its_bytes() {
    let z = hex("7801010c00f3ff73746f7265642062797465731fcf04d9");
    assert_eq!(zlib(&z).unwrap(), b"stored bytes");
}

#[test]
fn a_fixed_huffman_block_inflates() {
    let z = hex("78dacb48cdc9c957c84090003a2e067d");
    assert_eq!(zlib(&z).unwrap(), b"hello hello hello");
}

#[test]
fn a_dynamic_huffman_block_inflates() {
    let words = [
        "tile", "sprite", "palette", "scene", "wait", "frame", "shade", "map",
    ];
    let text: Vec<&str> = (0..200usize).map(|i| words[(i * i + i / 5) % 8]).collect();
    let z = hex(
        "78daed8f510a80300c43afb2ab15ad38d864ccc2aeef9a38f50ac27eca4b5a126a3169384b8da6a149b4c1e67e\
         91a4d6c55625bfeabe78e42e6b9f8b1e1f0f8a1ba6c2006629040c46a38dc87366b288825bf2a8f1283a4ec345\
         981b0036036dfe3a7f9dbffee5d70b5f58b1ba",
    );
    assert_eq!(zlib(&z).unwrap(), text.join(" ").as_bytes());
}

#[test]
fn a_wrong_checksum_is_refused() {
    let mut z = hex("7801010c00f3ff73746f7265642062797465731fcf04d9");
    let last = z.len() - 1;
    z[last] ^= 1;
    assert!(zlib(&z).unwrap_err().contains("checksum"));
}

#[test]
fn a_truncated_stream_is_refused() {
    let z = hex("78dacb48cdc9c957c84090003a2e067d");
    assert!(zlib(&z[..8]).is_err());
}

#[test]
fn a_preset_dictionary_is_refused_by_name() {
    // FDICT (0x20) set in FLG 0x3F, whose check bits make 0x783F a multiple
    // of 31.
    let z = [0x78, 0x3F, 0, 0, 0, 0, 3, 0, 0, 0, 0, 1];
    assert!(zlib(&z).unwrap_err().contains("dictionary"));
}
