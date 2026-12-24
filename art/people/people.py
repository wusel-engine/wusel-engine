# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Paints figures: every one is registered in outfits.F with its looks, its body, how to dress it, and its moves.

    blender -b --python people.py -- OUT FIGURE[,FIGURE] MOVE[,MOVE] [TIMES] [draft]

`*` stands for all moves. A draft has only four frames and three directions."""
import os
import sys
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from figure import Body, Shape
from outfits import F
import trades
for more in ("workers", "fighters", "guests", "guests3"):
    if os.path.exists(os.path.join(os.path.dirname(os.path.abspath(__file__)), more + ".py")):
        __import__(more)


def build(name, move, only=None):
    """The shapes of all frames of a move, or None for those not in only(number of frames)."""
    f = F[name]
    shapes = []
    frames = f["moves"][move](f["build"])
    only = only and only(len(frames))
    for i, (pose, extra) in enumerate(frames):
        if only and i not in only:
            shapes.append(None)
            continue
        s, b = Shape(), Body(f["build"], pose)
        extra["plank"] = "plank" in move
        f["dress"](s, b, extra)
        shapes.append(s)
    return shapes, f["looks"], f["manner"]


if __name__ == "__main__":
    import time
    import paint
    a = sys.argv[sys.argv.index("--") + 1:]
    draft = a[-1] == "draft"
    a = a[:-1] if draft else a
    out, names, which, times = a[0], a[1].split(","), a[2], int(a[3]) if len(a) > 3 else 3
    for name in names:
        for move in (F[name]["moves"] if which == "*" else which.split(",")):
            t = time.time()
            shapes, looks, manner = build(name, move)
            more = {}
            if draft:
                last = len(shapes) - 1
                shapes = [shapes[round(i * last / (4 if move.startswith("walk") else 3))] for i in range(4)]
                more = dict(headings=[paint.HEADINGS[k] for k in (1, 3, 5)])
            if F[name]["build"].get("wide"):  # long weapons need room
                more.update(cell=dict(s3=(96, 80), s4=(132, 112))[manner], point=dict(s3=(46, 54), s4=(64, 76))[manner])
                if move == "die" and manner == "s3":  # a standard reaches far when he lies there
                    more.update(cell=(128, 108), point=(62, 68))
            q = time.time()
            body, grey, fallen = paint.sheet(shapes, looks, manner, f"{out}/{name}-{move}", times, **more)
            np.savez_compressed(f"{out}/{name}-{move}{'-draft' if draft else ''}.npz", body=body, grey=grey, shadow=fallen, point=more.get("point", paint.MANNERS[manner]["point"]))
            print(f"{name} {move}: {body.shape[1]} frames, {q - t:.1f} + {time.time() - q:.1f} s", flush=True)
