# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The signs on the stones: solid shapes, as a chisel would cut them, white on nothing.

    python3 marks.py

Paths as in SVG, 24 x 24; holes by the even-odd rule. Writes marks.webp and marks.txt (name, x, y, w, h) into the crate."""
import math
import os
import re
from PIL import Image, ImageChops, ImageDraw

MARKS = dict(
    join="M4.500 2h2.800v20H4.500zM8.800 3c4 2 7-1.500 11.700.500v9c-4.700-2-7.700 1.500-11.700-.500z",
    load="M3 3h14.500L21 6.500V21H3zM6.300 13v6.200h11.400V13zM7.300 4.800v4.900h7.700V4.800zM12 5.700h1.900v3.100H12z",
    replays="M12 2.800a9.200 9.200 0 1 1-8.700 6.200l3 1.050A6 6 0 1 0 12 6v3.600L6.200 4.700 12 0zM10.200 8.600l5.600 3.400-5.600 3.400z",
    maps="M2 5.200l6-2.700v16.300L2 21.500zM9.400 2.500l5.200 2.700v16.300l-5.200-2.700zM16 5.200l6-2.700v16.300l-6 2.700z",
    editor="M2.500 21.500l1.400-6L14.200 5.200l4.600 4.600L8.500 20.100zM15.600 3.800l1.500-1.500a2.200 2.200 0 0 1 3.100 0l1.500 1.500a2.200 2.200 0 0 1 0 3.100l-1.500 1.500z",
    minds="M10.900 1.300h2.200v3.200h5.200a2.200 2.200 0 0 1 2.200 2.200v9.600a2.200 2.200 0 0 1-2.200 2.200H5.700a2.200 2.200 0 0 1-2.200-2.200V6.700a2.200 2.200 0 0 1 2.200-2.200h5.200zM6.700 8.200v3.800h3.700V8.200zM13.600 8.200v3.800h3.700V8.200zM7.400 14.300v1.900h9.200v-1.900zM.800 8.800h1.500v5.600H.800zM21.700 8.800h1.500v5.600h-1.500zM8 19.800h8v2.700H8z",
    options="M9.75 4.74L10.00 1.59L14.00 1.59L14.25 4.74L15.55 5.28L17.94 3.22L20.78 6.06L18.72 8.45L19.26 9.75L22.41 10.00L22.41 14.00L19.26 14.25L18.72 15.55L20.78 17.94L17.94 20.78L15.55 18.72L14.25 19.26L14.00 22.41L10.00 22.41L9.75 19.26L8.45 18.72L6.06 20.78L3.22 17.94L5.28 15.55L4.74 14.25L1.59 14.00L1.59 10.00L4.74 9.75L5.28 8.45L3.22 6.06L6.06 3.22L8.45 5.28zM12 8.300a3.700 3.700 0 1 0 .01 0z",
    honours="M6 2.500h12v2h3.200c0 4.200-1.600 6.800-4.700 7.400-.9 1.700-2 2.600-3.100 3v3.300h3.400v3.300H7.200v-3.300h3.400v-3.300c-1.100-.400-2.200-1.300-3.100-3C4.400 11.300 2.800 8.700 2.800 4.500H6zM4.900 6.400c.2 1.500.7 2.500 1.700 3.100C6.200 8.500 6 7.500 6 6.400zM19.100 6.400H18c0 1.100-.2 2.100-.6 3.100 1-.600 1.500-1.600 1.700-3.100z",
    library="M2.500 17h19v4.500h-19zM4.500 11h16v4.500h-16zM3 5h16v4.500H3z",
    thanks="M12 21.500C4 15.500 2.200 11.300 3.800 7.600 5.400 4 10 4 12 8c2-4 6.600-4 8.200-.400C21.800 11.300 20 15.500 12 21.500z",
    quit="M2.500 2h11.700v5.300h-3V5H5.500v14h5.700v-2.300h3V22H2.500zM9 10.400h7V6.600l6.500 5.400-6.500 5.400v-3.800H9z",
    dots="M5 8.500L8.200 12 5 15.500 1.800 12zM12 8.500l3.200 3.500-3.200 3.500L8.800 12zM19 8.500l3.200 3.500-3.200 3.500-3.200-3.500z",
    ship="M11 2v12H4.500C6 9 8.500 5 11 2zM12.600 4c3 2.500 5 6 5.600 10h-5.600zM2.500 16h19c-1 3-2.800 5-5 5.500h-9C5 21 3.300 19 2.500 16z",
    mouse="M12 2a6.500 6.500 0 0 1 6.500 6.500v7a6.500 6.500 0 0 1-13 0v-7A6.500 6.500 0 0 1 12 2zM11 5v5h2V5z",
    pad="M7 6h10c3 0 4.500 3 5.300 7.500.700 4-2.300 5.500-4.300 3L16.300 14.500H7.700L6 16.500c-2 2.500-5 1-4.300-3C2.500 9 4 6 7 6zM7 8v1.500H5.500v1.600H7v1.500h1.600v-1.500h1.500V9.500H8.600V8zM15 9.200a1.100 1.100 0 1 0 2.200 0a1.100 1.100 0 1 0-2.200 0M17 11.400a1.100 1.100 0 1 0 2.200 0a1.100 1.100 0 1 0-2.200 0",
    finger="M9.500 2.500a1.800 1.800 0 0 1 3.600 0V10l5 1.200c1.500.4 2.300 1.500 2 3l-1 5c-.3 1.400-1.300 2.300-2.800 2.300h-4.500c-1 0-1.800-.4-2.500-1.200L4.800 14.800c-1.200-1.500.6-3.200 2.100-2.100L9.500 14.500z",
    loading="M5 2h14v3.200h-1.400c-.2 3-2 4.900-3.900 6.800 1.900 1.900 3.700 3.800 3.900 6.800H19V22H5v-3.200h1.400c.2-3 2-4.900 3.900-6.800C8.400 10.100 6.600 8.200 6.400 5.200H5z",
    there="M9.500 20L2 12.500l3-3 4.500 4.500L19 4.500l3 3z",
    away="M6 10.300h12v3.400H6z",
    people="M8 3a3.600 3.600 0 1 0 .01 0zM16.500 4.500a3 3 0 1 0 .01 0zM1.500 21v-4.500c0-3.500 2.900-5.300 6.500-5.300s6.500 1.800 6.500 5.300V21zM16 21v-4.500c0-2-.7-3.700-1.900-4.900.7-.200 1.500-.300 2.400-.300 3.200 0 6 1.600 6 4.700v5z",
    play="M5.500 2.500L20.500 12 5.500 21.500z",
    folder="M2 4.500h7.500l2 3H22v13H2zM4.200 11h15.600v1.700H4.200z",
    shield="M12 1.800l9 3v6.700c0 5-3.500 8.700-9 10.700-5.500-2-9-5.700-9-10.700V4.800zM12 5l-6 2v4.600c0 3.300 2.100 5.700 6 7.400z",
    keys="M1.500 7.500h9.500v9H1.500zM13 7.500h9.500v9H13zM3.800 9.800v4.400h4.900V9.800zM15.300 9.800v4.400h4.900V9.800z",
    anvil="M2 6h4.500V4.500H22V8c-3.500.200-5.500 1.500-6 4.500V15h3v4.500H6V15h3v-2.500C5 12.300 2.600 10 2 6z",
    crown="M2.500 6.500l4.700 4L12 3l4.800 7.500 4.700-4L19.500 17h-15zM4.500 18.700h15V21.500h-15z",
    chain="M1 5.500h7.500v13H1zM15.500 5.500H23v13h-7.500zM9.900 7.400L14.300 12 9.900 16.600z",
    feather="M21.500 2C13 2.500 6.500 7 5.500 14.500L2.500 21l1.500.800 3-4.800c8 .500 13.500-6 14.500-15zM8 14.500l8-8.500-6.200 9z",
)
SIZE, FINE = 96, 6


def flat(path):
    """Its outlines as points."""
    words = re.findall(r"[MmLlHhVvCcSsAaZz]|-?(?:\d+\.?\d*|\.\d+)", path)
    out, i, x, y, last, op = [], 0, 0.0, 0.0, None, ""

    def num(n):
        nonlocal i
        q = [float(w) for w in words[i:i + n]]
        i += n
        return q
    while i < len(words):
        if words[i].isalpha():
            op = words[i]
            i += 1
        low, dx, dy = op.lower(), x if op.islower() else 0, y if op.islower() else 0
        ctrl = None
        if low == "z":
            x, y = out[-1][0]
        elif low == "m":
            a, b = num(2)
            x, y = a + dx, b + dy
            out.append([(x, y)])
            op = "l" if op == "m" else "L"
        elif low == "l":
            a, b = num(2)
            x, y = a + dx, b + dy
            out[-1].append((x, y))
        elif low == "h":
            x = num(1)[0] + dx
            out[-1].append((x, y))
        elif low == "v":
            y = num(1)[0] + dy
            out[-1].append((x, y))
        elif low in "cs":
            q = num(6 if low == "c" else 4)
            q = [v + (dx if n % 2 == 0 else dy) for n, v in enumerate(q)]
            if low == "s":
                q = ([2 * x - last[0], 2 * y - last[1]] if last else [x, y]) + q
            for k in range(1, 17):
                t = k / 16
                w = ((1 - t) ** 3, 3 * t * (1 - t) ** 2, 3 * t * t * (1 - t), t ** 3)
                out[-1].append((w[0] * x + w[1] * q[0] + w[2] * q[2] + w[3] * q[4], w[0] * y + w[1] * q[1] + w[2] * q[3] + w[3] * q[5]))
            ctrl, (x, y) = (q[2], q[3]), q[4:]
        elif low == "a":
            rx, ry, _, big, sweep, a, b = num(7)
            x1, y1 = a + dx, b + dy
            px, py = (x - x1) / 2, (y - y1) / 2
            k = max(1, math.sqrt(px * px / rx / rx + py * py / ry / ry))
            rx, ry = rx * k, ry * k
            q = max(0, rx * rx * ry * ry - rx * rx * py * py - ry * ry * px * px) / (rx * rx * py * py + ry * ry * px * px)
            q = math.sqrt(q) * (-1 if big == sweep else 1)
            cx, cy = q * rx * py / ry, -q * ry * px / rx
            t0, t1 = math.atan2((py - cy) / ry, (px - cx) / rx), math.atan2((-py - cy) / ry, (-px - cx) / rx)
            if sweep and t1 < t0:
                t1 += 2 * math.pi
            if not sweep and t1 > t0:
                t1 -= 2 * math.pi
            mx, my = (x + x1) / 2, (y + y1) / 2
            out[-1] += [(mx + cx + rx * math.cos(t), my + cy + ry * math.sin(t)) for t in (t0 + (t1 - t0) * n / 24 for n in range(1, 25))]
            x, y = x1, y1
        last = ctrl
    return out


def main():
    cols = 8
    sheet = Image.new("L", (cols * SIZE, -(-len(MARKS) // cols) * SIZE))
    lines = []
    for n, (name, path) in enumerate(MARKS.items()):
        d = SIZE * FINE
        im = Image.new("1", (d, d))
        for line in flat(path):
            one = Image.new("1", (d, d))
            ImageDraw.Draw(one).polygon([(x * d / 24, y * d / 24) for x, y in line], fill=1)
            im = ImageChops.logical_xor(im, one)
        at = n % cols * SIZE, n // cols * SIZE
        sheet.paste(im.convert("L").resize((SIZE, SIZE), Image.LANCZOS), at)
        lines.append(f"{name} {at[0]} {at[1]} {SIZE} {SIZE}")
    out = os.path.dirname(os.path.abspath(__file__)) + "/../../../crates/wusel-skin-stone/assets/marks"
    white = Image.new("L", sheet.size, 255)
    Image.merge("RGBA", (white, white, white, sheet)).save(out + ".webp", lossless=True, method=6, exact=True)
    with open(out + ".txt", "w") as f:
        f.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
