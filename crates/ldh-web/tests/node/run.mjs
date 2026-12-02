// Runs a game's tick loop in the compiled wasm, under Node, as the test
// harness's reference for the browser (crates/ldh-web/tests/it/wasm_node.rs).
//
//   node run.mjs WASM GAME_DIR TICKS SCRIPT_JSON OUT_RGBA [OUT_PCM RATE]
//
// SCRIPT_JSON is [[tick, keyName, down], ...]. Writes the last frame as raw
// RGBA to OUT_RGBA and prints one JSON line: ticks, running, diagnostics,
// error, and the wall time of the update loop in ms. With OUT_PCM and RATE
// it sets the sound rate before the first tick and writes every update's
// samples, concatenated, as little-endian 16-bit values.
import { readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { join, relative, sep } from "node:path";
import { performance } from "node:perf_hooks";
import { KEYS, load } from "../../../../web/ldh.js";

const [wasm, dir, ticksArg, scriptArg, out, pcmOut, rateArg] = process.argv.slice(2);
const ticks = Number(ticksArg);
const script = JSON.parse(scriptArg);
const FRAME_MS = 16.742708;

function* walk(root, d) {
  for (const name of readdirSync(d)) {
    const p = join(d, name);
    if (statSync(p).isDirectory()) yield* walk(root, p);
    else yield [relative(root, p).split(sep).join("/"), new Uint8Array(readFileSync(p))];
  }
}

const runtime = await (await load(readFileSync(wasm))).instantiate();
const game = runtime.open(walk(dir, dir));
let elapsed = 0;
if (game.running) {
  if (rateArg !== undefined && !game.setSoundRate(Number(rateArg))) {
    throw new Error(`the sound rate ${rateArg} was refused`);
  }
  const pcm = [];
  const start = performance.now();
  for (let tick = 0; tick < ticks; tick++) {
    for (const [at, key, down] of script) {
      if (at === tick) game.key(KEYS.indexOf(key), down);
    }
    if (!game.update(FRAME_MS)) throw new Error(`tick ${tick} drew no frame`);
    pcm.push(game.pcm());
  }
  elapsed = performance.now() - start;
  writeFileSync(out, game.frame());
  if (pcmOut !== undefined) {
    // Every update's samples, in order, as little-endian 16-bit values.
    const all = new Int16Array(pcm.reduce((n, p) => n + p.length, 0));
    let at = 0;
    for (const p of pcm) {
      all.set(p, at);
      at += p.length;
    }
    writeFileSync(pcmOut, new Uint8Array(all.buffer));
  }
}
console.log(
  JSON.stringify({
    ticks: game.ticks,
    running: game.running,
    diagnostics: game.diagnostics,
    error: game.error,
    ms: elapsed,
  }),
);
