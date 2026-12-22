#!/usr/bin/env python3
"""Render every preset with projectM and BelViz, score RGB SSIM, and rank them.

The two engines stream raw frames through a pair of FIFOs into FFmpeg's SSIM
filter, so the 663 MB of per-preset RGBA data never touches disk. Results are
cached in results.jsonl and can be resumed with the same --output directory.
"""
import argparse
import csv
import hashlib
import html
import json
import math
import os
import re
import shutil
import subprocess as sp
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path

W, H, FRAMES = 640, 360, 360
RAW = W * H * 4 * FRAMES
SSIM_RE = re.compile(r"All:([-+0-9.eE]+)")


def parse_args():
    root = Path(__file__).resolve().parents[2]
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--presets", default=str(root / "examples"),
                   help="folder containing .milk presets (default: examples)")
    p.add_argument("--music", default=str(root / "target/compare/music.f32"),
                   help="6 s stereo float32 PCM at 48 kHz (default: target/compare/music.f32)")
    p.add_argument("--pm", default=str(root / "target/compare/projectm"),
                   help="projectM reference renderer")
    p.add_argument("--bv", default=str(root / "target/release/examples/compare_belviz"),
                   help="BelViz reference renderer")
    p.add_argument("--pm-lib", default=os.environ.get("BV_PM_LIB"),
                   help="optional DYLD_LIBRARY_PATH for a deterministic projectM build")
    p.add_argument("--output", default=str(root / "comparison-rank"),
                   help="result directory (default: comparison-rank)")
    p.add_argument("--jobs", type=int, default=2,
                   help="parallel presets; each job runs projectM, BelViz and FFmpeg")
    p.add_argument("--timeout", type=float, default=90.,
                   help="seconds allowed per preset")
    p.add_argument("--limit", type=int,
                   help="only process the first N presets (useful for testing)")
    p.add_argument("--filter", default="",
                   help="only presets whose filename contains this text")
    p.add_argument("--force", action="store_true", help="ignore cached results")
    p.add_argument("--retry-errors", action="store_true",
                   help="rerun cached presets whose status is error")
    return p.parse_args()


def preset_label(path: Path) -> str:
    stem = path.stem
    return stem.split(" - ", 1)[1] if " - " in stem else stem


def tail(path: Path, limit=240) -> str:
    try:
        text = path.read_text(errors="replace").strip().replace("\n", " ")
    except OSError:
        return ""
    return text[-limit:]


