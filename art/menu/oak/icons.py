# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The pictures on the signs of the pages: drawn here, on a field of 100 × 100. `python3 icons.py OUT.json` writes their outlines
for pieces.py, which cuts them out of wood."""
import json
import math
import sys
import cv2
import numpy as np


def _p(im, pts, k, col=255):
    cv2.fillPoly(im, [np.int32(np.round(np.array(pts, float) * k))], col, cv2.LINE_AA)


def _c(im, x, y, r, k, col=255, t=-1):
    cv2.circle(im, (int(round(x * k)), int(round(y * k))), int(round(r * k)), col, -1 if t < 0 else int(round(t * k)), cv2.LINE_AA)


def _l(im, pts, w, k, col=255, close=False):
    cv2.polylines(im, [np.int32(np.round(np.array(pts, float) * k))], close, col, int(round(w * k)), cv2.LINE_AA)


def draw(name, px):
    k = px / 100
    im = np.zeros((px, px), np.uint8)
    P, C, L = (lambda p, col=255: _p(im, p, k, col)), (lambda x, y, r, col=255, t=-1: _c(im, x, y, r, k, col, t)), (lambda p, w, col=255, close=False: _l(im, p, w, k, col, close))
    if name == "star":
        P([(50 + (47 if i % 2 == 0 else 20) * math.sin(i * math.pi / 5), 52 - (47 if i % 2 == 0 else 20) * math.cos(i * math.pi / 5)) for i in range(10)])
    elif name == "join":  # two of them
        for x, s in ((32, 1), (69, 1)):
            C(x, 27, 16)
            P([(x - 24, 90), (x - 21, 60), (x - 11, 49), (x + 11, 49), (x + 21, 60), (x + 24, 90)])
        L([(50, 40), (50, 96)], 5, 0)
    elif name == "load":  # a chest
        P([(8, 46), (12, 26), (24, 16), (76, 16), (88, 26), (92, 46)])
        P([(8, 53), (92, 53), (92, 88), (8, 88)])
        P([(40, 40), (60, 40), (60, 66), (40, 66)], 0)
        P([(44, 44), (56, 44), (56, 61), (44, 61)])
    elif name == "replays":  # an hourglass
        P([(16, 6), (84, 6), (84, 17), (16, 17)])
        P([(16, 83), (84, 83), (84, 94), (16, 94)])
        P([(24, 22), (76, 22), (74, 34), (54, 50), (74, 66), (76, 78), (24, 78), (26, 66), (46, 50), (26, 34)])
        P([(36, 28), (64, 28), (62, 33), (38, 33)], 0)
        P([(50, 56), (63, 67), (37, 67)], 0)
    elif name == "editor":  # a pair of compasses
        C(50, 14, 11)
        L([(47, 20), (22, 92)], 10)
        L([(53, 20), (78, 92)], 10)
        L([(33, 58), (67, 58)], 8)
    elif name == "panel":  # a page with its list
        P([(6, 10), (94, 10), (94, 90), (6, 90)])
        P([(14, 30), (38, 30), (38, 82), (14, 82)], 0)
        P([(46, 30), (86, 30), (86, 82), (46, 82)], 0)
        for y in (40, 56, 72):
            L([(53, y), (79, y)], 7)
    elif name == "maps":  # a folded map
        P([(6, 22), (34, 10), (34, 78), (6, 90)])
        P([(39, 10), (62, 22), (62, 90), (39, 78)])
        P([(67, 22), (94, 10), (94, 78), (67, 90)])
        L([(46, 62), (54, 70)], 6, 0)
        L([(54, 62), (46, 70)], 6, 0)
    elif name == "minds":  # a jointed wooden man
        C(50, 17, 14)
        P([(36, 36), (64, 36), (60, 62), (40, 62)])
        for s in (-1, 1):
            L([(50 + s * 19, 40), (50 + s * 30, 56)], 9)
            C(50 + s * 32, 60, 6)
            L([(50 + s * 32, 64), (50 + s * 27, 78)], 8)
            L([(50 + s * 7, 68), (50 + s * 11, 94)], 10)
    elif name == "options":  # hammer and pliers: here a wheel with teeth
        for i in range(8):
            a = i * math.pi / 4
            L([(50, 50), (50 + 42 * math.cos(a), 50 + 42 * math.sin(a))], 15)
        C(50, 50, 32)
        C(50, 50, 14, 0)
    elif name == "honours":  # a cup
        P([(26, 10), (74, 10), (71, 42), (60, 56), (55, 60), (55, 74), (72, 82), (72, 91), (28, 91), (28, 82), (45, 74), (45, 60), (40, 56), (29, 42)])
        L([(27, 18), (10, 18), (13, 36), (32, 46)], 7)
        L([(73, 18), (90, 18), (87, 36), (68, 46)], 7)
    elif name == "library":  # four game boxes on a shelf
        for x, h in ((10, 66), (31, 74), (52, 62)):
            P([(x, 84 - h), (x + 17, 84 - h), (x + 17, 84), (x, 84)])
        P([(72, 27), (87, 21), (98, 80), (82, 84)])
        P([(4, 88), (98, 88), (98, 95), (4, 95)])
    elif name == "thanks":  # a heart
        C(30, 34, 22)
        C(70, 34, 22)
        P([(11, 46), (89, 46), (50, 92)])
        P([(20, 40), (80, 40), (84, 52), (50, 88), (16, 52)])
    elif name == "quit":  # a door that stands open
        P([(18, 6), (82, 6), (82, 94), (70, 94), (70, 17), (30, 17), (30, 94), (18, 94)])
        P([(34, 20), (58, 30), (58, 99), (34, 92)])
        C(52, 62, 4, 0)
    elif name == "plus":
        P([(40, 10), (60, 10), (60, 40), (90, 40), (90, 60), (60, 60), (60, 90), (40, 90), (40, 60), (10, 60), (10, 40), (40, 40)])
    elif name == "search":
        C(42, 42, 26, 255, 11)
        L([(62, 62), (88, 88)], 14)
    elif name == "left":
        L([(64, 14), (30, 50), (64, 86)], 15)
    elif name == "right":
        L([(36, 14), (70, 50), (36, 86)], 15)
    elif name == "check":
        L([(14, 54), (40, 80), (88, 22)], 17)
    elif name == "play":
        P([(24, 8), (88, 50), (24, 92)])
    elif name == "more":
        for x in (18, 50, 82):
            C(x, 50, 12)
    elif name == "picture":
        L([(8, 16), (92, 16), (92, 84), (8, 84)], 8, 255, True)
        P([(14, 78), (38, 42), (54, 62), (66, 48), (88, 78)])
        C(68, 32, 7)
    elif name == "sound":  # a horn
        P([(8, 58), (20, 46), (52, 38), (78, 12), (90, 88), (60, 62), (26, 66), (14, 72)])
    elif name == "play2":  # a flag on its pole
        L([(26, 6), (26, 96)], 10)
        P([(32, 10), (90, 24), (32, 56)])
    elif name == "rules":  # scales
        L([(50, 8), (50, 90)], 8)
        L([(14, 24), (86, 24)], 8)
        L([(28, 92), (72, 92)], 9)
        for x in (18, 82):
            P([(x - 17, 54), (x + 17, 54), (x + 9, 68), (x - 9, 68)])
            L([(x, 24), (x - 14, 54)], 4)
            L([(x, 24), (x + 14, 54)], 4)
    elif name == "keys":
        P([(6, 26), (94, 26), (94, 78), (6, 78)])
        for yy, xs in ((38, (18, 34, 50, 66, 82)), (52, (18, 34, 50, 66, 82))):
            for x in xs:
                P([(x - 4, yy - 4), (x + 4, yy - 4), (x + 4, yy + 4), (x - 4, yy + 4)], 0)
        P([(30, 63), (70, 63), (70, 70), (30, 70)], 0)
    elif name == "mouse":
        cv2.ellipse(im, (int(50 * k), int(54 * k)), (int(29 * k), int(42 * k)), 0, 0, 360, 255, -1, cv2.LINE_AA)
        L([(20, 46), (80, 46)], 6, 0)
        L([(50, 10), (50, 46)], 6, 0)
    elif name == "pad":  # a controller
        P([(24, 24), (76, 24), (90, 40), (98, 78), (86, 84), (68, 64), (32, 64), (14, 84), (2, 78), (10, 40)])
        C(24, 40, 16)
        C(76, 40, 16)
        L([(28, 34), (28, 52)], 6, 0)
        L([(19, 43), (37, 43)], 6, 0)
        C(68, 48, 5, 0)
        C(78, 38, 5, 0)
    elif name == "finger":
        L([(42, 16), (42, 60)], 15)
        P([(20, 58), (34, 54), (34, 44), (50, 44), (50, 50), (84, 54), (82, 84), (74, 96), (42, 96)])
    elif name == "net":
        C(50, 50, 40, 255, 8)
        cv2.ellipse(im, (int(50 * k), int(50 * k)), (int(18 * k), int(40 * k)), 0, 0, 360, 255, int(7 * k), cv2.LINE_AA)
        L([(12, 50), (88, 50)], 7)
    elif name == "reset":
        cv2.ellipse(im, (int(50 * k), int(52 * k)), (int(32 * k), int(32 * k)), 0, -60, 220, 255, int(12 * k), cv2.LINE_AA)
        P([(38, 2), (70, 20), (40, 42)])
    elif name == "campaigns":  # a ship
        P([(6, 66), (94, 66), (80, 90), (20, 90)])
        L([(50, 6), (50, 68)], 6)
        P([(18, 16), (46, 12), (46, 56), (14, 56), (24, 36)])
        P([(54, 12), (82, 16), (90, 36), (86, 56), (54, 56)])
    elif name == "free":  # a house
        P([(50, 8), (96, 48), (84, 48), (84, 92), (16, 92), (16, 48), (4, 48)])
        P([(42, 62), (58, 62), (58, 92), (42, 92)], 0)
        P([(66, 14), (78, 14), (78, 34), (66, 24)])
    elif name == "ranked":  # a shield before two swords
        for s in (-1, 1):
            L([(50 - s * 34, 92), (50 + s * 40, 10)], 9)
            L([(50 - s * 36, 70), (50 - s * 14, 88)], 7)
        P([(24, 22), (50, 14), (76, 22), (74, 56), (50, 84), (26, 56)], 0)
        P([(29, 27), (50, 20), (71, 27), (69, 53), (50, 77), (31, 53)])
    elif name == "online":  # a globe
        C(50, 50, 40, 255, 9)
        cv2.ellipse(im, (int(50 * k), int(50 * k)), (int(18 * k), int(40 * k)), 0, 0, 360, 255, int(8 * k), cv2.LINE_AA)
        L([(12, 50), (88, 50)], 8)
    elif name == "people":  # three of them
        for x, y, r in ((22, 34, 11), (78, 34, 11)):
            C(x, y, r)
            P([(x - 18, 86), (x - 15, 58), (x - 8, 50), (x + 8, 50), (x + 15, 58), (x + 18, 86)])
        P([(27, 98), (31, 50), (41, 40), (59, 40), (69, 50), (73, 98)], 0)
        C(50, 22, 18, 0)
        C(50, 21, 14)
        P([(31, 94), (35, 54), (43, 44), (57, 44), (65, 54), (69, 94)])
    elif name == "generator":  # a die
        P([(50, 4), (92, 26), (92, 72), (50, 96), (8, 72), (8, 26)])
        L([(12, 28), (50, 49), (88, 28)], 5, 0)
        L([(50, 49), (50, 92)], 5, 0)
        for x, y in ((50, 26), (22, 48), (36, 74), (63, 72), (80, 47)):
            C(x, y, 5.5, 0)
    elif name == "news":  # a letter
        P([(6, 22), (94, 22), (94, 82), (6, 82)])
        L([(8, 25), (50, 60), (92, 25)], 7, 0)
    elif name == "files":  # a folder
        P([(6, 18), (40, 18), (50, 30), (94, 30), (94, 86), (6, 86)])
        L([(8, 42), (92, 42)], 5, 0)
    elif name == "presets":  # three sliders
        for y, x in ((22, 66), (50, 30), (78, 56)):
            L([(8, y), (92, y)], 8)
            C(x, y, 14)
    elif name == "result":  # a flag on a hill
        L([(34, 6), (34, 84)], 8)
        P([(40, 8), (92, 24), (40, 46)])
        P([(6, 94), (24, 78), (50, 72), (76, 78), (94, 94)])
    elif name == "loading":  # a hammer
        P([(14, 14), (66, 14), (84, 34), (66, 40), (14, 40)])
        P([(34, 44), (50, 44), (54, 94), (30, 94)])
    return im


NAMES = ("campaigns", "free", "ranked", "online", "load", "replays", "people", "editor", "maps", "minds", "generator", "news", "files", "options", "presets", "numbers", "controls", "honours", "library", "thanks", "result", "loading")
SAME = dict(numbers="rules", controls="keys")


def outlines(name, px=800):
    im = (draw(SAME.get(name, name), px) > 127).astype(np.uint8)
    lines, _ = cv2.findContours(np.pad(im, 2), cv2.RETR_CCOMP, cv2.CHAIN_APPROX_NONE)
    lines = [cv2.approxPolyDP(q, 1.6, True)[:, 0] for q in lines if cv2.contourArea(q) > 300]
    return [[(round(float(x - 2) / px, 4), round(float(y - 2) / px, 4)) for x, y in q] for q in lines if len(q) > 2]


if __name__ == "__main__":
    json.dump({n: outlines(n) for n in NAMES}, open(sys.argv[1], "w"))
