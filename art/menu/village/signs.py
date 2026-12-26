# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Sign boards as pictures with alpha, to be cut in nine: blender -b --python signs.py -- OUTDIR [samples]
Each is a board that faces us; light from the upper left; what it throws on the grass is drawn by the page."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from houses import *

OUT = sys.argv[sys.argv.index("--") + 1]
SAMPLES = int(sys.argv[-1]) if sys.argv[-1].isdigit() else 24


def flat(name, w, h, build_, scale=1.0, margin=14):
    """Seen from the front; x to the right, z up, 0,0 the lower left corner of the plate."""
    fresh()
    tribe(four.roman)
    kit.seed(4)
    material("paint_", [(176, 158, 120), (222, 208, 174), (240, 230, 202)], (.45, .45, .035), 6, (.25, .7), .35, .85, crevice=.4)
    material("night_", [(24, 34, 46), (38, 52, 68), (60, 78, 96)], (.45, .45, .035), 6, (.25, .7), .35, .7, crevice=.4)
    material("red_", [(120, 18, 14), (176, 32, 24), (212, 62, 44)], (.45, .45, .035), 6, (.25, .7), .35, .7, crevice=.4)
    material("dark_", [(44, 24, 12), (82, 48, 24), (124, 78, 42)], (.5, .5, .05), 6, (.25, .7), .6, .8, crevice=.6)
    material("honey_", [(206, 146, 44), (242, 190, 82), (252, 216, 128)], (.45, .45, .035), 6, (.25, .7), .35, .85, crevice=.4)
    material("paper_", [(222, 200, 152), (240, 224, 184), (248, 238, 208)], (.03, .03, .03), 7, (.25, .75), .12, .9, crevice=.15)
    material("green_", [(58, 92, 30), (84, 124, 42), (112, 154, 62)], (.45, .45, .035), 6, (.25, .7), .3, .7, crevice=.4)
    material("bronze", [(112, 70, 24), (164, 108, 44), (206, 150, 76)], (.12, .12, .12), 3, (.1, .9), .08, .38, .55, crevice=.8)
    build_(w, h)
    col = bpy.context.scene.collection
    flush(col)
    W, H = w + 2 * margin, h + 2 * margin
    cam = bpy.data.cameras.new("c"); cam.type, cam.ortho_scale, cam.clip_end = "ORTHO", max(W, H), 3000
    o = bpy.data.objects.new("c", cam); col.objects.link(o)
    o.location, o.rotation_euler = (w / 2, -900, h / 2), (math.radians(90), 0, 0)
    bpy.context.scene.camera = o
    light((.62, .74, -.86), 2.7, (1, .95, .86), .5, (.86, .92, 1.0), 6)
    render(f"{OUT}/{name}.png", int(W * scale), int(H * scale), SAMPLES, transparent=True)


def boards_(mat, w, h, n, y=0, thick=5, tints=None, ragged=2.5, x0=0):
    for i in range(n):
        a, b = r(-ragged, ragged), r(-ragged, ragged)
        box(mat, (x0 + a, y, h * i / n + .25), (0, thick, 0), (0, 0, h / n - .5), (w - a + b, 0, 0), 1.5, .25, tint=rnd.choice(tints or [(1, 1, 1), (.96, .95, .93), (1.03, 1.02, 1.0)]), vary=.03)


def nails(pts):
    for x, z in pts:
        rock("iron", (x, -1.2, z), (2.1, 1.4, 2.1), 1, 0, vary=.1)


def big(paint, frame="dark_"):
    """A thick board in a frame of timber with iron corners."""
    def f(w, h):
        core("dark", 4, 5, w - 4, 8, 3, h - 3)
        AT.append(Matrix.Translation((0, 0, 4)))
        boards_(paint, w - 10, h - 8, 3, 2, 5, x0=5, ragged=0)
        AT.pop()
        for z in (0, h - 8):
            box(frame, (-3, -3, z), (0, 9, 0), (0, 0, 8), (w + 6, 0, 0), 1.8, .3, vary=.05)
        for x in (0, w - 8):
            box(frame, (x, -2, 1), (8, 0, 0), (0, 8, 0), (0, 0, h - 2), 1.6, .3, vary=.05)
        for x, s in ((0, 1), (w, -1)):
            for z, t in ((0, 1), (h, -1)):
                box("gilt" if frame == "gilt" else "iron", (x - s * 2, -4.6, z - t * 2), (s * 19, 0, 0), (0, 2, 0), (0, 0, t * 5.4), .7, .1, vary=.05)
                box("gilt" if frame == "gilt" else "iron", (x - s * 2, -4.6, z - t * 2), (s * 5.4, 0, 0), (0, 2, 0), (0, 0, t * 19), .7, .1, vary=.05)
                rock("iron", (x + s * 1.2, -5.2, z + t * 1.2), (2.4, 1.6, 2.4), 1, 0, tint=(1.4, 1.4, 1.4), vary=0)
                rock("iron", (x + s * 13, -5.2, z + t * .8), (1.7, 1.2, 1.7), 1, 0, tint=(1.4, 1.4, 1.4), vary=0)
    return f


