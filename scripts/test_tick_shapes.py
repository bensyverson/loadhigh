"""Tests for sm83_disasm.py, tick_shapes.py, tick_candidates.py and rom_shapes.py's pure parts.

Run: python3 -I -m unittest discover -s scripts
"""

import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sm83_disasm as d  # noqa: E402
import tick_candidates  # noqa: E402
import tick_shapes  # noqa: E402


def rom_with(code, bank=0, at=0):
    """A 32 KB (two-bank) or larger image with `code` at `at` in `bank`."""
    rom = bytearray(0x4000 * max(2, bank + 1))
    base = at if at < 0x4000 else bank * 0x4000 + at - 0x4000
    rom[base:base + len(code)] = code
    return bytes(rom)


class Decode(unittest.TestCase):
    # Calibrated 2026-11-27 against `gbcli opcode` on all 500 opcodes (texts, lengths, cycles);
    # these cases freeze a sample of each form.
    def cases(self):
        return [
            (b"\x2a", "ld a, [hl+]", 1),
            (b"\xfa\x86\xcc", "ld a, [$CC86]", 3),
            (b"\xe0\xab", "ldh [$AB], a", 2),
            (b"\xcb\x26", "sla [hl]", 2),
            (b"\xcb\x5e", "bit 3, [hl]", 2),
            (b"\x36\x00", "ld [hl], $00", 2),
            (b"\x21\x39\xcc", "ld hl, $CC39", 3),
            (b"\xc6\x04", "add $04", 2),
            (b"\xb9", "cp c", 1),
            (b"\xc2\x34\x12", "jp nz, $1234", 3),
            (b"\xd3", "db $D3", 1),
            # The undefined opcodes whose hex text holds an E, which the
            # relative-jump placeholder once read as a displacement.
            (b"\xe3", "db $E3", 1),
            (b"\xe4", "db $E4", 1),
            (b"\xeb", "db $EB", 1),
            (b"\xec", "db $EC", 1),
            (b"\xed", "db $ED", 1),
        ]

    def test_each_form_reads_as_rgbds_spells_it(self):
        for code, text, n in self.cases():
            self.assertEqual(d.decode(rom_with(code), 0, 0), (text, n), code.hex())

    def test_a_relative_jump_names_its_target(self):
        self.assertEqual(d.decode(rom_with(b"\x30\x01", 1, 0x4008), 1, 0x4008), ("jr nc, $400B", 2))

    def test_a_switchable_bank_is_read_at_its_own_offset(self):
        self.assertEqual(d.decode(rom_with(b"\xc9", 2, 0x4000), 2, 0x4000)[0], "ret")
        self.assertEqual(d.decode(rom_with(b"\xc9", 2, 0x4000), 1, 0x4000)[0], "nop")

    def test_code_in_ram_is_not_read_from_the_rom(self):
        self.assertEqual(d.decode(rom_with(b""), 1, 0xFFBA), ("(code in RAM)", 1))

    def test_cycles_taken_and_not(self):
        for text, want in [("jp nz, $1234", (4, 3)), ("ret z", (5, 2)), ("ret", (4, 4)), ("ld a, [$CC86]", (4, 4)),
                           ("ld [hl], $00", (3, 3)), ("bit 3, [hl]", (3, 3)), ("sla [hl]", (4, 4)),
                           ("ld [$C000], sp", (5, 5)), ("jr nc, $400B", (3, 2)), ("ldh [$AB], a", (3, 3)),
                           ("inc hl", (2, 2)), ("inc l", (1, 1)), ("call $1361", (6, 6))]:
            self.assertEqual(d.cycles(text), want, text)


def ins(texts, sec="<std>:0:sequencer.begin", callee=None):
    return [(t, sec, callee) for t in texts]


