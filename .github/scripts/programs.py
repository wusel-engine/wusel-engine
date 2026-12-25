#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""cargo build --message-format json-render-diagnostics … | programs.py <folder>: the built programs
in one folder, with a list of them (crate folder|name|program|test, bin or example). It takes each one
as soon as it is built: examples of different crates may have the same name, and the next one
replaces the last."""
import json
import os
import re
import sys

folder = sys.argv[1]
os.makedirs(folder, exist_ok=True)
root = os.getcwd()
lines = []
for line in sys.stdin:
    m = json.loads(line)
    program = m.get("executable")
    if not program:
        continue
    test = m["profile"]["test"]
    kind = "test" if test else m["target"]["kind"][0]
    crate = os.path.relpath(os.path.dirname(m["manifest_path"]), root)
    name = os.path.basename(program) if test else f"{os.path.basename(crate)}--{os.path.basename(program)}"
    os.link(program, os.path.join(folder, name))
    target, src = m["target"]["name"], m["target"]["src_path"]
    if test and target == "all":
        # the test files of a crate as modules of one program: each has a line of its own
        files = re.findall(r"(?m)^mod (\w+);", open(src, encoding="utf-8").read())
        names = [n for n in files if os.path.exists(os.path.join(os.path.dirname(src), n + ".rs"))]
    else:
        names = [target]
    lines += [f"{crate}|{n}|{name}|{kind}" for n in names]
with open(os.path.join(folder, "list"), "w") as f:
    f.write("\n".join(sorted(lines)) + "\n")
print(len(lines), "programs")
