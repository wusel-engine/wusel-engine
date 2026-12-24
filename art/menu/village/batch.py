# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Several small pictures with one start of Blender: blender -b --python batch.py -- script.py args… + script.py args…"""
import os, runpy, sys, time, traceback
HERE = os.path.dirname(os.path.abspath(__file__))
steps, bad = " ".join(sys.argv[sys.argv.index("--") + 1:]).split(" + "), 0
for s in steps:
    w, t = s.split(), time.time()
    for m in list(sys.modules):                            # nothing may point to what the last scene had
        if (getattr(sys.modules[m], "__file__", "") or "").startswith(os.path.dirname(os.path.dirname(HERE))) and m != "__main__":
            del sys.modules[m]
    sys.argv = ["blender", "--"] + w[1:]
    try:
        runpy.run_path(os.path.join(HERE, w[0]), run_name="__main__")
    except SystemExit:
        pass
    except Exception:
        traceback.print_exc()
        bad = 1
    print("STEP", s, round(time.time() - t), "s", flush=True)
sys.exit(bad)
