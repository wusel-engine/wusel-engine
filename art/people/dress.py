# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Parts to dress a figure with: head and hair, limbs, shoes, clothes, and what people carry."""
import math
import numpy as np
from figure import UP, V, ring, smooth, strap, trunk, turn, unit, wave


FRIENDLY = [False]                                      # for large pictures as in art/brand: raised brows, a smile, open eyes, a smooth chest


def face(s, b, skin="skin", nose=1.0, eyes=True, brow=None, ear=True, jaw=1.0, chin=0.0):
    r, R, at = b.b["head"], b.HEAD, b.head

    def form(p):
        q = p.copy()
        low = smooth(.1, -1, p[..., 2])
        q[..., 1] *= 1 - .22 * low * jaw
        q[..., 0] *= 1 - .10 * low
        q[..., 0] += chin * low * .1
        return q
    s.blob(at, (r * .93, r * .90, r * 1.02), skin, R, (12, 18), form)
    s.blob(at + R @ V(r * .97, 0, -r * .10), (1.5 * nose, 1.0 * nose, 1.05 * nose), skin, R, (7, 10))
    for m in (1, -1):
        if ear:
            s.blob(at + R @ V(-.1, m * r * .90, -r * .10), (.95, .55, 1.35), skin, R, (6, 8))
        if eyes == "slit" and not FRIENDLY[0]:
            s.blob(at + R @ V(r * .86, m * r * .38, r * .10), (.42, .8, .26), "dark", R @ turn(0, 0, 10 * m), (6, 8))
        elif eyes:
            s.blob(at + R @ V(r * .82, m * r * .36, r * .13), (.5, .72, .62), "eye", R, (6, 8))
            s.blob(at + R @ V(r * .82 + .32, m * r * .34, r * .11), (.3, .42, .52), "dark", R, (6, 8))
        if brow:
            s.blob(at + R @ V(r * .84, m * r * .38, r * (.40 if FRIENDLY[0] else .32)), (.55, 1.05, .34), brow, R @ turn(0, 0, (9 if FRIENDLY[0] else -8) * m), (6, 8))
    if FRIENDLY[0]:
        s.tube([at + R @ V(r * (.90 - .05 * q * q), q * r * .27, r * (-.52 + .10 * q * q)) for q in (-1, -.5, 0, .5, 1)], (.16, .27, .32, .27, .16), "mouth", 8, 3)
    else:
        s.blob(at + R @ V(r * .84, 0, -r * .46), (.5, 1.1, .28), "mouth", R, (6, 8))
    s.tube([b.neck - b.C @ UP * 1.5, b.neck + b.C @ UP * .5, at - R @ UP * r * .5], (2.3, 2.0, 2.0), skin, 10, 2)


def hair(s, b, mat="hair", style="short", thick=1.1, ridge=.35, waves=11):
    r, R, at = b.b["head"], b.HEAD, b.head
    size = (r * .93, r * .92, r * 1.02)
    if style == "short":
        line = lambda a: 44 - 70 * smooth(56, 88, abs(a)) + 5 * math.sin(a * .17)
    elif style == "crop":
        line = lambda a: 44 - 60 * smooth(48, 90, abs(a))
    elif style == "cap":  # above the ears, the neck is free
        line = lambda a: 40 - 32 * smooth(44, 72, abs(a)) - 34 * smooth(100, 140, abs(a)) + 5 * math.sin(a * .17)
    elif style == "bob":  # to the jaw
        line = lambda a: 38 - 88 * smooth(40, 66, abs(a))
    elif style == "ring":  # bald above
        line = lambda a: 30 - 62 * smooth(60, 95, abs(a))
    s.cap(at, R, size, line, thick, mat, ridge, waves, seed=b.b.get("seed", 1), **(dict(top=34) if style == "ring" else {}))


