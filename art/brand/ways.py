# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The small pictures of the setup, from the same people and things as the banner (brand.py):
blender -b --python ways.py -- WHAT OUT.png [percent] [samples]
WHAT: install (a house and who builds it), portable (everything on one cart), start (somebody waves), update (new boards for
the house), remove (all is carried away), walk (twelve steps of a carrier with a plank, in a row)."""
import os
import sys

sys.path.insert(0, os.environ.get("BRAND") or os.path.dirname(os.path.abspath(__file__)))
from brand import *

W, H = 512, 320


def clear():
    four.common()
    base.extra()
    kit.PILES.clear()


def patch(wide=100, road=((-150, -34), (150, -40)), seed=3, tufts=60):
    """A round piece of land with a road, and the grass on it."""
    none = lambda X, Y: np.zeros(X.shape)
    disc_of(wide, V((0, 0, 0)), dict(road=road_field([(list(road), 22)], []), sand=none, rock=none), ground_material(), 2.0)
    p, dice = plants(), random.Random(seed)
    for _ in range(tufts):
        x, a = dice.uniform(-wide, wide), dice.uniform(-wide, wide)
        if math.hypot(x, a) < wide - 6 and not -62 < a < -14:
            col = dice.choice(p["tufts"] if dice.random() < .85 else p["flowers"])
            put(col, P(x, a), dice.uniform(0, 360), dice.uniform(.6, 1.0))
    return p


def look_at(up=38, scale=1.9):
    v = View(W, H, scale)
    v.camera()
    bpy.context.scene.camera.matrix_world.translation += UP * up
    lamp(P(-50, -60, 60), 60000, (1, .66, .3), 6)
    base.light(**dict(DUSK, travel=(.85, -.6, -.9), sun=4.4, sun_color=(1, .80, .56), sky=1.05, sky_color=(.80, .80, .95)))


def firs(p, *where):
    for x, a, k in where:
        put(p["firs"][0], P(x, a), 40 * x, k)


def install():
    clear()
    p = patch()
    put(thing("cottage", cottage), P(-6, 10), 0, 1.0)
    put(thing("ladder", ladder, P(60, 14, 0), P(46, 22, 60)), P(0, 0))
    put(thing("boards", stacks, "boards", 0, 0), P(-66, -10), 20, 1.0)
    firs(p, (74, 34, .85), (-74, 26, .8), (-56, 48, .9))
    men(Flat, [(R4, "walk_plank", 4, 34, -44, 180, RED, 1.9), ("s3-roman-vehiclemaker", "work", 5, -34, -46, 200, RED, 1.9)])


def portable():
    clear()
    p = patch()
    cart_at(P(8, -34, .4), 180, RED, "roman", 2.1)
    put(thing("crates", stacks, "crates", 0, 0), P(66, 6), 30, 1.0)
    firs(p, (78, 36, .8), (-70, 34, .9), (-48, 54, .8))
    men(Flat, [(T4, "walk_coal", 3, -78, -40, 180, YELLOW, 1.9)])


def start():
    clear()
    p = patch()
    f = P(26, -30)
    put(thing("fire", __import__("camp").campfire, 2), f, size=1.35)
    lamp(f + UP * 20 + FRONT * 8, 200000, (1, .5, .16), 6)
    firs(p, (70, 36, .95), (-72, 30, .85), (44, 56, .85))
    men(Flat, [(R4, WAVE, 0, -22, -40, 110, RED, 2.5), (M4, WAVE, 0, -58, -22, 80, GREEN, 2.2)])
    posed(VK, "sitf", seated, P(66, -34, 6), 190, BLUE, 2.1)


def update():
    clear()
    p = patch()
    put(thing("cottage", cottage), P(12, 12), 0, 1.0)
    put(thing("scaffold", scaffold, -58, -14, 4, (26, 50), 16), P(0, 0))
    man(R4, "walk_plank", 4, P(-36, -2, 51), 160, RED, 1.7)
    put(thing("boards", stacks, "boards", 0, 0), P(70, -14), 20, 1.0)
    firs(p, (76, 36, .85), (-66, 44, .8))
    men(Flat, [("s3-roman-vehiclemaker", "work", 5, 44, -46, 200, RED, 1.9), (T4, "walk_coal", 3, -40, -46, 0, YELLOW, 1.9)])


def remove():
    clear()
    p = patch()
    put(thing("crates", stacks, "crates", 0, 0), P(38, -6), 30, 1.35)
    put(thing("casks", stacks, "casks", 0, 0), P(0, 6), 0, 1.2)
    put(thing("logs", stacks, "logs", 0, 0), P(66, 22), 0, 1.0)
    firs(p, (76, 46, .85), (-64, 40, .9), (-40, 58, .8))
    men(Flat, [(R4, "walk_plank", 4, -52, -42, 180, RED, 1.9), (T4, "walk_coal", 3, -4, -44, 180, YELLOW, 1.9), (R4, WAVE, 0, 62, -40, 180, PURPLE, 1.9)])


class Flat:
    """For men(): the ground is flat."""
    at = staticmethod(lambda x, a: P(x, a, 0))


STEP = 76


def walk():
    """Every step in a cell of its own, seen from the side as everything in the village."""
    clear()
    for n in range(12):
        man(R4, "walk_plank", n, P((n - 5.5) * STEP, 0), 0, RED, 1.9)
    v = View(W2, H2, W2 / (12 * STEP))
    v.camera()
    bpy.context.scene.camera.matrix_world.translation += UP * 27
    base.light(**dict(DUSK, travel=(.75, -.8, -.85), sun=4.4, sun_color=(1, .80, .56), sky=1.0, sky_color=(.85, .82, .95)))


W2, H2 = 12 * 128, 128

if __name__ == "__main__":
    a = sys.argv[sys.argv.index("--") + 1:]
    fresh()
    dress.FRIENDLY[0] = True
    base.LAMP[0] = 6
    kit.seed(5)
    globals()[a[0]]()
    w, h = (W2, H2) if a[0] == "walk" else (W, H)
    if a[0] != "walk":
        look_at(*((38, 1.74) if a[0] in ("install", "update") else (23, 2.08)))
    base.render(a[1], w, h, int(a[3]) if len(a) > 3 else 12, int(a[2]) if len(a) > 2 else 100, True)
    print("rendered", a[0], flush=True)