class Classify(unittest.TestCase):
    def test_a_prologue_takes_its_offset_and_its_carry(self):
        tags = tick_shapes.classify(ins(["ld hl, $CC39", "ld a, [hl+]", "ld h, [hl]", "add $04", "ld l, a",
                                         "jr nc, $4010", "inc h", "ld a, [hl]"]))
        self.assertEqual(tags, ["prologue"] * 7 + ["field load/store"])

    def test_a_pointer_stored_into_the_next_callee_s_frame_is_passed(self):
        tags = tick_shapes.classify(ins(["ld a, l", "ld [$CC39], a", "ld a, h", "ld [$CC3A], a"],
                                        callee=(0xCC39, 0xCC8B)))
        self.assertEqual(tags, ["pass pointer"] * 4)

    def test_the_same_stores_with_no_callee_are_frame_stores(self):
        tags = tick_shapes.classify(ins(["ld a, l", "ld [$CC39], a", "ld a, h", "ld [$CC3A], a"]))
        self.assertEqual(tags, ["reg move", "frame load/store", "reg move", "frame load/store"])

    def test_a_constant_stored_through_a_register_past_a_prologue(self):
        tags = tick_shapes.classify(ins(["ld a, $00", "ld c, a", "ld hl, $CEA5", "ld a, [hl+]", "ld h, [hl]",
                                         "ld l, a", "ld [hl], c"]))
        self.assertEqual(tags[:2], ["const via reg"] * 2)
        self.assertEqual(tags[-1], "field load/store")

    def test_a_constant_the_register_is_read_for_is_not(self):
        tags = tick_shapes.classify(ins(["ld a, $00", "ld c, a", "ld a, [$CC86]", "add c"]))
        self.assertEqual(tags[:2], ["constant", "reg move"])

    def test_temporaries_and_hardware_registers_differ(self):
        tags = tick_shapes.classify(ins(["ldh [$AB], a", "ldh a, [$B6]", "ldh [$E1], a"]))
        self.assertEqual(tags, ["temps", "temps", "io"])

    def test_the_runtime_and_trampolines_are_not_shapes(self):
        tags = tick_shapes.classify([("ld a, $01", "music.ldh:1:trampolines", None),
                                     ("ld a, $01", "sprites.asm:65:phase 6", None)])
        self.assertEqual(tags, ["trampoline", "kernel: sprites.asm:65:phase 6"])

    def test_compiled_sections_are_declarations_not_line_one_glue(self):
        self.assertTrue(tick_shapes.compiled("<std>:0:sequencer.begin"))
        self.assertTrue(tick_shapes.compiled("x/music.ldh:288:high"))
        self.assertFalse(tick_shapes.compiled("x/music.ldh:1:trampolines"))
        self.assertFalse(tick_shapes.compiled("runtime.asm:91:start-up"))


class Driving(unittest.TestCase):
    def test_the_steps_a_halt_waits_are_idle(self):
        steps = [(10, 0, 4), (11, 0, 4), (11, 0, 4), (11, 0, 4), (12, 0, 4)]
        texts = ["halt", "ei", "ei", "ei", "nop"]
        self.assertEqual([s for s, _ in tick_shapes.drop_idle(steps, texts)], [(10, 0, 4), (12, 0, 4)])

    def test_keys_change_as_their_tick_begins(self):
        inp = {"keys": [[9, ["right"]], [38, []]]}
        self.assertEqual(tick_shapes.tick_keys(inp, 8), [])
        self.assertEqual(tick_shapes.tick_keys(inp, 9), ["RIGHT@0"])
        self.assertEqual(tick_shapes.tick_keys(inp, 10), [])
        self.assertEqual(tick_shapes.tick_keys(inp, 38), ["-RIGHT@0"])

    def test_pokes_are_written_little_endian_at_their_width(self):
        with tempfile.TemporaryDirectory() as t:
            with open(os.path.join(t, "g.layout.json"), "w") as f:
                json.dump({"vars.coins": {"address": "$C015", "type": "u8"},
                           "actors.Hero[0].pos.x": {"address": "$C272", "type": "px"}}, f)
            inp = {"pokes": [[8, [["actors.Hero[0].pos.x", 15360], ["vars.coins", 7]]]]}
            got = tick_shapes.tick_writes(os.path.join(t, "g.gb"), inp, 8)
        self.assertEqual(got, [{"kind": "poke", "target": "$C272", "bytes": "003c"},
                               {"kind": "poke", "target": "$C015", "bytes": "07"}])


