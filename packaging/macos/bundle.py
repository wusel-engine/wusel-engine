#!/usr/bin/env python3
"""Pack two programs (Apple Silicon and Intel) as "Wusel Engine.app" in a zip.

  bundle.py <version> <rcodesign> <arm64 program> <x86_64 program> <out.zip>

Run it in the top folder of the repository. Needs Pillow (python3-pil).
"""

import io
import os
import struct
import subprocess
import sys
import tempfile
import zipfile

from PIL import Image

APP = "Wusel Engine.app"
CPU = {0x0100000C: "arm64", 0x01000007: "x86_64"}
PAGE = 1 << 14  # programs start at a multiple of the largest page size


def universal(paths):
    """One file with the programs for several processors ("fat" Mach-O)."""
    parts = [open(p, "rb").read() for p in paths]
    parts.sort(key=lambda d: struct.unpack_from("<I", d, 4)[0])  # Intel first, as lipo does
    out = bytearray(struct.pack(">II", 0xCAFEBABE, len(parts)).ljust(PAGE, b"\0"))
    for i, data in enumerate(parts):
        magic, cpu, subtype = struct.unpack_from("<III", data)
        if magic != 0xFEEDFACF or cpu not in CPU:
            sys.exit("not a 64-bit program for macOS")
        out += bytes(-len(out) % PAGE)
        struct.pack_into(">IIIII", out, 8 + 20 * i, cpu, subtype, len(out), len(data), 14)
        out += data
    return bytes(out)


def icns(path):
    """The icon in the sizes macOS takes as PNG pictures (it makes the smallest ones itself)."""
    icon = Image.open(path).convert("RGBA")
    out = b""
    # 128, 256 and 512 points, then 16, 32, 128 and 256 for screens with double resolution
    sizes = {b"ic07": 128, b"ic08": 256, b"ic09": 512, b"ic11": 32, b"ic12": 64, b"ic13": 256, b"ic14": 512}
    for kind, size in sizes.items():
        png = io.BytesIO()
        icon.resize((size, size), Image.Resampling.LANCZOS).save(png, "PNG", optimize=True)
        out += kind + struct.pack(">I", 8 + png.tell()) + png.getvalue()
    return b"icns" + struct.pack(">I", 8 + len(out)) + out


def pack(folder, out):
    """Zip `folder` with its name, the rights of its files and its links."""
    base = os.path.dirname(folder)
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        for here, folders, files in os.walk(folder):
            folders.sort()
            z.write(here, os.path.relpath(here, base))
            for name in sorted(files):
                path = os.path.join(here, name)
                if os.path.islink(path):
                    sys.exit(f"a link in the bundle: {path}")
                z.write(path, os.path.relpath(path, base))


def main(version, rcodesign, arm64, x86_64, out):
    os.umask(0o022)  # for the files the signing writes
    with tempfile.TemporaryDirectory() as work:
        app = os.path.join(work, APP)
        contents = os.path.join(app, "Contents")
        os.makedirs(os.path.join(contents, "MacOS"))
        os.makedirs(os.path.join(contents, "Resources"))

        def put(name, data, mode=0o644):
            path = os.path.join(contents, name)
            with open(path, "wb") as f:
                f.write(data)
            os.chmod(path, mode)

        put("MacOS/wusel-engine", universal([arm64, x86_64]), 0o755)
        with open("packaging/macos/Info.plist", "rb") as f:
            put("Info.plist", f.read().replace(b"@VERSION@", version.encode()))
        put("Resources/icon.icns", icns("packaging/icon.png"))
        for name in ("LICENSE", "NOTICE.md"):
            with open(name, "rb") as f:
                put(f"Resources/{name}", f.read())
        for here, _, _ in os.walk(app):
            os.chmod(here, 0o755)
        # without a certificate: an "ad-hoc" signature, which Apple Silicon needs to start a program at all
        subprocess.run([rcodesign, "sign", app], check=True)
        pack(app, out)


if __name__ == "__main__":
    if len(sys.argv) != 6:
        sys.exit(__doc__)
    main(*sys.argv[1:])
