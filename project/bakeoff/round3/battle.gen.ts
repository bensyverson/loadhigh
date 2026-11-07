// RPG battle round: choose actions with menus (B goes back), then act in SPD order.

function* choose(m: Member): Gen<Action | null> {   // null on B from the top menu
  for (;;) {
    const act = yield* menu(["FIGHT", "MAGIC", "ITEM", "RUN"], { at: [1, 13], wrap: true, disabled: potions === 0 ? [2] : [] });
    if (act === BACK) return null;
    if (act === 0) {
      const t = yield* menu(living(foes), { axis: "horizontal" });
      if (t !== BACK) return { kind: "fight", who: m, target: t };
    } else if (act === 1) {
      if (m.kind !== "mage") continue;
      const s = yield* menu(["FIRE  4", "HEAL  3"], { at: [8, 13] });
      if (s === BACK) continue;
      if (m.mp < spells[s].mp) { yield* say("Not enough MP."); continue; }
      if (s === FIRE) return { kind: "fire", who: m, target: null };
      const a = yield* menu(living(party), { axis: "vertical" });
      if (a !== BACK) return { kind: "heal", who: m, target: a };
    } else if (act === 2) {
      const a = yield* menu(living(party), { axis: "vertical" });
      if (a !== BACK) return { kind: "potion", who: m, target: a };
    } else return { kind: "run", who: m, target: null };
  }
}

function* hurt(t: Fighter, d: u8) {
  t.hp = max(0, t.hp - d);
  yield* say(`${t.name} takes ${d} damage.`);
  if (t.hp === 0) yield* say(`${t.name} is defeated!`);
}

function* act(a: Action) {
  const who = a.who;
  if (a.kind === "fight") {
    const t = a.target.hp > 0 ? a.target : living(foes)[0];
    yield* say(`${who.name} attacks!`);
    yield* hurt(t, max(1, who.atk * 2 - t.def + rand(0, who.atk / 4)));
  } else if (a.kind === "fire") {
    if (who.mp < 4) { yield* say("Not enough MP."); return; }
    who.mp -= 4;
    yield* say(`${who.name} casts FIRE!`);
    for (const t of living(foes)) yield* hurt(t, 10 + rand(0, 4));
  }
  // heal, potion and run follow the same pattern
}

function* round(): Gen<Outcome> {
  const plan: Action[] = [];
  let i = 0;
  while (i < 2) {
    if (party[i].hp === 0) { i++; continue; }
    const a = yield* choose(party[i]);
    if (a === null) i = max(0, i - 1);              // B on a top menu returns to the previous member
    else plan[i++] = a;
  }
  for (const f of bySpeed([...living(party), ...living(foes)])) {
    if (f.hp === 0) continue;
    if (isFoe(f)) yield* enemyAttack(f);
    else yield* act(plan[f.slot]);
    if (noneLiving(foes)) return "won";
    if (noneLiving(party)) return "lost";
  }
  return "next";
}
