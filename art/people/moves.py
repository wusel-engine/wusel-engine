# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""How the figures move: functions that give the pose (see figure.Body) for a frame."""
import math
from figure import smooth

mix = lambda a, b, t: a + (b - a) * t


def arm(build, side, swing=0.0, flex=20.0, out=8.0, across=0.0):
    """Where a hand is when the upper arm swings forward by `swing` degrees and the elbow is bent by `flex`."""
    s, f, o, c = (math.radians(v) for v in (swing, swing + flex, out, across))
    u, l = build["upper"], build["lower"]
    x = u * math.sin(s) * math.cos(o) + l * math.sin(f) * math.cos(c)
    z = -u * math.cos(s) * math.cos(o) - l * math.cos(f) * math.cos(o)
    y = build["shoulder"][1] + u * math.sin(o) + l * math.sin(o) * .5 - l * math.sin(c)
    return (x, side * y, z)


def track(keys, p):
    """Smooth values over a closed cycle: keys = (phase, value...), ... (Catmull-Rom through them)."""
    n = len(keys)
    i = max(k for k in range(n) if keys[k][0] <= p) if p >= keys[0][0] else n - 1
    g = lambda k: (keys[k % n][0] + k // n, keys[k % n][1:])
    a, b, c, d = (g(k) for k in (i - 1, i, i + 1, i + 2))
    q = p if p >= b[0] else p + 1
    if b[0] > p + 1:
        q = p + 1
    if i == n - 1 and p < keys[0][0]:
        a, b, c, d = (g(k - n) for k in (i - 1, i, i + 1, i + 2))
        q = p
    h = c[0] - b[0]
    u = (q - b[0]) / h
    out = []
    for v in range(len(b[1])):
        m0, m1 = (c[1][v] - a[1][v]) / (c[0] - a[0]) * h, (d[1][v] - b[1][v]) / (d[0] - b[0]) * h
        out.append((2 * u ** 3 - 3 * u ** 2 + 1) * b[1][v] + (u ** 3 - 2 * u ** 2 + u) * m0 + (3 * u ** 2 - 2 * u ** 3) * c[1][v] + (u ** 3 - u ** 2) * m1)
    return out


# A foot in one cycle: phase, forward (parts of the stride), height, pitch. They run: at 0 and .5 both feet are in the air.
GAIT = ((.00, 1.00, 1.4, -24), (.09, .84, .0, -4), (.25, .10, .0, 0), (.38, -.60, .8, 30), (.50, -1.42, 4.6, 80), (.60, -1.34, 5.8, 92), (.75, -.12, 4.0, 40), (.90, .92, 2.8, -14))


def step(p, stride, lift):
    x, z, pitch = track(GAIT, p % 1)
    return x * stride, max(z, 0) * lift, pitch


def stand(b, **more):
    toes, y, o = b.get("toes", 8), b["apart"] * b.get("spread", .72) + 1.2, b.get("out", 9)
    p = dict(root=(0, 0, -.1), footL=(.6, y, 0, 0, toes), footR=(-.6, -y, 0, 0, -toes),
             handL=arm(b, 1, 4, 22, o), handR=arm(b, -1, -2, 22, o))
    p.update(more)
    return p


def start(b, t):
    """The games do not all begin with the same foot."""
    return (t + .72 + b.get("phase", 0)) % 1


def swinging(b, side, t, much=1.0):
    """The hand of an arm that swings against the leg of its side."""
    ahead, behind, flex, across = b.get("arms", (30, 42, 45, 16))  # degrees: upper arm forward and back, elbow, before the body
    q = -side * math.cos(2 * math.pi * t)
    return arm(b, side, much * (ahead * max(0, q) - behind * max(0, -q)), 20 + flex * max(0, q), b.get("out", 9) + 3, across * max(0, q))


def walk(b, t, stride=None, lift=1.0, bob=.7, swing=1.0, lean=None, hands=None, twist=9, back=0.0, **more):
    """t: part of the full cycle of two steps. `hands` replaces the arms (a dictionary or a function of t)."""
    stride, lean = stride or b.get("stride", 8.6), b.get("lean", 6) if lean is None else lean
    c = math.cos(2 * math.pi * t)
    lx, lz, lp = step(t, stride, lift)
    rx, rz, rp = step(t + .5, stride, lift)
    up = bob * math.cos(4 * math.pi * t) - .2
    toes, y = b.get("toes", 8) - 3, b["apart"] * b.get("spread", .72)
    p = dict(root=(back, .45 * math.sin(2 * math.pi * t + .5), up), lean=lean, bend=1, twist=twist * c, hips=-4 * c, side=1.5 * math.sin(2 * math.pi * t),
             footL=(lx, y, lz, lp, toes), footR=(rx, -y, rz, rp, -toes),
             handL=swinging(b, 1, t, swing), handR=swinging(b, -1, t, swing))
    if hands:
        p.update(hands(t) if callable(hands) else hands)
    p.update(more)
    return p


def blend(a, b, t):
    """Between two poses with the same joints."""
    out = {}
    for k in {**a, **b}:
        x, y = a.get(k, b.get(k)), b.get(k, a.get(k))
        if hasattr(x, "__len__") and not isinstance(x[0], str) and not isinstance(y[0], str):
            n = max(len(x), len(y))
            x, y = list(x) + [0] * (n - len(x)), list(y) + [0] * (n - len(y))
            out[k] = tuple(mix(i, j, t) for i, j in zip(x, y))
        elif hasattr(x, "__len__"):
            out[k] = x if t < .5 else y
        else:
            out[k] = mix(x, y, t)
    return out


def path(keys, t):
    """Between poses at given times: keys = (time, pose), ... with soft stops."""
    for (a, p), (b, q) in zip(keys, keys[1:]):
        if t <= b:
            return blend(p, q, smooth(0, 1, (t - a) / (b - a)))
    return keys[-1][1]
