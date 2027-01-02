#!/bin/bash
# The test files of a crate are modules of one program, tests/all.rs: one that is not named there
# would never run. The same with tests in what its Cargo.toml calls `test = false`. Says so for
# each such file, in the words of the compiler.
cd "$(dirname "$0")/../.." && exec python3 -I - <<'P'
import glob, os, re, sys

bad = 0
def wrong(text):
    global bad
    print("error:", text)
    bad = 1

def read(toml):
    """The tables of a Cargo.toml with the strings and switches in them, one on each line. (Python has a reader of its own
    only since 3.11, and not every system that runs this is as new.)"""
    tables = {}
    here = {}
    for line in open(toml, encoding="utf-8"):
        if m := re.match(r"\[\[([\w-]+)\]\]", line):
            here = {}
            tables.setdefault(m[1], []).append(here)
        elif m := re.match(r"\[([^\[\]]+)\]", line):
            here = tables.setdefault(m[1], {})
        elif m := re.match(r'([\w-]+)\s*=\s*(?:"([^"]*)"|(true|false)\b)', line):
            here[m[1]] = m[2] if m[3] is None else m[3] == "true"
    return tables

def has_tests(f):
    return re.search(r"#\[(\w+::)?test\]", open(f, encoding="utf-8").read())

for toml in sorted(glob.glob("crates/*/Cargo.toml")) + ["warpzone/Cargo.toml"]:
    d = os.path.dirname(toml)
    t = read(toml)
    every = f"{d}/tests/all.rs"
    if os.path.exists(every):
        named = set(re.findall(r"(?m)^mod (\w+);", open(every, encoding="utf-8").read()))
        alone = {os.path.basename(x.get("path", "")) for x in t.get("test", [])}
        for f in sorted(glob.glob(f"{d}/tests/*.rs")):
            n = os.path.basename(f)
            if n not in alone and n[:-3] not in named:
                wrong(f"{f} is in no test program: add `mod {n[:-3]};` to {every}")
    programs = {b["name"]: b for b in t.get("bin", [])}
    paths = {os.path.normpath(f"{d}/{b.get('path', 'src/bin/' + n + '.rs')}") for n, b in programs.items()} | {f"{d}/src/main.rs"}
    for n, b in programs.items():
        f = os.path.normpath(f"{d}/{b.get('path', 'src/bin/' + n + '.rs')}")
        if b.get("test") is False and has_tests(f):
            wrong(f"{f} has tests, but {toml} calls it `test = false`")
    if t.get("lib", {}).get("test") is False:
        for f in sorted(glob.glob(f"{d}/src/**/*.rs", recursive=True)):
            if f not in paths and "/src/bin/" not in f and has_tests(f):
                wrong(f"{f} has tests, but {toml} calls its library `test = false`")
sys.exit(bad)
P
