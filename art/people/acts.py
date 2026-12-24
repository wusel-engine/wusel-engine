# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""What people do besides walking: every function gives a list of (pose, what is to be seen with it) for the frames."""
import math
from figure import V, smooth
from moves import arm, blend, path, stand, start, swinging, walk


def cycle(n, f):
    """Frame 0 stands, the others walk."""
    return lambda b: [f(b, None)] + [f(b, i / (n - 1)) for i in range(n - 1)]


def going(n, hands=None, see=None, **more):
    """Walking with something: hands(b, t) gives the pose of the arms."""
    def f(b, t):
        u = None if t is None else start(b, t)
        h = hands(b, u) if hands else {}
        p = stand(b, **h) if t is None else walk(b, u, hands=h, **more)
        return p, dict(see or {}, t=t)
    return cycle(n, f)


def shot(n, keys, see):
    """Once from the first key to the last: keys = (time, pose as a function of the build), see(t) = what is to be seen."""
    return lambda b: [(path([(t, k(b)) for t, k in keys], i / (n - 1)), see(i / (n - 1))) for i in range(n)]


def round_(n, keys, see):
    """The same for something that repeats: the last frame comes before the first one."""
    return lambda b: [(path([(t, k(b)) for t, k in keys], i / n), see(i / n)) for i in range(n)]


BOTH = dict(handL=(5.8, 2.3, -4.2), handR=(5.8, -2.3, -4.2), elbowL=(-.6, 1, -.5), elbowR=(-.6, -1, -.5))


def in_front(b, t):
    """Both hands hold something before the belly."""
    return BOTH


def bow_down(b, deep=1.0, x=7.5, z=3.0, wide=2.6, **more):
    h = dict(root=(-3.0 * deep, 0, -2.6 * deep), lean=34 * deep, bend=36 * deep, nod=-18 * deep, footL=(.8, b["apart"] + .9, 0, 0, 10), footR=(-.8, -b["apart"] - .9, 0, 0, -10),
             handL=("world", x, wide, z), handR=("world", x, -wide, z), elbowL=(-.6, 1, .1), elbowR=(-.6, -1, .1))
    return {**h, **more}


def take(n, good=None):
    """Bends down and comes up with something in both hands. (Backwards it puts it down.)"""
    up = (lambda b: stand(b, **BOTH)) if good else stand
    return shot(n, ((0, stand), (.45, bow_down), (.58, bow_down), (1, up)), lambda t: dict(load=good if t >= .5 else None, t=t))


# --- the alchemist

def mixing(n=24):
    """Pours one thing to another in a bowl; it hisses, and coloured smoke goes up."""
    low = lambda b: stand(b, lean=3, bend=6, nod=6, handL=(5.4, 2.0, -5.0), handR=(5.0, -5.0, -3.0), elbowR=(-.4, -1, -.6), elbowL=(-.6, 1, -.4))
    high = lambda b: stand(b, lean=4, bend=8, nod=10, twist=6, handL=(5.8, 1.8, -5.0), handR=(5.6, -2.6, 5.2), elbowR=(-.1, -1, -.1), elbowL=(-.6, 1, -.4))
    away = lambda b: stand(b, lean=-3, bend=-4, nod=-8, twist=12, handL=(7.0, 2.6, -4.2), handR=(2.6, -7.2, -1.0), elbowR=(-.4, -1, -.6), elbowL=(-.6, 1, -.4))
    swing = lambda k: lambda b: {**low(b), "twist": 7 * k, "handL": (5.6, 2.0 + 1.0 * k, -5.0)}

    def see(t):
        return dict(load="mix", t=t, tilt=smooth(.24, .32, t) * (1 - smooth(.50, .57, t)), pour=(t - .28) / .26, puff=(t - .44) / .5)
    return round_(n, ((0, low), (.10, swing(1)), (.18, swing(-1)), (.29, high), (.50, high), (.62, away), (.80, away), (1, low)), see)


GOODS = ("gems", "sulfur", "metals", "gold", "iron")


def alchemist(n):
    d = dict(walk=going(n), walk_flasks=going(n, lambda b, t: dict(handL=(5.4, 2.6, -4.6), handR=(5.0, -4.4, -2.4), elbowL=(-.6, 1, -.4), elbowR=(-.4, -1, -.6)), dict(load="mix", tilt=0, pour=-1, puff=-1)), mix=mixing(), take=take(7))
    for g in GOODS:
        d["walk_" + g] = going(n, in_front, dict(load=g))
        d["take_" + g] = take(7, g)
    return d


