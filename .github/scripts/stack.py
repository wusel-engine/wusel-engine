#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""stack.py <program.exe>…: fails if a program for Windows gives its main thread too little stack.

Windows takes the size from the file. Without a word to the linker it is 1 MB: matches of two
games on one map fell over with that (packaging/windows/stack.rs)."""
import struct
import sys

LEAST = 16 << 20


def reserve(path):
    with open(path, "rb") as f:
        head = f.read(4096)
    at = struct.unpack_from("<I", head, 0x3C)[0]
    if head[:2] != b"MZ" or head[at : at + 4] != b"PE\0\0":
        sys.exit(f"{path}: no program for Windows")
    if struct.unpack_from("<H", head, at + 24)[0] != 0x20B:
        sys.exit(f"{path}: not one of 64 bits")
    return struct.unpack_from("<Q", head, at + 24 + 72)[0]


if len(sys.argv) < 2:
    sys.exit(__doc__)
bad = 0
for path in sys.argv[1:]:
    size = reserve(path)
    good = size >= LEAST
    bad += not good
    print(f"{'ok' if good else '::error::too little'}: {path}: {size >> 10} KB of stack")
sys.exit(bad > 0)