def beard(s, b, mat="hair", long=1.0, moustache=True):
    r, R, at = b.b["head"], b.HEAD, b.head

    def form(p):
        q = p.copy()
        q[..., 2] *= 1 + .55 * long * smooth(0, -r, p[..., 2]) * smooth(-.2 * r, .7 * r, p[..., 0])
        return q
    n = lambda a: -14 - 60 * smooth(76, 100, abs(a)) - 12 * (1 - smooth(8, 26, abs(a)))
    e = np.arange(28) * 2 * math.pi / 28
    rows = []
    for i in range(10):
        t = i / 9
        top = np.array([n(math.degrees((w + math.pi) % (2 * math.pi) - math.pi)) for w in e])
        z = np.radians(top + (-90 - top) * t)
        d = np.stack([np.cos(z) * np.cos(e), np.cos(z) * np.sin(e), np.sin(z)], 1)
        k = -.2 if i == 0 else .9 * long
        rows.append(d * (np.array((r * .93, r * .8, r * 1.0)) + k) * (1 + .05 * np.sin(e * 9 + i))[:, None])
    s.grid(form(np.array(rows))[::-1] @ R.T + at, mat)
    if moustache:
        for m in (1, -1):
            s.blob(at + R @ V(r * .93, m * 1.1, -r * .33), (.6, 1.3, .5), mat, R @ turn(0, 0, 14 * m), (6, 8))


def scarf(s, b, mat, tail=True, thick=.8, low=22):
    """A cloth tied around the head, knotted behind."""
    r, R, at = b.b["head"], b.HEAD, b.head
    s.cap(at, R, (r * .95, r * .94, r * 1.02), lambda a: low - 34 * smooth(50, 150, abs(a)), thick, mat, .12, 5)
    if tail:
        for m in (1, -1):
            s.tube([at + R @ V(-r * .95, m * .3, -r * .28), at + R @ V(-r * 1.3, m * 1.0, -r * .7), at + R @ V(-r * 1.25, m * 1.5, -r * 1.15)], (.7, .95, .5), mat, 8, 3, .5)


def nemes(s, b, mat, stripe=None, band=None, wide=1.0):
    """The cloth of the Egyptians: tight over the head, falling wide on the shoulders."""
    r, R, at = b.b["head"], b.HEAD, b.head

    def form(p):  # falls straight from the widest place, as a block
        q = p.copy()
        low = smooth(.15 * r, -.95 * r, p[..., 2])
        k = np.sqrt(p[..., 0] ** 2 + p[..., 1] ** 2) / (r * .97)
        out = 1 + (1 / np.maximum(k, .25) - 1) * smooth(.1 * r, -.3 * r, p[..., 2])
        q[..., 0] = q[..., 0] * out * (1 + .02 * low) - .4 * low
        q[..., 1] *= out * (1 + .16 * low * wide)
        q[..., 2] -= 3.0 * low
        return q
    s.cap(at, R, (r * .93, r * .94, r * .97), lambda a: 36 - 112 * smooth(62, 84, abs(a)), .75, mat, .10, 10, form=form, stripe=(stripe, 4, 1) if stripe else None)
    if band:
        s.lathe(at, R, [(r * .8, r * .54), (r * .80 + 1.25, r * .56), (r * .72 + 1.3, r * .73), (r * .6, r * .75)], band, 28, soft=False)


def brim(s, b, mat, wide=4.4, high=5.0, tip=.4, band=None, tilt=-6, droop=1.0, at=None, wave_=0.0):
    """A hat with a brim; tip 1 = flat crown, 0 = pointed."""
    r = b.b["head"]
    R = b.HEAD @ turn(0, tilt)
    p = b.head + R @ V(-.3, 0, r * (.42 if at is None else at))
    k = r * 1.02 + .5
    f = (lambda q: q + np.stack([q[..., 0] * 0, q[..., 0] * 0, wave_ * np.cos(2 * np.arctan2(q[..., 1], q[..., 0])) * smooth(k, k + wide, np.hypot(q[..., 0], q[..., 1]))], -1)) if wave_ else None
    s.lathe(p, R, [(k * .8, -.5), (k + wide, -droop - .3), (k + wide + .25, -droop), (k + wide, -droop + .35), (k + .2, .3), (k * .98, high * .35), (k * (.45 + .5 * tip), high * .82), (k * (.12 + .7 * tip), high), (.05, high + .1)], mat, 24, form=f)
    if band:
        s.lathe(p, R, [(k + .2, .2), (k + .5, .4), (k + .32, 1.5), (k * .9, 1.6)], band, 24, soft=False)
    return p, R


