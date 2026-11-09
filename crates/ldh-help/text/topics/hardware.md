# Budgets, registers and asm

Every scene has a budget of screen writes per tick, and ldh budget reports it.
Below the language, asm declares a routine with its reads and writes; most
games never need it.

```ldh
game Hardware { target: dmg, edition: 1 }

scene Play {
  center("BUDGET", 8)
  wait press start
  goto Play
}

start Play
```

Codes: D-WRITES-EXCEED-BUDGET
See also: raster
