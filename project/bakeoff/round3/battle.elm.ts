// RPG battle round: choose actions with menus (B goes back), then act in SPD order.
// No waiting: the round is a state machine in the model, advanced once per tick.

type Phase =
  | { k: "top"; i: u8 }                       // member i's command menu
  | { k: "foe"; i: u8 }                       // FIGHT target
  | { k: "spell"; i: u8 }
  | { k: "ally"; i: u8; then: "heal" | "potion"; from: "spell" | "top" }
  | { k: "say"; next: Phase }                 // a message is showing
  | { k: "acting"; order: Fighter[]; n: u8; step: u8 }
  | { k: "done"; outcome: Outcome };

type Battle = { phase: Phase; plan: Action[]; menu: Handle<i8> | null; msg: Handle<void> | null;
                queue: Template[] };          // pending messages for the current action

function openMenu(b: Battle, p: Phase) {
  b.phase = p;
  switch (p.k) {
    case "top":   b.menu = menu(["FIGHT", "MAGIC", "ITEM", "RUN"], { at: [1, 13], wrap: true, disabled: potions === 0 ? [2] : [] }); break;
    case "foe":   b.menu = menu(living(foes), { axis: "horizontal" }); break;
    case "spell": b.menu = menu(["FIRE  4", "HEAL  3"], { at: [8, 13] }); break;
    case "ally":  b.menu = menu(living(party), { axis: "vertical" }); break;
  }
}

function nextMember(b: Battle, i: u8) {
  while (i < 2 && party[i].hp === 0) i++;
  if (i < 2) openMenu(b, { k: "top", i });
  else b.phase = { k: "acting", order: bySpeed([...living(party), ...living(foes)]), n: 0, step: 0 };
}

function chose(b: Battle, i: u8, a: Action) { b.plan[i] = a; nextMember(b, i + 1); }

function sayThen(b: Battle, t: Template, next: Phase) { b.msg = say(t); b.phase = { k: "say", next }; }

function hurt(b: Battle, t: Fighter, d: u8) {
  t.hp = max(0, t.hp - d);
  b.queue.push(tpl`${t.name} takes ${d} damage.`);
  if (t.hp === 0) b.queue.push(tpl`${t.name} is defeated!`);
}

function act(b: Battle, a: Action) {               // queues this action's messages; they show one per `say` phase
  const who = a.who;
  if (a.kind === "fight") {
    const t = a.target.hp > 0 ? a.target : living(foes)[0];
    b.queue.push(tpl`${who.name} attacks!`);
    hurt(b, t, max(1, who.atk * 2 - t.def + rand(0, idiv(who.atk, 4))));
  } else if (a.kind === "fire") {
    if (who.mp < 4) { b.queue.push(tpl`Not enough MP.`); return; }
    who.mp -= 4;
    b.queue.push(tpl`${who.name} casts FIRE!`);
    for (const t of living(foes)) hurt(b, t, 10 + rand(0, 4));
  }
  // heal, potion and run follow the same pattern
}

export function stepBattle(b: Battle) {
  const p = b.phase;
  if (p.k === "say") {
    if (step(b.msg!) === "running") return;
    b.msg = null;
    // A menu phase needs its menu reopened. My first draft only set the phase back,
    // which leaves `b.menu` null — the kind of bug this style invites.
    if (p.next.k === "spell" || p.next.k === "top") openMenu(b, p.next); else b.phase = p.next;
    return;
  }
  if (p.k === "acting") {
    if (b.queue.length) { sayThen(b, b.queue.shift()!, p); return; }      // drain this action's messages
    if (noneLiving(foes)) { b.phase = { k: "done", outcome: "won" }; return; }
    if (noneLiving(party)) { b.phase = { k: "done", outcome: "lost" }; return; }
    if (p.n === p.order.length) { b.phase = { k: "done", outcome: "next" }; return; }
    const f = p.order[p.n++];
    if (f.hp > 0) isFoe(f) ? enemyAttack(b, f) : act(b, b.plan[f.slot]);
    return;
  }
  if (p.k === "done") return;
  const r = step(b.menu!);
  if (r === "running") return;
  b.menu = null;
  const m = party[p.i];
  switch (p.k) {
    case "top":
      if (r === BACK) { let j = p.i - 1; while (j >= 0 && party[j].hp === 0) j--; openMenu(b, { k: "top", i: max(0, j) }); }
      else if (r === 0) openMenu(b, { k: "foe", i: p.i });
      else if (r === 1) m.kind === "mage" ? openMenu(b, { k: "spell", i: p.i }) : openMenu(b, p);
      else if (r === 2) openMenu(b, { k: "ally", i: p.i, then: "potion", from: "top" });
      else chose(b, p.i, { kind: "run", who: m, target: null });
      break;
    case "foe":
      r === BACK ? openMenu(b, { k: "top", i: p.i }) : chose(b, p.i, { kind: "fight", who: m, target: living(foes)[r] });
      break;
    case "spell":
      if (r === BACK) openMenu(b, { k: "top", i: p.i });
      else if (m.mp < spells[r].mp) sayThen(b, tpl`Not enough MP.`, { k: "spell", i: p.i });
      else if (r === FIRE) chose(b, p.i, { kind: "fire", who: m, target: null });
      else openMenu(b, { k: "ally", i: p.i, then: "heal", from: "spell" });
      break;
    case "ally":
      r === BACK ? openMenu(b, { k: p.from, i: p.i }) : chose(b, p.i, { kind: p.then, who: m, target: living(party)[r] });
      break;
  }
}
