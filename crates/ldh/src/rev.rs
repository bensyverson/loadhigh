//! A file's revision: the content hash `check` prints per file (07 ▸ Verbs ▸
//! Revisions), which `fix --rev` and `fmt --rev` will compare against.

/// FNV-1a's 64-bit offset basis and prime.
const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

/// The revision of a file holding `bytes`: `h-` and the 64-bit FNV-1a hash
/// of its bytes in 16 hex digits. It tells one version of a file from
/// another; it is not a defense against a forged file.
pub fn rev(bytes: &[u8]) -> String {
    let hash = bytes
        .iter()
        .fold(OFFSET, |h, &b| (h ^ u64::from(b)).wrapping_mul(PRIME));
    format!("h-{hash:016x}")
}
