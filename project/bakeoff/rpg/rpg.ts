import {
  game, u8, u16, i8, i16, pos, v2, Map, Handle, Io, View, assets,
  rand, clamp, min, max, tile, flash, dialog, step, save, restore,
  pad2,          // INVENTED: pad2(n) — the TS spelling of common.md's "{n:02}" inside a template
} from "gbhl";

const A = assets({
  sprites: {
    hero: "16x16 down1 down2 up1 up2 side1 side2",
    slime: "48x48 idle", bat: "48x48 idle", golem: "48x48 idle",
  },
  tiles: ["wall", "water", "floor", "grass", "inn", "save_crystal", "town_floor"],
});

// ------------------------------------------------------------------ data

type Stat = "hp" | "mp" | "atk" | "def" | "spd";
type Row = { [s in Stat]: u8 };

const HERO = 0, MAGE = 1;
const PARTY: readonly { name: "HERO" | "MAGE"; base: Row; grow: Row }[] = [
  //                       HP      MP      ATK     DEF     SPD
  { name: "HERO", base: { hp: 30, mp: 0,  atk: 8, def: 5, spd: 6 }, grow: { hp: 6, mp: 0, atk: 2, def: 2, spd: 1 } },
  { name: "MAGE", base: { hp: 20, mp: 12, atk: 4, def: 3, spd: 8 }, grow: { hp: 3, mp: 3, atk: 1, def: 1, spd: 2 } },
];

const SLIME = 0, BAT = 1, GOLEM = 2;
const ENEMY = [
  { name: "SLIME", art: "slime", hp: 12, atk: 5, def: 2, spd: 3, xp: 3,  g: 2 },
  { name: "BAT",   art: "bat",   hp: 9,  atk: 6, def: 1, spd: 9, xp: 4,  g: 3 },
  { name: "GOLEM", art: "golem", hp: 30, atk: 9, def: 7, spd: 2, xp: 12, g: 10 },
] as const;

const ENCOUNTER = [                 // each enemy's kind: rand(1, 100) walks the running total
  { kind: SLIME, pct: 50 },
  { kind: BAT,   pct: 35 },
  { kind: GOLEM, pct: 15 },
] as const;

const FIRE = 0, HEAL = 1;
const SPELL = [
  { name: "FIRE", mp: 4, power: 10, spread: 4 },   // power + rand(0, spread) to every living enemy, ignores DEF
  { name: "HEAL", mp: 3, power: 20, spread: 0 },   // restores power HP to one ally, up to max
] as const;

const XP_NEED = [0, 0, 10, 30, 60, 100] as const;  // total XP to reach level n (index = level)
const SUFFIX = ["", " A", " B", " C"] as const;
const MAX_LEVEL = 5;
const ENCOUNTER_ODDS = 12, RUN_ODDS = 2, POTION_HP = 30, INN_COST = 10;
const START_GOLD = 20, START_POTIONS = 3, START: [u8, u8] = [4, 3];
const HOLD = 40, CELL = 16, MAP_PX = 40 * 16, QUEUE = 16, NONE = 255;
const FIGHT = 0, MAGIC = 1, ITEM = 2, RUN = 3;
const COMMANDS = ["FIGHT", "MAGIC", "ITEM", "RUN"] as const;