def rows_of(texts, sec="<std>:0:sequencer.strike", pc=0x5000):
    """Rows as tick_shapes.analyse gives them, one activation, each instruction at its taken cost."""
    out = []
    for t in texts:
        out.append((t, sec, d.cycles(t)[0], (sec,), pc, 0))
        pc += 3
    return out


class Candidates(unittest.TestCase):
    T = ["ld hl, $CEA5", "ld a, [hl+]", "ld h, [hl]", "ld l, a"]
    INST = ["ld hl, $CEAB", "ld a, [hl+]", "ld h, [hl]", "ld l, a"]

    def count(self, texts):
        rows = rows_of(texts)
        tags = tick_shapes.classify([(r[0], r[1], None) for r in rows])
        return tick_candidates.candidates(rows, tags, {}, {})

    def test_a_prologue_of_the_pointer_hl_holds(self):
        c = self.count(self.T + ["ld a, [hl]"] + self.T)
        self.assertEqual(c["prologue: HL already held it"], [1, 8])
        self.assertEqual(c["prologue: first use in the routine's run"], [1, 8])

    def test_a_prologue_after_another_pointer_took_hl(self):
        c = self.count(self.T + self.INST + self.T)
        self.assertEqual(c["prologue: HL taken by another pointer since"], [1, 8])

    def test_a_prologue_after_a_call(self):
        c = self.count(self.T + ["call $1361"] + self.T)
        self.assertEqual(c["prologue: a call since it was loaded"], [1, 8])

    def test_a_taken_jump_between_is_named_but_a_one_byte_skip_is_not(self):
        rows = rows_of(self.T + ["jp $5100"] + self.T)
        tags = tick_shapes.classify([(r[0], r[1], None) for r in rows])
        c = tick_candidates.candidates(rows, tags, {}, {})
        self.assertEqual(c["prologue: HL already held it (across a taken jump)"], [1, 8])
        skip = rows_of(self.T)
        skip.append(("jr nc, $%04X" % (skip[-1][4] + 6), skip[0][1], 3, skip[0][3], skip[-1][4] + 3, 0))
        skip += rows_of(self.T, pc=skip[-1][4] + 3)
        tags = tick_shapes.classify([(r[0], r[1], None) for r in skip])
        c = tick_candidates.candidates(skip, tags, {}, {})
        self.assertEqual(c["prologue: HL already held it"], [1, 8])

    def test_a_copy_between_two_pointers(self):
        c = self.count(self.INST + ["ld a, [hl]", "ld c, a"] + self.T + ["ld [hl], c"])
        self.assertEqual(c["copy: a byte read through one pointer and stored through another"][0], 1)

    def test_a_temporary_overwritten_before_it_is_read_is_dead(self):
        c = self.count(["ldh [$B3], a", "add $01", "ldh [$B3], a", "ldh a, [$B3]"])
        self.assertEqual(c["fate: temps: overwritten before it is read"], [1, 3])
        self.assertEqual(c["fate: temps: read by the same run before a call"], [1, 3])

    def test_a_same_bank_trampoline(self):
        caller = "<std>:0:sequencer.perform"
        rows = [("call $1221", caller, 6, (caller,), 0x7D62, 0)]
        far = "x/music.ldh:1:trampolines"
        for t in ["ldh a, [$E1]", "push af", "ld a, $01", "ldh [$E1], a"]:
            rows.append((t, far, d.cycles(t)[0], (caller, far), 0x1221, 1))
        tags = tick_shapes.classify([(r[0], r[1], None) for r in rows])
        c = tick_candidates.candidates(rows, tags, {caller: 1}, {})
        self.assertEqual(c["trampoline: same bank as the caller"], [1, 36])
        c = tick_candidates.candidates(rows, tags, {caller: 2}, {})
        self.assertEqual(c["trampoline: another bank"], [1, 36])


if __name__ == "__main__":
    unittest.main()
