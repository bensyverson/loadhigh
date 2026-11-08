#!/usr/bin/env python3
"""Writes spikes/s5/opcodes.json: every SM83 opcode's text, length and cycles,
as `gbcli opcode` reports them from gbdev's table (the one its disassembler
uses), so the static model's instruction timings are not typed by hand.

    python3 spikes/s5/mkopcodes.py
"""
import json, os, subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
GBCLI = os.environ.get("GBCLI", "/Users/ben/git/gbcli/target/release/gbcli")


def one(code):
    p = subprocess.run([GBCLI, "opcode", code, "--json"], capture_output=True, text=True)
    row = json.loads(p.stdout)["result"]["opcodes"][0]
    out = {"asm": row["asm"], "bytes": row["bytes"], "m": row["t"] // 4}
    if "t_not_taken" in row:
        out["m_n"] = row["t_not_taken"] // 4
    return out


def main():
    table = {"base": [one(f"${b:02X}") for b in range(256)],
             "cb": [one(f"$CB{b:02X}") for b in range(256)]}
    with open(os.path.join(HERE, "opcodes.json"), "w") as f:
        json.dump(table, f, indent=0)


if __name__ == "__main__":
    main()