const WORLD = Map({
  "#": "wall", "~": "water", ".": "floor", ":": "grass", "I": "inn", "S": "save_crystal", ",": "town_floor",
}, `
{#*40}
#{,*8}#{.*14}{:*15}#
#,I,,,,S,#{.*14}{:*15}#
#{,*8}#{.*6}{~*6}{.*2}{:*15}#
#{,*8}#{.*5}{~*8}.{:*15}#
#{,*8}{.*6}{~*8}{:*16}#
#{,*8}#{.*5}{~*6}{.*3}{:*15}#
{#*4},,{#*4}{.*29}#
#{.*38}#
#{.*4}{:*10}{.*4}{#*6}{.*4}{:*9}.#
#{.*4}{:*10}{.*4}#{.*4}#{.*4}{:*9}.#
#{.*4}{:*10}{.*4}#.{,*2}.#{.*4}{:*9}.#
#{.*4}{:*10}{.*4}#.SI.#{.*4}{:*9}.#
#{.*4}{:*10}{.*4}#{.*4}#{.*4}{:*9}.#
#{.*4}{:*10}{.*4}{#*2}..{#*2}{.*4}{:*9}.#
#{.*38}#
#{:*12}{.*2}{~*10}{.*2}{:*12}#
#{:*12}{.*2}{~*10}{.*2}{:*12}#
#{:*12}.{~*12}.{:*12}#
#{:*12}.{~*12}.{:*12}#
#{:*12}{.*2}{~*10}{.*2}{:*12}#
#{.*38}#
#{:*6}{#*8}{.*10}{#*8}{:*6}#
#{:*6}#{:*6}#{.*10}#{:*6}#{:*6}#
#{:*6}#{:*6}#{.*10}#{:*6}#{:*6}#
#{:*6}#{:*6}{.*12}{:*6}#{:*6}#
#{:*6}#{:*6}#{.*10}#{:*6}#{:*6}#
#{:*6}{#*3}..{#*3}{.*10}{#*3}..{#*3}{:*6}#
#{.*38}#
#{:*38}#
#{:*38}#
#{:*10}{~*4}{:*10}{~*4}{:*10}#
#{:*10}{~*4}{:*10}{~*4}{:*10}#
#{:*38}#
#{:*38}#
#{.*38}#
#{.*16}{#*6}{.*16}#
#{.*16}#,,,,#{.*16}#
#{.*16}#,SI,{.*17}#
{#*40}`, { cell: 16 });           // INVENTED: Map(..., { cell: 16 }) — the primer gives no TS spelling for `cell 16`

// ------------------------------------------------------------------ model

type Dir = "up" | "down" | "left" | "right";
const DV: { [d in Dir]: { x: i16; y: i16 } } = {
  up: { x: 0, y: -1 }, down: { x: 0, y: 1 }, left: { x: -1, y: 0 }, right: { x: 1, y: 0 },
};

// Battle messages are data: the view formats them, since the subset has no string values.
type MsgKind =
  | "attack" | "down" | "defeated" | "casts_fire" | "burn" | "heal" | "potion"
  | "nothing" | "no_potions" | "no_mp" | "escaped" | "no_escape" | "won" | "level" | "fell";
type Msg = { kind: MsgKind; a: u8; b: u8; n: u16; n2: u16 };   // a, b: combatant ids
type Plan = { act: u8; spell: u8; tgt: u8 };
type Menu = "none" | "act" | "spell" | "foe" | "ally";

type Model = {
  scene: "boot" | "title" | "world" | "battle";
  // saved
  hx: u8; hy: u8;
  lvl: [u8, u8]; xp: [u16, u16]; hp: [u8, u8]; mp: [u8, u8];
  gold: u16; potions: u8;
  // title
  hasSave: boolean; tsel: u8;
  // overworld
  px: pos; py: pos; dir: Dir; walk: u8;
  status: boolean;
  dlg: Handle<i8> | null; dlgKind: "inn" | "save" | "info";
  fx: Handle<void> | null;
  // battle — combatant ids: 0 HERO, 1 MAGE, 2..4 enemy slots 0..2
  nfoes: u8; fk: [u8, u8, u8]; fhp: [u8, u8, u8]; fsuf: [u8, u8, u8];
  phase: "choose" | "act";
  menu: Menu; from: Menu; turn: u8; cur: u8; scur: u8; tcur: u8;
  plan: [Plan, Plan];
  acted: [boolean, boolean, boolean, boolean, boolean];
  queue: Msg[]; qn: u8; qi: u8; hold: u8;          // fixed capacity QUEUE
  after: "none" | "world" | "title";               // where to go once the queue drains
};

// ------------------------------------------------------------------ formulas

