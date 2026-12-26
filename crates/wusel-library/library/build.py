#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Builds the list of community maps: index.json.gz and sketches.json.gz.

    python3 -I library/build.py --tool <library-tool> --work <folder> --out <folder>

Only the standard library is used. The tool is the example program of the crate
wusel-library; it reads the maps with the readers of the game.

One importer per source (IMPORTERS). GitHub is asked for one shallow clone per
source and run, without the files; then only maps nobody has read yet are
fetched, all at once. What was read is remembered in facts.json.gz, by the
number git gives a file, so the next run fetches only what is new.

Kept by hand, and stronger than anything imported (see README.md):
    sources.toml      where maps come from, and what is allowed
    corrections.toml  titles, authors, notes for single maps
    entries.toml      packs and maps that no importer finds
    removed.toml      what authors or sites do not want here
Written by this program, and kept as well:
    ids.json          which id belongs to which file, for ever
    facts.json.gz     what the readers found
    official.txt      hashes of the maps that belong to the games

Everything loaded is a stranger's data: it is never run, never unpacked by
git, and written only under numbers as names into a folder of its own.
"""

import argparse
import gzip
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
import time
import tomllib
import unicodedata
from pathlib import Path
from urllib.parse import quote

HERE = Path(__file__).resolve().parent
FORMAT = 1
MAPS = (".map", ".edm", ".swd", ".wld", ".wmf")
MAX_MAP = 32 << 20
OFFICIAL_AUTHORS = re.compile(r"blue ?byte|ubi ?soft", re.I)
TO_DOWNLOAD = ("licence", "yes")
FOR_TESTS = "Local test build: holds addresses nobody has agreed to. Not for publishing."


def fail(text):
    sys.exit(f"build.py: {text}")


def log(text):
    """For whoever wants to know more: 2>file."""
    print(text, file=sys.stderr)


# ---- small helpers -------------------------------------------------------


def clean(value, most=120):
    """A line of a stranger's text."""
    text = unicodedata.normalize("NFC", str(value or ""))
    text = "".join(c if c.isprintable() else " " for c in text if unicodedata.category(c) != "Cf")
    return re.sub(r"\s+", " ", text).strip()[:most].strip()


def without_version(name):
    """A new version of a map is still the same map."""
    return re.sub(r"[-_ ](?:[vV]\d+(?:[-_.]\d+)*|\d+(?:[_.]\d+){2,})(?=$|[-_ ])", "", name) or name


def person(value):
    """An author's name; "" for nobody. An address for mail is nobody's business."""
    name = re.sub(r"(?<=\w)@[\w.]+", "", clean(value, 80))
    return "" if re.fullmatch(r"(?i)unknown|unbekannt|unnamed|no ?name|niemand|nobody|\W*", name) else name


SPECIAL = str.maketrans({"ß": "ss", "æ": "ae", "œ": "oe", "ø": "o", "ł": "l", "đ": "d"})


def slug(text, most=60):
    """A part of an id: a-z, 0-9, _ and single - between them."""
    text = unicodedata.normalize("NFKD", str(text).lower().translate(SPECIAL))
    text = "".join(c for c in text if not unicodedata.combining(c))
    text = re.sub(r"[^a-z0-9_]+", "-", text).strip("-")[:most].strip("-")
    if re.fullmatch(r"con|prn|aux|nul|(com|lpt)[0-9]", text):
        text += "_"
    return text or "map"


def plain_title(name, group=""):
    """A title from a file name: no underscores, no number of a collection."""
    rest = re.sub(r"^(?:SP-DV|COOP|MP|SP|RM|[A-Z]{1,3}\d{1,2}|(?:TM|WC)\d{4})-(?=.)", "", name)
    if re.fullmatch(r"(1v1-SD-|MAP)?\d+(-GROUP)?", rest):
        # only a number: the collection has to say what it is
        group = re.sub(r"\(.*|the settlers iv|with specator|map pack|maps", "", group, flags=re.I)
        rest = " ".join(w if w[:1].isdigit() else w.capitalize() for w in group.split()) + f" {rest}"
    rest = re.sub(r"[-_ ]([vV]?\d+(?:[_.]\d+)+)(?=$|_v\d)", lambda m: " " + m[1].replace("_", "."), rest)
    return clean(re.sub(r"[_\s]+|(?<=\w)-(?=\w)|^-+|-$", " ", rest)) or clean(name)


