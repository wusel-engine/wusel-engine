# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""A small jointed figure. A pose gives the places of hips, chest, head, hands and feet; the body and its
clothes are made anew around the bones for every pose, so cloth follows the knees and nothing tears.

Lengths: one unit is one pixel of The Settlers III, a man is 36 high. The figure looks along x, its left is y, z is up."""
import math
import numpy as np

V = lambda *a: np.array(a, float)
UP = V(0, 0, 1)


def unit(v):
    return v / max(np.linalg.norm(v), 1e-9)


def turn(yaw=0, pitch=0, roll=0):
    """Rotation in degrees: pitch bows forward, yaw turns left, roll leans to the figure's left."""
    a, b, c = (math.radians(v) for v in (yaw, pitch, roll))
    z = np.array([[math.cos(a), -math.sin(a), 0], [math.sin(a), math.cos(a), 0], [0, 0, 1]])
    y = np.array([[math.cos(b), 0, math.sin(b)], [0, 1, 0], [-math.sin(b), 0, math.cos(b)]])
    x = np.array([[1, 0, 0], [0, math.cos(c), math.sin(c)], [0, -math.sin(c), math.cos(c)]])
    return z @ y @ x


def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def bones(a, b, la, lb, pole):
    """The joint between a and b for two bones of these lengths, on the side of `pole`; b moves near if it is too far."""
    d = b - a
    n = np.linalg.norm(d)
    far = min(n, (la + lb) * .995)
    d = d / max(n, 1e-9)
    b = a + d * far
    x = (la * la - lb * lb + far * far) / (2 * max(far, 1e-9))
    p = pole - d * pole.dot(d)
    return a + d * x + unit(p) * math.sqrt(max(la * la - x * x, 0)), b


def wave(p, seed=0.0):
    """Cheap smooth noise around 0 for points (n, 3)."""
    s = seed * 1.7
    return (np.sin(p[..., 0] * 1.3 + 2.1 * np.sin(p[..., 1] * .9 + s) + s) + np.sin(p[..., 1] * 1.7 + 1.7 * np.sin(p[..., 2] * 1.1 + 2 * s))
            + np.sin(p[..., 2] * 1.5 + 1.9 * np.sin(p[..., 0] * .8 + 3 * s))) / 3


