# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The wares of Widelands that The Settlers II does not have, in the manner of the latter.

    python3 wares2.py OUT [NAME...]

A sheet has three pictures, each in a cell of 24 x 24: for windows (with a black line around it), as it lies at a flag, and in the
basket of a pack animal, where only its upper part is seen. The first two have their point in the middle (12, 12), the last one at
the middle of its foot (12, 16)."""
import math
import os
import sys
import numpy as np
from PIL import Image
from solids import R, SIZE, Thing, arc, ball, bow, box, paint, plate, rimmed, ring, rod, turned

STEEL, IRON, WOOD, BARK = R["steel"], R["steel"][:6], R["tan"], R["bark"]
OAK = [(55, 7, 0), (91, 47, 19), (115, 71, 35), (147, 87, 31), (171, 119, 47), (183, 139, 55)]
BRONZE = [(91, 47, 19), (111, 47, 31), (147, 87, 31), (159, 103, 39), (195, 159, 67), (231, 195, 159)]
GOLD = [(123, 59, 19), (147, 87, 31), (183, 139, 55), (207, 175, 75), (231, 215, 99), (255, 255, 127)]
DARKWOOD = [(55, 7, 0), (87, 51, 39), (111, 47, 31), (135, 71, 51), (159, 99, 71)]
PALEWOOD = [(135, 103, 79), (163, 131, 103), (191, 163, 115), (219, 199, 151), (239, 223, 187), (255, 243, 211)]
STONE, WHITE, RED, LEAF, STRAW, CLAY = R["plaster"], R["linen"], R["red"], R["leaf"], R["straw"], R["copper"]
SCARLET = [(91, 15, 7), (147, 27, 27), (195, 35, 35), (223, 99, 99)]
PURPLE = [(51, 51, 59), (71, 75, 83), (95, 67, 119), (123, 91, 155), (155, 119, 191)]
BLUE, NIGHT = R["water"][:6], [(0, 0, 0), (35, 39, 35), (51, 51, 59), (63, 63, 71), (79, 79, 79), (107, 111, 107)]
ROOT = [(35, 39, 35), (55, 39, 11), (83, 55, 39), (103, 71, 55), (127, 91, 71), (159, 123, 99)]
FUR = [(55, 7, 0), (91, 47, 19), (115, 71, 35), (139, 99, 55), (167, 131, 83), (191, 163, 115)]
WATER = R["water"][2:]
MARBLE = [(95, 99, 111), (135, 139, 147), (171, 179, 187), (199, 207, 215), (223, 235, 239), (255, 255, 255)]
WARES = {}


def ware(**look):
    def keep(make):
        def build():
            t = Thing(**look)
            make(t)
            return t
        WARES[make.__name__] = build
        return make
    return keep


def rough(size, much, seed=0):
    """Uneven, lighter and darker."""
    def look(p):
        q = np.floor(p / size + 50 + seed).astype(np.int64)
        h = (q[..., 0] * 73856093 ^ q[..., 1] * 19349663 ^ q[..., 2] * 83492791 ^ seed * 7919) & 0xffff
        return ((h * 40503 >> 7 & 255) / 255 - .5) * 2 * much
    return look


stripes = lambda axis, wide, much, at=0.0: lambda p: np.where(np.floor(p[..., axis] / wide + 50 + at) % 2 > 0, much, -much)
weave = lambda wide, much: lambda p: np.where((np.floor(p[..., 0] / wide + 50) + np.floor(p[..., 2] / wide + 50)) % 2 > 0, much, -much)


def shaft(t, low=-13, high=13, r=1.0, ramp=OAK):
    t.add(rod((0, 0, low), (0, 0, high), r), ramp, .05)


# ---- tools and weapons on a shaft
TILT = dict(turn=42, down=0, flag=.68, load=.4)


def blade(t, side, z, neck, reach, edge, ramp, thick=1.2, light=.08, hook=0.0):
    """The blade of an axe at one side of the shaft; `hook`: how far its lower corner hangs down."""
    p = [(0, z + neck), (reach * .55, z + neck * 1.05), (reach, z + edge), (reach + 1.4, z + edge * .45), (reach + 1.7, z - hook * .3), (reach + 1.3, z - edge * .5 - hook * .6),
         (reach * .9, z - edge - hook), (reach * .55, z - neck * 1.1), (0, z - neck)]
    t.add(plate([(side * x, y) for x, y in p], thick, 2.4), ramp, light, shine=.35)


@ware(**TILT)
def ax(t):
    shaft(t, -13, 9), blade(t, 1, 5, 1.8, 5, 3.6, STEEL), t.add(box((-.8, 0, 5), (1.8, 1.4, 1.7)), STEEL)


@ware(**TILT)
def ax_sharp(t):
    shaft(t, -13, 10), blade(t, 1, 5, 1.6, 7, 5.4, STEEL, light=.16), t.add(plate([(0, 7), (-4.4, 5), (0, 3.4)], 1.2), STEEL, .1)


@ware(**TILT)
def ax_broad(t):
    shaft(t, -13, 10), blade(t, 1, 5.4, 2, 6.6, 3.6, STEEL, hook=5.4)


@ware(**TILT)
def ax_bronze(t):
    shaft(t, -13, 10), blade(t, 1, 5, 2, 6.4, 5, BRONZE, light=.1), t.add(box((-.8, 0, 5), (1.8, 1.5, 1.9)), BRONZE)


@ware(**TILT)
def ax_battle(t):
    shaft(t, -13, 11, 1.1, DARKWOOD), blade(t, 1, 5, 2, 5.4, 5.4, STEEL), blade(t, -1, 5, 2, 5.4, 5.4, STEEL)


@ware(**TILT)
def ax_warriors(t):
    shaft(t, -13, 9, 1.1, DARKWOOD), blade(t, 1, 5, 2.2, 6.4, 6.6, STEEL, light=.14), blade(t, -1, 5, 2.2, 6.4, 6.6, STEEL, light=.14)
    t.add(rod((0, 0, 9), (0, 0, 14), 1.4, .2), GOLD, .1), t.add(ball((0, 1, 5), 1.9), GOLD, .1)
    for z in (-3, -6, -9):
        t.add(ring((0, 0, z), 1.1, .7, 2), SCARLET, .1)


def tip(t, z, high, wide, ramp, light=.1, thick=1.1):
    t.add(plate([(0, z + high), (wide, z + high * .32), (wide * .3, z), (-wide * .3, z), (-wide, z + high * .32)], thick, 1.6), ramp, light, shine=.3)


@ware(**TILT)
def spear_wooden(t):
    shaft(t, -14, 9, 1.1, PALEWOOD), t.add(rod((0, 0, 8), (0, 0, 14.6), 1.2, .1), WHITE, .1)


@ware(**TILT)
def spear_hardened(t):
    shaft(t, -14, 7, 1.2, DARKWOOD), t.add(rod((0, 0, 4), (0, 0, 14.6), 1.6, .2), NIGHT, .02)
    for z in (0, 2, 4):
        t.add(ring((0, 0, z), 1.2, .8, 2), SCARLET, .15)


@ware(**TILT)
def spear_stone_tipped(t):
    shaft(t, -14, 7, 1.0, WOOD), tip(t, 5, 9.6, 3.8, STONE[1:], .12, 1.6)
    for z in (4.6, 6.2):
        t.add(ring((0, 0, z), 1.0, .7, 2), PALEWOOD, .1)


@ware(**TILT)
def spear(t):
    shaft(t, -14, 7), tip(t, 6.4, 7.6, 2.2, STEEL), t.add(rod((0, 0, 4.6), (0, 0, 7), 1.3), IRON, .1)


@ware(**TILT)
def spear_advanced(t):
    shaft(t, -14, 6), tip(t, 4.6, 9.8, 3.2, STEEL, .16), t.add(rod((-4.4, 0, 3.6), (4.4, 0, 3.6), 1.1), GOLD, .1), t.add(rod((0, 0, -1), (0, 0, 3), 1.6), BLUE, .2)


@ware(**TILT)
def spear_heavy(t):
    shaft(t, -14, 5, 1.6, DARKWOOD), tip(t, 3, 11, 4, STEEL, .12, 1.7), t.add(rod((0, 0, 1.4), (0, 0, 4), 2), IRON, .1), t.add(rod((0, 0, -14), (0, 0, -11.6), 1.9), IRON, .1)


@ware(**TILT)
def spear_war(t):
    shaft(t, -14, 5, 1.3, DARKWOOD), tip(t, 3.4, 11, 3.8, STEEL, .2, 1.6), t.add(rod((0, 0, 1.6), (0, 0, 4), 1.8), GOLD, .1)
    t.add(plate([(0, 2), (5.4, .4), (4, -1.4), (6, -3.6), (0, -3.4)], .9), SCARLET, .2)


def prongs(t, z, side, wide, high, r, ramp):
    s = side
    t.add(rod((0, 0, z), (0, 0, z + s * high), r, .2), ramp, .12, shine=.2)
    for k in (-1, 1):
        t.add(bow([(0, 0, z), (k * wide * .8, 0, z + s * 1.0), (k * wide, 0, z + s * 3)], r), ramp, .1)
        t.add(rod((k * wide, 0, z + s * 3), (k * wide, 0, z + s * (high - 1)), r, .2), ramp, .12, shine=.2)


@ware(**TILT)
def trident_light(t):
    shaft(t, -14, 6, .9, WOOD), prongs(t, 5, 1, 3, 8, .8, BRONZE)


@ware(**TILT)
def trident_long(t):
    shaft(t, -15, 6, 1.1), prongs(t, 4, 1, 3.8, 10, 1.0, BRONZE), t.add(rod((0, 0, 2.4), (0, 0, 4.6), 1.7), BRONZE, .1)


@ware(**TILT)
def trident_steel(t):
    shaft(t, -15, 6, 1.1), prongs(t, 4, 1, 4, 10, 1.1, STEEL), t.add(rod((0, 0, 2.4), (0, 0, 4.6), 1.8), STEEL, .1)


@ware(**TILT)
def trident_double(t):
    shaft(t, -7, 7, 1.1), prongs(t, 6, 1, 3.8, 8, 1.0, STEEL), prongs(t, -6, -1, 3.8, 8, 1.0, STEEL)


@ware(**TILT)
def trident_heavy_double(t):
    shaft(t, -7, 7, 1.7, DARKWOOD), prongs(t, 4.6, 1, 4.8, 9.6, 1.4, STEEL), prongs(t, -4.6, -1, 4.8, 9.6, 1.4, STEEL)
    for z in (-3, 0, 3):
        t.add(ring((0, 0, z), 1.5, .8, 2), GOLD, .1)


def sword(t, low, high, wide, ramp, hilt, x=0.0, y=0.0):
    t.add(plate([(x, high), (x + wide, high - wide * 1.4), (x + wide, low), (x - wide, low), (x - wide, high - wide * 1.4)], 1.0, wide * .9, y), ramp, .14, shine=.25)
    t.add(rod((x - wide - 2.4, y, low), (x + wide + 2.4, y, low), 1.0), hilt, .1), t.add(rod((x, y, low), (x, y, low - 4.4), .9), DARKWOOD, .1), t.add(ball((x, y, low - 5), 1.5), hilt, .1)


@ware(**TILT)
def sword_long(t):
    sword(t, -7, 14.6, 1.5, STEEL, STEEL)


@ware(**TILT)
def sword_broad(t):
    sword(t, -7, 13, 3, STEEL, GOLD)


@ware(turn=0, down=0, flag=.68)
def sword_double(t):
    for k in (-1, 1):
        a, b = math.cos(k * .75), math.sin(k * .75)
        turn = lambda f, a=a, b=b: lambda p: f(np.stack([p[..., 0] * a - p[..., 2] * b, p[..., 1], p[..., 0] * b + p[..., 2] * a], -1))
        s = Thing()
        sword(s, -7, 13.6, 1.7, STEEL, GOLD, y=k * 1.1)
        for solid, *rest in s.solids:
            t.add(turn(solid), *rest)


@ware(**TILT)
def machete(t):
    t.add(plate([(-1, -5), (-1.4, 6), (-1, 13), (1.4, 13.6), (3.8, 10), (3, 2), (1.4, -5)], 1.0, 2), STEEL, .14, shine=.25), t.add(rod((0, 0, -5), (0, 0, -11.6), 1.7), DARKWOOD, .12, stripes(2, 1.6, .12))


@ware(turn=42, down=0, flag=.7)
def chisel(t):
    t.add(plate([(-1.6, 0), (-2, 9), (-2.8, 12), (2.8, 12), (2, 9), (1.6, 0)], 1.1, 1.6), STEEL, .12, shine=.2)
    t.add(rod((0, 0, 1), (0, 0, -2), 1.8), IRON, .1), t.add(rod((0, 0, -2), (0, 0, -10), 2.2, 2.7), OAK, .12)


@ware(**TILT)
def hook_pole(t):
    shaft(t, -15, 7, 1.0, WOOD), t.add(bow([(0, 0, 6), *arc((-3, 9), 3, 0, 200)], .9, .5), STEEL, .12), t.add(rod((0, 0, 4.6), (0, 0, 7), 1.5), IRON, .1)


@ware(turn=0, down=0, flag=.68)
def milking_tongs(t):
    for k in (-1, 1):
        t.add(bow([(k * 5, k * .8, -11), (k * 3.4, k * .8, -4), (0, k * .8, 1), (-k * 4.4, k * .8, 5), (-k * 4, k * .8, 9), (-k * 1.4, k * .8, 11)], 1.2, .9), BRONZE, .12, shine=.2)
    t.add(ball((0, 1.6, 1), 1.5), IRON, .2)


@ware(turn=30, down=0, flag=.7)
def needles(t):
    for k in (-1, 1):
        t.add(rod((k * 1.4 + 1, 0, -12), (k * 4, 0, 11), .4, 1.6), STEEL, .16, shine=.3)
        t.add(ball((k * 3.8, 1.4, 8.8), (.6, .7, 1.6)), NIGHT, -.3)
    t.add(bow([(4, 1.8, 9), (-3, 1.8, 10.4), (-8, 1.8, 6), (-6, 1.8, 0), (-9, 1.8, -5), (-5, 1.8, -10)], 1.0), RED, .15)


# ---- what is worn
def helm(t, ramp, high=9.0, wide=7.4, look=None, light=.02):
    n = 7
    t.add(turned([(0, -3), *[(wide * math.cos(a), -3 + high * math.sin(a)) for a in (i * math.pi / 2 / n for i in range(n + 1))]]), ramp, light, look, .35)
    t.add(ring((0, 0, -3), wide - .2, 1.1, 2), ramp, .08)


def guards(t, ramp):
    """For the neck and the cheeks."""
    t.add(plate([(-7, -2), (7, -2), (7.6, -8.6), (-7.6, -8.6)], 1.2, 1.4, -4), ramp, -.22)
    for k in (-1, 1):
        t.add(plate([(k * 7.4, -2), (k * 3, -2), (k * 3, -6.4), (k * 4.4, -9), (k * 7, -8)], 1.4, 1.4, 4), ramp, .03)


@ware(down=12)
def helmet(t):
    helm(t, STEEL), t.add(plate([(-1.4, -2), (1.4, -2), (1.1, -8), (-1.1, -8)], 1, 1, 7.4), STEEL, .16)
    guards(t, IRON)


@ware(down=8)
def helmet_mask(t):
    helm(t, STEEL)
    t.add(plate([(-6.4, -1.6), (6.4, -1.6), (5.6, -7), (2.4, -11), (-2.4, -11), (-5.6, -7)], 1.8, 2.4, 6.4), STEEL, .1)
    for k in (-1, 1):
        t.add(ball((k * 2.9, 8.2, -4), (1.6, 1.2, .9)), NIGHT, -.4)
    t.add(rod((-1.6, 8.2, -8.4), (1.6, 8.2, -8.4), .5), NIGHT, -.4)


@ware(down=10)
def helmet_warhelm(t):
    helm(t, IRON, 8.4, 6.4), t.add(ring((0, 0, -3), 6.2, 1.4, 2), GOLD, .1), t.add(plate([(-1.4, -2), (1.4, -2), (1.2, -8.4), (-1.2, -8.4)], 1, 1, 6.6), GOLD, .1)
    for k in (-1, 1):
        t.add(bow([(k * 5.4, 0, 0), (k * 9, 0, .6), (k * 10.6, 0, 4), (k * 9.6, 0, 9.6)], 1.9, .3), PALEWOOD, .1)


@ware(down=12)
def helmet_wooden(t):
    helm(t, OAK, 9.4, 7.6, lambda p: np.where(np.floor(np.arctan2(p[..., 1], p[..., 0]) * 3.2 + 50) % 2 > 0, .1, -.1)), t.add(ring((0, 0, -3), 7.6, 1.2, 2), PALEWOOD, .05), t.add(bow([(0, 7.4, -3), (0, 6.6, 1.6), (0, 4, 5), (0, 0, 6.6)], .9), PALEWOOD, .05), guards(t, OAK)


@ware(down=12)
def helmet_golden(t):
    helm(t, GOLD), t.add(plate([(-1.4, -2), (1.4, -2), (1.1, -8), (-1.1, -8)], 1, 1, 7.4), GOLD, .16)
    guards(t, GOLD)
    t.add(rod((0, 0, 5.6), (0, 0, 9.4), .9, .3), SCARLET, .2), t.add(ball((0, 7.4, .6), 1.4), SCARLET, .3)


@ware(down=10)
def armor_helmet(t):
    helm(t, STEEL, 8.4, 6.8)
    t.add(plate([(-7.8, 3), (-6, 8), (0, 11), (6, 8), (7.8, 3), (5.4, 3.4), (3.4, 5.4), (0, 6.4), (-3.4, 5.4), (-5.4, 3.4)], 1.5, 1.4), SCARLET, .2, lambda p: np.where(np.floor(np.arctan2(p[..., 2], p[..., 0]) * 7) % 2 > 0, .12, -.12))
    for k in (-1, 1):
        t.add(plate([(k * 6.4, -3), (k * 2.6, -3), (k * 3, -8.4), (k * 5.4, -9.4)], 1.2, 1.4, 4.4), STEEL, .05)


COAT = [(-3, 10), (-7, 8.6), (-10.6, 2.4), (-7.8, .8), (-6, 3.4), (-6.8, -10), (6.8, -10), (6, 3.4), (7.8, .8), (10.6, 2.4), (7, 8.6), (3, 10), (0, 7.8)]
VEST = [(-3, 10), (-6.8, 9.4), (-6.2, 4), (-7, -9), (7, -9), (6.2, 4), (6.8, 9.4), (3, 10), (0, 6.6)]
CLOTHES = dict(down=6, flag=.62, load=.42)


@ware(**CLOTHES)
def armor_chain(t):
    t.add(plate(COAT, 2.6, 4), IRON, .1, weave(1.0, .16)), t.add(rod((-6.4, 2, -9.6), (6.4, 2, -9.6), .8), IRON, .2)


@ware(**CLOTHES)
def armor_gilded(t):
    t.add(plate(COAT, 2.2, 4), IRON, 0, weave(1.0, .14)), t.add(plate([(-6, 9), (-6, -2), (-3, -5), (3, -5), (6, -2), (6, 9), (2.6, 8), (0, 6), (-2.6, 8)], 3.6, 3.4, .6), GOLD, .05, shine=.3)
    t.add(rod((0, 4.2, 6), (0, 4.2, -4), .4), GOLD, -.3)


@ware(**CLOTHES)
def armor_wooden(t):
    t.add(plate(VEST, 2.6, 3), OAK, .12, stripes(0, 2.4, .1))
    for z in (5, -1, -7):
        t.add(rod((-6.4, 2.4, z), (6.4, 2.4, z), .8), PALEWOOD, .1)


@ware(**CLOTHES)
def vest_padded(t):
    t.add(plate(VEST, 3, 3), PALEWOOD, 0, lambda p: np.where(np.minimum((p[..., 0] + p[..., 2] + 60) % 4, (p[..., 0] - p[..., 2] + 60) % 4) < .9, -.22, .06))


@ware(**CLOTHES)
def protector_padded(t):
    t.add(plate(COAT, 3.2, 3.4), CLAY[1:7], .02, lambda p: np.where(np.minimum((p[..., 0] + p[..., 2] + 60) % 4, (p[..., 0] - p[..., 2] + 60) % 4) < .9, -.22, .06))
    for k in (-1, 1):
        t.add(ball((k * 7.4, 1, 6.6), (3.6, 3, 3)), OAK, .12)
    t.add(rod((-6.4, 3, -4), (6.4, 3, -4), 1.2), LEAF, .1)


@ware(**CLOTHES)
def tunic(t):
    t.add(plate(COAT, 2.2, 4), LEAF, 0, stripes(0, 2.6, .06)), t.add(rod((-6, 2.2, -3), (6, 2.2, -3), .9), OAK, .1)


@ware(**CLOTHES)
def tabard(t):
    t.add(plate([(-3, 10), (-7, 9), (-7, 4), (-6, -10), (6, -10), (7, 4), (7, 9), (3, 10), (0, 8)], 1.8, 3), BLUE, .1), t.add(rod((0, 1.8, 6), (0, 1.8, -7), 1.0), WHITE, .1), t.add(rod((-3.6, 1.8, 2), (3.6, 1.8, 2), 1.0), WHITE, .1)


@ware(**CLOTHES)
def tabard_golden(t):
    t.add(plate([(-3, 10), (-7, 9), (-7, 4), (-6, -10), (6, -10), (7, 4), (7, 9), (3, 10), (0, 8)], 1.8, 3), BLUE, .05), t.add(plate([(0, 5), (3.6, .4), (0, -4.4), (-3.6, .4)], 1.8, 2, 1.2), GOLD, .1)
    t.add(rod((-6, 1.6, -9), (6, 1.6, -9), 1.2), GOLD, .1)
    for k in (-1, 1):
        t.add(rod((k * 6.6, .8, 9), (k * 5.8, .8, -9), .8), GOLD, .1)


def fur(t, ramp, trim, seed=1):
    t.add(plate(COAT, 3, 3.4), ramp, .05, rough((1.2, 4, 2), .14, seed)), t.add(bow([(-3.4, 2, 9.6), (0, 3, 6.4), (3.4, 2, 9.6)], 1.7), trim, .1, rough(1.3, .1)), t.add(rod((-6, 1.8, -9.4), (6, 1.8, -9.4), 1.4), trim, .1, rough(1.3, .1))


@ware(**CLOTHES)
def fur_garment(t):
    fur(t, FUR, WHITE)


@ware(**CLOTHES)
def fur_garment_old(t):
    t.add(plate([(-3, 10), (-7, 8.6), (-10.6, 2.4), (-7.8, .8), (-6, 3.4), (-6.8, -8), (-4.4, -10), (-2.8, -7.4), (0, -9.6), (2.4, -6.6), (4, -9.8), (6.8, -7), (6, 3.4), (7.8, .8), (10.6, 2.4), (7, 8.6), (3, 10), (0, 7.8)], 2.6, 3.4), STONE[:6], .05, rough((1.2, 4, 2), .16, 5))
    t.add(ball((-2.4, 2.6, -2), (1.8, 1, 1.8)), NIGHT, -.1), t.add(box((3, 2.4, 1), (1.8, .8, 1.8)), FUR, .1)


@ware(**CLOTHES)
def fur_garment_studded(t):
    fur(t, DARKWOOD[:4], IRON)
    for x in (-3.6, 0, 3.6):
        for z in (3, -1.6, -6):
            t.add(ball((x, 3, z), 1.2), STEEL, .3)


@ware(**CLOTHES)
def fur_garment_golden(t):
    fur(t, PALEWOOD, GOLD)
    for k in (-1, 1):
        t.add(ball((k * 6.4, .6, 7), (3, 2.4, 2.4)), GOLD, .05, shine=.2)
    for z in (3, -1.6, -6):
        t.add(ball((0, 3, z), 1.3), GOLD, .2)
    t.add(rod((-6, 2.4, -3), (6, 2.4, -3), 1), GOLD, .1)


@ware(**CLOTHES)
def warriors_coat(t):
    t.add(plate(COAT, 2.6, 4), SCARLET, .1), t.add(plate([(-5, 8), (0, 3), (5, 8), (4, -6), (0, -8.6), (-4, -6)], 2, 2.4, 1.6), GOLD, 0, stripes(2, 2.2, .1))
    for k in (-1, 1):
        for n in range(3):
            t.add(rod((k * (6 + n * 1.4), 1.6, 8 - n), (k * (8 + n * 2.2), 1.6, 11 - n * 2.4), 1.1, .4), (WHITE, LEAF, WHITE)[n], .15)


def boots(t, ramp, trim, high=7.0, light=.05):
    for k in (-1, 1):
        x = k * 5 - 1
        t.add(rod((x, k * -1.5, -5), (x, k * -1.5, high), 2.7, 3.1), ramp, light), t.add(rod((x, k * -1.5, -6.6), (x + 4.4, k * -1.5 + 1, -7.4), 2.6, 1.9), ramp, light + .05)
        t.add(ring((x, k * -1.5, high), 2.6, 1.1, 2), trim, .12), t.add(ball((x, k * -1.5, high + 1.4), (2.1, 2.1, .9)), NIGHT, -.4)
        t.add(box((x + 1.6, k * -1.5 + .4, -9.4), (4.4, 2.3, .7)), NIGHT, .05)


@ware(down=20)
def boots_sturdy(t):
    boots(t, DARKWOOD, DARKWOOD)
    for k in (-1, 1):
        t.add(ring((k * 5 - 1, k * -1.5, 1), 2.9, .8, 2), IRON, .2)


@ware(down=20)
def boots_swift(t):
    boots(t, CLAY[1:7], WHITE)
    for k in (-1, 1):
        t.add(plate([(k * 5 - 2, 0), (k * 5 - 7, 5), (k * 5 - 6, 1.6), (k * 5 - 8, 1.6), (k * 5 - 6, -1), (k * 5 - 2, -3)], .9, 1, k * -1.5 + 2.2), WHITE, .1)


@ware(down=20)
def boots_hero(t):
    boots(t, SCARLET, GOLD, light=.15)
    for k in (-1, 1):
        t.add(ball((k * 5 - 1, k * -1.5 + 2.8, 2), 1.4), GOLD, .25), t.add(rod((k * 5 - 1, k * -1.5 + 2.4, -1.4), (k * 5 - 1, k * -1.5 + 2.4, -4.6), .7), GOLD, .1)


@ware(down=0, flag=.55)
def shield_advanced(t):
    t.add(turned([(0, -.6), (0, 2.4), (5, 1.8), (10.4, 0), (10.4, -1)], front=True), IRON, .05, lambda p: np.where(np.hypot(p[..., 0], p[..., 2]) > 8.6, .16, -.06))
    t.add(turned([(5.2, 0), (5.2, 2.6), (7.4, 2.1), (7.4, 0)], front=True), SCARLET, .15), t.add(ball((0, 2, 0), 2.8), GOLD, .08, shine=.3)
    for n in range(8):
        a = n * math.pi / 4 + .2
        t.add(ball((9.2 * math.cos(a), 1.2, 9.2 * math.sin(a)), .9), GOLD, .2)


# ---- food and drink
def jar(t, points, ramp, light=.05, look=None, c=(0, 0, 0)):
    t.add(turned(points, c), ramp, light, look, .15)


def sack(t, ramp, top, heap=None):
    t.add(ball((0, 0, -4), (7.4, 5.6, 6.4)), ramp, .05, rough((1.6, 9, 9), .08))
    if heap:
        t.add(ring((0, 0, 2.6), 4.4, 1.8, 2), ramp, .1), t.add(ball((0, 0, 3.4), (4.6, 4, 2.6)), heap, .12, rough(1.4, .12))
    else:
        t.add(rod((0, 0, 1), (.6, 0, 6), 3.2, 2.2), ramp, .05), t.add(ring((.4, 0, 4.4), 1.9, 1.1, 2), top, .1), t.add(ball((.8, 0, 7.8), (3.6, 2.4, 1.9)), ramp, .1)


@ware()
def blackroot_flour(t):
    sack(t, STONE[1:7], None, PURPLE[:4])


@ware()
def cocoa_beans(t):
    sack(t, FUR[1:], None, DARKWOOD[:4])
    for x, y, z in ((-2.6, 2, 5.4), (.6, 3, 5.2), (2.8, 1, 5.6), (-.6, 0, 6.6)):
        t.add(ball((x, y, z), (1.7, 1.1, 1.1)), DARKWOOD, .12)


@ware(turn=20, down=16)
def blackroot(t):
    for x, z, r in ((-4.6, 1, 2.6), (0, 2, 3), (4.6, .6, 2.5)):
        t.add(bow([(x, 0, z + 4), (x * 1.1, 1, z - 2), (x * .9 + 1, 0, z - 9)], r, .4), ROOT, .02, stripes(2, 1.8, .07))
        t.add(rod((x, 0, z + 5), (x * 1.4 - .6, 0, z + 9.4), .9, .4), LEAF, .05), t.add(rod((x, 0, z + 5), (x * 1.1 + 1.6, 0, z + 8.4), .9, .4), LEAF, .2)


@ware(turn=38, down=14)
def cassavaroot(t):
    for x, y, z in ((-4, 0, 1), (3.8, 0, -1), (0, 3.4, 0)):
        t.add(bow([(x, y, z + 7), (x, y, z), (x * .9, y, z - 9.4)], 2.9, .8), CLAY[1:6], .05, stripes(2, 2.6, .07))
        t.add(turned([(0, z + 7.4), (0, z + 10), (2.5, z + 9.6), (2.7, z + 7.4)], (x, y, 0)), WHITE, .12)


@ware(down=26)
def fruit(t):
    jar(t, [(0, -9), (4, -9), (8.6, -1.6), (9.4, 0), (8.4, .4), (7, -1), (0, -1)], OAK, .08, weave(1.8, .1))
    for n, (x, y, z) in enumerate(((-5, 1, 1), (-1.6, 3.4, .6), (2.4, 3.2, .8), (5.6, .6, 1), (0, 0, 3.4), (-3, -2, 3), (3.4, -1.6, 3.2), (.2, -2, 5.6))):
        t.add(ball((x, y, z), 2.5), (RED, STRAW, RED, RED, RED[:7], STRAW, RED, RED)[n], .05, shine=.4)
    t.add(plate([(0, 7), (3.6, 9.6), (6.4, 8.4), (3, 6.4)], .8), LEAF, .2)


@ware(down=20)
def honey(t):
    jar(t, [(0, -9), (6, -9), (7.6, -6), (7.6, 1), (5, 4), (0, 4)], [(147, 87, 31), (187, 99, 19), (215, 159, 0), (255, 191, 51), (255, 219, 23), (255, 255, 127)], .04)
    t.add(turned([(0, 3.6), (5.6, 3.6), (6.4, 5), (4, 7.4), (0, 8)]), PALEWOOD, .05, stripes(0, 1.8, .08)), t.add(ring((0, 0, 4), 5, 1, 2), OAK, .1)
    t.add(box((0, 7.4, -3), (3, .8, 2.2)), WHITE, .05)


@ware(down=30)
def honey_bread(t):
    t.add(ball((0, 0, -3), (10, 7, 5)), CLAY[2:8], .05, rough(2.4, .05)), t.add(ball((0, .4, -1.2), (7.4, 5.4, 4.6)), GOLD, .02, shine=.5)
    for x in (-5, 0, 4.4):
        t.add(rod((x, 5, 0), (x + .4, 6.4, -4.6), 1.3, 1), GOLD, .05, shine=.3)


@ware(down=18)
def beer_strong(t):
    jar(t, [(0, -9), (6, -9), (6.4, 4), (0, 4)], DARKWOOD, .1, lambda p: np.where(np.floor(np.arctan2(p[..., 1], p[..., 0]) * 3.5 + 50) % 2 > 0, .08, -.08), (-1.6, 0, 0))
    for z in (-6.4, 1):
        t.add(ring((-1.6, 0, z), 6.2, .8, 2), IRON, .1)
    t.add(bow([(4, 0, 2), (8.4, 0, 1.4), (8.4, 0, -5), (4, 0, -6)], 1.2), DARKWOOD, .15)
    for x, y, z, r in ((-5, 1, 5, 2.9), (-1.4, 3, 5, 3), (2.4, 1, 5, 2.8), (-1.6, -1, 7, 3.2), (-6.6, 3.4, 2.4, 1.6)):
        t.add(ball((x, y, z), r), WHITE, .1)


@ware(turn=-30, down=10)
def mead(t):
    t.add(bow([(7, 0, 8), (6, 0, 1), (1.6, 0, -4.6), (-4.6, 0, -6.6), (-10, 0, -4.4)], 4.4, .5), PALEWOOD, .02, rough((3, 9, 3), .05)), t.add(ring((7, 0, 8), 4, 1.2, 2), GOLD, .1), t.add(ball((7, 0, 8.8), (3.4, 3.4, 1)), [(159, 75, 0), (187, 99, 19), (219, 127, 43)], .3)
    t.add(ring((1.4, 0, -4.4), 3.0, .9, 0), GOLD, .1), t.add(ball((-10.4, 0, -4), 1.3), GOLD, .2)


@ware(down=28)
def chocolate(t):
    jar(t, [(0, -9), (4.4, -9), (5, -7), (8.4, -2), (8.6, 3.6), (7.4, 3.6), (7, 2), (0, 2)], CLAY[1:7], .06), t.add(ball((0, 0, 2.2), (7, 7, .8)), DARKWOOD[:4], .2), t.add(ring((0, 0, 3.4), 8, .8, 2), CLAY[3:], .1)
    t.add(rod((2, -1, 1), (6.4, -2, 10.4), .8), WOOD, .15)
    for z in (-3,):
        t.add(ring((0, 0, z), 7.9, .7, 2), SCARLET, .15)


@ware(down=34)
def meal(t):
    jar(t, [(0, -4), (5, -4), (10.6, -.8), (10.6, .4), (6, -1.4), (0, -1.4)], STONE[2:], .05)
    t.add(ball((-3, 0, 1), (4.8, 3.8, 3.4)), RED[1:7], .05, shine=.2), t.add(rod((0, .6, 1.6), (4.4, 2, 3.8), .9), WHITE, .1), t.add(ball((4.8, 2, 4.2), 1.4), WHITE, .1)
    for x, y in ((4, -3), (6.4, -1), (5, 0), (2.6, -4.4)):
        t.add(ball((x, y, .6), 2), LEAF, .1)
    for x, y in ((1, 4.4), (3.6, 4.4), (-1.6, 5)):
        t.add(ball((x, y, 0), 1.5), STRAW, .12)


@ware(down=30)
def snack(t):
    t.add(box((0, 0, -6), (10, 6, 1), .6), OAK, .05, stripes(1, 2.4, .08)), t.add(ball((-2.6, 0, -3), (6, 4, 2)), CLAY[2:8], .05), t.add(box((-2.6, .4, -1.4), (5.6, 4, .6), .4), RED[2:7], .1), t.add(ball((-2.6, 0, .4), (6, 4, 2)), CLAY[3:], .05)
    t.add(plate([(3.4, -4), (10, -4), (9.4, 1.4)], 2.4, .8, 1), GOLD, .02)


@ware(down=22)
def ration(t):
    t.add(ball((0, 0, -3), (8, 6.6, 6)), PALEWOOD, 0, lambda p: np.where((np.floor(p[..., 0] / 2.4 + 50) % 2 > 0) ^ (np.floor(p[..., 2] / 2.4 + 50) % 2 > 0), .02, -.1))
    t.add(ball((0, 0, 3.4), (2.4, 2.4, 2)), SCARLET, .1)
    for k in (-1, 1):
        t.add(plate([(0, 3), (k * 4.4, 9.6), (k * 7, 7.4), (k * 5, 4.6)], 1.3, 1.4), PALEWOOD, .1)


@ware(turn=0, down=0, flag=.7)
def smoked_fish(t):
    t.add(rod((-11, 0, 9), (11, 0, 9), .8), OAK, .1)
    for x in (-6, 0.4, 6.6):
        t.add(rod((x, .4, 9), (x, .4, 6), .5), PALEWOOD, .1), t.add(ball((x, 0, 0), (2.8, 1.8, 6.4)), [(91, 47, 19), (123, 59, 19), (159, 103, 39), (195, 159, 67), (219, 195, 87)], .06, stripes(2, 1.5, .08))
        t.add(plate([(x, -5), (x + 2.8, -10), (x, -8.6), (x - 2.8, -10)], .9, 1), BRONZE, .05), t.add(ball((x - .8, 1.8, 3.8), .7), NIGHT, -.3)


# ---- stuff
@ware(turn=0, down=24, flag=.66)
def reed(t):
    for n in range(9):
        x = (n - 4) * 1.5
        t.add(rod((x * .8, (n % 3 - 1) * 1.6, -10), (x * 1.5, (n % 3 - 1) * 1.6, 8 + n * 5 % 4), 1.1, .8), STRAW if n % 3 else R["grass"][2:], .1), t.add(rod((x * 1.5, (n % 3 - 1) * 1.6, 7 + n * 5 % 4), (x * 1.55, (n % 3 - 1) * 1.6, 10 + n * 5 % 4), 1.2, .5), DARKWOOD if n % 2 else STRAW, .1)
    t.add(ring((0, 0, -2), 4.8, 1, 2), OAK, .15)


@ware(down=28)
def grout(t):
    jar(t, [(0, -8), (6.6, -8), (8.6, 1), (7.2, 1), (6.8, -.6), (0, -.6)], OAK, .08, lambda p: np.where(np.floor(np.arctan2(p[..., 1], p[..., 0]) * 4 + 50) % 2 > 0, .08, -.08)), t.add(ball((0, 0, 0), (7, 7, 2.8)), STONE[3:], .05, rough(2, .08)), t.add(ring((0, 0, -4), 7.6, .8, 2), IRON, .1)
    t.add(rod((1, 0, 2), (6.4, -1, 10), 1), WOOD, .1), t.add(plate([(-2.6, 1), (2.4, 4.4), (2.8, .4)], .8, 1), STEEL, .1)


@ware(down=30)
def clay(t):
    t.add(ball((0, 0, -4), (9.6, 7, 5)), CLAY[1:6], .02, rough(2.6, .08)), t.add(ball((-2, 0, 0), (6, 5, 4)), CLAY[1:6], .05, rough(2.6, .08, 3)), t.add(ball((2.4, 1, 1), (4, 3.4, 3.4)), CLAY[1:7], .06, rough(2.2, .08, 5))


@ware(down=30, flag=.62)
def brick(t):
    for x, y, z, a in ((-5, 0, -6, 8), (5.2, 1.4, -6, -6), (0, 0, -.8, 14), (.6, .4, 4.4, -12)):
        t.add(box((x, y, z), (4.8, 3.2, 2.2), .3, yaw=a), RED[1:8], .06, rough(2, .06, int(z)))
        t.add(box((x, y, z - 2.6), (4.4, 2.8, .3), .1, yaw=a), RED[:2], -.3)


@ware(down=28)
def marble(t):
    t.add(box((0, 0, -1), (8.6, 5.6, 6.4), .5, yaw=24), MARBLE, -.06, lambda p: np.where(np.abs(np.sin(p[..., 0] * .5 + p[..., 2] * .42 + np.sin(p[..., 1] * .7 + p[..., 2] * .5) * 1.2)) < .24, -.3, .0))


@ware(down=18, flag=.66)
def marble_column(t):
    t.add(rod((0, 0, -8), (0, 0, 7), 4, 3.5), MARBLE, .02, lambda p: np.where(np.floor(np.arctan2(p[..., 1], p[..., 0]) * 3 + 50) % 2 > 0, .06, -.2))
    t.add(box((0, 0, -9.4), (6, 4.8, 1.4)), MARBLE, .0), t.add(box((0, 0, 8.6), (6, 4.8, 1.3)), MARBLE, .0), t.add(ring((0, 0, 6.4), 3.8, 1, 2), MARBLE, .04), t.add(ring((0, 0, -7), 4.2, 1, 2), MARBLE, .0)


def logs(t, ramp, end, r=2.9, square=False):
    """Three of them; they lie across the picture, with their ends at the left and towards us."""
    a, b = math.cos(math.radians(38)), math.sin(math.radians(38))
    for u, z, long in ((-r * 1.05, -r * .9, 10), (r * 1.05, -r * .9, 11), (0, r * .85, 10.4)):
        at = lambda v, u=u: (v * a + u * b, -v * b + u * a)
        if square:
            t.add(box((*at(0), z), (long, r - .1, r - .1), .3, yaw=-38), ramp, .05, stripes(2, 1.4, .05)), t.add(box((*at(-long), z), (.6, r - .4, r - .4), .2, yaw=-38), end, .12)
        else:
            t.add(rod((*at(-long + r), z), (*at(long - r), z), r), ramp, .05, stripes(2, 1.3, .07)), t.add(rod((*at(-long + r * .6), z), (*at(-long + r * .5), z), r * .94), end, .1, lambda p, z=z: np.where(np.floor(np.abs(p[..., 2] - z)) % 2 > 0, .06, -.08))


@ware(down=30, flag=.7)
def ironwood(t):
    logs(t, [(35, 39, 35), (55, 7, 0), (91, 15, 7), (111, 47, 31), (135, 71, 51)], RED[3:8])


@ware(down=30, flag=.7)
def balsa(t):
    logs(t, PALEWOOD, WHITE, 2.8, True)


@ware(down=26)
def rubber(t):
    for x, y, z in ((-4.6, 0, -4), (4.6, 0, -4), (0, 3, -3), (0, 0, 3)):
        t.add(ball((x, y, z), (5, 4.4, 4.2)), [*NIGHT[:5], (135, 139, 147), (199, 207, 215)], -.12, None, 1.1)


def coil(t, ramp, r=1.7, twist=.12, wide=6.6):
    for n, (z, x) in enumerate(((-4, 0), (-1.4, .4), (1.2, -.3))):
        t.add(ring((x, 0, z), wide, r, 2), ramp, .06, lambda p: np.where(np.floor(np.arctan2(p[..., 1], p[..., 0]) * 5 + p[..., 2] * .8 + 50) % 2 > 0, twist, -twist))


@ware(down=48)
def rope(t):
    coil(t, PALEWOOD), t.add(bow([(4, 5.4, 1.4), (8, 7, -1), (10, 7, -4)], 1.4), PALEWOOD, .1, stripes(0, 1.2, .12))


@ware(down=48)
def liana(t):
    coil(t, [(19, 51, 0), (31, 71, 0), (47, 91, 7), (71, 83, 47), (103, 103, 0), (115, 159, 31)], 1.6, .08)
    for a, z in ((20, 1), (75, 0), (120, 2), (165, -2), (200, 3), (300, 3)):
        x, y = 7.6 * math.cos(math.radians(a)), 7.6 * math.sin(math.radians(a))
        t.add(ball((x, y, z + 1), (2.2, 1.6, 1.2)), LEAF[:5], .05)


@ware(down=24)
def wool(t):
    for n, (x, y, z) in enumerate(((-5, 0, -4), (0, 2, -5), (5, 0, -4), (-3, 0, 1), (3, 0, 1), (0, 1, 4), (-6.4, 0, -1), (6.4, 0, -1), (0, 4, -1))):
        t.add(ball((x, y, z), 4), WHITE, .02, rough(1.8, .12, n))


@ware(down=30)
def cloth(t):
    for n, z in enumerate((-6.4, -2.6, 1.2)):        # folded, the edge of each fold in front
        t.add(box((-.6 + n * .3, 0, z), (8.6 - n * .3, 5.4, 1.8), 1.5), PURPLE, (.0, .06, .1)[n], stripes(0, 2.4, .05))
    t.add(plate([(1, 3), (6.4, 3), (6.8, -8), (5, -9.4), (3.6, -8), (2, -9.4), (.6, -8)], 1, 1.2, 6), PURPLE, .2, stripes(0, 1.6, .09))
    t.add(rod((.8, 7, -7), (6.8, 7, -7), .6), GOLD, .1)


@ware(down=30)
def spidercloth(t):
    for n, z in enumerate((-6, -2.4, 1.2)):
        t.add(box((n * .4 - .4, 0, z), (8.6 - n * .3, 5.6, 1.7), 1.4), [(135, 139, 147), (171, 179, 187), (199, 207, 215), (223, 235, 239), (255, 255, 255)], .04)
    t.add(rod((0, 6, -7), (0, 6, 2), 1.0), GOLD, .1), t.add(rod((0, 6, 2.6), (0, -5, 3.4), 1.0), GOLD, .1)


def spool(t, thread, shine=.1):
    t.add(rod((0, 0, -5.4), (0, 0, 5.4), 5.2), thread, .04, stripes(2, 1.0, .09), shine)
    for z in (-7.4, 7.4):
        t.add(turned([(0, z - 1.2), (6.8, z - 1.2), (6.8, z + 1.2), (0, z + 1.2)]), OAK, .1)
    t.add(ball((0, 0, 8.6), (1.7, 1.7, .5)), NIGHT, -.3)


@ware(down=24)
def spider_silk(t):
    spool(t, [(135, 139, 147), (171, 179, 187), (199, 207, 215), (223, 235, 239), (255, 255, 255)])


@ware(down=24)
def gold_thread(t):                                 # wound into a ball
    wound = lambda p: np.where(np.floor((p[..., 0] * .8 + p[..., 2] * .6) / 1.5 + 50) % 2 > 0, .12, -.12) * np.where(p[..., 0] - p[..., 2] > -1, 1, 0) + np.where((np.floor((p[..., 0] * .7 - p[..., 2]) / 1.5 + 50) % 2 > 0) & (p[..., 0] - p[..., 2] <= -1), -.2, 0)
    t.add(ball((-.6, 0, .6), 8), GOLD, 0, wound, .2), t.add(bow([(5, 3, -5), (8, 4, -7.6), (10, 4, -7), (10.4, 4, -4.6)], .8), GOLD, .1)


@ware(down=30)
def gold_dust(t):
    jar(t, [(0, -8), (4.4, -8), (8.6, -2), (9.6, 0), (8.4, .2), (0, -2)], OAK, .08), t.add(ball((0, 0, -1), (7.6, 7, 5.6)), GOLD, .02, rough(1.3, .18))


@ware(down=30, flag=.55)
def diamond(t):
    ice = [(0, 71, 147), (0, 115, 179), (0, 143, 195), (31, 183, 215), (99, 211, 223), (199, 207, 215), (239, 251, 255), (255, 255, 255)]
    facet = lambda p: np.where(np.floor(np.arctan2(p[..., 1], p[..., 0]) * 8 / 6.283 + 50.5) % 2 > 0, .1, -.24)
    t.add(turned([(0, -10), (9.6, 1.4), (0, 1.4)]), ice, -.02, facet), t.add(turned([(0, 1.4), (9.6, 1.4), (6, 5.6), (0, 5.6)]), ice, -.02, lambda p: np.where(p[..., 2] > 5.3, .1, -facet(p) - .1))


@ware(down=20, flag=.6)
def quartz(t):
    pale = [(95, 67, 119), (123, 91, 155), (155, 119, 191), (199, 207, 215), (223, 235, 239), (255, 255, 255)]
    for x, y, h, l, r in ((0, 0, 11, 0, 3), (-5, 1, 6, -5, 2.4), (5, 1, 7, 5, 2.5), (-1.6, 4, 3, -1.6, 2.2), (3, 4.4, 1.6, 4, 1.8)):
        t.add(rod((x * .5, y, -7), (x + l * .2, y, h - 3), r), pale, .02, lambda p, x=x: np.where(p[..., 0] > x * .8, -.16, .1), .3), t.add(rod((x + l * .2, y, h - 3), (x + l * .3, y, h), r, .2), pale, .12)
    t.add(ball((0, 1, -8), (9, 6, 3)), STONE[1:7], 0, rough(2, .1))


@ware(down=24)
def firestones(t):
    t.add(ball((-5, 0, -4), (5.6, 4.6, 4.4)), STONE[:6], .04, rough(2.4, .1)), t.add(ball((5, 1, -3), (5, 4.6, 5)), NIGHT, .15, rough(2.4, .1, 4))
    for a in (40, 75, 105, 140):
        x, z = math.cos(math.radians(a)), math.sin(math.radians(a))
        t.add(rod((x * 4, 3, 1 + z * 3.4), (x * 7.4, 3, 1 + z * 8.6), .9, .5), GOLD, .35)
    t.add(ball((0, 3, 2), 1.9), GOLD, .4)


@ware(down=28)
def stone_bowl(t):
    jar(t, [(0, -8), (4.6, -8), (8, -3.4), (9.6, 3), (7.8, 3), (6, -1.4), (0, -3)], STONE[1:8], .04, rough(1.8, .06)), t.add(rod((1, 0, -1), (7, -1, 9), 1.4, 1.9), STONE[:6], .1)


@ware(down=24, flag=.62)
def buckets(t):
    for x, y in ((-5.4, -1.6), (4.8, 1.6)):
        jar(t, [(0, -8), (4, -8), (5, 1.6), (4.2, 1.6), (3.8, -.4), (0, -.4)], OAK, .08, lambda p, x=x, y=y: np.where(np.floor(np.arctan2(p[..., 1] - y, p[..., 0] - x) * 3 + 50) % 2 > 0, .08, -.08), (x, y, 0))
        t.add(ball((x, y, -.2), (4, 4, .8)), WATER, .1), t.add(ring((x, y, -5), 4.4, .7, 2), IRON, .1), t.add(bow([(x + a * 4.8, y, 1.4 + h) for a, h in ((-1, 0), (-.8, 4), (0, 6), (.8, 4), (1, 0))], .6), IRON, .2)


@ware(down=26)
def basket(t):
    jar(t, [(0, -9), (6, -9), (8.6, 0), (7.4, 0), (6.8, -2), (0, -2)], [(91, 47, 19), (123, 59, 19), (147, 87, 31), (183, 139, 55), (207, 175, 75), (219, 195, 87)], .05, lambda p: np.where((np.floor(np.arctan2(p[..., 1], p[..., 0]) * 4 + 50) + np.floor(p[..., 2] / 2 + 50)) % 2 > 0, .11, -.11))
    t.add(ball((0, 0, -1.8), (6.8, 6.8, .8)), NIGHT, -.2), t.add(ring((0, 0, .2), 8, 1.1, 2), BRONZE, .08), t.add(bow([(-8, 0, 0), (-7, 0, 6), (-3, 0, 9.6), (3, 0, 9.6), (7, 0, 6), (8, 0, 0)], 1.0), OAK, .12)


@ware(turn=0, down=24, flag=.64)
def scrap_iron(t):
    t.add(plate([(-10, -8), (-8, 0), (-2, -3), (1, -9)], 1.4, 1.4, 1), IRON, .05, rough(2, .12)), t.add(bow([(-3, 0, -7), (2, 0, 1), (8, 0, 0), (9.6, 0, 6)], 1.4), IRON, .1)
    t.add(ring((4.4, 2, -5), 3.4, 1.1), [(55, 7, 0), (91, 47, 19), (115, 71, 35), (135, 71, 51), (159, 99, 71)], .12), t.add(rod((-8, 1.4, 3), (0, 1.4, 8), 1.2), IRON, .12), t.add(box((-3, 0, -2), (3, 2, 2), .3, 20, 30), IRON, 0, rough(2, .12, 3))


@ware(turn=0, down=24, flag=.64)
def scrap_metal_mixed(t):
    t.add(plate([(-10, -8), (-8, 0), (-2, -3), (1, -9)], 1.4, 1.4, 1), IRON, .05, rough(2, .12)), t.add(bow([(-3, 0, -7), (2, 0, 1), (8, 0, 0), (9.6, 0, 6)], 1.5), GOLD, .04)
    t.add(ring((4.4, 2, -5), 3.4, 1.2), GOLD, .08), t.add(rod((-8, 1.4, 3), (0, 1.4, 8), 1.2), STEEL, .12), t.add(ball((-3, 1.6, -1), 2.6), GOLD, .04)


# ---- the sheet
def crop(picture, foot):
    """What stands in a basket: its foot is hidden by the rim."""
    rows = np.flatnonzero(picture[..., 3].any(1))
    out = np.zeros_like(picture)
    part = picture[rows[0]:rows[0] + min(len(rows), 7)]
    columns = np.flatnonzero(part[..., 3].any(0))
    x = SIZE // 2 - (columns[0] + columns[-1] + 1) // 2
    out[foot - len(part):foot] = np.roll(part, x, 1)
    return out


def middle(picture):
    rows, columns = np.flatnonzero(picture[..., 3].any(1)), np.flatnonzero(picture[..., 3].any(0))
    return np.roll(picture, (SIZE // 2 - (rows[0] + rows[-1] + 1) // 2, SIZE // 2 - (columns[0] + columns[-1] + 1) // 2), (0, 1))


def sheet(name):
    out = np.zeros((SIZE, SIZE * 3, 4), np.uint8)
    thing = WARES[name]()
    out[:, :SIZE] = middle(rimmed(paint(thing)))
    out[:, SIZE:SIZE * 2] = middle(paint(thing, thing.flag))
    out[:, SIZE * 2:] = crop(paint(thing, thing.load), 16)
    return Image.fromarray(out)


if __name__ == "__main__":
    os.makedirs(sys.argv[1], exist_ok=True)
    for name in sys.argv[2:] or WARES:
        sheet(name).save(os.path.join(sys.argv[1], f"{name}.png"), optimize=True)
