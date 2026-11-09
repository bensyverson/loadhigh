"""Builds S6(3) re-run prompts from the frozen edition-2 set and specs.md.

Usage: python3 -B -I spikes/s6/runs2/build_prompts.py   (from the repo root)
Writes spikes/s6/runs2/prompts/: subject-A1.txt (harness + primer + Bricks),
spec-crossing.txt, spec-hornets.txt, B01.txt..B10.txt.
"""
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[3]
S6 = ROOT / "spikes/s6"
OUT = S6 / "runs2/prompts"

NO_TOOLS = ("(Answer in text only. Do not use any tools: no file reads, searches, "
            "shell or web. Everything you need is in this message.)\n\n")


def harness_text() -> str:
    body = (S6 / "harness.md").read_text().split("\n---\n", 1)[1].strip("\n")
    primer = (S6 / "primer.md").read_text().strip("\n")
    assert "[primer.md, verbatim]" in body
    return body.replace("[primer.md, verbatim]", primer)


def spec_sections() -> dict:
    text = (S6 / "specs.md").read_text()
    conv = re.search(r"## Conventions shared by both games\n.*?(?=\n---\n)", text, re.S).group(0)
    conv = conv.replace("shared by both games", "shared by every game")
    parts = {}
    for key, title in (("A", "Bricks"), ("B", "Crossing"), ("C", "Hornets")):
        m = re.search(rf"## {key}\. {title}\n.*?(?=\n---\n|\Z)", text, re.S)
        sec = m.group(0).rstrip("\n")
        # Experimenter provenance notes are not part of the spec a subject sees.
        sec = re.sub(r"\nAdded 2026-11-09 by the main thread[^\n]*\n", "\n", sec)
        sec = re.sub(r" \(\*\*Revised 2026-11-09:\*\*[^)]*\)\)?", "", sec)
        sec = re.sub(r" \(\*\*Revised 2026-11-09:\*\*.*?CANNOT\.\)", "", sec)
        parts[title] = sec
    return conv, parts


def renderings() -> dict:
    text = (S6 / "diagnostics.md").read_text()
    block = text.split("## The ten programs, rendered", 1)[1]
    block = block.split("```\n", 1)[1].split("\n```", 1)[0]
    out, cur = {}, None
    for line in block.splitlines():
        m = re.match(r"(\d\d)\.ldh:", line)
        if m:
            cur = m.group(1)
            out[cur] = []
        out[cur].append(line)
    return {k: "\n".join(v) for k, v in out.items()}


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    conv, specs = spec_sections()
    (OUT / "subject-A1.txt").write_text(
        NO_TOOLS + harness_text() + "\n\n---\n\n**Task A.** Here is the game spec.\n\n"
        + conv + "\n\n" + specs["Bricks"] + "\n")
    for name in ("Crossing", "Hornets"):
        (OUT / f"spec-{name.lower()}.txt").write_text(
            "**Task A.** Here is the next game spec. Write it as a new `game.ldh`, "
            "from the primer above.\n\n" + conv + "\n\n" + specs[name] + "\n")
    rend = renderings()
    for n in range(1, 11):
        k = f"{n:02d}"
        prog = (S6 / f"errors/{k}.ldh").read_text().rstrip("\n")
        (OUT / f"B{k}.txt").write_text(
            f"**Task B.** Here is a program, `{k}.ldh`, and what `ldh check` printed for it. "
            "The same instructions as before apply (Task B: make it pass `ldh check` without "
            "changing what it does; hand back the fixed file whole, or run `ldh fix` and say so; "
            "then `DONE`). Your next reply is turn 1.\n\n"
            f"```ldh\n{prog}\n```\n\n```\n$ ldh check\n{rend[k]}\nexit: 1\n```\n")


if __name__ == "__main__":
    main()