# --- the hunter

def bow_hand(b, t):
    """The left hand swings little, it has the bow; the right one swings freely."""
    c = 0 if t is None else math.cos(2 * math.pi * t)
    r = swinging(b, -1, t) if t is not None else arm(b, -1, -2, 22, b.get("out", 9))
    return dict(handL=arm(b, 1, 6 - 14 * c, 34, 14), handR=r)


def meat_hand(b, t):
    return {**bow_hand(b, t), "handR": (2.0, -4.4, 2.6), "elbowR": (.6, -1, -.8)}


def shooting(n=20):
    side = dict(root=(-.6, 0, -1.8), hips=-24, footL=(5.8, 3.4, 0, 0, 8), footR=(-5.8, -3.2, 0, 0, -44))
    rest = lambda b: stand(b, **{**bow_hand(b, None)})
    reach = lambda b: stand(b, hips=-10, twist=-10, nod=-4, handL=(5.6, 3.6, -3.6), handR=(-2.0, -4.0, 6.0), elbowR=(.3, -1, .8))
    nock = lambda b: stand(b, **{**side, "twist": -14, "lean": 12, "bend": 10, "nod": 8, "look": 26, "handL": (8.0, 3.0, -2.8), "handR": (4.6, .6, -2.6), "elbowR": (-.5, -1, -.2)})
    aim = lambda b: stand(b, **{**side, "twist": -50, "look": 66, "lean": -6, "handL": (3.6, 14.4, 1.4), "handR": (2.6, 9.6, 1.4), "elbowR": (-.6, -1, .15), "elbowL": (0, 0, -1)})
    full = lambda b: {**aim(b), "handR": (.9, 3.0, 1.8)}
    loose = lambda b: {**aim(b), "handR": (.0, -1.6, 1.6)}

    def see(t):
        return dict(load="shoot", t=t, stage="walk" if t < .06 or t > .97 else "low" if t < .4 else "up", arrow=.24 < t < .78, held=.34 < t < .78)
    return shot(n, ((0, rest), (.18, reach), (.25, reach), (.38, nock), (.52, aim), (.68, full), (.775, full), (.80, loose), (.88, loose), (1, rest)), see)


def skinning(n=8):
    """Kneels at the game."""
    down = lambda k: lambda b: bow_down(b, 1.0, 9.0 + k, 5.0 - k, 2.6, root=(-4.5, 0, -5.6), footR=(-6.5, -b["apart"] - 1, .4, 52, -8), footL=(2.6, b["apart"] + 1.0, 0, 0, 14))
    half = lambda b: blend(stand(b), down(0)(b), .5)
    return shot(n, ((0, half), (.25, down(0)), (.45, down(1.4)), (.65, down(-.6)), (.85, down(1)), (1, down(0))), lambda t: dict(load="game", t=t))


def shoulder_meat(n=8):
    """Takes the meat from the ground on the right shoulder; the bow stays in the left hand."""
    low = lambda b: bow_down(b, 1.0, 7.5, 3.4, handL=(3.0, 6.0, -8.0))
    up = lambda b: stand(b, **meat_hand(b, None))
    half = lambda b: {**blend(low(b), up(b), .55), "handR": ("world", 7.8, -3.2, 14)}
    return shot(n, ((0, stand), (.42, low), (.55, low), (.8, half), (1, up)), lambda t: dict(load="meat_lift" if t >= .5 else "bow", t=t, up=(t - .5) / .5))


def hunter(n):
    return dict(walk=going(n, bow_hand, dict(load="bow")), walk_meat=going(n, meat_hand, dict(load="meat")), take_meat=shoulder_meat(), take_game=skinning(), shoot=shooting())


# --- tools and weapons: a pose may say where the thing in the right hand points ("dir", in the frame of the chest) and
# the one in the left ("dirL")

def one_hand(at=(1.6, -6.0, -8.2), to=(.96, 0, -.28), left=None, **more):
    """The right hand carries something and keeps still, the left one swings (or carries, too)."""
    def f(b, t):
        c = 0 if t is None else math.cos(2 * math.pi * t)
        k = b["upper"] / 5.6
        h = dict(handR=(at[0] * k + .8 * c, at[1], at[2] * k), dir=to, **more)
        h["handL"] = arm(b, 1, 4, 22, b.get("out", 9)) if t is None else swinging(b, 1, t)
        if left:
            h.update(left)
        return h
    return f


