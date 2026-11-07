import { game, u8, Dir, Cell, Ring, Pool, Map, assets, tile, at, all, face, load, play } from "gbhl";

const A = assets({
  sprites: { hero: "16x16 down up side", crate: "16x16 plain placed" },
  tiles: ["wall", "floor", "target"], sfx: ["push", "bump"],
});

const LEGEND = { "#": "wall", " ": "floor", ".": "target", "$": "spawn crate", "*": "spawn crate on target",
                 "@": "spawn hero", "+": "spawn hero on target" } as const;
const LEVELS = [
  Map(LEGEND, `
#####
#@$.#
#####`, { cell: 16 }),
  Map(LEGEND, `
######
#    #
# #@ #
# $* #
# .* #
#    #
######`, { cell: 16 }),
  Map(LEGEND, `
#######
#.  # #
#.$   #
#.## $#
#  $ @#
#######`, { cell: 16 }),
];

type Step = { dir: Dir; pushed: boolean };
type Thing = { cell: Cell };
type Model = {
  scene: "play" | "clear" | "end";
  level: u8; moves: u8; banner: u8;
  hero: Thing & { facing: Dir };
  crates: Pool<Thing, 8>;
  history: Ring<Step, 64>;
};

function start(m: Model) {
  load(LEVELS[m.level], { hero: (c) => (m.hero.cell = c), crate: (c) => m.crates.spawn({ cell: c }) });
  m.scene = "play"; m.moves = 0; m.history.clear();
}

function step(m: Model, d: Dir) {
  m.hero.facing = d;
  const ahead = m.hero.cell.add(d);
  const crate = at(m.crates, ahead);
  const beyond = ahead.add(d);
  if (tile(ahead) === "wall" || (crate && (tile(beyond) === "wall" || at(m.crates, beyond)))) {
    play("bump");
    return;
  }
  if (crate) { crate.cell = beyond; play("push"); }
  m.hero.cell = ahead;
  m.history.push({ dir: d, pushed: !!crate });
  m.moves++;
  if (all(m.crates, (c) => tile(c.cell) === "target")) { m.scene = "clear"; m.banner = 90; }
}

function undo(m: Model) {
  const h = m.history.pop();
  if (!h) return;
  if (h.pushed) at(m.crates, m.hero.cell.add(h.dir))!.cell = m.hero.cell;
  m.hero.cell = m.hero.cell.sub(h.dir);
  m.hero.facing = h.dir;
  m.moves--;
}

export default game<Model>({
  target: "dmg",
  init: () => {
    const m: Model = { scene: "play", level: 0, moves: 0, banner: 0,
      hero: { cell: Cell(0, 0), facing: "down" }, crates: Pool(8), history: Ring(64) };
    start(m);
    return m;
  },
  update(m, io) {
    if (m.scene === "play") {
      const d = io.pressedDir;            // the direction pressed this frame, if any
      if (d) step(m, d);
      else if (io.pressed.b) undo(m);
      else if (io.pressed.select) start(m);
    } else if (m.scene === "clear") {
      if (--m.banner === 0) {
        if (++m.level < 3) start(m); else m.scene = "end";
      }
    } else if (io.pressed.start) {
      m.level = 0; start(m);
    }
  },
  view(m, v) {
    if (m.scene === "end") { v.center("THE END", 8); return; }
    v.map(LEVELS[m.level]);
    v.text(`L${m.level + 1}  MOVES ${m.moves}`, 1, 0);
    for (const c of m.crates.live) v.sprite("crate", tile(c.cell) === "target" ? "placed" : "plain", c.cell);
    v.sprite("hero", face(m.hero.facing), m.hero.cell);
    if (m.scene === "clear") v.center("CLEAR", 9);
  },
});
