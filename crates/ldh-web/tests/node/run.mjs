// Runs a game's tick loop in the compiled wasm, under Node, as the test
// harness's reference for the browser (crates/ldh-web/tests/it/wasm_node.rs).
//
//   node run.mjs WASM GAME_DIR TICKS SCRIPT_JSON OUT_RGBA
//
// SCRIPT_JSON is [[tick, keyName, down], ...]. Writes the last frame as raw
// RGBA to OUT_RGBA and prints one JSON line: ticks, running, diagnostics,
// error, and the wall time of the update loop in ms.
import { readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { join, relative, sep } from "node:path";
import { performance } from "node:perf_hooks";
import { KEYS, load } from "../../../../web/ldh.js";

const [wasm, dir, ticksArg, scriptArg, out] = process.argv.slice(2);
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
  const start = performance.now();
  for (let tick = 0; tick < ticks; tick++) {
    for (const [at, key, down] of script) {
      if (at === tick) game.key(KEYS.indexOf(key), down);
    }
    if (!game.update(FRAME_MS)) throw new Error(`tick ${tick} drew no frame`);
  }
  elapsed = performance.now() - start;
  writeFileSync(out, game.frame());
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
