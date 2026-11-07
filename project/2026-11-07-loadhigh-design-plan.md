# Plan: LoadHigh design and confidence (2026-11-07)

Ruling: [2026-11-07-decision-loadhigh.md](2026-11-07-decision-loadhigh.md). The order is design → independent review → revision → spikes with pass/fail criteria written in advance → conviction review. Implementation is not planned here; it is planned only after the conviction review.

Imported 2026-11-07; the tracker is the live version.

```yaml
tasks:
  - title: LoadHigh design and confidence
    desc: |
      Earn full confidence in LoadHigh's design before any production implementation. Ruling: project/2026-11-07-decision-loadhigh.md.
    children:
      - title: Design LoadHigh (Fable deep dive)
        ref: design
        desc: |
          A Fable agent writes the language and toolchain design: spec, types, semantics (folding in the frame-semantics doc), the Rust crate architecture and IR, the CLI per the house guidelines, catalogs of diagnostics, lints, fixes and formatting, the oracle with gbcli, a risk register, and pre-registered spikes.
        criteria:
          - design doc set exists with a risk register and a spike list with pass/fail criteria
      - title: Review the design independently (Opus)
        ref: review
        blockedBy: [design]
        desc: |
          A fresh agent on a different model critiques the design against the goals and the bake-off evidence, without the designer's reasoning. Findings are ranked by severity.
        criteria:
          - review doc exists with ranked findings
      - title: Revise the design from the review
        ref: revise
        blockedBy: [review]
        desc: |
          The designer answers every review finding: adopted, rejected with a reason, or turned into a spike.
        criteria:
          - every finding has a recorded disposition
      - title: Run the pre-registered spikes
        ref: spikes
        blockedBy: [revise]
        desc: |
          Placeholder: detailed from the revised design's spike list. Expected spikes: Céu-style lowering of Pong and the battle excerpt to RGBDS in gbcli; an oracle trace comparison; measured hardware budgets; a grammar over the nine-game corpus; fresh-agent learnability and diagnostics.
        criteria:
          - every spike reports against its pre-registered criteria
      - title: Conviction review
        blockedBy: [spikes]
        labels: [decision]
        desc: |
          Check every risk in the register against spike evidence; go or no-go on implementation, for Ben.
        criteria:
          - every risk has evidence, and Ben has ruled go or no-go
```