def straw_hat(s, b, mat, band):
    """A flat cone whose rim hangs lower than the brow."""
    r = b.b["head"]
    R = b.HEAD @ turn(0, -8)
    p = b.head + R @ V(-.2, 0, r * .42)
    s.lathe(p, R, [(r * 1.0, -.7), (r * 1.95, -.9), (r * 2.02, -.4), (r * 1.2, 2.2), (r * .55, 4.2), (.1, 5.2)], mat, 24)
    s.lathe(p, R, [(r * 1.42, 1.3), (r * 1.52, 1.5), (r * 1.22, 2.6), (r * 1.12, 2.4)], band, 24)


def limbs(s, b, skin="skin", sleeve=None, leggings=None, shoes=None, gloves=None, cuffs=None, sole="sole", fingers=True, trim=None):
    """sleeve = (material, part of the upper arm 0..1 or up to 2 for the whole arm, width); leggings = (material, 0..2, width);
    shoes = "bare", "sandals", "boots", "shoes"."""
    B = b.b
    for k, m in (("L", 1), ("R", -1)):
        a, e, h = b.arms[k]
        r = B["arm"]
        o = .4 if sleeve else 0
        s.tube([a + (e - a) * o, a + (e - a) * (.5 + o * .5), e, e + (h - e) * .45, h], (r[0], r[0] * .9, r[1], r[2], r[3]), skin, 12, 3)
        if sleeve:
            mat, part, wide = sleeve
            pts, rad = [a - b.C @ V(0, m * .6, 0), a + (e - a) * min(part, 1)], [r[0] + wide * .55, r[0] * .95 + wide]
            if part > 1:
                pts.append(e + (h - e) * (part - 1))
                rad[1] = r[1] + wide
                rad.append(r[3] + wide)
            s.tube(pts, rad, mat, 12, 3)
            if trim:
                q, d = pts[-1], unit(pts[-1] - pts[-2])
                s.rod(q - d * .45, q + d * .45, rad[-1] + .3, trim, n=12)
        p, H = b.hand(k)
        w = B["hand"]
        hm = gloves or skin
        s.blob(p, (w * .62, w * .95, w * 1.12), hm, H, (7, 10))
        s.blob(p + H @ V(w * .55, -m * w * .35, w * .05), (w * .34, w * .36, w * .7), hm, H @ turn(0, 25), (6, 8))
        if fingers:
            for i in range(4):
                s.blob(p + H @ V(w * .12, w * (.62 - i * .42), w * .95), (w * .32, w * .25, w * .62), hm, H @ turn(0, 14), (5, 7))
        if gloves:
            s.tube([e + (h - e) * .45, h], (r[2] + .75, r[3] + .45), gloves, 12, 2, straight=True)
        if cuffs:
            s.tube([e + (h - e) * .62, e + (h - e) * .92], (r[3] + .55, r[3] + .5), cuffs, 12, 2, straight=True)
        hip, knee, ank, F = b.legs[k]
        r = B["leg"]
        if FRIENDLY[0]:                                 # large, one would see the hips through the cloth
            s.tube([hip, hip + (knee - hip) * .3, hip + (knee - hip) * .6, knee, knee + (ank - knee) * .4, ank], (r[0] * .6, r[0] * .72, r[0] * .88, r[1], r[2], r[3]), skin, 12, 3)
        else:
            s.tube([hip, hip + (knee - hip) * .5, knee, knee + (ank - knee) * .4, ank], (r[0], r[0] * .92, r[1], r[2], r[3]), skin, 12, 3)
        if leggings:
            mat, part, wide = leggings
            pts, rad = [hip, hip + (knee - hip) * min(1, part)], [r[0] + wide, r[1] + wide]
            if part > 1:
                pts.append(knee + (ank - knee) * (part - 1) * .5)
                pts.append(knee + (ank - knee) * (part - 1))
                rad += [r[2] + wide * .9, r[3] + wide * .8]
            s.tube(pts, rad, mat, 12, 3)
        foot(s, b, ank, F, k, m, skin, shoes, sole, knee)


