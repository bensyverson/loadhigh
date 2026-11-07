// Game 4 — top-down adventure room, in Elm-TS.
import {
  game, u8, i8, fx, v2, Map, assets, Io, View,
  rand, abs, move, tile, settile, load, play, fade, dialog, step, running, target,
  Handle, // INVENTED: Handle — the type fade()/dialog() return for step(); the primer names the idea, not the type.
} from "gbhl";

// INVENTED: `palettes` and `tilePalettes` asset keys — a GBC background palette per tile kind; DMG ignores it.
const A = assets({
  sprites: { hero: "16x16 down1 down2 up1 up2 side1 side2", oldman: "16x16 down up side" },
  tiles: ["wall", "floor", "door_locked", "door_open", "sign", "grass"],
  sfx: ["item", "unlock"],
  palettes: ["blue", "red", "green", "brown"],
  tilePalettes: { floor: "green", grass: "green", wall: "brown", door_locked: "brown", door_open: "brown", sign: "brown" },
});

const room1 = Map({ "#": "wall", ".": "floor", ",": "grass", "D": "door_locked", "@": "spawn hero", "M": "spawn oldman" }, `
#########DD#########
#..................#
#..,,..............#
#..,,..........,,..#
#..............,,..#
#..................#
#....M.............#
#..................#
#..................#
#..........,,......#
#..........,,......#
#.........@........#
#..................#
#..,,..............#
#..,,..............#
####################`);

const room2 = Map({ "#": "wall", ".": "floor", ",": "grass", "S": "sign", "@": "spawn hero" }, `
####################
#..................#
#..................#
#.........S........#
#..................#
#..,,..........,,..#
#..,,..........,,..#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#........@.........#
#..................#
#########..#########`);

type Room = "room1" | "room2";
const ROOMS = { room1, room2 };

type Dir = "up" | "down" | "left" | "right";
const DIRS: Dir[] = ["up", "down", "left", "right"];
const DX: Record<Dir, i8> = { up: 0, down: 0, left: -1, right: 1 };
const DY: Record<Dir, i8> = { up: -1, down: 1, left: 0, right: 0 };

const HERO_SOLID = ["wall", "door_locked", "sign"];
const MAN_SOLID = ["wall", "door_locked", "door_open", "sign"];

type Mode = "play" | "talk" | "leaving" | "entering";
type Topic = "offer" | "closing"; // offer: the key question is open; closing: the next page ends the talk

type Hero = { pos: v2; vel: v2; facing: Dir; last: Dir; walk: u8 };
type OldMan = { pos: v2; vel: v2; dir: Dir; wait: u8; steps: u8 };

type Model = {
  room: Room;
  mode: Mode;               // anything but "play" freezes the hero and the Old Man
  topic: Topic;
  h: Handle | null;         // the fade or dialog in progress
  hasKey: boolean;
  doorOpened: boolean;      // the door's state; enterRoom re-applies it after load()
  hero: Hero;
  oldman: OldMan;           // live only in room1
};

function touching(ax: fx, ay: fx, b: v2): boolean {
  return abs(ax - b.x) < 16 && abs(ay - b.y) < 16;
}

function setVel(o: { vel: v2 }, d: Dir, speed: fx) {
  o.vel.x = DX[d] * speed;
  o.vel.y = DY[d] * speed;
}

function cell(px: fx): u8 {
  return (px / 8) | 0;
}

function openDoor() {
  settile(room1, 9, 0, "door_open");
  settile(room1, 10, 0, "door_open");
}

function enterRoom(m: Model, room: Room, fadeIn: boolean) {
  m.room = room;
  load(ROOMS[room]);
  const hero = m.hero;
  hero.walk = 0;
  if (room === "room1") {
    if (m.doorOpened) openDoor();
    // INVENTED: map.spawn(kind) — the pixel position of that kind's spawn character in the literal.
    const at = fadeIn ? { x: 72, y: 8 } : room1.spawn("hero"); // returning: just below the door
    hero.pos.x = at.x;
    hero.pos.y = at.y;
    hero.facing = hero.last = "down";                          // away from the door
    const o = m.oldman, start = room1.spawn("oldman");
    o.pos.x = start.x;
    o.pos.y = start.y;
    o.dir = "down";
    o.steps = 0;
    o.wait = rand(90, 120);
  } else {
    const at = room2.spawn("hero");                            // just inside the bottom doorway
    hero.pos.x = at.x;
    hero.pos.y = at.y;
    hero.facing = hero.last = "up";
  }
  if (fadeIn) {
    // INVENTED: named args as a trailing options object — fade(dir, frames, { color }), dialog(pages, { choice }), move(o, map, { solid }).
    m.h = fade("in", 16, { color: "white" });
    m.mode = "entering";
  } else {
    m.mode = "play";
  }
}

function openTalk(m: Model, h: Handle, topic: Topic) {
  m.h = h;
  m.topic = topic;
  m.mode = "talk";
}

