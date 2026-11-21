//! The RGBDS assembly `ldh build` would hand gbcli for a game, printed on
//! stdout, to read the backend's code beside a cycle profile.
//!
//! Usage: `cargo run -q -p ldh --example emit_asm -- PATH [PASSES]
//! [--measuring]`, PASSES as `ldh build --passes` takes it (default all).
//! `--measuring` prints the banked measuring build's assembly instead
//! (ldh_gb::emit_measuring), which a banked game links first, and which
//! holds banks.asm's words beside every kernel's: the only build that
//! showed HRAM past its 127 bytes in the music app (patterns.md Errata 298).

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let measuring = args.iter().any(|a| a == "--measuring");
    args.retain(|a| a != "--measuring");
    let Some(path) = args.first() else {
        eprintln!("usage: emit_asm PATH [PASSES] [--measuring]");
        std::process::exit(2);
    };
    let passes = match args.get(1) {
        Some(list) => ldh_opt::Passes::parse(list).unwrap_or_else(|e| {
            eprintln!("emit_asm: {e}");
            std::process::exit(2)
        }),
        None => ldh_opt::Passes::all(),
    };
    let made = ldh::game::load(path, None).and_then(|g| {
        let checked = ldh::game::check(path, &g)?;
        ldh::build::lower_and_emit(&ldh::build::gbcli(), path, &checked, &passes)
    });
    let asm = made.map(|(lir, asm)| {
        if measuring {
            ldh_gb::emit_measuring(&lir).map(|b| b.asm)
        } else {
            Ok(asm)
        }
    });
    match asm {
        Ok(Ok(asm)) => print!("{asm}"),
        Ok(Err(e)) => {
            eprintln!("emit_asm: {e:?}");
            std::process::exit(1)
        }
        Err(e) => {
            eprintln!("emit_asm: {e:?}");
            std::process::exit(1)
        }
    }
}