HAMMER = one_hand((1.0, -5.8, -9.0), (.90, 0, -.42))


def shouldered(at=(3.4, -3.6, -1.9), to=(-.80, -.12, .62), **more):
    """A long tool lies over the right shoulder, the hand holds its foot before the chest."""
    return one_hand(at, to, elbowR=(-.2, -1, -.5), **more)


def hammering(n=8):
    hold = dict(handL=(6.6, 2.6, -3.8), elbowL=(-.5, 1, -.4))
    up = lambda b: stand(b, lean=-3, bend=-4, twist=-16, handR=(-.6, -5.4, 6.4), elbowR=(.1, -1, -.2), dir=(-.35, -.1, 1), **hold)
    hit = lambda b: stand(b, lean=9, bend=13, twist=10, nod=6, handR=(7.6, -1.6, -3.2), elbowR=(-.4, -1, .2), dir=(.75, .35, -.65), **hold)
    return round_(n, ((0, up), (.12, up), (.42, hit), (.56, hit), (1, up)), lambda t: dict(load="work", t=t))


def shovelling(n=13):
    low = lambda b: stand(b, root=(-1.6, 0, -2.4), lean=20, bend=26, nod=-10, footL=(4.0, b["apart"] + .8, 0, 0, 8), footR=(-3.6, -b["apart"] - .9, 0, 0, -20), handL=(6.6, 1.6, -7.2), handR=(2.4, -4.2, -3.8), dir=(.72, .18, -.52), elbowR=(-.8, -1, .4))
    push = lambda b: {**low(b), "root": (.4, 0, -3.2), "lean": 26, "dir": (.80, .16, -.50)}
    lift = lambda b: stand(b, root=(-.6, 0, -1.0), lean=6, bend=10, twist=14, footL=(4.0, b["apart"] + .8, 0, 0, 8), footR=(-3.6, -b["apart"] - .9, 0, 0, -20), handL=(7.6, 2.4, -4.6), handR=(1.8, -4.2, -4.2), dir=(.93, .30, .02), elbowR=(-.8, -1, .2))
    toss = lambda b: {**lift(b), "twist": 44, "dir": (.9, .34, .12)}
    return round_(n, ((0, low), (.20, push), (.45, lift), (.62, toss), (.72, toss), (1, low)), lambda t: dict(load="work", t=t, earth=.22 < t < .64))


def offering(n=14):
    """Holds a vessel before the chest and pours on the ground."""
    hold = lambda b: stand(b, handL=(6.2, 2.6, -2.6), handR=(6.2, -2.6, -2.6), tip=0, nod=2)
    high = lambda b: stand(b, handL=(7.4, 2.6, 2.4), handR=(7.4, -2.6, 2.4), tip=0, nod=-10, lean=-3)
    pour = lambda b: stand(b, lean=8, bend=12, nod=8, handL=(8.0, 2.5, -1.4), handR=(8.0, -2.5, -1.4), tip=1)
    return round_(n, ((0, hold), (.22, high), (.34, high), (.52, pour), (.80, pour), (1, hold)), lambda t: dict(load="offer", t=t, pour=(t - .48) / .40))


def digging_low(n=25):
    """Bent low, with short strokes and a look around."""
    base = lambda b: dict(root=(-3.4, 0, -4.6), lean=30, bend=34, nod=-16, footL=(3.4, b["apart"] + 1.0, 0, 0, 10), footR=(-4.4, -b["apart"] - 1.0, .3, 34, -14), handL=(6.0, 1.8, -5.0), elbowL=(-.6, 1, .1), elbowR=(-.4, -1, .5))
    back = lambda b: {**stand(b), **base(b), "handR": (3.6, -3.6, 1.0), "dir": (.5, .2, .85)}
    hit = lambda b: {**stand(b), **base(b), "lean": 33, "handR": (7.4, -1.2, -5.0), "dir": (.9, .25, -.35)}
    look = lambda k: lambda b: {**back(b), "nod": -34, "look": 42 * k, "bend": 26}
    return round_(n, ((0, back), (.09, hit), (.18, back), (.27, hit), (.36, back), (.48, look(1)), (.58, look(1)), (.70, look(-1)), (.78, back), (.87, hit), (1, back)), lambda t: dict(load="work", t=t))