// A pressed: talk to whatever the hero faces. Returns whether a dialogue opened.
function interact(m: Model): boolean {
  const h = m.hero;
  if (m.room === "room1" && touching(h.pos.x + DX[h.facing] * 4, h.pos.y + DY[h.facing] * 4, m.oldman.pos)) {
    if (m.hasKey) openTalk(m, dialog(["Good luck."]), "closing");
    else openTalk(m, dialog(["It's dangerous to go alone.", "Want my key?"], { choice: ["YES", "NO"] }), "offer");
    return true;
  }
  const tx = cell(h.pos.x + 8 + DX[h.facing] * 12), ty = cell(h.pos.y + 8 + DY[h.facing] * 12);
  if (m.room === "room2" && tile(room2, tx, ty) === "sign") {
    openTalk(m, dialog(["THE END?"]), "closing");
    return true;
  }
  return false;
}

function talking(m: Model) {
  const r = step(m.h!);
  if (r === running) return;
  if (m.topic === "closing") {
    m.mode = "play";
  } else if (r === 0) {
    m.hasKey = true;
    play("item");
    openTalk(m, dialog(["Take this KEY."]), "closing");
  } else {
    openTalk(m, dialog(["Suit yourself."]), "closing");
  }
}

function walkHero(m: Model, io: Io) {
  const h = m.hero;
  for (const d of DIRS) if (io.pressed[d]) h.last = d;
  if (!io.held[h.last]) for (const d of DIRS) if (io.held[d]) { h.last = d; break; }
  if (!io.held[h.last]) {
    h.walk = 0;
    return;
  }
  h.facing = h.last;
  setVel(h, h.facing, 1);
  if (m.room === "room1" && touching(h.pos.x + h.vel.x, h.pos.y + h.vel.y, m.oldman.pos)) setVel(h, h.facing, 0);
  const hit = move(h, ROOMS[m.room], { solid: HERO_SOLID });
  h.walk++;
  if (m.room === "room1" && hit.hity && h.facing === "up" && m.hasKey && tile(room1, cell(h.pos.x + 8), 0) === "door_locked") {
    openDoor();
    m.doorOpened = true;
    play("unlock");
  }
}

function wander(m: Model) {
  const o = m.oldman;
  if (o.steps === 0) {
    if (o.wait > 0) { o.wait--; return; }
    o.dir = DIRS[rand(0, 3)];
    setVel(o, o.dir, 0.5);
    o.steps = 32;            // 16 px at 0.5 px/f
    o.wait = rand(90, 120);  // the next pause
  }
  if (touching(o.pos.x + o.vel.x, o.pos.y + o.vel.y, m.hero.pos)) { o.steps = 0; return; }
  const hit = move(o, room1, { solid: MAN_SOLID });
  o.steps = hit.hitx || hit.hity ? 0 : o.steps - 1;
}

function leave(m: Model) {
  m.h = fade("out", 16, { color: "white" });
  m.mode = "leaving";
}

const SIDE_FRAME = 4; // hero frames in declaration order: down1 down2 up1 up2 side1 side2
const MAN_FRAME: Record<Dir, u8> = { down: 0, up: 1, left: 2, right: 2 }; // oldman: down up side

export default game<Model>({
  target: "both",
  maps: { room1, room2 },
  init: () => {
    const m: Model = {
      room: "room1", mode: "play", topic: "closing", h: null, hasKey: false, doorOpened: false,
      hero: { pos: { x: 0, y: 0 }, vel: { x: 0, y: 0 }, facing: "down", last: "down", walk: 0 },
      oldman: { pos: { x: 0, y: 0 }, vel: { x: 0, y: 0 }, dir: "down", wait: 0, steps: 0 },
    };
    enterRoom(m, "room1", false);
    return m;
  },
  update(m, io) {
    switch (m.mode) {
      case "talk":
        talking(m);
        return;
      case "leaving":
        if (step(m.h!) !== running) enterRoom(m, m.room === "room1" ? "room2" : "room1", true);
        return;
      case "entering":
        if (step(m.h!) !== running) m.mode = "play";
        return;
      case "play":
        if (io.pressed.a && interact(m)) return;
        walkHero(m, io);
        if (m.room === "room1") {
          wander(m);
          if (m.hero.pos.y < 8) leave(m);    // stepped into the open doorway
        } else if (m.hero.pos.y > 104) {
          leave(m);                          // stepped down into room 2's doorway
        }
    }
  },
  view(m, v) {
    const gbc = target() === "gbc";
    const h = m.hero;
    const base = h.facing === "down" ? 0 : h.facing === "up" ? 2 : SIDE_FRAME;
    v.sprite("hero", base + ((h.walk >> 3) & 1), h.pos.x, h.pos.y, h.facing === "left", gbc ? "blue" : 0);
    if (m.room === "room1") {
      const o = m.oldman;
      v.sprite("oldman", MAN_FRAME[o.dir], o.pos.x, o.pos.y, o.dir === "left", gbc ? "red" : 0);
    }
  },
});