def small(paint):
    """One plank, hewn at the ends, two nails."""
    def f(w, h):
        boards_(paint, w, h, 1, 0, 6, ragged=2.2)
        for x in (3, w - 9):
            box("dark_", (x, -2.4, -3), (6, 0, 0), (0, 3, 0), (0, 0, h + 6), 1.0, .2, vary=.05)
        nails([(6, 6), (6, h - 6), (w - 6, 6), (w - 6, h - 6)])
    return f


def post(w, h):
    box("dark_", (0, 0, 0), (w, 0, 0), (0, w, 0), (0, 0, h), 1.6, .3, vary=.05)


def switch(on):
    """An iron slot with a wooden peg that is pushed to the other side."""
    def f(w, h):
        box("iron", (0, 2, 0), (w, 0, 0), (0, 5, 0), (0, 0, h), 3, .1, vary=0, tint=(.55, .57, .62))
        box("green_" if on else "night_", (6, 1.0, 6), (0, 2, 0), (0, 0, h - 12), (w - 12, 0, 0), 2, 0, vary=0)
        x = w - h / 2 if on else h / 2
        AT.append(Matrix.Translation((x, 2, h / 2)) @ Matrix.Rotation(math.radians(90), 4, "X"))
        lathe("cut", [(h * .40, 0), (h * .42, 6), (h * .38, 10), (h * .30, 11.4), (.1, 11.6)], 40, vary=0)
        lathe("bronze", [(h * .43, 2), (h * .45, 3), (h * .45, 5.6), (h * .43, 6.6)], 40, vary=0)
        AT.pop()
        nails([(4, 4), (4, h - 4), (w - 4, 4), (w - 4, h - 4)])
    return f


def knob(w, h):
    AT.append(Matrix.Translation((w / 2, 2, h / 2)) @ Matrix.Rotation(math.radians(90), 4, "X"))
    lathe("bronze", [(w * .48, 0), (w * .5, 3), (w * .46, 6), (w * .36, 7), (w * .33, 6), (w * .28, 9), (.1, 10)], 44, vary=0)
    AT.pop()


def rail(w, h):
    box("iron", (0, 2, 0), (w, 0, 0), (0, 4, 0), (0, 0, h), 2, .1, vary=0, tint=(.6, .62, .66))
    box("dark", (4, 1.6, h * .3), (w - 8, 0, 0), (0, 1, 0), (0, 0, h * .4), 1, 0, vary=0)


def choice(w, h):
    box("dark_", (0, 2, 0), (0, 5, 0), (0, 0, h), (w, 0, 0), 2.4, .1, vary=0)
    box("paint_", (40, .4, 5), (0, 3, 0), (0, 0, h - 10), (w - 80, 0, 0), 1.4, .1, vary=0)
    for x, s in ((20, -1), (w - 20, 1)):
        AT.append(Matrix.Translation((x, 1, h / 2)) @ Matrix.Rotation(math.radians(90), 4, "X"))
        lathe("bronze", [(15, 0), (15.4, 3), (14, 5), (.1, 5.4)], 36, vary=0)
        AT.pop()
        piece("dark", [(x - s * 4, -5, h / 2 - 7), (x - s * 4, -5, h / 2 + 7), (x + s * 6.4, -5, h / 2)], [(0, 1, 2) if s < 0 else (0, 2, 1)], vary=0)


def panel(w, h):
    """The board a page is written on: long planks between two posts, iron at the corners."""
    core("dark", 4, 6, w - 4, 9, 4, h - 4)
    boards_("paint_", w - 12, h - 8, max(1, round(h / 74)), 3, 4, [(.95, .945, .93), (.93, .925, .91), (.965, .96, .95)], 0, 6)
    for z in (-4, h - 8):
        box("dark_", (-6, -4, z), (0, 10, 0), (0, 0, 12), (w + 12, 0, 0), 2.4, .3, vary=.05)
    for x in (-3, w - 9):
        box("dark_", (x, -3, 2), (12, 0, 0), (0, 9, 0), (0, 0, h - 4), 2.2, .3, vary=.05)
    for x, s in ((-3, 1), (w + 3, -1)):
        for z, t in ((-3, 1), (h + 3, -1)):
            box("iron", (x - s * 3, -6, z - t * 3), (s * 30, 0, 0), (0, 2.4, 0), (0, 0, t * 13), .9, .1, vary=.05)
            for e in (5, 20):
                rock("iron", (x + s * e, -7, z + t * 3.4), (2.5, 1.7, 2.5), 1, 0, tint=(1.4, 1.4, 1.4), vary=0)


