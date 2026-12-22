#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""python3 -I library/test_build.py: the rules of the builder, without any network."""

import importlib.util
import tempfile
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("build", Path(__file__).resolve().parent / "build.py")
build = importlib.util.module_from_spec(spec)
spec.loader.exec_module(build)


class Names(unittest.TestCase):
    def test_titles(self):
        for name, group, title in [
            ("B02-Two_Isles-2er", "", "Two Isles 2er"),
            ("C01-Waves_1_8_2", "", "Waves 1.8.2"),
            ("SP-DV-Mirror03-V1.5.1", "", "Mirror03 V1.5.1"),
            ("TM2020-91", "THE SETTLERS IV TOURNAMENT 2020 MAPS", "Tournament 2020 91"),
            ("RG8-021", "RANDOM MIRRORED MAPS 8er (by X)", "Random Mirrored 8er 021"),
        ]:
            self.assertEqual(build.plain_title(name, group), title)

    def test_slugs_are_safe(self):
        for text, slug in [("Große Karte!", "grosse-karte"), ("../..", "map"), ("CON", "con_"), ("ä" * 100, "a" * 60), ("", "map")]:
            self.assertEqual(build.slug(text), slug)

    def test_people(self):
        self.assertEqual(build.person(" Anna\u202e \n"), "Anna")
        self.assertEqual(build.person("anna12@example.org"), "anna12")
        for nobody in ("Unknown", "Niemand", "???", None, ""):
            self.assertEqual(build.person(nobody), "")

    def test_dates(self):
        self.assertEqual(build.iso_date("03.05.2021"), "2021-05-03")
        for bad in ("31.02.2021", "yesterday", None, "2021"):
            self.assertIsNone(build.iso_date(bad))


class Lists(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.here, build.HERE = build.HERE, Path(self.folder.name)
        self.addCleanup(setattr, build, "HERE", self.here)
        build.log = lambda text: None
        lines = ["file " + "a" * 64, "land " + "b" * 64, build.names_line("Big Lake", 256, 256)]
        (build.HERE / "official.txt").write_text("# hashes\n" + "\n".join(lines) + "\n")
        for name in ("removed.toml", "corrections.toml"):
            (build.HERE / name).write_text("")

    def entry(self, **more):
        base = {"id": "s4/x/a", "game": "s4", "kind": "map", "title": {"und": "A"}, "page": "https://example.org/a.map",
                "source": "x", "licence": "GPL-3.0", "permission": "licence", "authors": ["B"], "width": 64, "height": 64}
        return base | more

    def test_ids_stay(self):
        ids = build.Ids()
        self.assertEqual(ids.of("x", "s4/x", "m/Lake_v1.map", "1", {"m/Lake_v1.map"}), "s4/x/lake")
        self.assertEqual(ids.of("x", "s4/x", "n/Lake.map", "2", {"m/Lake_v1.map", "n/Lake.map"}), "s4/x/lake-2")
        ids.save()
        ids = build.Ids()
        # a new version, the same file elsewhere, changed under its old name
        self.assertEqual(ids.of("x", "s4/x", "m/Lake_v2.map", "3", {"m/Lake_v2.map", "n/Lake.map"}), "s4/x/lake")
        self.assertEqual(ids.of("x", "s4/x", "o/Sea.map", "2", {"m/Lake_v2.map", "o/Sea.map"}), "s4/x/lake-2")
        self.assertEqual(ids.of("x", "s4/x", "o/Sea.map", "9", {"o/Sea.map"}), "s4/x/lake-2")
        # another one never gets the id of a map that is gone
        self.assertEqual(ids.of("x", "s4/x", "p/Lake.map", "7", {"p/Lake.map", "m/Lake_v2.map", "o/Sea.map"}), "s4/x/lake-3")

    def test_official_maps(self):
        official = [
            {"sha256": "a" * 64}, {"land_number": "b" * 64}, {"authors": ["Blue Byte"]}, {"authors": ["(c) UBISOFT 2001"]},
            {"title": {"und": "BIG_lake 4er"}, "width": 256, "height": 256},
        ]
        numbers = {}
        self.assertEqual(build.refuse_official([self.entry(**o) for o in official], numbers), [])
        self.assertEqual(numbers["official"], 5)
        others = [self.entry(), self.entry(title={"und": "Big Lake"}, width=128, height=128)]
        self.assertEqual(len(build.refuse_official(others, {})), 2)

    def test_what_is_refused(self):
        index = lambda *entries, **more: {"sources": {"x": {}}, "entries": list(entries), **more}
        self.assertEqual(build.check(index(self.entry())), [])
        for bad in [{"id": "s3/x/a"}, {"id": "a"}, {"title": {}}, {"page": "ftp://a"}, {"authors": []}, {"licence": ""}, {"source": "y"},
                    {"permission": "open", "get": {"sha256": "c" * 64}}, {"known": ["a" * 64]}, {"missions": [{"map": "s4/x/none"}]}]:
            self.assertTrue(build.check(index(self.entry(**bad))), bad)
        self.assertTrue(build.check(index(self.entry(), self.entry())), "twice")
        test = self.entry(permission="open", get={"sha256": "c" * 64})
        self.assertEqual(build.check(index(test, not_for_publishing="x")), [])

    def test_by_hand_wins(self):
        (build.HERE / "removed.toml").write_text('ids = ["s4/x/gone"]\nhashes = ["' + "d" * 64 + '"]')
        (build.HERE / "corrections.toml").write_text(
            'hidden = ["s4/x/b"]\n["s4/x/a"]\nauthors = ["C"]\ntags = ["new"]\npermission = "no"\n')
        entries = [self.entry(tags=["old"], get={}), self.entry(id="s4/x/gone"), self.entry(id="s4/x/b"),
                   self.entry(id="s4/x/c", sha256="d" * 64)]
        a, b = build.correct(entries)
        self.assertEqual((a["authors"], a["tags"], "get" in a, a["authors_from"]), (["C"], ["new", "old"], False, "hand"))
        self.assertTrue(b["hide"])

    def test_doubles(self):
        one, two = self.entry(sha256="e" * 64, authors=[]), self.entry(id="s4/x/b", sha256="e" * 64, page="https://example.org/b")
        (only,) = build.join_doubles([one, two], {"x": {}})
        self.assertEqual((only["id"], only["same_as"], only["also_at"][0]["page"]), ("s4/x/b", ["s4/x/a"], "https://example.org/a.map"))


if __name__ == "__main__":
    unittest.main()
