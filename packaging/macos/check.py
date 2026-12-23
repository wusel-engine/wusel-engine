#!/usr/bin/env python3
"""Check a macOS package as far as that is possible without a Mac.

  check.py <symbols.txt> <package.zip> [older package.zip to compare with]

Looks at what macOS looks at when it starts the program: the bundle, both
architectures, the oldest system, every library and every symbol (from the
right library, see symbols.txt), and the signature with all its hashes.
"""

import hashlib
import os
import plistlib
import struct
import sys
import zipfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import stubs  # noqa: E402

APP = "Wusel Engine.app/"
OLDEST = "11.0"
CPU = {0x0100000C: "arm64", 0x01000007: "x86_64"}
# asked for by name while the program runs, so no symbol of theirs may be used
NEEDED = {"AppKit", "Foundation", "QuartzCore", "Metal", "CoreGraphics", "libobjc", "libSystem"}

problems = []


def check(ok, text):
    if not ok:
        problems.append(text)
    return ok


def cstring(data, at):
    return data[at : data.index(b"\0", at)].decode()


def leb(data, at):
    value = shift = 0
    while True:
        byte = data[at]
        at += 1
        value |= (byte & 0x7F) << shift
        shift += 7
        if byte < 0x80:
            return value, at


def dotted(v):
    return f"{v >> 16}.{v >> 8 & 255}" + (f".{v & 255}" if v & 255 else "")