class Shape:
    """Collects polygons with their materials."""

    def __init__(self):
        self.verts, self.faces, self.mats, self.soft, self.names, self.count = [], [], [], [], [], 0

    def add(self, v, f, mat, soft=True):
        if mat not in self.names:
            self.names.append(mat)
        v = np.asarray(v, float).reshape(-1, 3)
        self.verts.append(v)
        self.faces += [tuple(int(i) + self.count for i in q) for q in f]
        self.mats += [self.names.index(mat)] * len(f)
        self.soft += [soft] * len(f)
        self.count += len(v)

    def grid(self, p, mat, closed=True, soft=True, keep=None, caps=()):
        """p: (rows, columns, 3)."""
        n, m = p.shape[:2]
        f = []
        for i in range(n - 1):
            for j in range(m if closed else m - 1):
                if keep is None or keep(i, j):
                    k = (j + 1) % m
                    f.append((i * m + j, i * m + k, (i + 1) * m + k, (i + 1) * m + j))
        if 0 in caps:
            f.append(tuple(reversed(range(m))))
        if 1 in caps:
            f.append(tuple((n - 1) * m + j for j in range(m)))
        self.add(p, f, mat, soft)

    def tube(self, points, radii, mat, n=12, steps=4, flat=1.0, side=None, straight=False):
        """A limb along the points; `flat` makes it thinner across `side`."""
        p = np.array(points, float)
        r = np.array([(q, q * flat) if not hasattr(q, "__len__") else q for q in radii], float)
        if not straight and len(p) > 2:
            e = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]])
            c, q = [], []
            for i in range(len(p) - 1):
                for t in np.arange(steps) / steps:
                    a, b, d, g = e[i:i + 4]
                    c.append(.5 * (2 * b + (d - a) * t + (2 * a - 5 * b + 4 * d - g) * t * t + (3 * b - a - 3 * d + g) * t ** 3))
                    q.append(r[i] + (r[i + 1] - r[i]) * t)
            p, r = np.array(c + [p[-1]]), np.array(q + [r[-1]])
        w = np.arange(n) * 2 * math.pi / n
        ref = side if side is not None else V(.31, .95, .05)
        rows = []
        for i in range(len(p)):
            t = unit(p[min(i + 1, len(p) - 1)] - p[max(i - 1, 0)])
            a = unit(ref - t * t.dot(ref))
            b = np.cross(t, a)
            ref = a if side is None else side
            rows.append(p[i] + np.outer(np.cos(w) * r[i, 0], a) + np.outer(np.sin(w) * r[i, 1], b))
        # round ends
        first, last = [], []
        for t in (.9, .55):
            k = math.sqrt(1 - t * t)
            first.append(p[0] + (rows[0] - p[0]) * k - unit(p[1] - p[0]) * r[0].min() * t)
            last.insert(0, p[-1] + (rows[-1] - p[-1]) * k + unit(p[-1] - p[-2]) * r[-1].min() * t)
        self.grid(np.array(first + rows + last), mat, caps=(0, 1))

    def rod(self, a, b, r, mat, r1=None, n=8):
        """A pole with flat ends."""
        a, b = np.asarray(a, float), np.asarray(b, float)
        t = unit(b - a)
        x = unit(np.cross(t, V(.3, .2, .93) if abs(t[2]) < .9 else V(1, .1, 0)))
        y = np.cross(t, x)
        w = np.arange(n) * 2 * math.pi / n
        ring = np.outer(np.cos(w), x) + np.outer(np.sin(w), y)
        k = max(2, min(8, int(np.linalg.norm(b - a) / 4) + 1))
        s = np.linspace(0, 1, k)
        self.grid(np.array([a + (b - a) * t + ring * (r + ((r if r1 is None else r1) - r) * t) for t in s]), mat, caps=(0, 1))

    def blob(self, at, size, mat, R=np.eye(3), n=(9, 14), form=None, rough=0.0, seed=0.0):
        """A sphere of three radii; form(p) changes its points before it is turned."""
        e = np.linspace(-math.pi / 2, math.pi / 2, n[0])
        a = np.arange(n[1]) * 2 * math.pi / n[1]
        p = np.stack([np.outer(np.cos(e), np.cos(a)), np.outer(np.cos(e), np.sin(a)), np.repeat(np.sin(e)[:, None], n[1], 1)], 2)
        if rough:
            p = p * (1 + rough * wave(p * 3, seed))[..., None]
        if form:
            p = form(p)
        self.grid((p * np.array(size)) @ np.asarray(R).T + at, mat)

    def cap(self, at, R, r, line, thick, mat, ridge=0.0, waves=9, n=(16, 40), top=90, seed=0.0, form=None, close=.12, stripe=None):
        """A layer over a ball (hair, scarf, cap, beard): from `line(azimuth)` degrees up to `top`. Azimuth 0 is the face."""
        a = np.arange(n[1]) * 2 * math.pi / n[1]
        low = np.array([line(math.degrees((w + math.pi) % (2 * math.pi) - math.pi)) for w in a])
        rows = []
        for i in range(n[0]):
            t = i / (n[0] - 1)
            e = np.radians(low + (np.maximum(top, low + 1) - low) * t)
            d = np.stack([np.cos(e) * np.cos(a), np.cos(e) * np.sin(a), np.sin(e)], 1)
            k = thick * min(1, t / max(close, 1e-6)) if i else -.25
            if top < 85:  # open above: closed towards the head
                k = min(k, thick * (1 - t) / .3) if i < n[0] - 1 else -.25
            q = 1 + ridge * (np.sin(a * waves + 1.5 * np.sin(e * 5 + seed)) * np.cos(e) + .8 * wave(d * 4, seed)) / np.mean(r) if i else 1
            rows.append(d * (np.array(r) + k) * (q if np.isscalar(q) else q[:, None]))
        p = np.array(rows)
        if form:
            p = form(p)
        p = p @ np.asarray(R).T + at
        if stripe:  # (material, every how many rows, how many of them)
            other, m, k = stripe
            self.grid(p, mat, keep=lambda i, j: i % m >= k)
            self.grid(p, other, keep=lambda i, j: i % m < k)
        else:
            self.grid(p, mat)

    def lathe(self, at, R, profile, mat, n=20, caps=(), soft=True, form=None):
        """Turned around the z axis of R: profile = (radius, height), ..."""
        w = np.arange(n) * 2 * math.pi / n
        p = np.array([np.stack([np.cos(w) * r, np.sin(w) * r, np.full(n, h)], 1) for r, h in profile], float)
        if form:
            p = form(p)
        self.grid(p @ np.asarray(R).T + at, mat, caps=caps, soft=soft)

    def box(self, at, size, mat, R=np.eye(3), soft=False, edge=.12):
        """With broken edges; `at` is its middle."""
        x, y, z = (np.array(size, float) / 2)
        c = min(x, y, z) * edge * 2
        p = []
        for h, s in ((-z, c), (-z + c, 0), (z - c, 0), (z, c)):
            for a, b in ((x - s, y - s - c), (x - s - c, y - s), (-x + s + c, y - s), (-x + s, y - s - c), (-x + s, -y + s + c), (-x + s + c, -y + s), (x - s - c, -y + s), (x - s, -y + s + c)):
                p.append((a, b, h))
        self.grid(np.array(p).reshape(4, 8, 3) @ np.asarray(R).T + at, mat, caps=(0, 1), soft=soft)

    def plate(self, outline, thick, mat, at, R=np.eye(3), soft=False):
        """A flat shape in x and z of R, `thick` along y."""
        q = np.array([(x, 0, z) for x, z in outline], float)
        n = len(q)
        p = np.vstack([q - (0, thick / 2, 0), q + (0, thick / 2, 0)]) @ np.asarray(R).T + at
        area = sum(q[i - 1][0] * q[i][2] - q[i][0] * q[i - 1][2] for i in range(n))
        f = [tuple(range(n)), tuple(reversed(range(n, 2 * n)))] + [(i, i + n, (i + 1) % n + n, (i + 1) % n) for i in range(n)]
        self.add(p, f if area > 0 else [tuple(reversed(k)) for k in f], mat, soft)


