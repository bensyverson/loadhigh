"""Finding the ```ldh blocks of Markdown files, for ldh_grammar_check's command line.
"""

import re
from dataclasses import dataclass


@dataclass
class Block:
    path: str
    line: int  # 1-based line of the first code line, in `path`
    code: str


class FenceError(Exception):
    pass


_FENCE_OPEN = re.compile(r"^(\s*)```ldh\s*$")
_FENCE_LIKE = re.compile(r"^\s*(```+|~~~+)\s*ldh", re.IGNORECASE)
_FENCE_CLOSE = re.compile(r"^\s*```\s*$")


def extract_blocks(text, path, warnings=None):
    """Return the fenced ```ldh blocks of a Markdown text, dedented to the fence.

    A fence whose tag starts with `ldh` but is not exactly ```ldh (`~~~ldh`,
    ````ldh, ```ldh title) is skipped; if `warnings` is a list, a line for each
    is appended, since a skipped block is never checked.
    """
    blocks, lines = [], text.split("\n")
    i = 0
    while i < len(lines):
        m = _FENCE_OPEN.match(lines[i])
        if not m:
            if warnings is not None and _FENCE_LIKE.match(lines[i]):
                warnings.append(f"{path}:{i + 1}: fence `{lines[i].strip()}` is not ```ldh, so it is not checked")
            i += 1
            continue
        indent, start = m.group(1), i + 1
        body = []
        j = start
        while j < len(lines) and not _FENCE_CLOSE.match(lines[j]):
            line = lines[j]
            body.append(line[len(indent):] if line.startswith(indent) else line.lstrip())
            j += 1
        if j >= len(lines):
            raise FenceError(f"{path}:{i + 1}: unterminated ```ldh fence")
        blocks.append(Block(path, start + 1, "".join(l + "\n" for l in body)))
        i = j + 1
    return blocks


def load_blocks(paths, warnings=None):
    blocks = []
    for path in paths:
        with open(path, encoding="utf-8") as f:
            text = f.read()
        if path.endswith(".ldh"):
            blocks.append(Block(path, 1, text))
        else:
            blocks.extend(extract_blocks(text, path, warnings))
    return blocks
