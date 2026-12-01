//! Review rvfive's probe of parked and tracked handlers with their scripts
//! in switched banks, placed by hand.

use std::collections::BTreeMap;

use ldh_gb::{BankPlan, Place, Unit};
use ldh_ir::lir::ScriptOwner;

use crate::banks_rom::{agrees, lowered};
use crate::built_roms::build;
use crate::support::{gbcli, workdir};

const GAME: &str = "game Far { target: dmg, edition: 1 }
event E
var n: u16 = 0
var m: u16 = 0
var i: u8 = 0
var x: bool = false
actor T 8x8 {
  y: bool = false
  k: u8 = 0
  on E {
    yield
    par {
      wait 1
      n +%= 1
    } with {
      wait 5
      n +%= 2
    } finally {
      m +%= 1
    }
  }
  when y {
    race {
      wait 9
    } with {
      wait 2
      n +%= 100
    }
  }
  loop {
    k +%= 1
    if k % 5 == 1 { y = true }
    if k % 5 == 4 { y = false }
    yield
  }
}
pool ts: T[2]
scene One {
  every 3 {
    race {
      wait 9
    } with {
      wait 4
      m +%= 100
    }
  }
  spawn T(pos: (0, 0)) in ts
  spawn T(pos: (8, 0)) in ts
  loop {
    i += 1
    emit E
    if i % 13 == 7 { goto Two }
    yield
  }
}
scene Two {
  when x {
    par {
      wait 1
    } with {
      wait 4
      m +%= 7
    }
  }
  spawn T(pos: (0, 0)) in ts
  loop {
    i += 1
    x = i % 3 != 0
    emit E
    if i % 13 == 0 { goto One }
    yield
  }
}
start One
";

#[test]
#[ignore = "pre-release: review probe"]
fn prerelease_rvfive_banked_parked_and_tracked() {
    let Some(bin) = gbcli() else { return };
    let p = lowered("rvfive-far", GAME, false);
    let mut places = BTreeMap::new();
    for (s, script) in p.scripts.iter().enumerate() {
        let place = match script.owner {
            ScriptOwner::Scene(0) => Place::Bank(2),
            ScriptOwner::Scene(_) => Place::Bank(5),
            ScriptOwner::Kind(_) => Place::Rom0,
        };
        places.insert(Unit::Script(s), place);
    }
    let plan = BankPlan {
        scene_banks: vec![2, 5],
        places,
        used: Vec::new(),
    };
    let asm = ldh_gb::emit_banked(&p, &plan).expect("banked assembly");
    let work = workdir("rvfive", "far");
    let Some(rom) = build(&bin, &work, "far", &asm) else {
        return;
    };
    agrees(&bin, &work, "rvfive-far", GAME, &p, &rom, 80);
}
