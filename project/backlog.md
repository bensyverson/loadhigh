# Backlog

Work decided against, parked rather than dropped in silence. Nothing here is scheduled or blocking — active work lives in `job`. Read it before proposing something that sounds novel; it may already have been weighed and parked.

- **One dated H2 per item:** what it is, why it's parked, and *what would un-park it*.
- **Delete an item when it lands, or when it stops being plausible.** A long list is one nobody reads.
- **Something parked that turns out to be needed becomes a task in `job`** — move it, don't work it from here.

Format: one dated H2 per entry, a headline, then what it is, why it's parked, and the trigger that would revive it.

---

## 2026-11-07 — A web-based IDE and game design app

**What:** a browser app that edits a LoadHigh game, runs it, shows its budgets, and builds the ROM, built on LoadHigh's and gbcli's crates. Ben raised it on 2026-11-07. **Why parked:** nothing is implemented yet, and edition 1 must first prove the language end to end. **What keeps the door open now:** LoadHigh's core crates (syntax, types, interpreter, lowering, asm emission) do no I/O, spawn no processes, and assume no threads or wall clock, so they can compile to `wasm32`; the interpreter hands out a 160×144 framebuffer instead of drawing. gbcli's non-portable parts are the RGBDS subprocesses (`gbcli-build`) and the on-disk session bundle (`gbcli-bundle`); SameBoy is vendored C behind the `gbcli-core` trait. **Paths, cheapest first:** a desktop app with a web UI (Tauri) over the native crates; a browser UI talking to gbcli's server; a fully in-browser build with the interpreter in WASM first (instant play without RGBDS or an emulator), then SameBoy and RGBDS compiled to WASM [I: both are portable C/C++; recalled, not checked, that RGBDS has run in a browser before]. **Un-park when:** the conviction review rules go and edition 1's interpreter exists, or Ben asks for a prototype sooner.