const stat = (m: Model, i: u8, s: Stat): u8 => PARTY[i].base[s] + PARTY[i].grow[s] * (m.lvl[i] - 1);
const atk = (m: Model, c: u8): u8 => (c < 2 ? stat(m, c, "atk") : ENEMY[m.fk[c - 2]].atk);
const dfn = (m: Model, c: u8): u8 => (c < 2 ? stat(m, c, "def") : ENEMY[m.fk[c - 2]].def);
const spd = (m: Model, c: u8): u8 => (c < 2 ? stat(m, c, "spd") : ENEMY[m.fk[c - 2]].spd);
const alive = (m: Model, c: u8): boolean => (c < 2 ? m.hp[c] > 0 : c - 2 < m.nfoes && m.fhp[c - 2] > 0);
const partyAlive = (m: Model) => alive(m, HERO) || alive(m, MAGE);
const foesAlive = (m: Model) => alive(m, 2) || alive(m, 3) || alive(m, 4);

// SPD order, highest first; ties to the party, then table order — which is id order.
const key = (m: Model, c: u8): u8 => spd(m, c) * 8 + 7 - c;
function nextActor(m: Model): u8 {
  let best: u8 = NONE;
  for (let c = 0; c < 5; c++)
    if (alive(m, c) && !m.acted[c] && (best === NONE || key(m, c) > key(m, best))) best = c;
  return best;
}

// first living combatant in base..base+n−1 at or after slot `from`, stepping by `stride` (1 or n−1)
function seek(m: Model, base: u8, n: u8, from: u8, stride: u8): u8 {
  let j = from;
  for (let k = 0; k < n; k++) {
    if (alive(m, base + j)) return base + j;
    j = (j + stride) % n;
  }
  return NONE;
}

function rollKind(r: u8): u8 {
  let total = 0;
  for (const row of ENCOUNTER) {
    total += row.pct;
    if (r <= total) return row.kind;
  }
  return GOLEM;
}

function say(m: Model, kind: MsgKind, a: u8 = 0, b: u8 = 0, n: u16 = 0, n2: u16 = 0) {
  if (m.qn === 0) m.hold = HOLD;
  m.queue[m.qn] = { kind, a, b, n, n2 };
  m.qn += 1;
}

// ------------------------------------------------------------------ scenes

function newGame(m: Model) {
  m.hx = START[0]; m.hy = START[1];
  m.gold = START_GOLD; m.potions = START_POTIONS;
  for (let i = 0; i < 2; i++) {
    m.lvl[i] = 1; m.xp[i] = 0;
    m.hp[i] = stat(m, i, "hp"); m.mp[i] = stat(m, i, "mp");
  }
}

function enterTitle(m: Model) {
  m.scene = "title";
  m.hasSave = restore(0);        // fills the saved fields only when the checksum holds
  m.tsel = 0;
}

function enterWorld(m: Model) {
  m.scene = "world";
  m.px = m.hx * CELL; m.py = m.hy * CELL; m.walk = 0;
  m.status = false;
}

function enterBattle(m: Model) {
  m.scene = "battle";
  m.nfoes = rand(1, 3);
  for (let f = 0; f < m.nfoes; f++) {
    m.fk[f] = rollKind(rand(1, 100));
    m.fhp[f] = ENEMY[m.fk[f]].hp;
  }
  for (let f = 0; f < m.nfoes; f++) {            // "SLIME A", "SLIME B"; a lone kind has no letter
    let same = 0, before = 0;
    for (let g = 0; g < m.nfoes; g++)
      if (m.fk[g] === m.fk[f]) { same++; if (g < f) before++; }
    m.fsuf[f] = same > 1 ? before + 1 : 0;
  }
  m.qn = 0; m.qi = 0; m.after = "none";
  startRound(m);
}

function startRound(m: Model) {
  m.phase = "choose";
  for (let c = 0; c < 5; c++) m.acted[c] = false;
  m.turn = seek(m, 0, 2, 0, 1);
  m.menu = "act"; m.cur = 0;
}

// ------------------------------------------------------------------ update: title & overworld

function title(m: Model, io: Io) {
  const n = m.hasSave ? 2 : 1;
  if (io.pressed.up || io.pressed.down) m.tsel = (m.tsel + 1) % n;
  if (io.pressed.a) {
    if (m.tsel === 0) newGame(m);                 // CONTINUE: restore() already loaded it
    enterWorld(m);
  }
}