MAN = dict(hip=14.8, thigh=6.9, shin=6.5, ankle=2.2, apart=2.9, spine=11.3, shoulder=(.80, 5.4), upper=5.4, lower=5.0, head=4.6, neck=4.7,
           belly=(5.7, 6.2), chest=(4.5, 5.6), seat=(5.2, 5.7), leg=(3.1, 2.3, 2.5, 1.8), arm=(2.05, 1.65, 1.75, 1.3), hand=1.85, foot=(9.2, 4.9, 4.0),
           phase=.13, stride=8.2, arms=(30, 40, 64, 24), girth=((0, 1.09, 1.06), (.3, 1.09, 1.04), (.6, 1.03, 1.0), (.8, 1, .98)))
# the Amazons are a head taller, with long legs
WOMAN = dict(hip=21.8, thigh=10.4, shin=10.0, ankle=2.0, apart=2.6, spine=14.2, shoulder=(.86, 5.0), upper=6.8, lower=6.5, head=4.4, neck=5.0,
             belly=(3.9, 4.4), chest=(4.4, 5.1), seat=(5.2, 5.8), leg=(3.2, 2.2, 2.3, 1.55), arm=(1.75, 1.4, 1.45, 1.1), hand=1.6, foot=(9.2, 4.4, 3.4), phase=.13, stride=7.4, arms=(32, 38, 24, 10), girth=((0, 1.16, 1.18), (1, 1.12, 1.14)))
# those of IV have longer, thinner legs and a pear for a trunk
MAN4 = {**MAN, "spine": 10.8, "hip": 15.2, "thigh": 7.0, "shin": 6.7, "foot": (8.8, 4.1, 3.3), "leg": (2.7, 1.9, 2.0, 1.4), "arm": (1.95, 1.5, 1.6, 1.15), "hand": 1.75, "head": 4.5, "shoulder": (.80, 5.1), "upper": 5.8, "lower": 5.6,
        "stride": 7.9, "toes": 18, "spread": .95, "out": 16, "phase": .53, "lean": 8, "arms": (24, 40, 68, 26),
        "girth": ((0, .90, .85), (.3, .89, .84), (.6, .84, .82), (.8, .80, .85), (1, .84, .88))}
SLIGHT4 = {**MAN4, "hip": 14.6, "thigh": 6.8, "shin": 6.4, "spine": 10.2, "head": 4.35, "shoulder": (.80, 4.9), "leg": (2.6, 1.85, 1.9, 1.35), "arm": (1.75, 1.4, 1.45, 1.05), "girth": ((0, .95, .93), (.3, .97, .94), (.6, .88, .90), (.8, .82, .87), (1, .84, .86))}