def wall(w, h):
    """What the lines of a list lie on: dark planks in a frame of timber, iron at the corners."""
    core("dark", 4, 6, w - 4, 9, 4, h - 4)
    boards_("dark_", w - 12, h - 8, max(1, round(h / 92)), 3, 4, [(.62, .58, .55), (.58, .54, .51), (.66, .62, .585)], 0, 6)
    for z in (-4, h - 8):
        box("dark_", (-6, -4, z), (0, 10, 0), (0, 0, 12), (w + 12, 0, 0), 2.4, .3, vary=.05)
    for x in (-3, w - 9):
        box("dark_", (x, -3, 2), (12, 0, 0), (0, 9, 0), (0, 0, h - 4), 2.2, .3, vary=.05)
    for x, s in ((-3, 1), (w + 3, -1)):
        for z, t in ((-3, 1), (h + 3, -1)):
            box("iron", (x - s * 3, -6, z - t * 3), (s * 30, 0, 0), (0, 2.4, 0), (0, 0, t * 13), .9, .1, vary=.05)
            for e in (5, 20):
                rock("iron", (x + s * e, -7, z + t * 3.4), (2.5, 1.7, 2.5), 1, 0, tint=(1.4, 1.4, 1.4), vary=0)


def plank(paint, tint=(1, 1, 1), wide=1):
    """A row: one plank without ends; its grain does not repeat for 1400 pixels."""
    def f(w, h):
        core("dark", -30, 4, w + 30, 6, -2, h + 2)
        box(paint, (-30, 0, .5), (0, 4, 0), (0, 0, h - 1), (w + 60, 0, 0), 1.6, .1, tint=tint, vary=0)
    return f


def ledge(paint, frame="dark_"):
    """A line of a list on a board of its own: a planed plank in a thin rim."""
    def f(w, h):
        box(frame, (0, 1.4, 0), (0, 5, 0), (0, 0, h), (w, 0, 0), 2.2, .1, vary=0)
        box(paint, (2.6, 0, 2.6), (0, 4, 0), (0, 0, h - 5.2), (w - 5.2, 0, 0), 1.4, .1, vary=0)
    return f


def slip(paint):
    """A plain button: a planed board with two nails."""
    def f(w, h):
        box(paint, (0, 0, 0), (0, 6, 0), (0, 0, h), (w, 0, 0), 2.6, .2, vary=0)
        nails([(7, h / 2), (w - 7, h / 2)])
    return f


def card(paint, frame):
    """A framed little picture: only the frame and the board below; the picture is laid into it."""
    def f(w, h):
        box(paint, (3, 2, 3), (0, 4, 0), (0, 0, h - 6), (w - 6, 0, 0), .8, .1, vary=0)
        for z in (0, h - 7):
            box(frame, (-2, -2, z), (0, 7, 0), (0, 0, 7), (w + 4, 0, 0), 1.6, .2, vary=.05)
        for x in (0, w - 7):
            box(frame, (x, -1, 1), (7, 0, 0), (0, 6, 0), (0, 0, h - 2), 1.5, .2, vary=.05)
        nails([(3.5, 3.5), (3.5, h - 3.5), (w - 3.5, 3.5), (w - 3.5, h - 3.5)])
    return f


def sheet_(w, h):
    """Paper that is nailed on, its edge a little torn."""
    n = 60
    pts = []
    for (ax, az), (bx, bz) in (((0, 0), (w, 0)), ((w, 0), (w, h)), ((w, h), (0, h)), ((0, h), (0, 0))):
        for i in range(n):
            t = i / n
            nx, nz = (bz - az), -(bx - ax)
            k = (noise.noise(((ax + (bx - ax) * t) * .06, (az + (bz - az) * t) * .06, 3)) * 2.4 + r(-.5, .5)) / max(w, h)
            pts.append(V((ax + (bx - ax) * t + nx * k, 1.4 + 1.0 * noise.noise((t * 6, ax * .01, 1)), az + (bz - az) * t + nz * k)))
    c = V((w / 2, 1.2, h / 2))
    m = len(pts)
    inner = [c + (p - c) * .985 for p in pts]
    piece("paper_", pts + inner + [c], [(i, (i + 1) % m, m + (i + 1) % m, m + i) for i in range(m)] + [(m + i, m + (i + 1) % m, 2 * m) for i in range(m)], [V((1, 0, 0)), V((0, 1, 0)), V((0, 0, 1))], V((0, 0, 0)), vary=0)
    nails([(9, 9), (w - 9, 9), (9, h - 9), (w - 9, h - 9)])