const blocked = (x: u8, y: u8) => { const t = tile(WORLD, x, y); return t === "wall" || t === "water"; };
const dirOf = (d: { x: i16; y: i16 }): Dir =>
  d.y < 0 ? "up" : d.y > 0 ? "down" : d.x < 0 ? "left" : "right";

function world(m: Model, io: Io) {
  if (m.fx) {
    if (step(m.fx) !== "running") { m.fx = null; enterBattle(m); }
    return;
  }
  if (m.dlg) {
    const r = step(m.dlg);
    if (r === "running") return;
    m.dlg = null;
    if (m.dlgKind === "inn" && r === 0) {
      if (m.gold >= INN_COST) {
        m.gold -= INN_COST;
        for (let i = 0; i < 2; i++) { m.hp[i] = stat(m, i, "hp"); m.mp[i] = stat(m, i, "mp"); }
      } else {
        m.dlg = dialog(["Not enough gold."]); m.dlgKind = "info";
      }
    } else if (m.dlgKind === "save" && r === 0) save(0);
    return;
  }
  if (m.status) {
    if (io.pressed.b || io.pressed.start) m.status = false;
    return;
  }
  if (m.walk === 0) {
    if (io.pressed.start) { m.status = true; return; }
    if (io.dpad.x === 0 && io.dpad.y === 0) return;
    m.dir = dirOf(io.dpad);                       // blocked: turn without moving
    if (blocked(m.hx + DV[m.dir].x, m.hy + DV[m.dir].y)) return;
    m.walk = CELL;
  }
  m.px += DV[m.dir].x; m.py += DV[m.dir].y;       // 1 px/f; the first pixel moves on the input frame
  m.walk -= 1;
  if (m.walk === 0) {
    m.hx += DV[m.dir].x; m.hy += DV[m.dir].y;
    arrive(m);
  }
}

function arrive(m: Model) {
  const t = tile(WORLD, m.hx, m.hy);
  if (t === "grass" && rand(1, ENCOUNTER_ODDS) === 1) m.fx = flash(3, 4);
  else if (t === "inn") { m.dlg = dialog(["Rest for 10G?"], ["YES", "NO"]); m.dlgKind = "inn"; }
  else if (t === "save_crystal") { m.dlg = dialog(["Save?"], ["YES", "NO"]); m.dlgKind = "save"; }
}

// ------------------------------------------------------------------ update: battle

function battle(m: Model, io: Io) {
  if (m.qi < m.qn) {                              // a message is up: hold 40 frames or until A
    m.hold -= 1;
    if (m.hold === 0 || io.pressed.a) { m.qi += 1; m.hold = HOLD; }
    if (m.qi === m.qn) {
      m.qi = 0; m.qn = 0;
      if (m.after === "world") enterWorld(m);
      else if (m.after === "title") enterTitle(m);
    }
    return;
  }
  if (m.phase === "choose") return choose(m, io);

  const c = nextActor(m);
  if (c === NONE) return startRound(m);
  m.acted[c] = true;
  if (c < 2) partyTurn(m, c); else strike(m, c, foeTarget(m));
  if (m.after !== "none") return;                 // ran away
  if (!foesAlive(m)) victory(m);
  else if (!partyAlive(m)) { say(m, "fell"); m.after = "title"; }
}

function commit(m: Model, act: u8, spell: u8, tgt: u8) {
  m.plan[m.turn] = { act, spell, tgt };
  if (m.turn === HERO && alive(m, MAGE)) { m.turn = MAGE; m.menu = "act"; m.cur = 0; }
  else { m.phase = "act"; m.menu = "none"; m.turn = NONE; }
}