class Body:
    """Bones of one pose. pose: root (x, y, z), lean, bend, twist, side, hips (yaw), nod, look, feet and hands.
    foot = (x, y, z of the sole, pitch, yaw); hand = (x, y, z) from the middle between the shoulders, in the frame of the chest,
    or ("world", x, y, z); elbow poles may be given."""

    def __init__(self, build, pose):
        self.b, g = build, dict(root=(0, 0, 0), lean=0, bend=0, twist=0, side=0, hips=0, nod=0, look=0, tilt=0)
        g.update(pose)
        self.pose = g
        self.pelvis = V(*g["root"]) + V(0, 0, build["hip"])
        self.H = turn(g["hips"], g["lean"], g["side"])
        self.C = turn(g["hips"] + g["twist"], g["lean"] + g["bend"], g["side"])
        s = build["spine"]
        # the spine bends evenly
        self.mid = self.pelvis + self.H @ UP * s * .42
        self.neck = self.mid + self.C @ UP * s * .58
        self.HEAD = turn(g["hips"] + g["twist"] * .4 + g["look"], (g["lean"] + g["bend"]) * .45 + g["nod"] - 13, g["side"] * .4 + g["tilt"])
        self.head = self.neck + self.C @ UP * build["neck"] * .35 + self.HEAD @ V(.7, 0, build["neck"] * .65)
        up, wide = build["shoulder"]
        self.middle = self.pelvis + (self.neck - self.pelvis) * up
        self.legs, self.arms, self.shoulders = {}, {}, {}
        for k, m in (("L", 1), ("R", -1)):
            f = g["foot" + k]
            x, y, z, pitch, yaw = (list(f) + [0, 0])[:5]
            F = turn(yaw, pitch)
            hip = self.pelvis + self.H @ V(0, m * build["apart"], 0)
            # the foot turns around its ball when the heel lifts, around the heel when the toes do
            base = V(x, y, z)
            pivot = V(build["foot"][0] * (.30 if pitch > 0 else -.22), 0, 0)
            ankle = base + turn(yaw) @ pivot + F @ (V(-build["foot"][0] * .06, 0, build["ankle"]) - pivot)
            knee, ankle = bones(hip, ankle, build["thigh"], build["shin"], turn(yaw * .6 + g["hips"]) @ V(1, m * .12, .15))
            self.legs[k] = (hip, knee, ankle, F)
            sh = self.middle + self.C @ V(0, m * wide, 0)
            self.shoulders[k] = sh
            h = g["hand" + k]
            t = V(*h[1:]) if h[0] == "world" else self.middle + self.C @ V(*h)
            pole = self.C @ V(*g.get("elbow" + k, (-1, m * .7, -.5)))
            elbow, hand = bones(sh, t, build["upper"], build["lower"], pole)
            self.arms[k] = (sh, elbow, hand)

    def at(self, k):
        """Point and frame of the spine: 0 hips, 1 neck."""
        w = smooth(.2, .7, k)
        R = self.H * (1 - w) + self.C * w
        R = np.stack([unit(R[:, 0]), unit(R[:, 1]), unit(R[:, 2])], 1)
        a = self.pelvis + (self.mid - self.pelvis) * k / .42 if k < .42 else self.mid + (self.neck - self.mid) * (k - .42) / .58
        return a, R

    def girth(self, k):
        """How much wider than the common measures this build is at a height, front-back and side."""
        g = self.b.get("girth", ((0, 1, 1),))
        return tuple(float(np.interp(k, [v[0] for v in g], [v[i] for v in g])) for i in (1, 2))

    def chest(self, *p):
        return self.middle + self.C @ V(*p)

    def hand(self, k):
        """Point and frame of a hand: z along the lower arm."""
        s, e, h = self.arms[k]
        z = unit(h - e)
        x = unit(np.cross(self.C @ V(0, 1, 0), z)) if abs(z.dot(self.C @ V(0, 1, 0))) < .95 else self.C @ V(1, 0, 0)
        return h + z * self.b["hand"] * .5, np.stack([x, np.cross(z, x), z], 1)


