// The shim over ldh-web's C-ABI exports (crates/ldh-web/src/exports.rs).
// It copies bytes in and out of wasm memory and decides nothing: the key
// map, pacing and pixels are Rust's (ldh-player). Plain ES module with no
// dependency, used by the page and by the Node parity test.

const encoder = new TextEncoder();
const decoder = new TextDecoder();

/** Key codes are indices of ldh-player's KEY_MAP (a Rust test holds this order). */
export const KEYS = ["Up", "Down", "Left", "Right", "X", "Z", "Enter", "Backspace"];

export const SCREEN_WIDTH = 160;
export const SCREEN_HEIGHT = 144;

/** Compiles wasm bytes once; each `instantiate()` is a fresh heap. */
export async function load(wasmBytes) {
  const module = await WebAssembly.compile(wasmBytes);
  return {
    async instantiate() {
      const { exports } = await WebAssembly.instantiate(module, {});
      return new Runtime(exports);
    },
  };
}

export class Runtime {
  constructor(exports) {
    this.x = exports;
  }

  // Memory may grow, which detaches old views: make one per use.
  bytes() {
    return new Uint8Array(this.x.memory.buffer);
  }

  put(data) {
    const ptr = this.x.ldh_alloc(data.length);
    this.bytes().set(data, ptr);
    return ptr;
  }

  text(ptr, len) {
    return decoder.decode(this.bytes().subarray(ptr, ptr + len));
  }

  /**
   * Opens a game from `files`, an iterable of [relativePath, Uint8Array].
   * Always returns a Game; `running` says whether it started.
   */
  open(files) {
    const x = this.x;
    const set = x.ldh_files_new();
    for (const [path, data] of files) {
      const p = encoder.encode(path);
      const pp = this.put(p);
      const dp = this.put(data);
      x.ldh_files_add(set, pp, p.length, dp, data.length);
      x.ldh_free(pp, p.length);
      x.ldh_free(dp, data.length);
    }
    const handle = x.ldh_game_open(set);
    x.ldh_files_free(set);
    return new Game(this, handle);
  }
}

export class Game {
  constructor(runtime, handle) {
    this.rt = runtime;
    this.h = handle;
  }

  get running() {
    return this.rt.x.ldh_game_running(this.h) === 1;
  }

  get diagnostics() {
    const x = this.rt.x;
    return this.rt.text(x.ldh_game_diagnostics_ptr(this.h), x.ldh_game_diagnostics_len(this.h));
  }

  get error() {
    const x = this.rt.x;
    return this.rt.text(x.ldh_game_error_ptr(this.h), x.ldh_game_error_len(this.h));
  }

  // Why the music is not playing, "" while it is; the game plays on without it.
  get musicError() {
    const x = this.rt.x;
    return this.rt.text(x.ldh_game_music_error_ptr(this.h), x.ldh_game_music_error_len(this.h));
  }

  get ticks() {
    return this.rt.x.ldh_game_ticks(this.h);
  }

  key(code, down) {
    this.rt.x.ldh_game_key(this.h, code, down ? 1 : 0);
  }

  /** Hands the clock's elapsed milliseconds in; true when a new frame is ready. */
  update(ms) {
    return this.rt.x.ldh_game_update(this.h, ms) === 1;
  }

  /** The last frame as 160x144 RGBA bytes (a copy), empty before the first. */
  frame() {
    const x = this.rt.x;
    const len = x.ldh_game_frame_len(this.h);
    const ptr = x.ldh_game_frame_ptr(this.h);
    return this.rt.bytes().slice(ptr, ptr + len);
  }

  /**
   * The sound the last update rendered, as interleaved 16-bit left/right
   * samples (a copy): every tick that update ran, empty when none was due.
   */
  pcm() {
    const x = this.rt.x;
    const len = x.ldh_game_pcm_len(this.h);
    if (len === 0) return new Int16Array(0);
    const ptr = x.ldh_game_pcm_ptr(this.h);
    return new Int16Array(x.memory.buffer.slice(ptr, ptr + len * 2));
  }

  /** Renders sound at the device's rate from now on; false when refused. */
  setSoundRate(hz) {
    return this.rt.x.ldh_game_set_sound_rate(this.h, hz) === 1;
  }

  free() {
    this.rt.x.ldh_game_free(this.h);
  }
}