SHIELD = dict(handL=(3.0, 6.4, -4.4), elbowL=(-.8, 1, -.3))
SWORD = one_hand((.6, -6.2, -8.6), (.93, 0, -.36), SHIELD)
FEET = dict(footL=(4.4, 3.4, 0, 0, 10), footR=(-4.0, -3.2, 0, 0, -34))


def striking(n=13):
    """With a sword behind a shield: over the head and down before him, on the right of the shield; the shield swings out of
    the way. (The blade goes on pointing where he looks: `check.py` watches that.)"""
    s = dict(elbowL=(-.5, 1, -.3), **FEET)
    guard = lambda b: stand(b, lean=4, twist=-8, handL=(4.6, 5.8, -2.6), handR=(4.4, -6.4, -2.2), dir=(.92, .06, .52), elbowR=(-.6, -1, -.2), **s)
    up = lambda b: stand(b, lean=-3, twist=-30, handL=(5.6, 5.0, -1.4), handR=(-1.2, -5.4, 6.8), dir=(-.72, .1, .72), elbowR=(0, -1, .2), **s)
    over = lambda b: stand(b, lean=5, bend=2, twist=-6, root=(.8, 0, -.2), handL=(3.2, 7.0, -2.6), handR=(4.6, -5.0, 5.8), dir=(.62, -.02, .80), elbowR=(-.1, -1, .2), **s)
    cut = lambda b: stand(b, lean=15, bend=8, twist=20, root=(1.6, 0, -.6), handL=(1.0, 7.4, -3.6), handR=(9.0, -4.4, -.4), dir=(.96, -.26, .02), elbowR=(-.4, -1, .1), **s)
    low = lambda b: stand(b, lean=16, bend=9, twist=22, root=(1.6, 0, -.8), handL=(1.0, 7.4, -3.8), handR=(7.4, -4.6, -4.4), dir=(.90, -.28, -.26), elbowR=(-.4, -1, .1), **s)
    return shot(n, ((0, guard), (.24, up), (.38, up), (.47, over), (.56, cut), (.68, low), (.76, low), (1, guard)), lambda t: dict(load="fight", t=t))


PIKE = one_hand((1.8, -5.4, -6.4), (1, -.02, -.02))


def thrusting(n=12):
    """With a pike held in both hands."""
    g = lambda b, x, r: stand(b, lean=6 + r, twist=-30, hips=-14, root=(r * .28, 0, -1.4 - r * .06), footL=(5.0 + r * .25, 3.2, 0, 0, 6), footR=(-5.0, -3.2, 0, 0, -44), handL=(5.6 + x * .8, 4.8 + x * .25, -4.2), handR=(-1.2 + x, -5.0 + x * .3, -4.8), elbowR=(-1, -.8, .1), dir=(.90, .55, .02))
    guard, back, out = (lambda b: g(b, 0, 0)), (lambda b: g(b, -2.0, -4)), (lambda b: g(b, 4.4, 14))
    return round_(n, ((0, guard), (.24, back), (.46, out), (.60, out), (1, guard)), lambda t: dict(load="fight", t=t, flame=(t - .40) / .3))


def slinging(n=25):
    """The sling turns above the head three times, then the stone flies."""
    s = dict(**FEET, handL=(6.4, 4.6, -1.0))
    turn_ = lambda b: stand(b, lean=0, twist=-18, handR=(.6, -4.6, 7.4), elbowR=(.1, -1, .1), whirl=1, **s)
    wind = lambda b: stand(b, lean=-5, twist=-40, handR=(-2.6, -5.0, 6.8), elbowR=(.0, -1, .1), whirl=1, **s)
    throw = lambda b: stand(b, lean=14, bend=6, twist=30, root=(1.4, 0, -.5), handR=(9.4, -1.6, 2.6), elbowR=(0, -1, .1), whirl=0, **s)
    down = lambda b: stand(b, lean=14, bend=10, twist=34, handR=(6.6, .8, -5.0), whirl=0, **s)
    load = lambda b: stand(b, nod=10, bend=6, handL=(5.6, .4, -4.2), handR=(5.0, -1.6, -3.4), whirl=0)
    return shot(n, ((0, load), (.12, load), (.24, turn_), (.60, turn_), (.68, wind), (.76, throw), (.86, down), (1, load)), lambda t: dict(load="sling", t=t))


