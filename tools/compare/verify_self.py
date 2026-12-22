#!/usr/bin/env python3
"""Check exact frame reproducibility without retaining full-size captures."""
import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
WORK = ROOT / "target/compare"


def capture(exe, preset, env, cwd):
    # Both command-line renderers accept /dev/stdout as a binary output file.
    digest = hashlib.sha256()
    size = 0
    with tempfile.TemporaryFile() as log:
        with subprocess.Popen([exe, preset, env["BV_MUSIC"], "/dev/stdout"],
                              stdout=subprocess.PIPE, stderr=log, cwd=cwd, env=env) as proc:
            for chunk in iter(lambda: proc.stdout.read(1024 * 1024), b""):
                digest.update(chunk)
                size += len(chunk)
            if proc.wait() or size != 640 * 360 * 4 * 360:
                log.seek(0)
                raise RuntimeError(f"{exe.name} returned {proc.returncode}, {size} bytes, "
                                   + log.read().decode(errors="replace")[-512:])
    return digest.hexdigest()


def verify(exe, preset, env, cwd):
    try:
        pair = [capture(exe, preset, env, cwd) for _ in range(2)]
        return dict(preset=preset.name, engine=exe.name, identical=pair[0] == pair[1], sha256=pair)
    except Exception as exc:
        return dict(preset=preset.name, engine=exe.name, identical=False, error=str(exc))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--limit", type=int)
    parser.add_argument("--engine", choices=["projectm", "compare_belviz"])
    args = parser.parse_args()
    env = os.environ.copy()
    if "BELVIZ_SEED" not in env:
        parser.error("set BELVIZ_SEED")
    env.setdefault("BELVIZ_NOISE_DIR", str(WORK))
    env.setdefault("BELVIZ_TEXTURES", str(WORK / "textures"))
    env.setdefault("BV_MUSIC", str(WORK / "fresh.f32"))
    env["DYLD_LIBRARY_PATH"] = env.get("BV_PM_LIB", str(ROOT / "target/projectm-seeded/lib"))
    presets = sorted((ROOT / "examples").glob("*.milk"))[:args.limit]
    engines = [WORK / "projectm", ROOT / "target/release/examples/compare_belviz"]
    if args.engine:
        engines = [exe for exe in engines if exe.name == args.engine]
    if not presets:
        parser.error("no presets to verify")
    failed = 0
    with tempfile.TemporaryDirectory() as cwd, args.output.open("x") as output:
        (Path(cwd) / "examples").mkdir()
        (Path(cwd) / "examples/textures").symlink_to(Path(env["BELVIZ_TEXTURES"]).resolve(strict=True))
        with ThreadPoolExecutor(max_workers=args.jobs) as pool:
            jobs = [pool.submit(verify, e, p, env, cwd) for p in presets for e in engines]
            for i, future in enumerate(as_completed(jobs), 1):
                result = future.result()
                print(json.dumps(result, ensure_ascii=False), file=output, flush=True)
                if not result["identical"]:
                    failed += 1
                    print(result, flush=True)
                if i % 20 == 0 or i == len(jobs):
                    print(f"{i}/{len(jobs)} engine/preset pairs, {failed} failures", flush=True)
    raise SystemExit(int(failed != 0))


if __name__ == "__main__":
    main()
