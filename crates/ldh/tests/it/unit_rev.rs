use ldh::rev::*;

#[test]
fn known_hashes_are_pinned() {
    // FNV-1a test vectors (the FNV reference's "" and "a").
    assert_eq!(rev(b""), "h-cbf29ce484222325");
    assert_eq!(rev(b"a"), "h-af63dc4c8601ec8c");
}

#[test]
fn one_changed_byte_changes_the_rev() {
    assert_ne!(rev(b"var a: u8 = 1\n"), rev(b"var a: u8 = 2\n"));
}