def iso_date(text):
    m = re.fullmatch(r"(\d{1,2})\.(\d{1,2})\.(\d{4})", str(text or "").strip())
    if not m:
        return None
    day, month, year = map(int, m.groups())
    try:
        date = time.strptime(f"{year}-{month:02}-{day:02}", "%Y-%m-%d")
    except ValueError:
        return None
    return time.strftime("%Y-%m-%d", date)


def read_toml(name):
    with open(HERE / name, "rb") as f:
        return tomllib.load(f)


def write(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    new = path.with_name(path.name + ".new")
    new.write_bytes(data)
    os.replace(new, path)


def packed(value):
    text = json.dumps(value, ensure_ascii=False, separators=(",", ":"), sort_keys=True)
    return gzip.compress(text.encode(), 9, mtime=0)


def unpacked(path):
    return json.loads(gzip.decompress(path.read_bytes())) if path.exists() else {}


# ---- git -----------------------------------------------------------------


class Repository:
    """A shallow clone without files; they are fetched by number, together."""

    def __init__(self, url, folder):
        self.url, self.folder = url, folder
        if not (folder / ".git").exists():
            folder.parent.mkdir(parents=True, exist_ok=True)
            self.run("clone", "-q", "--depth", "1", "--filter=blob:none", "--no-checkout", url, str(folder), cwd=None)
        self.commit = self.run("rev-parse", "HEAD").decode().strip()
        self.branch = self.run("symbolic-ref", "--short", "HEAD").decode().strip()
        self.files = {}
        for line in self.run("ls-tree", "-r", "-z", "HEAD").decode("utf-8", "surrogateescape").split("\0"):
            if line:
                about, path = line.split("\t", 1)
                mode, kind, number = about.split()
                # no links, no other repositories
                if kind == "blob" and mode in ("100644", "100755") and path.isprintable():
                    self.files[path] = number
        there = self.run("cat-file", "--batch-all-objects", "--batch-check=%(objectname) %(objecttype)")
        self.there = {l.split()[0] for l in there.decode().splitlines() if l.endswith(" blob")}

    def run(self, *args, cwd=True, input=None):
        command = ["git", "-c", "core.hooksPath=/dev/null", "-c", "gc.auto=0", "-c", "fetch.negotiationAlgorithm=noop"]
        if cwd:
            command += ["-C", str(self.folder)]
        env = dict(os.environ, GIT_TERMINAL_PROMPT="0", LC_ALL="C")
        done = subprocess.run([*command, *args], input=input, capture_output=True, env=env)
        if done.returncode:
            fail(f"git {args[0]} {self.url}: {done.stderr.decode(errors='replace').strip()}")
        return done.stdout

    def fetch(self, numbers):
        missing = sorted(set(numbers) - self.there)
        for i in range(0, len(missing), 1000):
            part = "".join(n + "\n" for n in missing[i : i + 1000]).encode()
            self.run("fetch", "-q", "origin", "--no-tags", "--no-write-fetch-head", "--recurse-submodules=no",
                     "--filter=blob:none", "--stdin", input=part)
        self.there.update(missing)

    def read(self, paths):
        """Contents by path."""
        self.fetch(self.files[p] for p in paths)
        out = {}
        for path in paths:
            out[path] = self.run("cat-file", "blob", self.files[path])
        return out

    def raw(self, path):
        name = self.url.removeprefix("https://github.com/")
        return f"https://raw.githubusercontent.com/{name}/{self.commit}/{quote(path)}"

    def page(self, path, kind="blob"):
        """For people: the file as it is now, or gone if its author took it away."""
        return f"{self.url}/{kind}/{self.branch}/{quote(path)}"


def together(numbers, repo):
    """Contents of many files with one program instead of one each."""
    repo.fetch(numbers)
    data = repo.run("cat-file", "--batch", input="".join(n + "\n" for n in numbers).encode())
    out, at = {}, 0
    for n in numbers:
        end = data.index(b"\n", at)
        size = int(data[at:end].split()[2])
        out[n] = data[end + 1 : end + 1 + size]
        at = end + 1 + size + 1
    return out


# ---- importers -----------------------------------------------------------
#
# Each returns a list of (path of the map, entry without facts, how early its
# map should be read). The path gives the id; an entry needs a title and a
# page.


def import_s25maps(repo, source):
    out = []
    for path in sorted(repo.files):
        if path.lower().endswith(MAPS):
            folder = path.split("/")[0].lower() if "/" in path else ""
            out.append((path, {"tags": ["sea"] if folder == "sea" else []}, 0))
    return out


S4_TAGS = [
    (r"random mirrored", "random"),
    (r"tournament|championship", "tournament"),
    (r"scripted", "scripted"),
    (r"remastered", "remake"),
    (r"cooperative|koop|co-op", "co-op"),
]


def import_su_s4(repo, source):
    index = "Maps/#Global.json"
    if index not in repo.files:
        fail("Settlers United has moved its list of maps")
    listed = json.loads(together([repo.files[index]], repo)[repo.files[index]].decode("utf-8-sig"))
    out, seen_in_group = [], {}
    for e in listed:
        path = "Maps/" + str(e.get("map"))
        if path not in repo.files:
            log(f"su-s4: no file for {clean(e.get('map'))}")
            continue
        group = clean(e.get("mapgroup"))
        by = re.search(r"\(by ([^)]+)\)", group)
        entry = {
            "title": {"und": plain_title(str(e.get("mapname")), group)},
            "collected_by": f"{clean(by[1])}, Settlers United" if by else "Settlers United",
            "players": int(e.get("maxPlayers") or 0),
            "width": int(e.get("mapSize") or 0),
            "height": int(e.get("mapSize") or 0),
            "single_player": e.get("mapfolder") == "Singleplayer",
            "tags": [tag for pattern, tag in S4_TAGS if re.search(pattern, group, re.I)],
            "sha256": str(e.get("map_sha256")).lower(),
        }
        # campaigns and small groups first, then from every large pack a few
        n = seen_in_group[group] = seen_in_group.get(group, 0) + 1
        small = not re.search(r"pack|random|tournament|championship|train", group, re.I)
        out.append((path, entry, n if small else 1000 + n))
    return out


def import_su_s3(repo, source):
    metas = {p: n for p, n in repo.files.items() if re.fullmatch(r"[^/]+/meta\.json", p)}
    contents = together(sorted(metas.values()), repo)
    out = []
    for number, (path, blob) in enumerate(sorted(metas.items())):
        folder = path.split("/")[0]
        maps = [p for p in repo.files if p.startswith(folder + "/") and p.lower().endswith(".map")]
        if len(maps) != 1:
            log(f"su-s3: {clean(folder)}: {len(maps)} maps")
            continue
        meta = json.loads(contents[blob].decode("utf-8-sig"))
        size = int(meta.get("mapSize") or 0)
        author = clean(meta.get("author"))
        # what the collection says when it does not know
        date = iso_date(meta.get("created_at"))
        entry = {
            "title": {"und": plain_title(folder)},
            "authors": [a for a in map(person, author.split("|")) if a],
            "authors_from": "source",
            "collected_by": "Settlers United",
            "players": int(meta.get("maxPlayers") or 0),
            "width": size,
            "height": size,
            "date": None if date == "2000-06-01" else date,
        }
        out.append((maps[0], entry, number % 5))
    return out


ADDON_LINE = re.compile(r'^(\w+)=_?"?(.*?)"?\s*$', re.M)


def import_wl_addons(repo, source):
    abouts = {p: n for p, n in repo.files.items() if re.fullmatch(r"addons/[^/]+\.wad/addon", p)}
    contents = together(sorted(abouts.values()), repo)
    ids = {p.split("/")[1]: slug(p.split("/")[1].removesuffix(".wad")) for p in abouts}
    out = []
    for path, blob in sorted(abouts.items()):
        name = path.split("/")[1]
        about = dict(ADDON_LINE.findall(contents[blob].decode("utf-8", "replace")))
        needs = [f"wl/addons/{ids[n]}" for n in about.get("requires", "").split(",") if n in ids]
        entry = {
            "kind": "add-on",
            "title": {"und": clean(about.get("name") or name.removesuffix(".wad")).replace("_", " ")},
            "authors": [a for a in map(person, re.split(r"[,&]", about.get("author", ""))) if a.strip("_")],
            "authors_from": "file",
            "version": clean(about.get("version"), 20) or "1",
            "needs": ["wl:data", *needs],
            "tags": [slug(about.get("category", ""))],
            "page": repo.page(f"addons/{name}", "tree"),
            "files": sorted(p for p in repo.files if p.startswith(f"addons/{name}/")),
        }
        # Of those with maps only the maps are loaded, which are in a folder of
        # the add-on or, in older ones, beside its description. (Some have them as open
        # folders, which nobody could load as one file, and some need another
        # add-on, which the game cannot use yet.)
        maps = [p for p in entry["files"] if re.fullmatch(rf"addons/{re.escape(name)}/([A-Za-z0-9_-]+/)?[A-Za-z0-9_-][A-Za-z0-9._-]*\.wmf", p)]
        if entry["tags"] == ["maps"] and maps and not needs:
            entry |= {"kind": "map", "files": maps}
        out.append((f"addons/{name}", entry, 0))
    return out


IMPORTERS = {
    "s25maps": import_s25maps,
    "su-s4": import_su_s4,
    "su-s3": import_su_s3,
    "wl-addons": import_wl_addons,
}


# ---- facts ---------------------------------------------------------------


def run_tool(tool, folder, names):
    """One line of JSON for each file."""
    lines = "".join(f"{folder / n}\n" for n in names).encode()
    done = subprocess.run([str(tool), "facts"], input=lines, capture_output=True, cwd=folder)
    if done.returncode:
        fail(f"{tool}: {done.stderr.decode(errors='replace').strip()}")
    return [json.loads(l) for l in done.stdout.splitlines()]


def read_maps(tool, repo, wanted, facts, work):
    """Fetches maps and lets the game's readers look at them, a few at a time."""
    for i in range(0, len(wanted), 100):
        part = wanted[i : i + 100]
        contents = together([repo.files[p] for p in part], repo)
        with tempfile.TemporaryDirectory(dir=work) as folder:
            folder, names = Path(folder), []
            for n, path in enumerate(part):
                data = contents[repo.files[path]]
                if len(data) > MAX_MAP:
                    facts[repo.files[path]] = {"error": "too large", "bytes": len(data)}
                    continue
                name = f"{n:04}{Path(path).suffix.lower()}"
                (folder / name).write_bytes(data)
                names.append((name, path, len(data)))
            found = run_tool(tool, folder, [n[0] for n in names])
        for (_, path, size), about in zip(names, found, strict=True):
            facts[repo.files[path]] = about | {"bytes": size}


def make_official(tool, folders):
    """Hashes of the maps that came with the games: the file, and its land."""
    lines = set()
    for folder in folders:
        paths = sorted(p for p in Path(folder).rglob("*") if p.suffix.lower() in MAPS and p.is_file())
        # these hold maps by players, some put there by the publisher
        by_players = lambda p: {"user", "worlds", "plugins"} & {x.lower() for x in p.relative_to(folder).parts}
        paths = [str(p.resolve()) for p in paths if not by_players(p)]
        for path, about in zip(paths, run_tool(tool, Path(folder), paths), strict=True):
            lines.add(f"file {about['sha256']}")
            if "land" in about:
                f = about["facts"]
                lines.add(f"land {about['land']}")
                lines |= {names_line(t, f["width"], f["height"]) for t in (f.get("title"), Path(path).stem) if t}
    text = "# Hashes of the maps that belong to the games. They never go on the list.\n"
    write(HERE / "official.txt", (text + "\n".join(sorted(lines)) + "\n").encode())
    print(f"official.txt: {len(lines)} hashes")


def names_line(title, width, height):
    """A changed copy of an official map often keeps its name and size."""
    # collections add for how many players it is: "Issos Brawl 4er"
    name = re.sub(r"[\W_]+|(?<![^\W_])\d+er(?![^\W_])", "", title.lower())
    return f"name {hashlib.sha256(f'{name} {width} {height}'.encode()).hexdigest()}"


def official():
    path = HERE / "official.txt"
    lines = path.read_text().split("\n") if path.exists() else []
    return {l for l in lines if l and not l.startswith("#")}


# ---- entries -------------------------------------------------------------


class Ids:
    """Which id a file has. An id is given once and never again."""

    def __init__(self):
        path = HERE / "ids.json"
        self.known = json.loads(path.read_text()) if path.exists() else {}
        self.taken = {v[0] for files in self.known.values() for v in files.values()}

    def of(self, source, start, path, blob, files):
        known = self.known.setdefault(source, {})
        if path not in known:
            parts = Path(path)
            stem = parts.stem if parts.suffix.lower() in (*MAPS, ".wad") else parts.name
            name = without_version(stem)
            # the same file under a new name keeps its id, and so does a new version
            gone = [p for p in known if p not in files]
            old = next((p for p in gone if blob and known[p][1] == blob), None)
            old = old or next((p for p in gone if without_version(Path(p).stem) == name != stem), None)
            if old:
                known[path] = [known.pop(old)[0], blob]
            else:
                n, id = 1, f"{start}/{slug(name)}"
                while id in self.taken:
                    n += 1
                    id = f"{start}/{slug(name)}-{n}"
                self.taken.add(id)
                known[path] = [id, blob]
        known[path][1] = blob
        return known[path][0]

    def save(self):
        write(HERE / "ids.json", (json.dumps(self.known, ensure_ascii=False, indent=1, sort_keys=True) + "\n").encode())


def merge_facts(entry, about):
    f = about.get("facts", {})
    for key in ("width", "height", "players"):
        entry[key] = f.get(key) or entry.get(key)
    for key in ("land", "single_player", "coop", "scripted"):
        entry[key] = f.get(key) or entry.get(key)
    if f.get("needs"):
        entry["needs"] = sorted({*entry.get("needs", []), f["needs"]})
    title = clean(f.get("title"))
    # what an editor writes when its user wrote nothing
    title = "" if re.fullmatch(r"(?i)ohne namen|no name|unnamed|untitled|\W*", title) else title
    if not entry.get("title"):
        entry["title"] = {"und": title} if title else None
    author = person(f.get("author"))
    if author and not entry.get("authors"):
        entry["authors"], entry["authors_from"] = [author], "file"
    if entry.get("scripted") and "scripted" not in entry.setdefault("tags", []):
        entry["tags"].append("scripted")


def import_source(name, source, args, ids, facts, numbers):
    repo = Repository(source["git"], args.work / name)
    found = IMPORTERS[name](repo, source)
    numbers["in the source"] = len(found)
    maps = [f for f in found if f[1].get("kind") != "add-on" and not f[1].get("files")]
    unread = [f for f in maps if repo.files[f[0]] not in facts and not by_the_publisher(f[1])]
    unread.sort(key=lambda f: f[2])
    unread = unread[: args.maps] if args.maps is not None else unread
    read_maps(args.tool, repo, [f[0] for f in unread], facts, args.work)
    downloads = args.for_tests or source["permission"] in TO_DOWNLOAD and source.get("downloads", True)
    if downloads:
        measure_addons(args.tool, repo, found, facts, args)

    entries = []
    for path, entry, _ in found:
        entry = {"kind": "map", "game": source["game"], "source": name, "page": repo.page(path)} | entry
        entry["licence"], entry["permission"] = source["licence"], source["permission"]
        if not downloads and entry["permission"] in TO_DOWNLOAD:
            # the licence would allow it, but a question is open
            entry["permission"] = "open"
        blob, sha256, files = repo.files.get(path, ""), entry.pop("sha256", None), entry.pop("files", None)
        if files:
            sizes = entry.pop("sizes", None)
            if downloads and sizes:
                entry["get"] = {"url": repo.raw(f"{path}/"), "files": sizes}
            if len(files) == 1 and (about := facts.get(repo.files[files[0]], {})) and "error" not in about:
                merge_facts(entry, about)
                entry["sketch"], entry["preview"] = about["sketch"], {"from": "sketch"}
        else:
            about = facts.get(blob, {})
            if about.get("error"):
                numbers["not readable"] = numbers.get("not readable", 0) + 1
                log(f"{name}: {clean(path)}: {about['error']}")
                continue
            if about and sha256 and about["sha256"] != sha256:
                log(f"{name}: {clean(path)} is not the file its own list means")
            merge_facts(entry, about)
            entry["title"] = entry.get("title") or {"und": plain_title(Path(path).stem)}
            entry["sha256"], entry["land_number"] = about.get("sha256") or sha256, about.get("land")
            if about:
                if args.for_tests or source["permission"] in TO_DOWNLOAD:
                    # no pictures of other people's maps without a permission
                    entry["sketch"] = about["sketch"]
                    entry["preview"] = {"from": "sketch"}
            if about and downloads:
                entry["get"] = {"url": repo.raw(path), "pack": "none", "bytes": about["bytes"], "sha256": about["sha256"]}
        entry["id"] = ids.of(name, f"{source['game']}/{source['id']}", path, blob, repo.files)
        entries.append(entry)
    return entries


def measure_addons(tool, repo, found, facts, args):
    """Sizes and hashes of the maps in add-ons; for tests also of a few others."""
    maps = [(path, e) for path, e, _ in found if e.get("files") and e["kind"] == "map"]
    unread = [p for _, e in maps for p in e["files"] if repo.files[p] not in facts]
    read_maps(tool, repo, unread, facts, args.work)
    few = [(path, e) for path, e, _ in found if e.get("files") and e["kind"] == "add-on" and len(e["files"]) < 30]
    few = few[: args.addons] if args.for_tests else []
    contents = together(sorted({repo.files[p] for _, e in few for p in e["files"]}), repo) if few else {}
    for path, e in maps + few:
        about = [facts.get(repo.files[p], {}) for p in e["files"]] if e["kind"] == "map" else [
            {"bytes": len(d), "sha256": hashlib.sha256(d).hexdigest()} for d in (contents[repo.files[p]] for p in e["files"])]
        good = [n for n, a in enumerate(about) if "error" not in a and "sha256" in a]
        if len(good) < len(about) and e["kind"] == "map":
            # (a template that nobody can play, for example; the others are fine)
            for n in set(range(len(about))) - set(good):
                log(f"{e['files'][n]}: left out, cannot be read: {about[n].get('error', 'no facts')}")
            e["files"], about = [e["files"][n] for n in good], [about[n] for n in good]
        if not good or len(about) != len(e["files"]):
            continue
        e["sizes"] = [{"name": p.removeprefix(f"{path}/"), "bytes": a["bytes"], "sha256": a["sha256"]} for p, a in zip(e["files"], about)]


def by_the_publisher(entry):
    return any(OFFICIAL_AUTHORS.search(a) for a in entry.get("authors", []))


def refuse_official(entries, numbers):
    known = official()
    if not known:
        fail("official.txt is empty: --official <folders of the installed games> first")
    out = []
    for e in entries:
        same = {f"file {e.get('sha256')}", f"land {e.get('land_number')}"}
        same |= {names_line(t, e.get("width"), e.get("height")) for t in (*e["title"].values(), Path(e["page"]).stem)}
        if same & known or by_the_publisher(e):
            numbers["official"] = numbers.get("official", 0) + 1
            log(f"official: {e['page']}")
        else:
            out.append(e)
    return out


def join_doubles(entries, counts):
    """The same file twice is one entry that names both places."""
    first, out = {}, []
    # the one that knows more about its author wins
    for e in sorted(entries, key=lambda e: (not e.get("authors"), not e.get("get"))):
        other = first.setdefault(e["sha256"], e) if e.get("sha256") else e
        if other is e:
            continue
        counts[e["source"]]["double"] = counts[e["source"]].get("double", 0) + 1
        other.setdefault("also_at", []).append({"source": e["source"], "page": e["page"]})
        other.setdefault("same_as", []).append(e["id"])
        e["double"] = True
    out = [e for e in entries if not e.pop("double", False)]
    return out


def correct(entries):
    """What people wrote by hand is stronger than everything else."""
    removed = read_toml("removed.toml")
    ids, hashes = set(removed.get("ids", [])), set(removed.get("hashes", []))
    corrections = read_toml("corrections.toml")
    hidden = set(corrections.pop("hidden", []))
    # who made a campaign made its maps
    campaign_of = {m["map"]: e for e in entries for m in e.get("missions", []) if "map" in m}
    out = []
    for e in entries:
        if e["id"] in ids or e.get("sha256") in hashes:
            continue
        hand = corrections.pop(e["id"], {})
        if "tags" in hand:
            hand["tags"] = sorted({*e.get("tags", []), *hand["tags"]})
        if "authors" in hand:
            hand.setdefault("authors_from", "hand")
        campaign = campaign_of.get(e["id"])
        if campaign:
            e.setdefault("tags", []).append("campaign")
            if not e.get("authors"):
                e["authors"], e["authors_from"] = campaign["authors"], campaign["authors_from"]
        if e["id"] in hidden:
            e["hide"] = True
        e.update(hand)
        if e["permission"] not in TO_DOWNLOAD and "permission" in hand:
            e.pop("get", None)
        out.append(e)
    for id in corrections:
        log(f"corrections.toml: nobody has the id {id}")
    return out


def finish(e):
    """Only what the game reads, without empty fields."""
    if e.get("sha256") and not e.get("get"):
        e["known"] = sorted({e["sha256"], *e.get("known", [])})
    if not e.get("authors"):
        e["authors_from"] = "unknown"
    for key in ("sha256", "land_number", "sketch"):
        e.pop(key, None)
    return {k: v for k, v in e.items() if v not in (None, "", [], {}, 0, False)}


def check(index):
    """What must never be published; the crate has the same test in Rust."""
    wrong, ids = [], set()
    known = official()
    tests = "not_for_publishing" in index
    for e in index["entries"]:
        id = e.get("id", "?")
        say = lambda text: wrong.append(f"{id}: {text}")
        title = next(iter(e.get("title", {}).values()), "")
        if id in ids or not re.fullmatch(r"(s[1-4]|wl)/[a-z0-9_-]+/[a-z0-9_-]+", id) or id.split("/")[0] != e.get("game"):
            say("bad id, or twice")
        ids.add(id)
        if not e.get("title") or not re.match(r"https?://[^\s\"'<>\\`@]+$", e.get("page", "")):
            say("no title or no page")
        if not e.get("authors") and e.get("authors_from") != "unknown":
            say("no word about the author")
        if e.get("source") not in index["sources"] or not e.get("licence"):
            say("no source or no word about the licence")
        if by_the_publisher(e):
            say("an official map")
        if e["kind"] == "map" and names_line(title, e.get("width"), e.get("height")) in known:
            say("the name and size of an official map")
        if any(f"file {h}" in known for h in [*e.get("known", []), e.get("get", {}).get("sha256")]):
            say("an official map")
        if "get" in e and e.get("permission") not in TO_DOWNLOAD and not tests:
            say("an address without a permission")
    for e in index["entries"]:
        for m in e.get("missions", []):
            if "map" in m and m["map"] not in ids:
                wrong.append(f"{e['id']}: its map {m['map']} is not on the list")
    return wrong


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--tool", type=Path, help="the program library-tool")
    p.add_argument("--work", type=Path, help="folder for clones; what is there is used again, delete it for the newest state")
    p.add_argument("--out", type=Path, help="folder for the finished files; nothing is written without it")
    p.add_argument("--sources", help="which importers run (default: those whose maps may be loaded, with --for-tests all)")
    p.add_argument("--maps", type=int, help="read at most so many new maps per source (default: all)")
    p.add_argument("--addons", type=int, default=10, help="with --for-tests: so many add-ons get addresses")
    p.add_argument("--serial", type=int, default=int(time.strftime("%Y%m%d%H%M", time.gmtime())))
    p.add_argument("--for-tests", action="store_true", help="addresses for everything, into a file nobody may publish")
    p.add_argument("--official", nargs="+", metavar="FOLDER", help="only make official.txt from installed games")
    p.add_argument("--check", type=Path, metavar="FILE", help="only check a finished index.json.gz")
    args = p.parse_args()

    if args.check:
        index = unpacked(args.check)
        wrong = check(index)
        print("\n".join(wrong) or f"{len(index['entries'])} entries, all good")
        sys.exit(bool(wrong))
    if not args.tool:
        fail("--tool is needed")
    args.tool = args.tool.resolve()
    if args.official:
        return make_official(args.tool, args.official)
    if not args.work:
        fail("--work is needed")
    args.work = args.work.resolve()
    args.work.mkdir(parents=True, exist_ok=True)

    sources = read_toml("sources.toml")
    ids, facts = Ids(), unpacked(HERE / "facts.json.gz")
    entries, counts = [], {}
    allowed = [n for n in IMPORTERS if args.for_tests or sources[n]["permission"] in TO_DOWNLOAD]
    for name in allowed if args.sources is None else filter(None, args.sources.split(",")):
        counts[name] = numbers = {}
        entries += refuse_official(import_source(name, sources[name], args, ids, facts, numbers), numbers)
    entries = join_doubles(entries, counts)
    # only maps that still exist are remembered
    write(HERE / "facts.json.gz", packed(facts))

    for e in read_toml("entries.toml").get("entry", []):
        source = sources[e["source"]]
        e = {"kind": "map", "licence": source["licence"], "permission": source["permission"]} | e
        if e["permission"] not in TO_DOWNLOAD and not args.for_tests:
            e.pop("get", None)
        entries.append(e)
        counts.setdefault(e["source"], {}).setdefault("by hand", 0)
        counts[e["source"]]["by hand"] += 1
    entries = correct(entries)
    # What can only be found on its page stands in known-sources.toml.
    entries = [e for e in entries if args.for_tests or "get" in e]
    sketches = {e["id"]: e["sketch"] for e in entries if e.get("sketch")}
    entries = sorted(map(finish, entries), key=lambda e: e["id"])
    sketch_file = packed({"format": FORMAT, "sketches": sketches})
    public = ("name", "page", "hosts", "permission", "licence")
    index = {
        "format": FORMAT,
        "serial": args.serial,
        "built": time.strftime("%Y-%m-%d", time.gmtime()),
        "sources": {n: {k: s[k] for k in public if k in s} for n, s in sources.items()
                    if any(e["source"] == n for e in entries)},
        "entries": entries,
        "sketches": {"bytes": len(sketch_file), "sha256": hashlib.sha256(sketch_file).hexdigest()},
    }
    if args.for_tests:
        index["not_for_publishing"] = FOR_TESTS
    for e in entries:
        n = counts[e["source"]]
        for key, there in (("on the list", True), ("with an address", "get" in e), ("page only", "get" not in e),
                           ("author known", "authors" in e), ("with a sketch", e["id"] in sketches)):
            n[key] = n.get(key, 0) + there
    for name, n in counts.items():
        print(f"{name:16} " + ", ".join(f"{k} {v}" for k, v in n.items() if v))
    wrong = check(index)
    if wrong:
        fail("nothing written:\n" + "\n".join(wrong[:50]))
    data = packed(index)
    print(f"{len(entries)} entries, {len(data)} bytes; {len(sketches)} sketches, {len(sketch_file)} bytes")
    if args.out:
        name = "index-not-for-publishing.json.gz" if args.for_tests else "index.json.gz"
        sketch_name = "sketches-not-for-publishing.json.gz" if args.for_tests else "sketches.json.gz"
        write(args.out / sketch_name, sketch_file)
        write(args.out / name, data)
        ids.save()


if __name__ == "__main__":
    main()
