//! `ldh`, the thin executable: argv to library calls to output; it holds no
//! decisions (design part 07 ▸ Rust workspace). Today it prints only a stub of
//! the primer, which design part 07 ▸ Verbs caps at 40 lines.

const PRIMER: &str = "\
ldh - LoadHigh, a language for making Game Boy games

This is a stub: no verb is implemented yet.
Design: project/design/07-toolchain-cli.md
";

fn main() {
    print!("{PRIMER}");
}
