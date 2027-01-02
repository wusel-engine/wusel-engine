#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Makes the pack with our pictures that are only seen when games are mixed: python3 -I on-demand.py OUT.zip
They are the files named `packed!("…")` in `crates/wusel-drawings/src`. Prints the entry for
`crates/wusel-library/library/entries.toml`. If one of the pictures has changed, count up `NUMBER` in
`crates/wusel-drawings/src/pack.rs` first: a program only takes the pack with its own number, and every number keeps its
entry and its release, for the programs of that time."""
import hashlib
import re
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CRATE = ROOT / "crates/wusel-drawings"
ENTRY = """[[entry]]
id = "s3/mixed-drawings/pictures-{number}"
game = "s3"
kind = "pictures"
source = "mixed-drawings"
title = {{ und = "Wusel Engine: drawings for mixed games" }}
authors = ["Wusel Engine"]
authors_from = "hand"
version = "{number}"
page = "https://github.com/wusel-engine/wusel-engine/tree/main/art"
source_code = "https://github.com/wusel-engine/wusel-engine/tree/main/art"
unlocks = [{{ what = "drawings" }}]
documents = ["COPYING"]

[entry.get]
url = "https://github.com/wusel-engine/wusel-engine/releases/download/drawings-{number}/wusel-drawings-{number}.zip"
pack = "zip"
bytes = {bytes}
sha256 = "{sha256}"
keep = [
  {{ from = "people/", to = "people/" }},
  {{ from = "pictures/", to = "pictures/" }},
  {{ from = "number.txt", to = "number.txt" }},
  {{ from = "COPYING", to = "COPYING" }},
]"""


def main(target):
    sources = {p.name: p.read_text() for p in sorted((CRATE / "src").glob("*.rs"))}
    number = re.search(r"pub const NUMBER: u32 = (\d+);", sources.pop("pack.rs"))[1]
    names = {name for text in sources.values() for name in re.findall(r'packed!\("([^"]+)"\)', text)}
    assert names and all(n.startswith(("people/", "pictures/")) for n in names)
    files = {n: (CRATE / n).read_bytes() for n in names}
    files |= {"number.txt": f"{number}\n".encode(), "COPYING": (ROOT / "LICENSE").read_bytes()}
    with zipfile.ZipFile(target, "w") as out:
        for name in sorted(files):
            # (always the same bytes for the same files; pictures do not get smaller any more)
            entry = zipfile.ZipInfo(name, (2027, 1, 2, 0, 0, 0))
            entry.compress_type = zipfile.ZIP_STORED if name.endswith(".png") else zipfile.ZIP_DEFLATED
            entry.create_system, entry.external_attr = 3, 0o644 << 16
            out.writestr(entry, files[name], compresslevel=9)
    data = Path(target).read_bytes()
    print(ENTRY.format(number=number, bytes=len(data), sha256=hashlib.sha256(data).hexdigest()))


main(sys.argv[1])
