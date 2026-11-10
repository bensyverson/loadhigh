# Wait for a button

wait press a stops the script until A is pressed; the scene does nothing else
meanwhile.

```ldh
game Wait { target: dmg, edition: 1 }

scene Play {
  center("PRESS A", 8)
  wait press a
  center("THANKS!", 10)
  wait press start
  goto Play
}

start Play
```

Run: ldh run wait.ldh --logic-ticks 60 --keys "A@30" --shot wait.png
Words: button, press