def score_one(total: int, path: Path, args, count: int) -> dict:
    started = time.time()
    base = {
        "file": str(path),
        "preset": preset_label(path),
        "status": "error",
        "ssim": None,
        "ssim_min": None,
        "ssim_max": None,
        "frames": 0,
        "elapsed_s": None,
        "error": "",
    }
    tmp = Path(tempfile.mkdtemp(prefix="belviz-rank-"))
    pm_fifo, bv_fifo = tmp / "pm.fifo", tmp / "bv.fifo"
    stats = tmp / "ssim.txt"
    pm_err, bv_err, ff_err = tmp / "pm.log", tmp / "bv.log", tmp / "ff.log"
    fds = []
    procs = []
    try:
        os.mkfifo(pm_fifo)
        os.mkfifo(bv_fifo)
        # Keep one read/write descriptor per FIFO open until all processes are
        # launched, otherwise FFmpeg or a renderer can block on opening a FIFO.
        fds = [os.open(pm_fifo, os.O_RDWR), os.open(bv_fifo, os.O_RDWR)]
        ff_cmd = [
            "ffmpeg", "-loglevel", "error", "-y",
            "-f", "rawvideo", "-pix_fmt", "rgba", "-s", f"{W}x{H}", "-framerate", "60", "-i", str(pm_fifo),
            "-f", "rawvideo", "-pix_fmt", "rgba", "-s", f"{W}x{H}", "-framerate", "60", "-i", str(bv_fifo),
            "-filter_complex",
            f"[0:v]format=gbrp[a];[1:v]format=gbrp[b];[a][b]ssim=stats_file={stats}",
            "-f", "null", "-",
        ]
        with open(ff_err, "wb") as ff_log:
            procs.append(("ffmpeg", sp.Popen(ff_cmd, stdout=sp.DEVNULL, stderr=ff_log)))
        env = os.environ.copy()
        (tmp / "examples").mkdir()
        (tmp / "examples/textures").symlink_to(args.textures, target_is_directory=True)
        env["BELVIZ_TEXTURES"] = str(args.textures)
        env["BELVIZ_NOISE_DIR"] = args.noise_dir
        if args.pm_lib:
            env["DYLD_LIBRARY_PATH"] = args.pm_lib + (
                ":" + env["DYLD_LIBRARY_PATH"] if env.get("DYLD_LIBRARY_PATH") else ""
            )
        with open(pm_err, "wb") as log:
            procs.append(("projectM", sp.Popen(
                [args.pm, str(path), args.music, str(pm_fifo)],
                env=env, cwd=tmp, stdout=sp.DEVNULL, stderr=log,
            )))
        with open(bv_err, "wb") as log:
            procs.append(("BelViz", sp.Popen(
                [args.bv, str(path), args.music, str(bv_fifo)],
                env=env, cwd=tmp, stdout=sp.DEVNULL, stderr=log,
            )))
        for fd in fds:
            os.close(fd)
        fds = []
        deadline = started + args.timeout
        errors = []
        for name, proc in procs:
            remaining = max(0.01, deadline - time.time())
            try:
                rc = proc.wait(timeout=remaining)
            except sp.TimeoutExpired:
                errors.append(f"{name} timeout")
                rc = None
            if rc not in (None, 0):
                log = {"projectM": pm_err, "BelViz": bv_err, "ffmpeg": ff_err}[name]
                detail = tail(log)
                errors.append(f"{name} exit {rc}" + (f": {detail}" if detail else ""))
        if errors:
            base["error"] = "; ".join(errors)
        elif not stats.exists():
            base["error"] = "ffmpeg produced no SSIM stats"
        else:
            values = []
            for line in stats.read_text(errors="replace").splitlines():
                match = SSIM_RE.search(line)
                if match:
                    value = float(match.group(1))
                    if math.isfinite(value):
                        values.append(value)
            if len(values) != FRAMES:
                base["frames"] = len(values)
                base["error"] = f"expected {FRAMES} SSIM frames, got {len(values)}"
            else:
                base.update(
                    status="ok",
                    frames=len(values),
                    ssim=round(sum(values) / len(values), 6),
                    ssim_min=round(min(values), 6),
                    ssim_max=round(max(values), 6),
                )
    except Exception as exc:  # keep one bad preset from stopping the batch
        base["error"] = f"{type(exc).__name__}: {exc}"
    finally:
        for _, proc in procs:
            if proc.poll() is None:
                proc.kill()
                try:
                    proc.wait(timeout=2)
                except sp.TimeoutExpired:
                    pass
        for fd in fds:
            try:
                os.close(fd)
            except OSError:
                pass
        shutil.rmtree(tmp, ignore_errors=True)
    base["elapsed_s"] = round(time.time() - started, 2)
    s = f"SSIM {base['ssim']:.4f}" if base["ssim"] is not None else base["status"]
    print(f"[{count:>3}/{total}] {s:>14}  {base['elapsed_s']:>5.1f}s  {path.name}", flush=True)
    return base