def burning(n=25):
    """A lance that spits fire: set, burn, and shaken out."""
    g = lambda b, x, r, z=.04: stand(b, lean=8 + r, twist=-28, hips=-14, root=(r * .2, 0, -1.8), footL=(5.4, 3.2, 0, 0, 6), footR=(-5.0, -3.2, 0, 0, -44), handL=(6.4 + x * .8, 5.0, -3.4), handR=(-1.0 + x, -4.6, -4.4), elbowR=(-1, -.8, .1), dir=(.88, .54, z))
    guard, kick = (lambda b: g(b, 0, 0)), (lambda b: g(b, -1.4, -7, .08))
    sway = lambda k: lambda b: {**g(b, 1.4, 5), "twist": -28 + 9 * k}
    return shot(n, ((0, guard), (.16, sway(0)), (.28, kick), (.42, sway(1)), (.56, sway(-1)), (.70, sway(.6)), (.82, guard), (1, guard)), lambda t: dict(load="burn", t=t, flame=(t - .24) / .52))


NET = one_hand((3.0, -3.8, .8), left=dict(handL=(3.6, 6.4, -3.4), elbowL=(-.5, 1, -.3)), elbowR=(.2, -1, -1))


def netting(n=25):
    """The net turns above the head, opens and flies; then the next one comes off the shoulder."""
    s = dict(**FEET, handL=(2.6, 7.0, -2.6), elbowL=(-.5, 1, -.2))
    turn_ = lambda b: stand(b, twist=-16, handR=(1.0, -4.6, 7.8), elbowR=(.1, -1, .1), whirl=1, **s)
    wind = lambda b: stand(b, lean=-7, twist=-44, handR=(-3.4, -5.6, 5.4), elbowR=(-.1, -1, 0), whirl=1, **s)
    throw = lambda b: stand(b, lean=14, bend=6, twist=32, root=(1.6, 0, -.6), handR=(9.8, -1.4, 3.0), elbowR=(0, -1, .1), whirl=1, **s)
    down = lambda b: stand(b, lean=12, bend=8, twist=28, handR=(7.4, .4, -4.2), whirl=0, **s)
    load = lambda b: stand(b, twist=-6, handR=(3.0, -3.8, .8), elbowR=(.2, -1, -1), whirl=0, **s)
    return shot(n, ((0, load), (.10, load), (.24, turn_), (.48, turn_), (.57, wind), (.66, throw), (.80, down), (1, load)), lambda t: dict(load="cast", t=t))


STANDARD = one_hand((4.6, -8.2, -4.0), (.06, -.08, 1), elbowR=(-.5, -1, -.4))


def blessing(n=17):
    """Lifts the standard; what is hurt gets well."""
    low = lambda b: stand(b, handR=(7.6, -3.0, -3.8), handL=(6.6, .4, -6.8), dir=(.12, -.06, 1), elbowR=(-.5, -1, -.4))
    high = lambda b: stand(b, lean=-3, nod=-14, handR=(7.8, -1.8, 4.2), handL=(7.4, .8, .4), dir=(.14, 0, 1), elbowR=(-.3, -1, -.3))
    sway = lambda k: lambda b: {**high(b), "dir": (.14, .22 * k, 1), "twist": 7 * k}
    return round_(n, ((0, low), (.25, high), (.42, sway(1)), (.60, sway(-1)), (.76, high), (1, low)), lambda t: dict(load="bless", t=t, light=(t - .2) / .7))


def pole_fight(n=25):
    """Two strokes with the foot of the pole."""
    s = dict(**FEET, elbowR=(-.4, -1, .1))
    guard = lambda b: stand(b, handR=(3.6, -3.4, -1.2), handL=(6.0, 2.0, -4.8), dir=(-.35, -.35, .88), **s)
    back = lambda b: stand(b, lean=-5, twist=-34, handR=(1.0, -5.2, 1.6), handL=(5.2, 1.0, -2.6), dir=(-.7, -.45, .6), **s)
    out = lambda b: stand(b, lean=14, bend=6, twist=22, root=(1.6, 0, -.7), handR=(5.4, -3.8, 1.8), handL=(9.4, .6, -.8), dir=(-.86, -.1, .5), **s)
    return shot(n, ((0, guard), (.16, back), (.28, out), (.36, out), (.52, guard), (.64, back), (.76, out), (.84, out), (1, guard)), lambda t: dict(load="fight", t=t))


