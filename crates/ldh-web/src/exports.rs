//! The C-ABI exports the page's shim calls. Each is a line over [`Files`]
//! or [`Game`]; none decides anything. Handles are `Box` pointers the page
//! frees with the matching `_free`; byte buffers the page writes into are
//! made by `ldh_alloc`.
//!
//! # Safety contract (every `unsafe fn` here)
//! A handle is a pointer an export of this module returned and the page has
//! not freed; a (pointer, length) pair names bytes that are readable for
//! that length. The page's shim is the only caller and keeps both true.

use crate::{Files, Game};

/// `len` bytes of fresh memory for the page to write into; free it with
/// [`ldh_free`] and the same `len`.
#[unsafe(no_mangle)]
pub extern "C" fn ldh_alloc(len: usize) -> *mut u8 {
    let mut buf = vec![0u8; len.max(1)];
    let ptr = buf.as_mut_ptr();
    // The page owns it until `ldh_free`; `len.max(1)` keeps the size the
    // free side reconstructs the same for a zero-length ask.
    std::mem::forget(buf);
    ptr
}

/// Frees memory from [`ldh_alloc`].
///
/// # Safety
/// `ptr` came from `ldh_alloc(len)` and is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ldh_free(ptr: *mut u8, len: usize) {
    drop(unsafe { Vec::from_raw_parts(ptr, len.max(1), len.max(1)) });
}

/// An empty set of files.
#[unsafe(no_mangle)]
pub extern "C" fn ldh_files_new() -> *mut Files {
    Box::into_raw(Box::new(Files::new()))
}

/// Copies one file in: its path (UTF-8, `/`-separated, relative to the
/// game's folder) and its bytes.
///
/// # Safety
/// `files` is a live handle; both pairs are readable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ldh_files_add(
    files: *mut Files,
    path: *const u8,
    path_len: usize,
    data: *const u8,
    data_len: usize,
) {
    let path = String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(path, path_len) });
    let data = unsafe { std::slice::from_raw_parts(data, data_len) }.to_vec();
    unsafe { &mut *files }.add(&path, data);
}

/// Frees a set of files.
///
/// # Safety
/// `files` is a live handle, not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ldh_files_free(files: *mut Files) {
    drop(unsafe { Box::from_raw(files) });
}

/// Checks and starts the game in `files`; always returns a handle, which
/// says through [`ldh_game_running`] whether it started.
///
/// # Safety
/// `files` is a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ldh_game_open(files: *const Files) -> *mut Game {
    Box::into_raw(Box::new(Game::open(unsafe { &*files })))
}

/// Frees a game. The checked program it leaked stays until the wasm
/// instance goes (see `setup::start`).
///
/// # Safety
/// `game` is a live handle, not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ldh_game_free(game: *mut Game) {
    drop(unsafe { Box::from_raw(game) });
}

/// 1 while the game runs, 0 when it was refused or has stopped.
///
/// # Safety
/// `game` is a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ldh_game_running(game: *const Game) -> u32 {
    u32::from(unsafe { &*game }.running())
}

/// The diagnostics text (UTF-8): its address.
///
/// # Safety
/// `game` is a live handle; the bytes last until the next call on it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ldh_game_diagnostics_ptr(game: *const Game) -> *const u8 {
    unsafe { &*game }.diagnostics().as_ptr()
}

/// The diagnostics text's length in bytes.
///
/// # Safety
/// `game` is a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ldh_game_diagnostics_len(game: *const Game) -> usize {
    unsafe { &*game }.diagnostics().len()
}

/// The error text (UTF-8): its address.
///
/// # Safety
/// `game` is a live handle; the bytes last until the next call on it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ldh_game_error_ptr(game: *const Game) -> *const u8 {
    unsafe { &*game }.error().as_ptr()
}

/// The error text's length in bytes.
///
/// # Safety
/// `game` is a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ldh_game_error_len(game: *const Game) -> usize {
    unsafe { &*game }.error().len()
}

/// Why the music is not playing (UTF-8), empty while it is: its address.
///
/// # Safety
/// `game` is a live handle; the bytes last until the next call on it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ldh_game_music_error_ptr(game: *const Game) -> *const u8 {
    unsafe { &*game }.music_error().as_ptr()
}

/// The music error's length in bytes.
///
/// # Safety
/// `game` is a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ldh_game_music_error_len(game: *const Game) -> usize {
    unsafe { &*game }.music_error().len()
}

/// A key goes down (`down` 1) or up (0); `code` is the key map's index.
///
/// # Safety
/// `game` is a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ldh_game_key(game: *mut Game, code: u32, down: u32) {
    unsafe { &mut *game }.key(code, down != 0);
}

/// The clock moved `ms` milliseconds: 1 when a new frame is ready.
///
/// # Safety
/// `game` is a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ldh_game_update(game: *mut Game, ms: f64) -> u32 {
    u32::from(unsafe { &mut *game }.update_ms(ms))
}

/// The last frame's RGBA bytes: its address.
///
/// # Safety
/// `game` is a live handle; the bytes last until the next update.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ldh_game_frame_ptr(game: *const Game) -> *const u8 {
    unsafe { &*game }.frame().as_ptr()
}

/// The frame's length in bytes: 160 x 144 x 4, or 0 before the first.
///
/// # Safety
/// `game` is a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ldh_game_frame_len(game: *const Game) -> usize {
    unsafe { &*game }.frame().len()
}

/// The last update's sound (interleaved left and right `i16`): its address.
///
/// # Safety
/// `game` is a live handle; the samples last until the next update.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ldh_game_pcm_ptr(game: *const Game) -> *const i16 {
    unsafe { &*game }.pcm().as_ptr()
}

/// The sound's length in `i16` values (twice the sample frames); 0 when no
/// tick ran in the last update.
///
/// # Safety
/// `game` is a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ldh_game_pcm_len(game: *const Game) -> usize {
    unsafe { &*game }.pcm().len()
}

/// Renders sound at `hz` samples a second from now on: 1 when taken, 0
/// when refused.
///
/// # Safety
/// `game` is a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ldh_game_set_sound_rate(game: *mut Game, hz: u32) -> u32 {
    u32::from(unsafe { &mut *game }.set_sound_rate(hz))
}

/// The ticks run so far.
///
/// # Safety
/// `game` is a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ldh_game_ticks(game: *const Game) -> u32 {
    unsafe { &*game }.ticks()
}
