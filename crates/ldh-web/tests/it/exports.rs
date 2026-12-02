//! The C-ABI surface driven as the page's shim drives it: bytes copied
//! into allocated memory, handles passed back. Natively the pointers are
//! real, so the same calls the wasm exports take run here.

#![allow(unsafe_code)]

use ldh_web::exports::*;

use crate::support::{example, read_folder, single};

const FRAME_MS: f64 = 16.742_708;

/// Copies `bytes` into memory the library allocated, as the shim does.
fn put(bytes: &[u8]) -> *mut u8 {
    let p = ldh_alloc(bytes.len().max(1));
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len()) };
    p
}

fn text(ptr: *const u8, len: usize) -> String {
    String::from_utf8(unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec()).unwrap()
}

fn add(files: *mut ldh_web::Files, path: &str, bytes: &[u8]) {
    let (p, d) = (put(path.as_bytes()), put(bytes));
    unsafe { ldh_files_add(files, p, path.len(), d, bytes.len()) };
    unsafe { ldh_free(p, path.len().max(1)) };
    unsafe { ldh_free(d, bytes.len().max(1)) };
}

fn handle(f: &ldh_web::Files, names: &[&str]) -> *mut ldh_web::Files {
    let h = ldh_files_new();
    for n in names {
        add(h, n, f.get(n).unwrap());
    }
    h
}

#[test]
fn alloc_gives_distinct_memory_that_frees() {
    let a = ldh_alloc(16);
    let b = ldh_alloc(16);
    assert!(!a.is_null() && !b.is_null() && a != b);
    unsafe { ldh_free(a, 16) };
    unsafe { ldh_free(b, 16) };
}

#[test]
fn a_bad_game_reports_diagnostics_through_the_exports() {
    let src = single("bad.ldh", "scene main {\n  nope()\n}\n");
    let files = handle(&src, &["bad.ldh"]);
    let game = unsafe { ldh_game_open(files) };
    unsafe { ldh_files_free(files) };
    assert_eq!(unsafe { ldh_game_running(game) }, 0);
    let d = unsafe {
        text(
            ldh_game_diagnostics_ptr(game),
            ldh_game_diagnostics_len(game),
        )
    };
    assert!(d.contains("bad.ldh:2:"), "{d}");
    assert_eq!(unsafe { ldh_game_update(game, 100.0) }, 0);
    assert_eq!(unsafe { ldh_game_frame_len(game) }, 0);
    unsafe { ldh_game_free(game) };
}

#[test]
fn pong_runs_through_the_exports_and_matches_the_library() {
    let pong = read_folder(&example("pong"));
    // Pong's art is under assets/, so hand every file over.
    let files = ldh_files_new();
    for n in all_names(&example("pong")) {
        add(files, &n, pong.get(&n).unwrap());
    }
    let game = unsafe { ldh_game_open(files) };
    unsafe { ldh_files_free(files) };
    assert_eq!(unsafe { ldh_game_running(game) }, 1);

    let mut lib = ldh_web::Game::open(&pong);
    for tick in 0..30u32 {
        if tick == 5 {
            unsafe { ldh_game_key(game, 6, 1) };
            lib.key(6, true);
        }
        let ready = unsafe { ldh_game_update(game, FRAME_MS) };
        assert_eq!(ready, 1);
        assert!(lib.update_ms(FRAME_MS));
    }
    let len = unsafe { ldh_game_frame_len(game) };
    let got = unsafe { std::slice::from_raw_parts(ldh_game_frame_ptr(game), len) };
    assert_eq!(got, lib.frame());
    assert_eq!(unsafe { ldh_game_ticks(game) }, 30);
    unsafe { ldh_game_free(game) };
}

fn all_names(dir: &std::path::Path) -> Vec<String> {
    fn go(root: &std::path::Path, dir: &std::path::Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                go(root, &p, out);
            } else {
                out.push(p.strip_prefix(root).unwrap().to_str().unwrap().to_owned());
            }
        }
    }
    let mut out = Vec::new();
    go(dir, dir, &mut out);
    out
}
