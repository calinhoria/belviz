#!/usr/bin/env python3
"""Read back all six shared noise maps through the actual GPU samplers."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
MAPS = {
    "noise_lq": (256, 1),
    "noise_lq_lite": (32, 1),
    "noise_mq": (256, 1),
    "noise_hq": (256, 1),
    "noisevol_lq": (32, 32),
    "noisevol_hq": (32, 32),
}


def probe():
    # Flatten each volume into a 256x128 atlas. Sample texel centers.
    body = ["shader_body {", "float2 probePos=floor(uv*texsize.xy-0.25);",
            "float4 result=0;", "float2 xy=(fmod(probePos,32.)+0.5)/32.;",
            "float z=(floor(probePos.x/32.)+8.*floor(probePos.y/32.)+0.5)/32.;"]
    for i, (name, (side, depth)) in enumerate(MAPS.items()):
        coord = f"(probePos+0.5)/{side}." if depth == 1 else "float3(xy,z)"
        body.append(f"if (frame>={2*i}. && frame<{2*i+2}.) "
                    f"result=tex{2 if depth == 1 else 3}D(sampler_pw_{name},{coord});")
    body += ["ret=fmod(frame,2.)<1. ? result.rgb : result.aaa;", "}"]
    return ("MILKDROP_PRESET_VERSION=201\nPSVERSION_COMP=2\nPSVERSION_WARP=0\n"
            "[preset00]\nfWaveAlpha=0\n" +
            "".join(f"comp_{i}=`{line}\n" for i, line in enumerate(body, 1)))


def main():
    seed = os.environ["BELVIZ_SEED"]
    folder = Path(os.getenv("BELVIZ_NOISE_DIR", ROOT / "target/compare"))
    with tempfile.TemporaryDirectory() as temp:
        preset = Path(temp, "noise.milk")
        preset.write_text(probe())
        work = Path(temp, "captures")
        subprocess.run([sys.executable, Path(__file__).with_name("diag.py"), preset, "0,1"],
                       env=dict(os.environ, BV_DIAG_DIR=str(work)), check=True)
        for engine in ("pm", "bv"):
            frames = np.memmap(work / f"{engine}.rgba", dtype=np.uint8, mode="r",
                               shape=(360, 360, 640, 4))
            for i, (name, (side, depth)) in enumerate(MAPS.items()):
                expected = np.fromfile(folder / f"{seed}-{name}.rgba", np.uint8)
                expected = expected.reshape(depth, side, side, 4)
                if depth > 1:
                    expected = expected.reshape(4, 8, side, side, 4).transpose(0, 2, 1, 3, 4)
                expected = expected.reshape(-1, side if depth == 1 else 256, 4)
                h, w = expected.shape[:2]
                actual = frames[2*i, :h, :w].copy()
                actual[..., 3] = frames[2*i+1, :h, :w, 0]
                np.testing.assert_array_equal(actual, expected, err_msg=f"{engine} {name}")
                print(engine, name, actual.size, "bytes identical")


if __name__ == "__main__":
    main()
