# Third-party material

BelViz is licensed under the GPL-3.0 (see `LICENSE`). It contains or follows the work below.

| What | Where | License |
|---|---|---|
| [projectM](https://github.com/projectM-visualizer/projectm) (569b46e) and projectm-eval, followed by the MilkDrop import | `src/milk*`, `src/custom.rs`, `src/eel.rs`, `src/wave_samples.rs`, `src/playlist_filter.rs`, `src/projectm-rs`, `tools/compare` | LGPL-2.1 (`tools/compare/projectM-LGPL-2.1.txt`), projectm-eval: MIT |
| MilkDrop FFT (Nullsoft) | `src/milk_audio.rs`, `tools/compare` | `tools/compare/MilkdropFFT-LICENSE.txt` |
| [js.nation](https://github.com/caseif/js.nation) by Max Roncace and Nathan Cook, whose motion is followed | `src/nation.rs` | LGPL-2.1 |
| Fonts of the themes | `presets/themes/*` | SIL OFL 1.1; the license is beside each font |
| Inter | `editor/dist/assets` | SIL OFL 1.1 |
| wgpu, naga and the other Rust crates | `Cargo.lock` | MIT, Apache-2.0 and similar, each as it states |
| React, Radix UI and the other packages of the editor | `editor/package-lock.json`, built into `editor/dist` | MIT and similar, each as it states |

## Fountain scene

`presets/scenes/fountain/skyline.jpg` is made from "Shanghai Bund" of Poly Haven
(https://polyhaven.com/a/shanghai_bund), CC0: cropped and put out of focus. The film curve
in `presets/scenes/fountain.belviz` and `presets/scenes/discoball.belviz` is Krzysztof Narkowicz's fit of ACES (CC0).
