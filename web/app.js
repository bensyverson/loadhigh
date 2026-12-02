// The page: picks a game folder, hands its files to the wasm player, runs
// the loop with requestAnimationFrame and draws the RGBA frame to a canvas.
// Rules (key map, pacing, pixels) are Rust's; this file wires the browser.
import { KEYS, SCREEN_HEIGHT, SCREEN_WIDTH, load } from "./ldh.js";
import { SoundOut } from "./audio.js";

const $ = (id) => document.getElementById(id);
const canvas = $("screen");
const ctx = canvas.getContext("2d");
const image = ctx.createImageData(SCREEN_WIDTH, SCREEN_HEIGHT);

// The browser's key names for ldh-player's keys (the same as `ldh play`).
const KEY_FOR = {
  ArrowUp: "Up",
  ArrowDown: "Down",
  ArrowLeft: "Left",
  ArrowRight: "Right",
  KeyX: "X",
  KeyZ: "Z",
  Enter: "Enter",
  Backspace: "Backspace",
};

let wasm; // compiled once; each game gets a fresh instance (a fresh heap).
let game = null;
let frameHandle = 0;
let lastTime = 0;
let stats = { ms: 0, updates: 0, ticks: 0 };
let sound = null; // a SoundOut once the person has enabled sound.

function soundLabel() {
  $("sound").textContent = sound.muted ? "Sound muted (press M)" : "Sound on (press M to mute)";
}

// A click is the user gesture browsers require before any sound.
$("sound").addEventListener("click", async () => {
  if (sound) return;
  const out = new SoundOut();
  try {
    await out.enable();
  } catch (e) {
    show("error", `Sound did not start: ${e}`);
    return;
  }
  sound = out;
  if (game) game.setSoundRate(sound.rate);
  soundLabel();
  $("sound-how").textContent = `Playing through ${sound.how} at ${sound.rate} Hz.`;
  canvas.focus();
});

async function compiled() {
  if (!wasm) {
    const response = await fetch("ldh_web.wasm");
    if (!response.ok) throw new Error("ldh_web.wasm is missing: run scripts/build-web.sh");
    wasm = await load(await response.arrayBuffer());
  }
  return wasm;
}

function show(id, text) {
  const el = $(id);
  el.textContent = text;
  el.hidden = !text;
}

function stop() {
  cancelAnimationFrame(frameHandle);
  frameHandle = 0;
  if (game) game.free();
  game = null;
}

/** files: [relativePath, Uint8Array][] with the game folder as the root. */
async function start(files, label) {
  stop();
  show("diagnostics", "");
  show("error", "");
  show("music-note", "");
  $("screen-wrap").hidden = true;
  $("status").textContent = `Loading ${label}...`;
  try {
    const runtime = (await (await compiled()).instantiate());
    game = runtime.open(files);
  } catch (e) {
    $("status").textContent = "Could not start the player.";
    show("error", String(e));
    return;
  }
  show("diagnostics", game.diagnostics);
  show("music-note", game.musicError);
  if (sound && game.running) game.setSoundRate(sound.rate);
  if (!game.running) {
    $("status").textContent = `${label} did not start.`;
    show("error", game.error);
    return;
  }
  $("status").textContent = `${label} is running.`;
  $("screen-wrap").hidden = false;
  fit();
  canvas.focus();
  stats = { ms: 0, updates: 0, ticks: 0 };
  lastTime = performance.now();
  frameHandle = requestAnimationFrame(loop);
}

function loop(now) {
  if (!game) return;
  const before = game.ticks;
  const t0 = performance.now();
  const ready = game.update(now - lastTime);
  stats.ms += performance.now() - t0;
  stats.ticks += game.ticks - before;
  stats.updates += 1;
  lastTime = now;
  if (sound) {
    const pcm = game.pcm();
    if (pcm.length > 0) sound.push(pcm);
  }
  if (ready) {
    image.data.set(game.frame());
    ctx.putImageData(image, 0, 0);
  }
  if (!game.running) {
    show("error", game.error);
    $("status").textContent = "The game stopped.";
    return;
  }
  if (stats.updates % 30 === 0) show("music-note", game.musicError);
  if (stats.updates % 30 === 0 && stats.ticks > 0) {
    $("stats").textContent =
      `${(stats.ms / stats.ticks).toFixed(2)} ms per tick in this browser ` +
      `(${stats.ticks} ticks, pacing the DMG's 59.73 per second)`;
  }
  frameHandle = requestAnimationFrame(loop);
}

// Integer scale: the largest whole multiple that fits the column.
function fit() {
  const room = Math.min(window.innerWidth - 32, 720);
  const scale = Math.max(1, Math.floor(room / SCREEN_WIDTH));
  canvas.style.width = `${SCREEN_WIDTH * scale}px`;
  canvas.style.height = `${SCREEN_HEIGHT * scale}px`;
}
window.addEventListener("resize", fit);

for (const type of ["keydown", "keyup"]) {
  window.addEventListener(type, (event) => {
    if (event.code === "KeyM" && sound) {
      if (type === "keydown" && !event.repeat) {
        sound.toggleMute();
        soundLabel();
      }
      return;
    }
    const name = KEY_FOR[event.code];
    if (!game || name === undefined) return;
    event.preventDefault();
    if (event.repeat) return;
    game.key(KEYS.indexOf(name), type === "keydown");
  });
}

// A folder chosen: the first path segment is the folder itself, which is
// the game's root, so it is dropped from every path.
function fromInput(fileList) {
  const files = [...fileList];
  const root = files[0]?.webkitRelativePath.split("/")[0] ?? "game";
  return { files, root, path: (f) => f.webkitRelativePath.split("/").slice(1).join("/") };
}

async function readAll(files, path) {
  return Promise.all(
    files.map(async (f) => [path(f), new Uint8Array(await f.arrayBuffer())]),
  );
}

$("folder").addEventListener("change", async (event) => {
  const { files, root, path } = fromInput(event.target.files);
  if (files.length === 0) return;
  await start(await readAll(files, path), root);
});

// Drag and drop: walk the dropped folder's entries.
async function walk(entry, prefix, out) {
  if (entry.isFile) {
    const file = await new Promise((ok, no) => entry.file(ok, no));
    out.push([prefix + entry.name, new Uint8Array(await file.arrayBuffer())]);
  } else if (entry.isDirectory) {
    const reader = entry.createReader();
    for (;;) {
      const batch = await new Promise((ok, no) => reader.readEntries(ok, no));
      if (batch.length === 0) break;
      for (const child of batch) await walk(child, `${prefix}${entry.name}/`, out);
    }
  }
}

const drop = $("drop");
drop.addEventListener("dragover", (e) => {
  e.preventDefault();
  drop.classList.add("over");
});
drop.addEventListener("dragleave", () => drop.classList.remove("over"));
drop.addEventListener("drop", async (e) => {
  e.preventDefault();
  drop.classList.remove("over");
  const entry = [...e.dataTransfer.items].map((i) => i.webkitGetAsEntry()).find((x) => x?.isDirectory);
  if (!entry) {
    show("error", "Drop a game folder, not single files.");
    return;
  }
  const out = [];
  const reader = entry.createReader();
  for (;;) {
    const batch = await new Promise((ok, no) => reader.readEntries(ok, no));
    if (batch.length === 0) break;
    for (const child of batch) await walk(child, "", out);
  }
  await start(out, entry.name);
});
