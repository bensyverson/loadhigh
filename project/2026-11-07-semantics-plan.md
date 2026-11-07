# Plan: semantics and surface (2026-11-07)

Imported 2026-11-07; the tracker is the live version.

```yaml
tasks:
  - title: Semantics and surface
    desc: |
      Follows the bake-off (project/2026-11-07-notation-bakeoff-findings.md). Ben ruled 2026-11-07: (1) pin down the game model's semantics, (2) add a TypeScript-with-waiting surface and compare it with Tick, (3) if the comparison gives enough to go on, build a reference interpreter for the leading candidate.
    children:
      - title: Write the frame semantics
        ref: sem
        desc: |
          One dated doc defining the game model's semantics independent of surface syntax: the tick and everything's order within it, waiting and concurrency (await, race, par, every, when, suspend), procedures that don't cost a frame, scenes and actor lifetimes, number types with exact rounding and division, arrays, strings and templates. It answers every open question the bake-off agents raised (bakeoff/notes/calibration.md, */strain.md).
        criteria:
          - doc exists and answers each listed open question, or says why it is deferred
      - title: Write both surface primers and compare
        ref: surf
        blockedBy: [sem]
        desc: |
          Tick revision 3 and a TS-with-waiting primer (TypeScript generators over the same semantics), plus side-by-side versions of the same hard excerpts (RPG battle round with menus, falling-block DAS and lock, scroller death and respawn). Recommend a leader to Ben.
        criteria:
          - both primers and side-by-side excerpts exist, with a recommendation
      - title: Build a reference interpreter for the leader
        blockedBy: [surf]
        labels: [decision]
        desc: |
          Only if the comparison gives a clear leader. A small off-hardware interpreter that runs Pong and Sokoban and checks their acceptance behaviors as tests. The first piece of the test oracle.
        criteria:
          - Pong and Sokoban acceptance behaviors pass as automated tests
```