def foot(s, b, ank, F, k, m, skin, shoes, sole, knee):
    x, y, z = b.b["foot"]
    base = ank - F @ V(-x * .06, 0, b.b["ankle"])

    def form(p):
        q = p.copy()
        t = p[..., 0]
        q[..., 2] = np.where(p[..., 2] < -.35, -.35, p[..., 2])
        q[..., 2] = (q[..., 2] + .35) * (1 - .52 * smooth(-.1, .85, t))
        q[..., 1] *= .80 + .24 * smooth(-.5, .5, t)
        return q
    grow = dict(boots=1.10, shoes=1.06).get(shoes, 1)
    up = z * .74 * grow
    mat = shoes if shoes in ("boots", "shoes") else skin
    if shoes == "clogs":  # low shoes, the instep is free
        s.blob(base + F @ V(x * .10, 0, .15), (x * .56, y * .56, up * .62), "shoes", F, (10, 16), form)
    s.blob(base + F @ V(x * .14, 0, .25), (x * .5 * grow, y * .5 * grow, up), mat, F, (10, 16), form)
    if shoes in ("bare", "clogs"):
        return
    s.blob(base + F @ V(x * .14, 0, 0), (x * .53 * grow, y * .54 * grow, .85), sole, F, (6, 16), lambda p: np.stack([p[..., 0], p[..., 1] * (.80 + .24 * smooth(-.5, .5, p[..., 0])), np.clip(p[..., 2], -.4, .4)], -1))
    if shoes == "boots":
        s.tube([ank - F @ V(0, 0, .3), ank + (knee - ank) * .34, ank + (knee - ank) * .62], (b.b["leg"][3] + .7, b.b["leg"][2] + .55, b.b["leg"][2] + .8), "boots", 12, 3)
    if shoes == "sandals":
        for t in (.30, .02):
            w = np.linspace(0, math.pi, 9)
            c = [base + F @ V(x * (.14 + t * .62), math.cos(a) * y * .53, .2 + math.sin(a) * up * (1.0 - .5 * smooth(-.1, .8, t * 1.25)) * 1.12) for a in w]
            s.tube(c, [(.34, .85)] * 9, "strap", 6, 1, side=F @ V(1, 0, 0), straight=True)
        for h in (.08, .30, .52):
            p = ank + (knee - ank) * h
            z_ = unit(knee - ank)
            q = unit(np.cross(z_, V(0, 1, 0)))
            r = b.b["leg"][3] + .25 + .5 * h
            s.lathe(p, np.stack([q, np.cross(z_, q), z_], 1), [(r - .5, -.45), (r + .12, -.4), (r + .12, .4), (r - .5, .45)], "strap", 12, soft=False)


