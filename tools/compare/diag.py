#!/usr/bin/env python3
"""Render one preset with projectM and BelViz and print per-frame mean brightness and MAE.

usage: diag.py PRESET.milk [frames]   e.g. diag.py x.milk 1,5,30,100
Env: BV_TEXTURES (texture pack folder, default target/compare/textures),
     BV_MUSIC (f32le stereo 48k, default target/compare/music.f32),
     BV_PM_LIB (projectM dylib dir, default target/projectm/lib).
Writes pm.rgba / bv.rgba (640x360, 360 frames) into target/compare/diag/.
projectM sees textures through ./examples/textures relative to its cwd, so the
script runs both engines from a scratch folder that holds that path.
Use --self to run each engine twice. Any RGB difference returns status 1.
"""
import os, subprocess, sys
import numpy as np

root = os.path.abspath(os.path.join(os.path.dirname(__file__), "../.."))
work = os.path.abspath(os.environ.get("BV_DIAG_DIR", os.path.join(root, "target/compare/diag")))
tex = os.path.abspath(os.environ.get("BV_TEXTURES", os.path.join(root, "target/compare/textures")))
music = os.path.abspath(os.environ.get("BV_MUSIC", os.path.join(root, "target/compare/music.f32")))
seeded = "BELVIZ_SEED" in os.environ
default_lib = "target/projectm-seeded/lib" if seeded else "target/projectm/lib"
lib = os.path.abspath(os.environ.get("BV_PM_LIB", os.path.join(root, default_lib)))
args = [a for a in sys.argv[1:] if a != "--self"]
preset = os.path.abspath(args[0])
frames = [int(x) for x in args[1].split(",")] if len(args) > 1 else [1, 3, 10, 30, 100]
os.makedirs(work + "/examples", exist_ok=True)
link = work + "/examples/textures"
if os.path.islink(link) and os.path.realpath(link) != os.path.realpath(tex):
    sys.exit("Texture link points at another pack. Select a fresh BV_DIAG_DIR.")
if not os.path.islink(link):
    os.symlink(tex, link)
env = dict(os.environ, DYLD_LIBRARY_PATH=lib, BELVIZ_TEXTURES=tex)

env.setdefault("BELVIZ_NOISE_DIR", os.path.join(root, "target/compare"))

def run(cmd):
    if os.path.exists(cmd[-1]):
        os.unlink(cmd[-1])
    result = subprocess.run(cmd, cwd=work, env=env, capture_output=True, text=True, timeout=180)
    if result.returncode:
        sys.exit(f"{cmd[0]} failed ({result.returncode})\n{result.stderr}")
    if os.path.getsize(cmd[-1]) != 360 * 360 * 640 * 4:
        sys.exit(f"Incomplete capture: {cmd[-1]}")
    return result

def load(p):
    return np.memmap(p, np.uint8, mode="r").reshape(-1, 360, 640, 4)[..., :3]

pm = os.path.join(work, "pm.rgba")
bv = os.path.join(work, "bv.rgba")
run([root + "/target/compare/projectm", preset, music, pm])
r = run([root + "/target/release/examples/compare_belviz", preset, music, bv])
print("\n".join(l[:220] for l in r.stderr.splitlines() if "Adapter" not in l and "Apple" not in l))
a, b = load(pm), load(bv)
def mae(a, b):
    return abs(a.astype(np.int16) - b).mean()

failed = False
if "--self" in sys.argv:
    for label, binary, first in [
        ("pm", "/target/compare/projectm", a),
        ("bv", "/target/release/examples/compare_belviz", b),
    ]:
        path = os.path.join(work, label + "2.rgba")
        run([root + binary, preset, music, path])
        second = load(path)
        errors = [mae(x, y) for x, y in zip(first, second)]
        print(f"{label}-vs-{label} RGB MAE {np.mean(errors):.10g}, max frame MAE {max(errors):.10g}")
        failed |= any(errors)
        for i in frames:
            print(i, f"{label}-vs-{label} mae {errors[i]:.10g}")
for i in frames:
    print(i, "pm %.1f bv %.1f mae %.1f" % (a[i].mean(), b[i].mean(), mae(a[i], b[i])))
sys.exit(int(failed))