class Program:
    """One architecture of the program (a Mach-O file)."""

    def __init__(self, data):
        self.data = data
        magic, cpu, _, kind, count, _, self.flags, _ = struct.unpack_from("<8I", data)
        check(magic == 0xFEEDFACF and kind == 2, "not a 64-bit program")
        self.arch = CPU[cpu]
        self.libraries, self.segments, self.oldest, self.made_for = [], {}, None, None
        self.undefined, self.bound, self.signature, self.main = {}, {}, None, None
        at = 32
        for _ in range(count):
            command, size = struct.unpack_from("<II", data, at)
            command &= 0x7FFFFFFF
            if command == 0x19:  # segment
                name = data[at + 8 : at + 24].rstrip(b"\0").decode()
                self.segments[name] = struct.unpack_from("<QQQQ", data, at + 24)
            elif command in (0xC, 0x18, 0x1F):  # a library: needed, weak, reexported
                name, _, _, compatible = struct.unpack_from("<4I", data, at + 8)
                self.libraries.append((cstring(data, at + name), dotted(compatible), command))
            elif command == 0x32:  # build version
                platform, oldest, made_for = struct.unpack_from("<3I", data, at + 8)
                check(platform == 1, "not for macOS")
                self.oldest, self.made_for = dotted(oldest), dotted(made_for)
            elif command == 0x2:
                symtab = struct.unpack_from("<4I", data, at + 8)
            elif command == 0x22:
                info = struct.unpack_from("<10I", data, at + 8)
            elif command == 0x1D:
                self.signature = struct.unpack_from("<II", data, at + 8)
            elif command == 0x28:
                self.main = struct.unpack_from("<Q", data, at + 8)[0]
            elif command == 0xE:
                self.dyld = cstring(data, at + 12)
            at += size
        symbols, number, strings, _ = symtab
        for i in range(number):
            name, kind, _, desc, _ = struct.unpack_from("<IBBHQ", data, symbols + 16 * i)
            if kind & 0xE0 == 0 and kind & 0x0E == 0 and kind & 1:  # undefined, from a library
                self.undefined[cstring(data, strings + name)] = (desc >> 8, bool(desc & 0x40))
        self.binds(*info[2:4], "start")
        self.binds(*info[6:8], "call")
        check(info[5] == 0, "weak definitions are looked up: never needed so far")

    def binds(self, at, size, when):
        """Which symbols are looked up in which library, at the start or at the first call."""
        data, end = self.data, at + size
        library, name, weak = 0, "", False
        while at < end:
            code, low = data[at] & 0xF0, data[at] & 0x0F
            at += 1
            if code == 0x10:
                library = low
            elif code == 0x20:
                library, at = leb(data, at)
            elif code == 0x30:
                library = low - 16 if low else 0  # the program itself, or "anywhere"
            elif code == 0x40:
                name, weak = cstring(data, at), bool(low & 1)
                at += len(name) + 1
            elif code in (0x60, 0x70, 0x80, 0xA0):
                _, at = leb(data, at)
            elif code == 0xC0:
                _, at = leb(data, at)
                _, at = leb(data, at)
            if code in (0x90, 0xA0, 0xB0, 0xC0):
                self.bound.setdefault(name, set()).add((library, when, weak))

    def check(self, listed):
        paths = {lib.path: lib for lib in listed.values()}
        loaded = [paths.get(path) for path, _, _ in self.libraries]
        check(self.flags & 0x200085 == 0x200085, "flags: not position independent or two-level")
        check(self.oldest == OLDEST, f"needs macOS {self.oldest}")
        check(self.dyld == "/usr/lib/dyld" and self.main, "no way to start")
        for (path, compatible, command), lib in zip(self.libraries, loaded):
            if check(lib, f"a library that is not in symbols.txt: {path}"):
                check(stubs.version(compatible) == stubs.version(lib.compatible), f"{path}: compatible with {compatible}")
            check(command == 0xC, f"{path}: not simply needed")
        for name in NEEDED - {lib.name for lib in loaded if lib}:
            check(False, f"{name} is not loaded")
        check(len(set(self.libraries)) == len(self.libraries), "a library is loaded twice")
        check(set(self.undefined) - {"dyld_stub_binder"} <= set(self.bound), "undefined, but never looked up")
        for name, places in self.bound.items():
            check(name in self.undefined, f"{name}: looked up, but not undefined")
            for library, when, weak in places:
                lib = loaded[library - 1] if 0 < library <= len(loaded) else None
                if not check(lib, f"{name}: from no certain library ({library})"):
                    continue
                archs, since = lib.symbols.get(name, ((), None))
                check(self.arch in archs, f"{name}: not known to be in {lib.name} for {self.arch}")
                check(not since or when == "call" or weak, f"{name}: needs macOS {since} to start")
                check(self.undefined.get(name, (0,))[0] == library, f"{name}: two libraries")
        # one part after the other, each in whole pages, the signature at the end
        page = 0x4000 if self.arch == "arm64" else 0x1000
        end = file_end = 0
        for name, (address, size, offset, length) in self.segments.items():
            check(address % page == 0 and address >= end, f"{name}: wrong address")
            check(offset % page == 0 and offset >= file_end or not length, f"{name}: wrong place")
            check(length <= size, f"{name}: larger than its memory")
            end, file_end = address + size, max(file_end, offset + length)
        check(file_end == len(self.data), "something behind the last segment")

    def check_signature(self, identifier, info, resources):
        if not check(self.signature, "not signed"):
            return
        at, size = self.signature
        check(at + size == len(self.data), "the signature is not the end")
        blob = self.data[at : at + size]
        magic, length, count = struct.unpack_from(">3I", blob)
        check(magic == 0xFADE0CC0 and length <= size, "no signature")
        directories = 0
        for i in range(count):
            kind, start = struct.unpack_from(">II", blob, 12 + 8 * i)
            if kind != 0 and not 0x1000 <= kind < 0x1006:
                continue
            directories += 1
            d = blob[start:]
            (_, _, _, flags, hashes, name, special, pages, limit) = struct.unpack_from(">9I", d)
            width, algorithm, _, bits = d[36:40]
            digest = {1: hashlib.sha1, 2: hashlib.sha256}[algorithm]
            check(flags & 2, "the signature is not ad-hoc")
            check(cstring(d, name) == identifier, f"signed as {cstring(d, name)}")
            check(limit == at, "the signature does not cover the whole program")
            check(pages == (limit + (1 << bits) - 1) >> bits, "wrong number of pages")

            def stored(n):
                return d[hashes + n * width : hashes + (n + 1) * width]

            wrong = sum(
                stored(n) != digest(self.data[n << bits : min(n + 1 << bits, limit)]).digest()[:width]
                for n in range(pages)
            )
            check(wrong == 0, f"{wrong} pages with a wrong hash")
            check(special >= 3, "Info.plist and resources are not signed")
            check(stored(-1) == digest(info).digest()[:width], "Info.plist: wrong hash")
            check(stored(-3) == digest(resources).digest()[:width], "CodeResources: wrong hash")
        check(directories, "no code directory")