def basket(s, b, mat="wicker", fill="coal", size=1.0, at=(-7.9, 0, -2.6), R=None, straps="strap", heap=1.0, slat=False):
    """On the back; its straps go over the shoulders."""
    C = b.C if R is None else R
    p = b.middle + b.C @ V(*at) if R is None else np.asarray(at, float)
    r, h = 5.0 * size, 12.2 * size
    prof = [(r * .5, 0), (r * .78, .1), (r * .86, h * .25), (r * .97, h * .6), (r * 1.04, h * .94), (r * 1.1, h * .97), (r * 1.1, h), (r * .92, h), (r * .88, h * .8)]
    s.lathe(p - C @ UP * h * .45, C, prof, mat, 26, caps=(0,), form=lambda q: q * (1 + .018 * np.sin(np.arctan2(q[..., 1], q[..., 0]) * 13 + 3 * q[..., 2]))[..., None] if not slat else q)
    for t in ((.06, .34, .64) if slat else (.30, .62)):
        k = r * (.84 + .2 * t) + .25
        s.lathe(p - C @ UP * h * .45, C, [(k - .5, h * t), (k + .15, h * t), (k + .18, h * t + .9), (k - .5, h * t + .9)], mat + "2", 26, soft=False)
    if fill:
        top = p + C @ UP * h * .5
        rnd = np.random.RandomState(5)
        s.lathe(top - C @ UP * .9, C, [(r * .95, 0), (r * .5, 1.0 * heap), (.01, 1.5 * heap)], fill, 14)
        for i in range(13):
            a, q = rnd.rand() * 6.3, r * .82 * math.sqrt(rnd.rand())
            s.blob(top + C @ V(q * math.cos(a), q * math.sin(a), .1 + (1 - q / r) * 1.2 * heap), rnd.uniform(.9, 1.6, 3) * size, fill, turn(rnd.rand() * 360, rnd.rand() * 90), (5, 6), rough=.25, seed=i)
    if straps and R is None:
        for m in (1, -1):
            x, y = b.b["chest"]
            pts = [b.middle + b.C @ V(*q) for q in ((-x - .6, m * 2.6, -5.5), (-x - .3, m * 3.1, .2), (-.6, m * 3.4, 2.6), (x * .9, m * 3.2, .3), (x + .7, m * 3.5, -3.4), (x * .3, m * (y + .9), -6.4), (-x * .7, m * 3.4, -7))]
            s.tube(pts, [(.55, .9)] * 7, straps, 6, 3, side=b.C @ V(0, 1, 0))