def groove(w, h):
    """A field to write in: cut into the wood."""
    box("dark_", (0, 0, 0), (0, 5, 0), (0, 0, h), (w, 0, 0), 2.6, .1, vary=0, tint=(.9, .85, .8))
    box("dark", (5, -.6, 5), (w - 10, 0, 0), (0, 2, 0), (0, 0, h - 10), 1.4, 0, vary=0)


def bubble(w, h):
    """Slate for small hints."""
    box("night_", (0, 0, 0), (0, 5, 0), (0, 0, h), (w, 0, 0), 5, .2, vary=0, tint=(.7, .72, .78))


def frame_(w, h):
    """Around a picture that the page lays under it: the middle is open."""
    for z in (0, h - 8):
        box("dark_", (-1, -2, z), (0, 7, 0), (0, 0, 8), (w + 2, 0, 0), 1.8, .2, vary=.05)
    for x in (0, w - 8):
        box("dark_", (x, -1, 1), (8, 0, 0), (0, 6, 0), (0, 0, h - 2), 1.7, .2, vary=.05)
    nails([(4, 4), (4, h - 4), (w - 4, 4), (w - 4, h - 4)])


def seal(w, h):
    """A round of dark wood with a rim, for a few letters or a sign."""
    AT.append(Matrix.Translation((w / 2, 2, h / 2)) @ Matrix.Rotation(math.radians(90), 4, "X"))
    lathe("bronze", [(w * .46, 0), (w * .5, 2.4), (w * .47, 4.4), (w * .42, 4.6)], 48, vary=0)
    lathe("night_", [(w * .43, 1), (w * .43, 3), (.1, 3.2)], 48, vary=0)
    AT.pop()


def plain(w, h):
    """What a card without a picture shows."""
    box("night_", (-20, 0, -20), (0, 4, 0), (0, 0, h + 40), (w + 40, 0, 0), .5, 0, vary=0, tint=(1.2, 1.15, 1.05))


def disc_(w, h):
    """A ground for the colour of a person: it is tinted by the page."""
    AT.append(Matrix.Translation((w / 2, 2, h / 2)) @ Matrix.Rotation(math.radians(90), 4, "X"))
    lathe("lime", [(w * .44, 0), (w * .46, 2), (w * .44, 4), (.1, 5)], 44, vary=0, tint=(1.3, 1.3, 1.3))
    AT.pop()


ALL = dict(big=(big("paint_"), 300, 92), big_red=(big("red_"), 300, 92), big_gold=(big("paint_", "gilt"), 300, 92), big_gold_red=(big("red_", "gilt"), 300, 92), small=(small("paint_"), 200, 46), small_red=(small("red_"), 200, 46),
           small_dark=(small("night_"), 200, 46), post=(post, 9, 90), on=(switch(True), 96, 46), off=(switch(False), 96, 46), knob=(knob, 46, 46), rail=(rail, 260, 22), choice=(choice, 320, 50),
           panel=(panel, 700, 460), plank0=(plank("paint_"), 700, 48), plank1=(plank("paint_", (.965, .955, .94)), 700, 48), plank2=(plank("paint_", (1.03, 1.02, 1.0)), 700, 48), plank3=(plank("paint_", (.985, .965, .935)), 700, 48),
           plank_gold=(plank("paint_", (1.12, .90, .46)), 700, 48), plank_red=(plank("red_"), 700, 48), ledge=(ledge("paint_"), 700, 48), ledge_gold=(ledge("honey_"), 700, 48), ledge_red=(ledge("red_"), 700, 48), wall=(wall, 700, 460), slip=(slip("paint_"), 220, 44), slip_gold=(slip("honey_"), 220, 44), slip_red=(slip("red_"), 220, 44),
           card=(card("paint_", "dark_"), 200, 190), card_gold=(card("honey_", "gilt"), 200, 190), card_red=(card("red_", "dark_"), 200, 190), sheet=(sheet_, 420, 320), groove=(groove, 240, 44), bubble=(bubble, 200, 60), frame=(frame_, 240, 160), seal=(seal, 46, 46), plain=(plain, 120, 80))
only = next((k[5:].split(",") for k in sys.argv if k.startswith("only=")), None)
for n, (f, w, h) in ALL.items():
    n = n.replace("_", "-")
    if not only or n in only:
        flat(n, w, h, f, 2.0, margin=0 if n.startswith("pla") else 4 if n.startswith("ledge") else 14)
        print("made", n, flush=True)
