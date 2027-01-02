#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Makes the free models, animals, houses and grounds small enough to be downloaded: python3 -I pack.py FOLDER OUT
Pictures become WebP; places and normals of the models get as many bits as one can see. What comes out are glTF files as
others write them, too (`KHR_mesh_quantization`, `EXT_texture_webp`), and beside the folder OUT the archive OUT.zip,
which is the same file every time."""
import ast
import io
import json
import os
import struct
import sys
import zipfile
from array import array
from multiprocessing import Pool
from pathlib import Path
from PIL import Image

QUALITY = 84    # of colours
RELIEF = 88     # of pictures that tell how rough and how high something is
HOME = Path(__file__).resolve().parent
WORDS = {"LICENCES.md": HOME / "LICENCES.md", "COPYING": HOME.parents[1] / "LICENSE"}
FLOAT, BYTE, SHORT, WORD = 5126, 5120, 5123, 5125
# What the programs call their lists of what they make, and where that lies
PLACES = {"KINDS": "beasts", "MACHINES": "machines", "SIGHTS": "things", "WARES": "wares", "PILED": "wares"}
WIDE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}


def webp(picture, quality):
    out = io.BytesIO()
    # (`exact`: the colour under what cannot be seen counts for the smaller pictures made of it)
    picture.save(out, "WEBP", quality=quality, method=6, exact=True, alpha_quality=90)
    return out.getvalue()


class Out:
    def __init__(self):
        self.data, self.views = bytearray(), []

    def view(self, data, stride=None):
        self.data += bytes(-len(self.data) % 4)
        self.views.append({"buffer": 0, "byteOffset": len(self.data), "byteLength": len(data)})
        if stride:
            self.views[-1]["byteStride"] = stride
        self.data += data
        return len(self.views) - 1


def small(file):
    length = struct.unpack("<I", file[12:16])[0]
    old, data = json.loads(file[20:20 + length]), file[28 + length:]
    out = Out()

    def part(view):
        view = old["bufferViews"][view]
        assert "byteStride" not in view
        start = view.get("byteOffset", 0)
        return data[start:start + view["byteLength"]]

    def numbers(accessor):
        code = {FLOAT: "f", SHORT: "H", WORD: "I", 5121: "B"}[accessor["componentType"]]
        rows = array(code, part(accessor["bufferView"]))
        assert len(rows) == accessor["count"] * WIDE[accessor["type"]]
        return rows

    relief = {of["index"] for m in old.get("materials", []) for of in [m.get("normalTexture")] if of}
    relief = {old["textures"][t]["source"] for t in relief}
    for i, image in enumerate(old.get("images", [])):
        picture = Image.open(io.BytesIO(part(image["bufferView"])))
        image["bufferView"] = out.view(webp(picture, RELIEF if i in relief else QUALITY))
        image["mimeType"] = "image/webp"
    for texture in old.get("textures", []):
        texture["extensions"] = {"EXT_texture_webp": {"source": texture.pop("source")}}

    done = {}
    for node in old["nodes"]:
        assert not {"matrix", "scale", "translation", "rotation", "children"} & set(node)
        parts = old["meshes"][node["mesh"]]["primitives"]
        places = [numbers(old["accessors"][p["attributes"]["POSITION"]]) for p in parts]
        low = [min(min(p[k::3]) for p in places) for k in range(3)]
        size = max(max(max(p[k::3]) for p in places) - low[k] for k in range(3)) or 1.0
        node["translation"], node["scale"] = low, [size] * 3
        for p, rows in zip(parts, places):
            new = array("H", bytes(len(rows) // 3 * 8))
            for k in range(3):
                new[k::4] = array("H", [round((n - low[k]) / size * 65535) for n in rows[k::3]])
            of = old["accessors"][p["attributes"]["POSITION"]]
            of |= {"bufferView": out.view(new.tobytes(), 8), "componentType": SHORT, "normalized": True,
                   "min": [min(new[k::4]) for k in range(3)], "max": [max(new[k::4]) for k in range(3)]}
            done[p["attributes"]["POSITION"]] = True
            for name, accessor in p["attributes"].items():
                of = old["accessors"][accessor]
                if done.setdefault(accessor, name) is not name or name == "POSITION":
                    continue
                rows = numbers(of)
                if name == "NORMAL":
                    new = array("b", bytes(len(rows) // 3 * 4))
                    for k in range(3):
                        new[k::4] = array("b", [round(n * 127) for n in rows[k::3]])
                    of |= {"bufferView": out.view(new.tobytes(), 4), "componentType": BYTE, "normalized": True}
                    of.pop("min", 0), of.pop("max", 0)
                elif name.startswith("TEXCOORD") and not any(rows):
                    done[accessor] = None
                elif name.startswith("TEXCOORD"):
                    if min(rows) >= 0 and max(rows) <= 1:
                        new = array("H", [round(n * 65535) for n in rows])
                        of |= {"bufferView": out.view(new.tobytes(), 4), "componentType": SHORT, "normalized": True}
                    else:   # (a thousandth of a pixel's picture is less than one sees)
                        of["bufferView"] = out.view(array("f", [round(n * 4096) / 4096 for n in rows]).tobytes())
                elif all(n == 255 for n in rows):
                    done[accessor] = None
                else:
                    of["bufferView"] = out.view(rows.tobytes())
            p["attributes"] = {n: a for n, a in p["attributes"].items() if done[a] is not None}
            of = old["accessors"][p["indices"]]
            if done.setdefault(p["indices"], "indices"):
                of["bufferView"] = out.view(numbers(of).tobytes())
    # Accessors nobody names any more
    used = sorted({a for m in old["meshes"] for p in m["primitives"] for a in [*p["attributes"].values(), p["indices"]]})
    number = {a: i for i, a in enumerate(used)}
    old["accessors"] = [old["accessors"][a] for a in used]
    for m in old["meshes"]:
        for p in m["primitives"]:
            p["attributes"] = {n: number[a] for n, a in p["attributes"].items()}
            p["indices"] = number[p["indices"]]
    names = ["KHR_mesh_quantization"] + (["EXT_texture_webp"] if old.get("images") else [])
    old["extensionsRequired"] = names
    old["extensionsUsed"] = sorted({*old.get("extensionsUsed", []), *names})
    out.data += bytes(-len(out.data) % 4)
    old["bufferViews"], old["buffers"] = out.views, [{"byteLength": len(out.data)}]
    return whole(old, out.data)


def painted(file):
    """The same with smaller pictures: what moves is small, and nothing may go wrong with its bones."""
    length = struct.unpack("<I", file[12:16])[0]
    all_, data = json.loads(file[20:20 + length]), file[28 + length:]
    pictures = {image["bufferView"]: image for image in all_["images"]}
    out = Out()
    for number, view in enumerate(all_["bufferViews"]):
        start = view.get("byteOffset", 0)
        part = data[start:start + view["byteLength"]]
        if number in pictures:
            part = webp(Image.open(io.BytesIO(part)), QUALITY)
            pictures[number]["mimeType"] = "image/webp"
        out.view(part, view.get("byteStride"))
    for texture in all_["textures"]:
        texture["extensions"] = {"EXT_texture_webp": {"source": texture.pop("source")}}
    all_["extensionsUsed"] = sorted({*all_.get("extensionsUsed", []), "EXT_texture_webp"})
    all_["extensionsRequired"] = ["EXT_texture_webp"]
    out.data += bytes(-len(out.data) % 4)
    all_["bufferViews"], all_["buffers"] = out.views, [{"byteLength": len(out.data)}]
    return whole(all_, out.data)


def whole(all_, data):
    text = json.dumps(all_, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    head = struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(data)) + struct.pack("<I4s", len(text), b"JSON")
    return head + text + struct.pack("<I4s", len(data), b"BIN\0") + bytes(data)


def archive(folder, target):
    """Always the same bytes for the same files: its number stands in the list the game loads it from."""
    files = {p.relative_to(folder).as_posix(): p for p in folder.rglob("*") if p.is_file()} | WORDS
    with zipfile.ZipFile(target, "w") as out:
        for name in sorted(files):
            entry = zipfile.ZipInfo(name, (2026, 12, 29, 0, 0, 0))
            entry.compress_type, entry.create_system, entry.external_attr = zipfile.ZIP_DEFLATED, 3, 0o644 << 16
            out.writestr(entry, files[name].read_bytes(), compresslevel=9)


def missing(source):
    """What the programs here and in `art/folk` make and `source` has not got: nothing of ours is left out."""
    word = lambda node: node.value if isinstance(node, ast.Constant) and isinstance(node.value, str) else None
    wanted = set()
    for file in [*HOME.glob("*.py"), *(HOME.parent / "folk").glob("*.py")]:
        for node in ast.walk(ast.parse(file.read_text())):
            if isinstance(node, ast.Assign) and isinstance(node.value, ast.Dict):
                name, keys = getattr(node.targets[0], "id", ""), [word(key) for key in node.value.keys if key]
                if name == "HOUSES":
                    wanted |= {f"houses/{file.stem.split('_')[0]}-{key}.{end}" for key in keys for end in ("glb", "json")}
                elif name in PLACES:
                    wanted |= {f"{PLACES[name]}/{key}.glb" for key in keys}
            made = node.args if isinstance(node, ast.Call) and getattr(node.func, "id", "") in ("plant", "leafy") else \
                node.value.elts if isinstance(node, ast.Yield) and isinstance(node.value, ast.Tuple) else []
            if made and word(made[0]):
                wanted.add(f"things/{word(made[0])}.glb")
    assert len(wanted) > 150, "the programs are written differently now"
    return sorted(name for name in wanted if not (source / name).is_file())


LESS = {"things": small, "wares": small, "beasts": painted, "machines": painted, "houses": small}


def one(job):
    folder, path, target = job
    if folder == "ground":
        picture = webp(Image.open(path), RELIEF if ".bumps" in path.name else QUALITY)
        (target / folder / path.with_suffix(".webp").name).write_bytes(picture)
        return
    (target / folder / path.name).write_bytes(LESS[folder](path.read_bytes()))
    if folder == "houses":
        told = json.loads(path.with_suffix(".json").read_text())
        (target / folder / path.with_suffix(".json").name).write_text(json.dumps(told, separators=(",", ":")) + "\n")


def main():
    source, target = map(Path, sys.argv[1:])
    # (nothing of what we made may be left out)
    if lacks := missing(source):
        sys.exit("not made yet: " + ", ".join(lacks))
    for folder in ("things", "wares", "beasts", "machines", "houses", "ground"):
        (target / folder).mkdir(parents=True, exist_ok=True)
    jobs = [(folder, path, target) for folder in LESS for path in sorted((source / folder).glob("*.glb"))]
    jobs += [("ground", path, target) for path in sorted((source / "ground").glob("*.png"))]
    with Pool(min(os.cpu_count() or 1, 6)) as pool:
        pool.map(one, jobs, chunksize=1)
    archive(target, target.with_name(target.name + ".zip"))


if __name__ == "__main__":
    main()
