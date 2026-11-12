# Aim bullets at the player and spread them

aim gives a velocity toward a point; rotated turns it by an angle, a u8 of
256 to a turn: 14 is about 20 degrees, and (0 - 14) as! u8 is minus 14.

```ldh
game Aim { target: dmg, edition: 1 }
sprite dot 8x8 (d); sprite ship 8x8 (s)
let SPREAD: u8 = 14
actor Bullet 8x8 sprite dot {
  vel: vel2 = (0, 0)
  every frame { pos += vel; if pos.y > 144 || pos.y < -8 { kill } }
}
pool bullets: Bullet[12]; actor Ship 8x8 sprite ship {}
actor Turret 8x8 sprite dot {
  every 30 { if Ship.alive {
    let v = aim(pos, Ship.pos, 1.5, 32)
    spawn Bullet(pos: pos, vel: v) in bullets
    spawn Bullet(pos: pos, vel: rotated(v, SPREAD)) in bullets
    spawn Bullet(pos: pos, vel: rotated(v, (0 -% SPREAD) as! u8)) in bullets
  } }
}
scene Play { spawn Ship(pos: (76, 128)); spawn Turret(pos: (76, 16)); wait press start; goto Play }
start Play
```

Run: ldh run aim.ldh --logic-ticks 120 --shot aim.png
Words: bullet, spread, angle, rotate, shoot, shmup