def planting(n=25):
    """Kneels, makes a hole, sets the plant, presses the earth."""
    k = lambda b, l, r, **m: {**stand(b), **dict(root=(-4.0, 0, -5.8), lean=26, bend=30, nod=-10, footL=(3.2, b["apart"] + 1.0, 0, 0, 12), footR=(-6.8, -b["apart"] - 1, .4, 52, -8), handL=("world",) + l, handR=("world",) + r, elbowL=(-.6, 1, .1), elbowR=(-.6, -1, .1)), **m}
    hole = lambda z: lambda b: k(b, (8.0, 3.6, 4.0), (9.2, -1.4, 1.6 + z))
    set_ = lambda b: k(b, (9.0, 1.8, 3.2), (9.0, -1.8, 3.2), lean=30)
    press = lambda z: lambda b: k(b, (9.4, 2.6, 1.4 + z), (9.4, -2.6, 1.4 + z), lean=31)
    return shot(n, ((0, lambda b: stand(b, **BOTH)), (.18, hole(0)), (.27, hole(2.4)), (.36, hole(0)), (.50, set_), (.60, set_), (.70, press(0)), (.77, press(2)), (.84, press(0)), (1, stand)), lambda t: dict(load="plant", t=t))


def picking(n=12):
    """Picks something from a bush at the height of the chest and lays it down in a basket at the feet."""
    up = lambda k: lambda b: stand(b, lean=5, bend=2, handL=(8.4, 2.6 + k, 1.6 + k), handR=(8.4, -2.0 + k, 2.4 - k), nod=-4)
    low = lambda b: acts_low(b)
    return round_(n, ((0, up(0)), (.2, up(1)), (.4, up(-.6)), (.66, low), (.78, low), (1, up(0))), lambda t: dict(load="pick", t=t, held=.34 < t < .72))


def acts_low(b):
    return stand(b, lean=24, bend=26, root=(-2.2, 0, -1.4), nod=-8, handL=(6.6, 3.4, -6.4), handR=(6.6, .6, -6.4))


def dying(n=12, hold=None, load="fight"):
    """He is hit, his knees give way, he falls on his back and lies there. `hold`: how he held his weapon before."""
    def key(b, x, z, lean, l, r, hands, **more):
        """l, r: how far before the hips the feet are, their height and pitch."""
        y = b["apart"]
        k = b["upper"] / 5.6
        (lx, lz, lp), (rx, rz, rp) = l, r
        hl, hr, d = hands
        p = stand(b, root=(x, 0, z), lean=lean, footL=(x + lx, y + 1.2, lz, lp, 12), footR=(x + rx, -y - 1.4, rz, rp, -14),
                  handL=tuple(v * k for v in hl), handR=tuple(v * k for v in hr), dir=d, dirL=(d[0], -d[1], d[2]), elbowL=(-.7, 1, -.2), elbowR=(-.7, -1, -.2))
        return {**p, **more}

    def fall(b):
        down = 3.7 - b["hip"]  # hips on the ground
        leg = b["thigh"] + b["shin"]
        guard = lambda b: stand(b, **(hold(b, None) if hold else {}))
        hit = lambda b: key(b, -1.8, -.8, -13, (4.4, 0, 0), (-1.8, 0, 14), ((2.6, 7.4, 1.6), (1.4, -7.8, -.4), (.55, -.45, .70)), bend=-12, nod=-22, twist=-10)
        knees = lambda b: key(b, -3.2, .42 * down, -20, (4.8, 0, 0), (.8, 0, 26), ((3.6, 7.2, -1.8), (.6, -8.4, -2.2), (.35, -.80, .45)), bend=-6, nod=-8, twist=-6)
        seat = lambda b: key(b, -5.0, .92 * down, -34, (.72 * leg, .3, -18), (.62 * leg, 0, -6), ((-.6, 7.8, -4.4), (-1.8, -8.4, -4.2), (.10, -.95, .25)), bend=-10, nod=14)
        back = lambda b, up=0: key(b, -5.6, down, -78 + up, (.98 * leg, .8, -64), (.90 * leg, .6, -52), ((-1.4, 8.8, -3.4 + .1 * up), (-1.6, -9.2, -1.6), (.02, -.93, .34)), bend=-7, nod=12 - up, side=0, look=16)
        jolt = lambda b: back(b, 7)
        return path_of(((0, guard), (.13, hit), (.30, knees), (.48, seat), (.64, back), (.73, jolt), (.82, back), (1, back)), b, n)
    return lambda b: [(p, dict(load=load, t=0)) for p in fall(b)]


def path_of(keys, b, n):
    return [path([(t, k(b)) for t, k in keys], i / (n - 1)) for i in range(n)]