function choose(m: Model, io: Io) {
  switch (m.menu) {
    case "act":
      if (io.pressed.down) m.cur = (m.cur + 1) % 4;
      else if (io.pressed.up) m.cur = (m.cur + 3) % 4;
      else if (io.pressed.b) {
        if (m.turn === MAGE && alive(m, HERO)) { m.turn = HERO; m.cur = m.plan[HERO].act; }
      } else if (io.pressed.a) {
        if (m.cur === FIGHT) { m.menu = "foe"; m.tcur = seek(m, 2, m.nfoes, 0, 1); }
        else if (m.cur === MAGIC && m.turn === MAGE) m.menu = "spell";
        else if (m.cur === ITEM && m.potions > 0) { m.menu = "ally"; m.from = "act"; m.tcur = seek(m, 0, 2, 0, 1); }
        else if (m.cur === RUN) commit(m, RUN, 0, 0);
      }
      break;
    case "spell":
      if (io.pressed.down || io.pressed.up) m.scur = (m.scur + 1) % 2;
      else if (io.pressed.b) m.menu = "act";
      else if (io.pressed.a) {
        if (m.mp[m.turn] < SPELL[m.scur].mp) say(m, "no_mp");
        else if (m.scur === FIRE) commit(m, MAGIC, FIRE, 0);
        else { m.menu = "ally"; m.from = "spell"; m.tcur = seek(m, 0, 2, 0, 1); }
      }
      break;
    case "foe":
    case "ally": {
      const base = m.menu === "foe" ? 2 : 0, n = m.menu === "foe" ? m.nfoes : 2;
      const fwd = m.menu === "foe" ? io.pressed.right : io.pressed.down;
      const back = m.menu === "foe" ? io.pressed.left : io.pressed.up;
      if (fwd) m.tcur = seek(m, base, n, (m.tcur - base + 1) % n, 1);
      else if (back) m.tcur = seek(m, base, n, (m.tcur - base + n - 1) % n, n - 1);
      else if (io.pressed.b) m.menu = m.menu === "foe" ? "act" : m.from;
      else if (io.pressed.a) {
        if (m.menu === "foe") commit(m, FIGHT, 0, m.tcur);
        else if (m.from === "spell") commit(m, MAGIC, HEAL, m.tcur);
        else commit(m, ITEM, 0, m.tcur);
      }
      break;
    }
  }
}

function hurt(m: Model, t: u8, d: i16) {
  if (t < 2) m.hp[t] -= min(m.hp[t], d); else m.fhp[t - 2] -= min(m.fhp[t - 2], d);
}

function strike(m: Model, a: u8, t: u8) {         // FIGHT, for either side
  const d: i16 = max(1, atk(m, a) * 2 - dfn(m, t) + rand(0, atk(m, a) / 4));   // i16: can go negative before max
  hurt(m, t, d);
  say(m, "attack", a, t, d);
  if (!alive(m, t)) say(m, t < 2 ? "down" : "defeated", t);
}

function foeTarget(m: Model): u8 {                // a random living member
  const n = (alive(m, HERO) ? 1 : 0) + (alive(m, MAGE) ? 1 : 0);
  const r = rand(0, n - 1);
  return r === 1 ? MAGE : seek(m, 0, 2, 0, 1);    // r is 1 only when both live
}

function mend(m: Model, a: u8, t: u8, amount: u8, kind: MsgKind) {
  const n = min(amount, stat(m, t, "hp") - m.hp[t]);
  m.hp[t] += n;
  say(m, kind, a, t, n);
}

function partyTurn(m: Model, c: u8) {
  const p = m.plan[c];
  if (p.act === FIGHT) {
    const t = alive(m, p.tgt) ? p.tgt : seek(m, 2, m.nfoes, (p.tgt - 2 + 1) % m.nfoes, 1);  // next living enemy
    strike(m, c, t);
  } else if (p.act === MAGIC && p.spell === FIRE) {
    m.mp[c] -= SPELL[FIRE].mp;
    say(m, "casts_fire", c);
    for (let f = 0; f < m.nfoes; f++) {
      if (m.fhp[f] === 0) continue;
      const d = SPELL[FIRE].power + rand(0, SPELL[FIRE].spread);
      hurt(m, 2 + f, d);
      say(m, "burn", c, 2 + f, d);
      if (m.fhp[f] === 0) say(m, "defeated", 2 + f);
    }
  } else if (p.act === MAGIC) {
    if (!alive(m, p.tgt)) say(m, "nothing");
    else { m.mp[c] -= SPELL[HEAL].mp; mend(m, c, p.tgt, SPELL[HEAL].power, "heal"); }
  } else if (p.act === ITEM) {
    if (m.potions === 0) say(m, "no_potions");
    else if (!alive(m, p.tgt)) say(m, "nothing");
    else { m.potions -= 1; mend(m, c, p.tgt, POTION_HP, "potion"); }
  } else if (rand(1, RUN_ODDS) === 1) {
    say(m, "escaped"); m.after = "world";
  } else say(m, "no_escape");
}

