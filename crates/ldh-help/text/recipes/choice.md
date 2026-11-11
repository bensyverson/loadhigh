# Show a message box and a choice

```ldh
game Choice { target: dmg, edition: 1 }
var gold: u16 = 50
scene Inn {
  messages rows 4 at row 14
  await say "A bed is 10 gold. Stay?"
  let c = await menu ["YES", "NO"] at (2, 15)
  match c {
    .Pick(i) => {
      if i == 0 && gold >= 10 { gold -= 10; await say "Sleep well." }
    }
    .Back => { await say "Come again." }
  }
  goto Inn
}
start Inn
```

Run: ldh run choice.ldh --logic-ticks 120 --keys "A@60 -A@61 A@70" --shot choice.png
Words: message, dialog, say, menu, box
See also: text