class Package:
    def __init__(self, path):
        z = zipfile.ZipFile(path)
        self.files = {i.filename: i for i in z.infolist()}
        self.read = lambda name: z.read(APP + "Contents/" + name)
        self.program = self.read("MacOS/wusel-engine")
        magic, count = struct.unpack_from(">II", self.program)
        check(magic == 0xCAFEBABE, "not a universal program")
        self.programs = {}
        for i in range(count):
            cpu, _, at, size, align = struct.unpack_from(">5I", self.program, 8 + 20 * i)
            check(at % (1 << align) == 0 and align >= 12, "a program at a wrong place")
            p = Program(self.program[at : at + size])
            check(CPU[cpu] == p.arch, "wrong architecture")
            self.programs[p.arch] = p

    def check(self, listed):
        for name, i in self.files.items():
            mode = i.external_attr >> 16
            want = 0o40755 if i.is_dir() else 0o100755 if "/MacOS/" in name else 0o100644
            check(name.startswith(APP) and i.create_system == 3 and mode == want, f"{name}: mode {mode:o}")
        info, resources = self.read("Info.plist"), self.read("_CodeSignature/CodeResources")
        plist = plistlib.loads(info)
        check(plist["CFBundleExecutable"] == "wusel-engine", "Info.plist: wrong program")
        check(plist["LSMinimumSystemVersion"] == OLDEST, "Info.plist: wrong oldest system")
        check(plist["CFBundleVersion"][0].isdigit(), "Info.plist: no version")
        icon = self.read(f"Resources/{plist['CFBundleIconFile']}.icns")
        check(icon[:4] == b"icns" and struct.unpack_from(">I", icon, 4)[0] == len(icon), "the icon is broken")
        sealed = plistlib.loads(resources)["files2"]
        here = {n.removeprefix(APP + "Contents/") for n, i in self.files.items() if not i.is_dir()}
        here -= {"Info.plist", "MacOS/wusel-engine", "_CodeSignature/CodeResources"}
        check(here == set(sealed), f"signed files: {sorted(here ^ set(sealed))}")
        for name in here & set(sealed):
            check(sealed[name]["hash2"] == hashlib.sha256(self.read(name)).digest(), f"{name}: wrong hash")
        check(set(self.programs) == {"arm64", "x86_64"}, f"only for {sorted(self.programs)}")
        for p in self.programs.values():
            before = len(problems)
            p.check(listed)
            p.check_signature(plist["CFBundleIdentifier"], info, resources)
            problems[before:] = [f"{p.arch}: {t}" for t in problems[before:]]
            print(f"{p.arch}: macOS {p.oldest}, made for {p.made_for}, {len(p.libraries)} libraries, {len(p.bound)} symbols")
        print(f"version {plist['CFBundleShortVersionString']}, {plist['CFBundleIdentifier']}, {len(self.files)} files")


def differences(what, new, old):
    for sign, names in (("+", new - old), ("-", old - new)):
        for name in sorted(names):
            print(f"  {sign} {what} {name}")


def main(symbols, package, older=None):
    new = Package(package)
    new.check(stubs.read(symbols))
    if older:
        found = len(problems)
        old = Package(older)
        del problems[found:]
        print("compared with the older package:")
        differences("file", set(new.files), set(old.files))
        for arch, p in new.programs.items():
            q = old.programs[arch]

            def symbols_of(p):
                return {f"{n} from {p.libraries[o - 1][0].rsplit('/', 1)[1]}" for n, (o, _) in p.undefined.items()}

            differences(f"{arch} library", {f"{n} {v}" for n, v, _ in p.libraries}, {f"{n} {v}" for n, v, _ in q.libraries})
            differences(f"{arch} symbol", symbols_of(p), symbols_of(q))
            differences(f"{arch} segment", set(p.segments), set(q.segments))
    for p in problems:
        print(f"WRONG {p}")
    if problems:
        sys.exit(1)
    print("everything as it should be")


if __name__ == "__main__":
    if not 3 <= len(sys.argv) <= 4:
        sys.exit(__doc__)
    main(*sys.argv[1:])