function victory(m: Model) {
  let gx: u16 = 0, gg: u16 = 0;
  for (let f = 0; f < m.nfoes; f++) { gx += ENEMY[m.fk[f]].xp; gg += ENEMY[m.fk[f]].g; }
  m.gold += gg;
  for (let i = 0; i < 2; i++) if (m.hp[i] > 0) m.xp[i] += gx;
  say(m, "won", 0, 0, gx, gg);
  for (let i = 0; i < 2; i++)
    while (m.hp[i] > 0 && m.lvl[i] < MAX_LEVEL && m.xp[i] >= XP_NEED[m.lvl[i] + 1]) {
      m.lvl[i] += 1;
      m.hp[i] += PARTY[i].grow.hp; m.mp[i] += PARTY[i].grow.mp;
      say(m, "level", i, 0, m.lvl[i]);
    }
  m.after = "world";
}

// ------------------------------------------------------------------ view

// Names are literal picks, never built strings: table name + suffix, each a literal.
const nm = (m: Model, c: u8) => (c < 2 ? PARTY[c].name : ENEMY[m.fk[c - 2]].name);
const sf = (m: Model, c: u8) => (c < 2 ? "" : SUFFIX[m.fsuf[c - 2]]);

// INVENTED: a template literal passed straight to v.text / v.textbox compiles to the runtime's
// "{expr}" interpolation — it is never a string value.
// INVENTED: v.textbox(s, row, rows) — word-wraps s across full-width rows, blanking the rest.
function message(m: Model, v: View, g: Msg) {
  // INVENTED: a const holding a template fragment, inlined into each call below (still no string value)
  const who = `${nm(m, g.a)}${sf(m, g.a)}`, tgt = `${nm(m, g.b)}${sf(m, g.b)}`;
  switch (g.kind) {
    case "attack":     return v.textbox(`${who} attacks! ${tgt} takes ${g.n} damage.`, 11, 3);
    case "down":       return v.textbox(`${who} is down!`, 11, 3);
    case "defeated":   return v.textbox(`${who} is defeated!`, 11, 3);
    case "casts_fire": return v.textbox(`${who} casts FIRE!`, 11, 3);
    case "burn":       return v.textbox(`${tgt} takes ${g.n} damage.`, 11, 3);
    case "heal":       return v.textbox(`${who} casts HEAL! ${tgt} recovers ${g.n} HP.`, 11, 3);
    case "potion":     return v.textbox(`${who} uses a POTION! ${tgt} recovers ${g.n} HP.`, 11, 3);
    case "nothing":    return v.textbox("Nothing happens.", 11, 3);
    case "no_potions": return v.textbox("No potions left!", 11, 3);
    case "no_mp":      return v.textbox("Not enough MP.", 11, 3);
    case "escaped":    return v.textbox("Got away safely!", 11, 3);
    case "no_escape":  return v.textbox("Couldn't escape!", 11, 3);
    case "won":        return v.textbox(`Won! ${g.n} XP, ${g.n2}G.`, 11, 3);
    case "level":      return v.textbox(`${PARTY[g.a].name} is now level ${g.n}!`, 11, 3);
    case "fell":       return v.textbox("The party fell...", 11, 3);
  }
}

const HERO_FRAMES = { down: ["down1", "down2"], up: ["up1", "up2"], left: ["side1", "side2"], right: ["side1", "side2"] } as const;

