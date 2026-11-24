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
nearest. Names are lowercase letters, digits and _, and never dmg; one
that spells a built-in warns and keeps its name (W-PALETTE-NAME-BUILTIN).

A shade pin holds one color to a shade, ahead of every automatic rule:

  shade #346856 darkgray    the moss is dark gray in every image
  shade #f80 lightgray

The color is hex only, #rgb or #rrggbb; a gray is already its shade. A
pin moves its own color only, in the art and a palette's hex entries alike.

  bg.pal = inverted        the background (and the fixed layer) now draws
                           through inverted; bg.pal cannot be read,
                           so keep the palette you set in a var
  await fade out 16        step to blank over 16 ticks; fade in 16 returns
  cut fade 16 { ... }      a fade around a screen change (ldh help scenes)

bg.pal starts each scene as the identity: a scene that wants another
palette sets it in its first tick. A write lands with the tick's frame,
never in mid-screen. It is a screen write, so a fn may not make it; a
proc, task or script may. The read refusal's remedy — keep the palette
in a var of its own — names a construct that builds only on the
interpreter today: a var or parameter of type palette is refused by
name at `ldh build`, not built on the ROM yet.

ldh build lists the colors a pin can move that the rule had to guess
(stretched or nearest) as pins to paste: art colors and the hex entries
of a palette some bg.pal names, never its grays; --json lists all, pins marked.

On the GBC, tilepal assigns palettes to tile kinds and an actor's pal
picks its own (pal = none is its own); on the DMG tilepal is unused.

Traps: bg.pal takes a palette name, never a number; no BGP byte is
written. Colors that must build as one shade warn: two hex colors of one
RGB555 value, two colors a pin holds to one shade, and a gray beside a
pinned color. An unpinned gray spelling warns only for white and black.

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

Codes: D-PALETTE-NAME, W-PALETTE-NAME-BUILTIN, D-PALETTE-COLORS, D-PALETTE-WRITE-ONLY, D-SHADE-TWICE, D-TYPE-MISMATCH, D-FN-IMPURE, W-PALETTE-COLORS-MERGE
See also: drawing, scenes, hardware