def write_outputs(out: Path, records: list[dict]):
    out.mkdir(parents=True, exist_ok=True)
    ok = [r for r in records if r["status"] == "ok"]
    bad = [r for r in records if r["status"] != "ok"]
    ok.sort(key=lambda r: (r["ssim"], r["preset"], r["file"]))
    bad.sort(key=lambda r: (r["preset"], r["file"]))
    ranked = []
    for i, r in enumerate(ok, 1):
        ranked.append({"rank": i, **r})
    for r in bad:
        ranked.append({"rank": None, **r})
    (out / "results.json").write_text(json.dumps(ranked, indent=2, ensure_ascii=False))
    with (out / "ranking.csv").open("w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["rank", "ssim_mean", "ssim_min", "ssim_max", "frames", "elapsed_s", "preset", "file", "status", "error"])
        for r in ranked:
            w.writerow([
                r["rank"] if r["rank"] is not None else "",
                "" if r["ssim"] is None else f"{r['ssim']:.6f}",
                "" if r["ssim_min"] is None else f"{r['ssim_min']:.6f}",
                "" if r["ssim_max"] is None else f"{r['ssim_max']:.6f}",
                r["frames"], r["elapsed_s"], r["preset"], r["file"], r["status"], r["error"],
            ])
    if ok:
        lo, hi = ok[0]["ssim"], ok[-1]["ssim"]
    else:
        lo = hi = 1.0
    span = max(hi - lo, 1e-9)
    rows = []
    for r in ranked:
        if r["ssim"] is None:
            bar, score = "", "—"
        else:
            pct = max(0, min(100, (r["ssim"] - lo) / span * 100))
            good = "ok" if r["ssim"] >= 0.95 else "mid" if r["ssim"] >= 0.8 else "bad"
            bar = f'<span class="bar"><i class="{good}" style="width:{pct:.1f}%"></i></span>'
            score = f"{r['ssim']:.4f}"
        rank = r["rank"] if r["rank"] is not None else "—"
        status = r["status"] if r["status"] == "ok" else f'<span class="err" title="{html.escape(r["error"])}">{html.escape(r["status"])}</span>'
        rows.append(
            "<tr>"
            f"<td class=num>{rank}</td><td>{score}</td><td>{bar}</td>"
            f"<td class=num>{r['ssim_min'] if r['ssim_min'] is not None else '—'}</td>"
            f"<td class=num>{r['elapsed_s']}</td>"
            f"<td>{html.escape(r['preset'])}</td><td>{status}</td></tr>"
        )
    page = f"""<!doctype html><html lang="ro"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>BelViz · ranking SSIM</title>
<style>
body{{margin:0;background:#0d1118;color:#eef3fb;font:14px/1.4 system-ui;padding:22px}}
main{{max-width:1300px;margin:auto}}h1{{margin:0 0 4px;letter-spacing:-.03em}}
p{{color:#9bacc2;margin:0 0 16px}}b{{color:#65dfc2}}
table{{width:100%;border-collapse:collapse;background:#141a24;border:1px solid #2a3548;border-radius:10px;overflow:hidden}}
th,td{{padding:8px 10px;border-bottom:1px solid #232e40;text-align:left;vertical-align:middle}}
th{{position:sticky;top:0;background:#192231;color:#b7c8dc;font-size:12px;text-transform:uppercase;letter-spacing:.06em}}
td.num{{font-variant-numeric:tabular-nums;white-space:nowrap}}tr:hover td{{background:#1b2637}}
.bar{{display:block;height:9px;background:#263348;border-radius:9px;min-width:120px;overflow:hidden}}
.bar i{{display:block;height:100%;border-radius:9px}}.bar i.ok{{background:#65dfc2}}.bar i.mid{{background:#f6ba82}}.bar i.bad{{background:#ff7b86}}
.err{{color:#ff9b9b}}.small{{font-size:12px;color:#8194ad}}
</style><main>
<h1>BelViz · SSIM ranking toate presetările</h1>
<p><b>{len(ok)}</b> reușite · <b>{len(bad)}</b> erori · SSIM RGB mediu per cadru (360 cadre, 640×360) · ordonate de la <b>cel mai mic</b> la <b>cel mai mare</b>.</p>
<table><thead><tr><th>#</th><th>SSIM mediu</th><th>distribuție</th><th>SSIM min</th><th>timp s</th><th>presetare</th><th>status</th></tr></thead>
<tbody>{''.join(rows)}</tbody></table>
<p class="small">SSIM: FFmpeg pe RGB necomprimat, față de projectM 569b46e. BELVIZ_SEED={html.escape(os.getenv("BELVIZ_SEED", "off"))}. Fișiere: ranking.csv, results.json.</p>
</main></html>"""
    (out / "ranking.html").write_text(page)
    return ok, bad


def main():
    args = parse_args()
    root = Path(__file__).resolve().parents[2]
    args.textures = Path(os.getenv("BELVIZ_TEXTURES", os.getenv("BV_TEXTURES", root / "target/compare/textures"))).resolve(strict=True)
    args.noise_dir = str(Path(os.getenv("BELVIZ_NOISE_DIR", root / "target/compare")).resolve())
    if not args.pm_lib and "BELVIZ_SEED" in os.environ:
        args.pm_lib = str(root / "target/projectm-seeded/lib")
    for key in ["pm", "bv", "music", "pm_lib"]:
        if getattr(args, key):
            setattr(args, key, str(Path(getattr(args, key)).resolve()))
    all_presets = sorted(Path(args.presets).resolve().glob("*.milk"))
    presets = all_presets
    if args.filter:
        presets = [p for p in presets if args.filter.lower() in p.name.lower()]
    if args.limit:
        presets = presets[:args.limit]
    if not presets:
        raise SystemExit(f"no .milk presets found in {args.presets}")
    for label, path in [("music", args.music), ("projectM", args.pm), ("BelViz", args.bv)]:
        if not Path(path).exists():
            raise SystemExit(f"missing {label}: {path}")
    out = Path(args.output)
    out.mkdir(parents=True, exist_ok=True)
    cache = out / "results.jsonl"
    metadata = out / "inputs.json"
    inputs = dict(seed=os.getenv("BELVIZ_SEED"), textures=str(args.textures),
                  audio_sha256=hashlib.sha256(Path(args.music).read_bytes()).hexdigest(),
                  pm_lib=args.pm_lib, noise_dir=args.noise_dir)
    if cache.exists() and not args.force and (not metadata.exists() or json.loads(metadata.read_text()) != inputs):
        raise SystemExit("Comparison inputs changed. Use a fresh output directory or --force.")
    metadata.write_text(json.dumps(inputs, indent=2))
    cached = {}
    if cache.exists() and not args.force:
        for line in cache.read_text(errors="replace").splitlines():
            try:
                rec = json.loads(line)
            except json.JSONDecodeError:
                continue
            if rec.get("status") == "error" and args.retry_errors:
                continue
            cached[rec["file"]] = rec
    if args.force and cache.exists():
        cache.unlink()
    records = [cached[str(p)] for p in all_presets if str(p) in cached]
    todo = [p for p in presets if str(p) not in cached]
    total = len(presets)
    done = total - len(todo)
    if records:
        print(f"resuming: {done}/{total} cached, {len(todo)} to run", flush=True)
    started = time.time()
    if todo:
        with ThreadPoolExecutor(max_workers=max(1, args.jobs)) as pool:
            futures = {
                pool.submit(score_one, total, path, args, done + i): path
                for i, path in enumerate(todo, 1)
            }
            with cache.open("a") as log:
                for fut in as_completed(futures):
                    try:
                        rec = fut.result()
                    except Exception as exc:
                        path = futures[fut]
                        rec = {"file": str(path), "preset": preset_label(path), "status": "error",
                               "ssim": None, "ssim_min": None, "ssim_max": None, "frames": 0,
                               "elapsed_s": None, "error": f"worker exception: {exc}"}
                    log.write(json.dumps(rec, ensure_ascii=False) + "\n")
                    log.flush()
                    records.append(rec)
    # Keep all cached presets from the folder, including when a --filter
    # run updates only a subset of an existing ranking.
    names = {str(p) for p in all_presets}
    records = [r for r in records if r["file"] in names]
    ok, bad = write_outputs(out, records)
    dt = time.time() - started
    print(f"\nDone in {dt:.1f}s: {len(ok)} ok, {len(bad)} errors")
    print(f"Wrote {out / 'ranking.csv'}, {out / 'results.json'}, {out / 'ranking.html'}")
    if ok:
        print("\nLowest 15 SSIM:")
        for r in ok[:15]:
            print(f"  {r['ssim']:.4f}  {r['preset']}")
        print("Highest 5 SSIM:")
        for r in ok[-5:]:
            print(f"  {r['ssim']:.4f}  {r['preset']}")
    if bad:
        print(f"\nErrors: {len(bad)} (see ranking.csv)")


if __name__ == "__main__":
    main()