def trunk(shape, body, levels, mat, n=28, gap=None, folds=(0, 0), seed=0.0, hem=True, close=True, out=0.0, slack=.3, give=.75):
    """Trunk or clothes: levels = (height, front-back, side, forward) from below upwards; heights above 0 along the spine (1 =
    neck), below 0 in units under the hips, there the cloth makes room for the legs. gap = (azimuth, azimuth) stays open."""
    w = np.arange(n) * 2 * math.pi / n
    rows = []
    for lv in levels:
        k, rx, ry, fx = (tuple(lv) + (0,))[:4]
        gx, gy = body.girth(k)
        rx, ry = rx * gx + out, ry * gy + out
        if k >= 0:
            p, R = body.at(k)
        else:
            p, R = body.pelvis + V(0, 0, k) + body.H @ V(0, 0, 0), turn(body.pose["hips"], body.pose["lean"] * .3)
        c, s = np.cos(w), np.sin(w)
        q = np.stack([c * rx + fx, s * ry], 1)
        if k < 0:
            Ri = R[:2, :2]
            for hip, knee, ankle, _ in body.legs.values():
                z = p[2]
                if knee[2] < z:
                    t = (hip[2] - z) / max(hip[2] - knee[2], .1)
                    o, rad = hip + (knee - hip) * t, body.b["leg"][0]
                elif ankle[2] < z:
                    t = (knee[2] - z) / max(knee[2] - ankle[2], .1)
                    o, rad = knee + (ankle - knee) * t, body.b["leg"][1] + .3
                else:
                    o, rad = ankle, body.b["leg"][3]
                # also the knee itself, when it stands out above this height
                for o, rad in ((o, rad), (knee, body.b["leg"][1] + .4)) if knee[2] > z else ((o, rad),):
                    d = Ri.T @ (o - p)[:2]
                    along = d[0] * c + d[1] * s
                    room = along + rad + slack
                    r = np.hypot(q[:, 0], q[:, 1])
                    off = np.abs(-d[0] * s + d[1] * c)
                    push = give * np.where((room > r) & (along > 0), room - r, 0) * np.exp(-(off / (rad + 1.8)) ** 2 * .8)
                    q = q * (1 + push / np.maximum(r, .1))[:, None]
            f = min(1, -k / 4) * folds[0]
            q = q * (1 + f * np.sin(w * folds[1] + seed + .3 * k))[:, None]
        rows.append(p + q @ R[:, :2].T)
    p = np.array(rows)
    deg = np.degrees((w + math.pi) % (2 * math.pi) - math.pi)
    keep = None
    if gap:
        keep = lambda i, j: not gap[0] <= deg[j] <= gap[1]
    shape.grid(p, mat, keep=keep, caps=(1,) if close and not gap else ())
    if hem and levels[0][0] < 0:  # the inside, dark
        q = p[:2].mean(1, keepdims=True) + (p[:2] - p[:2].mean(1, keepdims=True)) * .93
        shape.grid(q[::-1], mat, caps=(0,))
    return p


def ring(shape, body, k, rx, ry, thick, high, mat, fx=0.0, n=28, tilt=0.0):
    """A belt around the trunk."""
    p, R = body.at(max(k, 0))
    gx, gy = body.girth(k)
    rx, ry = rx * gx, ry * gy
    p = p + V(0, 0, min(k, 0))
    w = np.arange(n) * 2 * math.pi / n
    rows = [p + (np.stack([np.cos(w) * (rx + o) + fx, np.sin(w) * (ry + o), np.full(n, h) + tilt * np.cos(w)], 1)) @ R.T
            for o, h in ((-.6, -high / 2), (thick, -high / 2), (thick, high / 2), (-.6, high / 2))]
    shape.grid(np.array(rows), mat, soft=False)


def strap(shape, body, points, width, mat, lift=.35):
    """A band lying on the chest: points = (height, azimuth, front-back, side)."""
    line, normal = [], []
    for k, a, rx, ry in points:
        p, R = body.at(k)
        gx, gy = body.girth(k)
        rx, ry = rx * gx, ry * gy
        a = math.radians(a)
        line.append(p + R @ V(math.cos(a) * (rx + lift), math.sin(a) * (ry + lift), 0))
        normal.append(R @ unit(V(math.cos(a) / rx, math.sin(a) / ry, .15)))
    line, normal = np.array(line), np.array(normal)
    rows = []
    for i in range(len(line)):
        t = unit(line[min(i + 1, len(line) - 1)] - line[max(i - 1, 0)])
        s = unit(np.cross(normal[i], t)) * width / 2
        rows.append([line[i] - s - normal[i] * .5, line[i] - s + normal[i] * .2, line[i] + s + normal[i] * .2, line[i] + s - normal[i] * .5])
    shape.grid(np.array(rows), mat, soft=False)