function viewWorld(m: Model, v: View) {
  const cx = clamp(m.px + 8 - 80, 0, MAP_PX - 160), cy = clamp(m.py + 8 - 72, 0, MAP_PX - 144);
  v.map(WORLD, { x: cx, y: cy });                  // INVENTED: the camera argument's shape ({ x, y } map position)
  if (m.status) {
    v.window(9);
    for (let i = 0; i < 2; i++) {
      v.text(`${PARTY[i].name} L${m.lvl[i]}`, 1, 1 + 2 * i, { layer: "win" });   // INVENTED: { layer: "win" } for layer=win
      v.text(`HP ${pad2(m.hp[i])}/${pad2(stat(m, i, "hp"))}`, 9, 1 + 2 * i, { layer: "win" });
      v.text(`MP ${pad2(m.mp[i])}/${pad2(stat(m, i, "mp"))}`, 9, 2 + 2 * i, { layer: "win" });
    }
    v.text(`GOLD ${m.gold}G`, 1, 6, { layer: "win" });
    v.text(`POTIONS ${m.potions}`, 1, 7, { layer: "win" });
    return;                                         // the hero is hidden under the menu
  }
  const f = m.walk > 0 && m.walk <= 8 ? 1 : 0;      // second walk frame for the back half of a step
  v.sprite("hero", HERO_FRAMES[m.dir][f], m.px - cx, m.py - cy, m.dir === "left");
}

function viewBattle(m: Model, v: View) {
  for (let f = 0; f < 3; f++) {
    if (alive(m, 2 + f)) v.blit(ENEMY[m.fk[f]].art, 1 + 6 * f, 1);   // INVENTED: v.blit(art, col, row) — art as bg tiles
    if (m.menu === "foe" && m.tcur === 2 + f) v.text("▼", 3 + 6 * f, 0);
  }
  if (m.phase === "choose") {
    for (let i = 0; i < 4; i++) v.text(COMMANDS[i], 1, 7 + i);
    if (m.menu === "act") v.text("▶", 0, 7 + m.cur);
    if (m.menu === "spell" || (m.menu === "ally" && m.from === "spell")) {
      for (let s = 0; s < 2; s++) v.text(`${SPELL[s].name} ${SPELL[s].mp}MP`, 10, 7 + s);
      if (m.menu === "spell") v.text("▶", 9, 7 + m.scur);
    }
  }
  if (m.qi < m.qn) message(m, v, m.queue[m.qi]);
  v.text("     HP    MP", 1, 14);
  for (let i = 0; i < 2; i++) {
    const mark = m.menu === "ally" && m.tcur === i ? "▶" : m.turn === i ? "●" : " ";
    v.text(`${mark}${PARTY[i].name} ${pad2(m.hp[i])}/${pad2(stat(m, i, "hp"))} ${pad2(m.mp[i])}/${pad2(stat(m, i, "mp"))}`, 0, 15 + i);
  }
}

// ------------------------------------------------------------------ game

const plan0 = (): Plan => ({ act: 0, spell: 0, tgt: 0 });

export default game<Model>({
  target: "dmg",
  maps: { world: WORLD },
  saved: ["hx", "hy", "lvl", "xp", "hp", "mp", "gold", "potions"],
  init: () => ({
    scene: "boot",
    hx: START[0], hy: START[1], lvl: [1, 1], xp: [0, 0], hp: [30, 20], mp: [0, 12],
    gold: START_GOLD, potions: START_POTIONS,
    hasSave: false, tsel: 0,
    px: 0, py: 0, dir: "down", walk: 0, status: false, dlg: null, dlgKind: "info", fx: null,
    nfoes: 0, fk: [0, 0, 0], fhp: [0, 0, 0], fsuf: [0, 0, 0],
    phase: "choose", menu: "none", from: "act", turn: NONE, cur: 0, scur: 0, tcur: 0,
    plan: [plan0(), plan0()], acted: [false, false, false, false, false],
    queue: new Array<Msg>(QUEUE), qn: 0, qi: 0, hold: 0, after: "none",   // INVENTED: new Array<T>(N) as the fixed-capacity array allocation in init
  }),
  update(m, io) {
    if (m.scene === "boot") enterTitle(m);        // restore() needs the live model, so not in init
    else if (m.scene === "title") title(m, io);
    else if (m.scene === "world") world(m, io);
    else battle(m, io);
  },
  view(m, v) {
    if (m.scene === "title" || m.scene === "boot") {
      v.center("RPG SLICE", 4);
      v.text("NEW GAME", 6, 10);
      if (m.hasSave) v.text("CONTINUE", 6, 12);
      v.text("▶", 4, 10 + 2 * m.tsel);
    } else if (m.scene === "world") viewWorld(m, v);
    else viewBattle(m, v);
  },
});
