"""The checks of ldh_grammar_check that sit after a successful parse, over the tree.
"""

from ldh_grammar_bitmix import bit_mix
from ldh_grammar_coalesce import coalesce_mix
from ldh_grammar_words import SCENE_SETTINGS


def check_tree(tree, in_scene=False, code=None):
    """Checks that sit after the parse; return None or `line:col: message`. `in_scene`
    says `tree` lies in a scene's body, as a template hole's may (check_holes). `code`
    is the text `tree` was parsed from; without it, `??`'s operands and `& ^ |` mixes go
    unchecked."""
    mixed = coalesce_mix(tree, code)
    if mixed is not None:
        return mixed
    mixed = bit_mix(tree, code)
    if mixed is not None:
        return mixed
    for actor in tree.find_data("actor"):
        for body in actor.find_data("owner_body"):
            for member in body.children:
                name = getattr(member, "data", None)
                if name in SCENE_SETTINGS:
                    word = SCENE_SETTINGS[name]
                    return (f"{member.meta.line}:{member.meta.column}: D-SCENE-SETTING-IN-ACTOR: "
                            f"`{word}` is a scene setting; move it to the scene that shows this actor")
    # Every list in one declaration steps on the same tick, so each needs the same count
    # (04 §7 ▸ Background tile animation; rulings ▸ Twelfth round 26).
    for decl in tree.find_data("animtiles"):
        lists = [c for c in decl.children if getattr(c, "data", None) == "animframes"]
        first = len(lists[0].children)
        for lst in lists[1:]:
            if len(lst.children) != first:
                return (f"{lst.meta.line}:{lst.meta.column}: D-ANIMTILES-UNEQUAL-LISTS: "
                        f"animtiles {decl.children[0]}: ({lists[0].children[0]}, …) has {first} frames "
                        f"and ({lst.children[0]}, …) has {len(lst.children)}; the lists step together, "
                        f"so each needs the same count")
    return (_target_twice(tree) or (None if in_scene else _map_outside_scene(tree))
            or _bare_payload_pattern(tree))


def _target_twice(tree):
    """One raw body per target in an `asm` item, one override per target on a `sprite`:
    a second would be parsed and never used (08 ▸ D-ASM-TARGET-TWICE, D-SPRITE-TARGET-TWICE)."""
    for item in tree.find_data("asm_item"):
        seen = {}
        for body in item.children:
            if getattr(body, "data", None) != "asm_body":
                continue
            target = str(body.children[0])
            if target in seen:
                return (f"{body.meta.line}:{body.meta.column}: D-ASM-TARGET-TWICE: asm {item.children[0]} "
                        f"has two {target} bodies (the first at line {seen[target]}); a build uses one, "
                        f"so delete the other or tag it for its own target")
            seen[target] = body.meta.line
    for sprite in tree.find_data("sprite"):
        kids, seen = sprite.children, set()
        for tok, nxt in zip(kids, kids[1:]):
            # An override is a target name followed by its file; frame names follow `(`.
            if getattr(tok, "type", None) == "IDENT" and getattr(nxt, "type", None) == "STRING" \
                    and tok is not kids[0]:
                if str(tok) in seen:
                    return (f"{tok.line}:{tok.column}: D-SPRITE-TARGET-TWICE: sprite {kids[0]} names "
                            f"an override for {tok} twice; a build uses one, so delete the other")
                seen.add(str(tok))
    return None


def _map_outside_scene(tree):
    """Bare `map` is the current scene's map, so it means something only in a scene's body
    (03 ▸ Asset handles; rulings ▸ Twelfth round 3); elsewhere it is D-MAP-OUTSIDE-SCENE."""
    inside = {id(n) for scene in tree.find_data("scene") for n in scene.find_data("scene_map")}
    for n in tree.find_data("scene_map"):
        if id(n) not in inside:
            return (f"{n.meta.line}:{n.meta.column}: D-MAP-OUTSIDE-SCENE: bare map names the current "
                    f"scene's map only inside a scene's body; name the scene (Level.map) or pass the map in")
    return None


def _bare_payload_pattern(tree):
    """A variant pattern with no parentheses does not match a variant with a payload (03
    ▸ Unions; rulings ▸ Thirteenth round 3). Without types the checker cannot tell which
    union a match is on, so in a match arm, `if let` or `let` pattern (nested ones
    included) it flags a sub-pattern with no parentheses that is either `.Name` where
    `Name` is a payload variant of some union in this file and no payload-free variant or
    enum member here, or a two-segment `Union.Name` whose union in this file declares
    `Name` with a payload. A bare name binds (Twenty-fifth round 1), so it is never
    flagged. When unions sharing the name give it different arities,
    the message gives no fix text, since the fix depends on which one is meant."""
    payload, bare, unions = {}, set(), {}
    for union in tree.find_data("union"):
        uname = str(union.children[0])
        for variant in union.children[1:]:
            if getattr(variant, "data", None) != "variant":
                continue
            name = str(variant.children[0])
            if len(variant.children) > 1:
                fields = [next(str(c) for c in p.children if getattr(c, "type", None) == "IDENT")
                          for p in variant.children[1].children
                          if getattr(p, "data", None) == "param"]
                payload.setdefault(name, []).append((uname, fields))
                unions[(uname, name)] = fields
            else:
                bare.add(name)
    for enum in tree.find_data("enum"):
        bare.update(str(t) for t in enum.children[1:] if getattr(t, "type", None) == "IDENT")
    if not payload:
        return None
    hits = []
    for rule in ("arm", "if_let", "let_stmt"):
        for site in tree.find_data(rule):
            root = next((c for c in site.children if getattr(c, "data", None) == "pattern"), None)
            if root is None:
                continue
            for pat in root.iter_subtrees():
                if pat.data != "pattern":
                    continue
                kids = pat.children
                if len(kids) == 2 and getattr(kids[0], "type", None) == "LDOT":
                    name = str(kids[1])
                    if name in payload and name not in bare:
                        hits.append((pat.meta.line, pat.meta.column, "." + name, payload[name]))
                    continue
                if len(kids) != 1 or getattr(kids[0], "data", None) != "path":
                    continue
                segs = [str(t) for t in kids[0].children]
                if len(segs) == 2 and tuple(segs) in unions:
                    hits.append((pat.meta.line, pat.meta.column, ".".join(segs),
                                 [(segs[0], unions[tuple(segs)])]))
    if not hits:
        return None
    line, col, written, owners = min(hits, key=lambda h: (h[0], h[1]))
    name = written.rsplit(".", 1)[-1]
    carriers = " and ".join(f"{u}.{name} ({', '.join(f)})" for u, f in owners)
    head = (f"{line}:{col}: D-PATTERN-MISSING-PAYLOAD: pattern {written} matches no value: "
            f"{carriers} {'carries' if len(owners) == 1 else 'carry'} a payload; ")
    if len({len(f) for _, f in owners}) > 1:
        return head + "write one _ per field of the variant meant to ignore it, or bind the fields"
    fix = f"{written}({', '.join('_' for _ in owners[0][1])})"
    return head + f"write {fix} to ignore it (ldh fix writes it), or bind the fields"