def log(s, at, along, length=22, r=2.0, bark="bark", cut="cut", n=1):
    t = unit(np.asarray(along, float))
    x = unit(np.cross(t, UP))
    y = np.cross(t, x)
    for i in range(n):
        o = x * ((i % 2) * 2 - (n > 1)) * r * .95 + y * (-(i // 2) * r * 1.6)
        a, c = at + o - t * length / 2, at + o + t * length / 2
        s.rod(a, c, r, bark, r * .92, 12)
        for q, d, k in ((a, -t, 1), (c, t, .92)):
            s.rod(q, q + d * .15, r * k * .86, cut, n=12)


def planks(s, at, along, length=24, wide=1.9, n=4, mat="plank"):
    t = unit(np.asarray(along, float))
    y = unit(np.cross(UP, t))
    R = np.stack([t, y, np.cross(t, y)], 1)
    for i in range(n):
        s.box(at + R @ V((i % 3 - 1) * .7, ((i % 2) - .5) * wide * 1.02, (i // 2 - .5) * 1.25), (length, wide, 1.15), mat + ("" if i % 3 else "2"), R)


def apron(s, b, mat, top=.62, low=-6.0, wide=62, out=.55, bib=34):
    """Leather or cloth in front, with a bib."""
    n = 13
    B = b.b
    rows = []
    x0, y0 = B["seat"]
    for lv in np.linspace(0, 1, 9):
        k = low + (0 - low) * lv * 1.6 if lv < .625 else (lv - .625) / .375 * top
        if k < 0:
            p, R = b.pelvis + V(0, 0, k), turn(b.pose["hips"], b.pose["lean"] * .3)
            rx, ry, w = x0 + .6, y0 + .5, wide
        else:
            p, R = b.at(k)
            t = smooth(0, .4, k) * (1 - smooth(.5, .9, k))
            rx, ry = B["belly"][0] * t + B["chest"][0] * (1 - t) + .2, B["belly"][1] * t + B["chest"][1] * (1 - t) + .2
            w = wide + (bib - wide) * smooth(.12, .4, k)
        gx, gy = b.girth(k)
        rx, ry = rx * gx, ry * gy
        a = np.radians(np.linspace(-w, w, n))
        q = np.stack([np.cos(a) * (rx + out), np.sin(a) * (ry + out), 0 * a], 1)
        if k < 0:
            for hip, knee, ank, _ in b.legs.values():
                for o, rad in ((hip + (knee - hip) * min(1, (hip[2] - p[2]) / max(hip[2] - knee[2], .1)), B["leg"][0]),):
                    d = R.T @ (o - p)
                    room = d[0] + rad + out + .5
                    q[:, 0] = np.maximum(q[:, 0], room * np.exp(-((q[:, 1] - d[1]) / 3.6) ** 2) + q[:, 0] * (1 - np.exp(-((q[:, 1] - d[1]) / 3.6) ** 2)))
        rows.append(p + q @ R.T)
    p = np.array(rows)
    s.grid(p, mat, closed=False)
    back = p.copy()
    c = p.mean((0, 1)) - b.C @ V(6, 0, 0)
    back = p + (c - p) / np.linalg.norm(c - p, axis=-1, keepdims=True) * .5
    s.grid(back[::-1], mat, closed=False)


def buckle(s, b, k, x, mat="metal", size=1.0):
    p, R = b.at(k)
    x *= b.girth(k)[0]
    s.box(p + R @ V(x, 0, 0), (.7, 2.3 * size, 1.9 * size), mat, R)


def hem(s, body, low, rx, ry, mat, high=.9, out=.42):
    """A coloured border at the lower end of a tunic."""
    trunk(s, body, [(low - .1, rx, ry), (low + high, rx, ry)], mat, out=out, close=False, hem=False)


def beads(s, b, k, rx, ry, mats, n=16, size=.62, fx=0.0):
    """Studs or beads around the trunk, in turn of these materials."""
    p, R = b.at(max(k, 0))
    gx, gy = b.girth(k)
    rx, ry = rx * gx, ry * gy
    p = p + V(0, 0, min(k, 0))
    for i in range(n):
        a = 2 * math.pi * i / n
        s.blob(p + R @ V(math.cos(a) * rx + fx, math.sin(a) * ry, 0), (size,) * 3, mats[i % len(mats)], R, (5, 6))


def collar(s, b, mat, second=None, wide=1.0):
    """The broad collar of the Egyptians, or any cloth around the neck."""
    p, R = b.at(1.0)
    wide *= min(1, b.girth(.8)[1] * 1.08)
    w = np.arange(28) * 2 * math.pi / 28
    rows = lambda ks: np.array([p + np.stack([np.cos(w) * x, np.sin(w) * y, np.full(28, z) - .8 * np.cos(w) * (z < -.4)], 1) @ R.T for x, y, z in ks])
    k = wide
    s.grid(rows([(4.3 * k, 5.4 * k, -2.0 * k), (3.9 * k, 4.8 * k, -1.2 * k), (2.9, 3.5, -.2)]), mat)
    s.grid(rows([(2.9, 3.5, -.2), (2.2, 2.4, .5), (1.6, 1.8, .4)]), second or mat)


def tail(s, b, mat, points, radii, flat=1.0):
    """Hair or feather that starts at the head: points in heads (radius = 1) in the frame of the head."""
    r = b.b["head"]
    s.tube([b.head + b.HEAD @ (V(*p) * r) for p in points], radii, mat, 9, 4, flat)


def topknot(s, b, mat="hair", band=None):
    r = b.b["head"]
    s.blob(b.head + b.HEAD @ V(-r * .5, 0, r * 1.2), (2.1, 2.0, 1.9), mat, b.HEAD, (7, 9))
    if band:
        s.blob(b.head + b.HEAD @ V(-r * .33, 0, r * 1.0), (1.75, 1.75, .55), band, b.HEAD, (6, 10))


def headband(s, b, mat, high=.42, wide=1.3, out=.95, knot=True):
    r, R = b.b["head"], b.HEAD
    k = math.sqrt(max(1 - high * high, .1))
    s.lathe(b.head, R @ turn(0, -8), [(r * k * .9, r * high - wide / 2), (r * k * .95 + out + .35, r * high - wide / 2), (r * k * .92 + out + .35, r * high + wide / 2), (r * k * .8, r * high + wide / 2)], mat, 26, soft=False)
    if knot:
        for m in (1, -1):
            tail(s, b, mat, [(-1.05, .06 * m, .2), (-1.35, .16 * m, -.1), (-1.4, .3 * m, -.5)], (.5, .8, .4), .5)


def hood(s, b, mat, tip=0.0):
    """Over the head and the shoulders."""
    r, R, at = b.b["head"], b.HEAD, b.head

    def form(p):
        q = p.copy()
        low = smooth(.1 * r, -1.05 * r, p[..., 2])
        q[..., 2] -= 1.6 * low
        q[..., 1] *= 1 + .12 * low
        q[..., 0] -= tip * smooth(.6 * r, 1.1 * r, p[..., 2])
        return q
    s.cap(at, R, (r * .98, r * .98, r * 1.03), lambda a: 46 - 118 * smooth(40, 62, abs(a)), 1.25, mat, .1, 5, form=form)
    collar(s, b, mat, wide=1.12)


def poncho(s, b, mat, border=None, low=.12, wide=1.0):
    B = b.b["belly"]
    lv = [(low, B[0] + 1.3 * wide, B[1] + 2.0 * wide), (low + .02, B[0] + 1.35 * wide, B[1] + 2.0 * wide), (.5, B[0] + .7, B[1] + 1.3), (.8, b.b["chest"][0] + .7, b.b["chest"][1] + 1.5), (.95, 3.3, 4.2), (1.03, 2.1, 2.4)]
    trunk(s, b, lv, mat, out=.2, folds=(.05, 7), hem=False)
    if border:
        trunk(s, b, [(low - .03, B[0] + 1.3 * wide, B[1] + 2.0 * wide), (low + .08, B[0] + 1.3 * wide, B[1] + 1.95 * wide)], border, out=.4, close=False)


def vest(s, b, mat, low=.02, gap=26, out=.5, levels=None):
    """Open in front."""
    B, K = b.b["belly"], b.b["chest"]
    trunk(s, b, levels or [(low, B[0] - .2, B[1] - .2), (.25, *B), (.5, B[0] - .3, B[1] - .2), (.75, *K), (.92, K[0] - 1.1, K[1] - 1.2)], mat, out=out, gap=(-gap, gap), hem=False)


def muscles(s, b, mat="skin", belly=1.0):
    """Of somebody with a bare chest: breast, shoulder blades, belly."""
    if FRIENDLY[0]:
        return
    K, B = b.b["chest"], b.b["belly"]
    gx, gy = b.girth(.72)
    p, R = b.at(.72)
    for m in (1, -1):
        s.blob(p + R @ V(K[0] * gx - 1.0, m * K[1] * gy * .42, 0), (1.7, 2.5, 1.7), mat, R @ turn(0, 0, 12 * m), (8, 12))
        s.blob(p + R @ V(-K[0] * gx + 1.0, m * K[1] * gy * .42, .6), (1.5, 1.9, 2.3), mat, R @ turn(0, 0, -12 * m), (8, 12))
    gx, gy = b.girth(.24)
    p, R = b.at(.24)
    s.blob(p + R @ V(B[0] * gx - 2.6 * belly, 0, 0), (3.6, 4.4, 2.7), mat, R, (10, 14))


def bosom(s, b, mat, size=1.0):
    if FRIENDLY[0]:
        return
    for m in (1, -1):
        s.blob(b.middle + b.C @ V(b.b["chest"][0] * b.girth(.7)[0] * .62, m * 2.0, -2.7), (2.0 * size, 1.9 * size, 1.8 * size), mat, b.C, (8, 10))


def bag(s, b, mat, side=-1, size=1.0, strap_=None):
    p, R = b.at(0)
    s.blob(p + R @ V(.4, side * (b.b["belly"][1] + 1.6), -1.4), (2.2 * size, 1.3 * size, 2.1 * size), mat, R, (8, 10))
    s.blob(p + R @ V(.4, side * (b.b["belly"][1] + 2.0), -.4), (2.3 * size, 1.2 * size, 1.2 * size), strap_ or mat, R, (7, 10))
