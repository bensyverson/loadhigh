# Palettes, shades, flashes and fades

Art is drawn in four shades, numbered 0 to 3. A palette names what each
shade shows, in order:

  palette normal (white, lightgray, darkgray, black)   the identity
  palette inverted (black, darkgray, lightgray, white)
  palette red (white, #fca, #a54, #000)    colors count on the GBC

A palette has exactly 4 colors, each a gray or a hex color of 3 or 6
digits (#f00, #ff0000). On the DMG a palette is a shade map: entry i is
the gray that shade i shows. The four grays (white, lightgray, darkgray,
black) are shades 0 to 3; any other color shows as the shade of the
nearest. Names are lowercase letters, digits and _, and never dmg.

  bg.pal = inverted        the background (and the fixed layer) now draws
                           through inverted; bg.pal cannot be read,
                           so keep the palette you set in a var
  await fade out 16        step to blank over 16 ticks; fade in 16 returns
  cut fade 16 { ... }      a fade around a screen change (ldh help scenes)

bg.pal starts each scene as the identity: a scene that wants another
palette sets it in its first tick. A write lands with the tick's frame,
never in mid-screen. It is a screen write, so a fn may not make it; a
proc, task or script may. The read refusal's remedy — keep the palette
you set in a var of its own — names a construct that builds only on
the interpreter today: a var or parameter of type palette is refused
by name at `ldh build`, which writes a palette by name (04 Revision
1252's not-built).

On the GBC, tilepal assigns palettes to tile kinds and an actor's pal
picks its own (pal = none is its sprite's own); on the DMG tilepal is
checked and unused.

A screen flash is a few quick swaps; the example flashes three times.

Traps: bg.pal takes a palette name, never a number; there is no BGP byte
to write. Two colors that truncate to one RGB555 value merge and warn.

```ldh
game Flash { target: dmg, edition: 1 }

palette normal (white, lightgray, darkgray, black)
palette inverted (black, darkgray, lightgray, white)

task flash(times: u8) {
  repeat times {
    bg.pal = inverted
    wait 4
    bg.pal = normal
    wait 4
  }
}

scene Battle {
  center("A FOE APPEARS", 8)
  wait press a
  await flash(3)
  await fade out 16
  cut { clear(bg) }
  await fade in 16
  wait press start
  goto Battle
}

start Battle
```

Codes: D-PALETTE-NAME, D-PALETTE-COLORS, D-PALETTE-WRITE-ONLY, D-TYPE-MISMATCH, D-FN-IMPURE, W-PALETTE-COLORS-MERGE
See also: drawing, scenes, hardware
