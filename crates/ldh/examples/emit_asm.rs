//! The RGBDS assembly `ldh build` would hand gbcli for a game, printed on
//! stdout, to read the backend's code beside a cycle profile.
//!
//! Usage: `cargo run -q -p ldh --example emit_asm -- PATH [PASSES]`, PASSES
//! as `ldh build --passes` takes it (default all).

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = args.first() else {
        eprintln!("usage: emit_asm PATH [PASSES]");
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
    match made {
        Ok((_, asm)) => print!("{asm}"),
        Err(e) => {
            eprintln!("emit_asm: {e:?}");
            std::process::exit(1)
        }
    }
}
