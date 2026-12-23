#!/usr/bin/env python3
"""Write stub libraries for linking a macOS program without Apple's SDK.

  stubs.py <symbols.txt> <folder> [zig's list of libSystem]

The folder then looks like an SDK to the linker (SDKROOT, -syslibroot): for
every library of symbols.txt a text file (.tbd) with its name, versions and the
symbols we use. Nothing in it comes from Apple's SDK. zig has a complete list of
libSystem (lib/libc/darwin/libSystem.tbd): with it, a symbol under the wrong
library is found at least between libSystem and the others.
"""

import os
import re
import shutil
import sys

ARCHS = ("x86_64", "arm64")
# names other than its own that libSystem is linked by
SYSTEM = ("c", "m", "pthread", "dl")


def version(text):
    """"1.2.0" as numbers, without zeros at the end."""
    numbers = [int(n) for n in text.split(".")]
    while numbers and numbers[-1] == 0:
        numbers.pop()
    return numbers


class Library:
    def __init__(self, line):
        path, current, compatible, *rest = line.split()
        self.path, self.current, self.compatible = path, current, compatible
        self.name = path.rsplit("/", 1)[1].split(".")[0]
        if rest and rest[0] != "reexports":
            sys.exit(f"symbols.txt: {line}")
        self.reexports = rest[1:]
        self.symbols = {}  # name -> (architectures, first version of macOS or None)


def read(path):
    """The libraries of symbols.txt, by name (AppKit, libSystem ...)."""
    libraries, library = {}, None
    for line in open(path, encoding="utf-8"):
        line = line.split("#")[0].rstrip()
        if not line:
            continue
        if not line[0].isspace():
            library = Library(line)
            libraries[library.name] = library
            continue
        m = re.fullmatch(r"\s+(\S+)(?:\s+(arm64|x86_64))?(?:\s+since\s+([\d.]+))?", line)
        if not m or library is None or m[1] in library.symbols:
            sys.exit(f"symbols.txt: wrong or twice: {line.strip()}")
        library.symbols[m[1]] = ((m[2],) if m[2] else ARCHS, m[3])
    return libraries


def tbd(library, libraries):
    def targets(archs):
        return "[ " + ", ".join(f"{a}-macos" for a in archs) + " ]"

    out = [
        "--- !tapi-tbd",
        "tbd-version:     4",
        f"targets:         {targets(ARCHS)}",
        f"install-name:    '{library.path}'",
        f"current-version: {library.current}",
        f"compatibility-version: {library.compatible}",
    ]
    if library.reexports:
        paths = ", ".join(f"'{libraries[n].path}'" for n in library.reexports)
        out += ["reexported-libraries:", f"  - targets:     {targets(ARCHS)}", f"    libraries:   [ {paths} ]"]
    groups = {}
    for symbol, (archs, _) in library.symbols.items():
        groups.setdefault(archs, []).append(symbol)
    if groups:
        out.append("exports:")
    for archs, symbols in groups.items():
        names = ", ".join(f"'{s}'" for s in symbols)
        out += [f"  - targets:     {targets(archs)}", f"    symbols:     [ {names} ]"]
    return "\n".join(out + ["...", ""])


def write(libraries, root):
    shutil.rmtree(root, ignore_errors=True)
    for library in libraries.values():
        if ".framework/" in library.path:
            # X.framework/Versions/A/X, found by the linker as X.framework/X
            link = f"{library.path.split('/Versions/')[0]}/{library.name}.tbd"
            links, file = [link], library.path + ".tbd"
        else:
            # /usr/lib/libobjc.A.dylib, found by the linker as libobjc
            file = library.path.removesuffix(".dylib") + ".tbd"
            names = [library.name.removeprefix("lib")] + (list(SYSTEM) if library.name == "libSystem" else [])
            links = [f"/usr/lib/lib{n}.tbd" for n in names]
        file = root + file
        os.makedirs(os.path.dirname(file), exist_ok=True)
        with open(file, "w", encoding="utf-8") as f:
            f.write(tbd(library, libraries))
        for link in links:
            link = root + link
            os.symlink(os.path.relpath(file, os.path.dirname(link)), link)


def compare(libraries, path):
    with open(path, encoding="utf-8") as f:
        system = set(re.findall(r"[\w$]+", f.read()))
    wrong = [
        f"symbols.txt: {symbol} is {'not ' if library.name == 'libSystem' else ''}in libSystem"
        for library in libraries.values()
        for symbol in library.symbols
        if (symbol in system) != (library.name == "libSystem")
    ]
    if wrong:
        sys.exit("\n".join(wrong))


if __name__ == "__main__":
    if not 3 <= len(sys.argv) <= 4:
        sys.exit(__doc__)
    libraries = read(sys.argv[1])
    if len(sys.argv) == 4:
        compare(libraries, sys.argv[3])
    write(libraries, os.path.abspath(sys.argv[2]))
