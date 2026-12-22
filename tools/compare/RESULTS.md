# BelViz comparison at seed 1

Reference build from projectM `569b46e305eeb7c4c23ba09cd24a471c1e940d90` with projectm-eval `22fb0cfd8f2dfbcd2b68f2443e7f44e19b32c09a`. Both renderers used the projectM texture pack plus filament.png and the 30–36 s clip of **BelutAI - Marele Premiu al Romaniei.mp3**, 48 kHz stereo. The control used an unpatched reference. Each score is the mean FFmpeg RGB SSIM of 360 raw frames at 640×360.

The unseeded run varies with the clock and random texture selection. Its counts describe one run. Reproducibility and similarity measure different things.

| Run | Scored | Errors | ≥0.99 | ≥0.95 | ≥0.90 | Mean SSIM |
|---|---:|---:|---:|---:|---:|---:|
| control-final | 558 | 0 | 10 | 61 | 82 | 0.528753 |
| seeded-final | 558 | 0 | 63 | 91 | 111 | 0.598626 |

## Repeatability

7 of 7 selected presets moved from unstable reference runs to exact RGB repeats across all 360 frames in both engines.

| Preset | Unseeded projectM MAE | Seeded projectM MAE | Seeded BelViz MAE | Seeded SSIM |
|---|---:|---:|---:|---:|
| Acid Sunrise | 52.051243 | 0.0 | 0.0 | 0.384069 |
| Washing Machine (V2) | 76.188429 | 0.0 | 0.0 | 0.045060 |
| Skin Dots Multi-layer 3 | 105.333469 | 0.0 | 0.0 | 0.217200 |
| Ritual Halostar | 49.211805 | 0.0 | 0.0 | 0.238741 |
| Thumbdrum Tokamak [crossfiring aftermath jelly mashup] | 109.446269 | 0.0 | 0.0 | 0.053988 |
| Geiss - Psychotic Roulette | 69.636437 | 0.0 | 0.0 | 0.087385 |
| predator-prey-spirals | 10.022898 | 0.0 | 0.0 | 0.521746 |

The full library produced 1116 matching pairs out of 1116 SHA-256 comparisons of all RGBA frames. See [the digest log](../../target/compare/seeded-self.jsonl).

All five native presets matched the original release renderer byte for byte with the seed enabled and disabled. All 52 tests passed in both configurations, including ignored tests. GPU readback matched every byte of all six shared noise maps in each engine.

The final rankings reuse completed entries for unchanged cases and refresh earlier renders after code changes. The seed 1 table contains 375 refreshed entries and 183 retained entries. The control contains 308 refreshed entries and 250 retained entries. The 90 early BelViz repeat checks were repeated on the final binary with unchanged hashes.

## Lowest 20 seeded scores

| Rank | Full preset filename | RGB SSIM |
|---:|---|---:|
| 1 | Eo.S. + Phat - vacuum deity watching you.milk | 0.038018 |
| 2 | martin - crystal palace.milk | 0.038240 |
| 3 | Stahlregen & baked + Geiss + Krash - Washing Machine (V2).milk | 0.045060 |
| 4 | Goody + martin - crystal palace - Ocular Anima.milk | 0.050378 |
| 5 | cope - digital sea.milk | 0.053785 |
| 6 | Geiss, Flexi + Stahlregen - Thumbdrum Tokamak [crossfiring aftermath jelly mashup].milk | 0.053988 |
| 7 | Rovastar + Flexi + Loadus + Geiss - Tone-mapped FractalDrop 4 [moebius edit].milk | 0.065406 |
| 8 | Goody - LSD Zoomtunnel.milk | 0.072200 |
| 9 | Mstress & Zylot - Acid UFO.milk | 0.075345 |
| 10 | martin - Geiss - Psychotic Roulette.milk | 0.087385 |
| 11 | Flexi - predator-prey-spirals [geiss' laplacian finish].milk | 0.093027 |
| 12 | martin - lightning [Goody tunnel artifact tweak].milk | 0.095011 |
| 13 | fiShbRaiN + geiss - witchcraft (Stahl's Mirror Crossfire Mix).milk | 0.097663 |
| 14 | martin - glass corridor.milk | 0.097724 |
| 15 | Rovastar - Solarized Space.milk | 0.105012 |
| 16 | Aderrasi + Flexi - Airhandler (Last Breath - Calm) [moebius morbid vision edit].milk | 0.105737 |
| 17 | Eo.S.+Phat Speak with the orb_rotation_mix_time_mod.milk | 0.112096 |
| 18 | Aderrasi - Songflower (Moss Posy).milk | 0.115700 |
| 19 | martin - gentle happiness.milk | 0.116846 |
| 20 | Goody + martin - crystal palace - Aqua Lumens.milk | 0.123747 |

[Full ranking](../../target/compare/seeded-final/ranking.csv) · [Control ranking](../../target/compare/control-final/ranking.csv) · [Comparison inputs](../../target/compare/seeded-final/inputs.json)

None of the lowest 20 emitted a Skipped warning in [frame diagnostics](../../target/compare/seeded-final/diagnostics.log). Across the full library, 23 script warnings remain in 16 files. Known differences include unsupported GPU rand expressions, EEL script limits, smoothed line geometry, blur history, shader rotation matrices and GPU filtering. Zero self-error does not imply matching output across engines.
