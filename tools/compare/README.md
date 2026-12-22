# Comparație Aderrasi pe macOS

Din rădăcina proiectului, cu CMake, Clang, Cargo, FFmpeg și Python 3 cu NumPy și Pillow. Folosește un director de build liber. Pentru rularea inițială am utilizat directorul temporar /tmp/bv-projectm pentru surse și /tmp/bv-pmbuild pentru CMake.

```sh
mkdir -p target/compare
git clone https://github.com/projectM-visualizer/projectm.git target/pm-src
git -C target/pm-src checkout 569b46e305eeb7c4c23ba09cd24a471c1e940d90
git -C target/pm-src submodule update --init --recursive
cmake -S target/pm-src -B target/pm-build -DCMAKE_BUILD_TYPE=Release -DENABLE_PLAYLIST=OFF -DENABLE_SYSTEM_PROJECTM_EVAL=OFF -DCMAKE_INSTALL_PREFIX="$PWD/target/projectm"
cmake --build target/pm-build -j4 --target install
clang++ -O3 -std=c++17 tools/compare/projectm.cpp -Itarget/projectm/include -Ltarget/projectm/lib -lprojectM-4 -Wl,-rpath,$PWD/target/projectm/lib -framework OpenGL -o target/compare/projectm
cargo build --release --example compare_belviz
ffmpeg -ss 30 -i "$SONG" -t 6 -ar 48000 -ac 2 -f f32le target/compare/music.f32
python3 tools/compare/run.py
python3 tools/compare/report.py
python3 tools/compare/viewer.py
```

Setează SONG la fișierul audio ales. Testul inițial a folosit BelutAI - Marele Premiu al Romaniei.mp3. Sunt necesari aproximativ 3,4 GB pentru capturile RGBA intermediare. Scripturile rescriu fișierele de rezultat. Clipurile din comparison includ fragmentul audio local.

Fiecare motor primește 800 de eșantioane stereo pe pas, cu timpul i/60. Motoarele analizează separat același flux audio. În BelViz, fereastra FFT de 2048 de eșantioane avansează la fiecare cadru. Rularea este offscreen pe Apple M1, cu finalizarea GPU a fiecărui cadru înaintea următorului. Rulările de performanță alternează ordinea motoarelor și exclud citirea pixelilor, scrierea pe disc, deschiderea presetării și primele 60 de cadre. Pentru fiecare rundă, FPS = 300 împărțit la timpul total în secunde al cadrelor 60–359. Raportul prezintă mediana celor trei rezultate. Aceste măsurători includ procesarea audio și sincronizarea CPU/GPU. Diferențele dintre OpenGL și Metal, efectele omise, algoritmii audio și aleatorietatea pot afecta rezultatele.

SSIM este media canalelor RGB calculată de FFmpeg pe fiecare pereche de cadre necomprimate, inclusiv primele 60 de cadre. MAE este media diferențelor absolute RGB pe o scară de 0–255. Numerele cadrelor încep cu 0. Capturile PNG conțin imaginile la rezoluția de randare. Videoclipurile H.264 servesc doar pentru vizionare.

## Comparația modurilor originale

Pentru a păstra referința, folosește cadrele projectM și sunetul din prima rundă. Timpii se măsoară din nou pentru ambele motoare. Rulează comenzile după ce ai recompilat exemplul compare_belviz în Release.

```sh
export BV_WORK=target/wave-test BV_FIXED_PM=1 BV_REPORT=comparison-wave
mkdir -p "$BV_WORK"
for f in target/compare/*-pm.rgba target/compare/music.f32; do
  cp "$f" "$BV_WORK/"
done
python3 tools/compare/run.py
python3 tools/compare/report.py
python3 tools/compare/viewer.py
python3 tools/compare/delta.py
```

Fișierele delta compară cadrele originale din comparison cu cele din comparison-wave. Dacă există target/wave-test/legacy.rgba cu randarea vechii conversii Airhandler după repararea postprocesării, delta.py generează și decupaj.png.

## Comparația efectelor de feedback

Folosește aceleași comenzi de comparație cu `BV_WORK=target/fx-test`, `BV_FIXED_PM=1`, `BV_REPORT=comparison-fx` și `BV_BASELINE=comparison-wave`. Referința este aceeași captură brută projectM. delta.py verifică numele, indicii, timpii și media RGB a referinței pe toate cadrele, apoi compară pixelii projectM din cele zece capturi. Rezultatele includ delta.csv și fișierele delta-*.png. Rulează scriptul gallery.py pentru galeria comparativă. FPS-urile sunt noi pentru ambele motoare.

## Comparația audio

Referința folosește obiectele CMake projectM 569b46e și fluxul stereo float32 la 48 kHz din testul vizual. Pentru macOS, după compilarea referinței și a exemplului compare_belviz în release, rulează din rădăcina proiectului.

```sh
export BV_WORK=target/audio-test BV_FIXED_PM=1 BV_REPORT=comparison-audio BV_BASELINE=comparison-fx
mkdir -p target/audio-test
for f in target/compare/*pm.rgba target/compare/music.f32; do ln -sf "../compare/$(basename "$f")" target/audio-test/; done
clang++ -O3 -std=c++17 -DPROJECTM_CXX_STATIC_DEFINE -I/tmp/bv-projectm/src/libprojectM -I/tmp/bv-pmbuild/src/api/include tools/compare/audio_ref.cpp /tmp/bv-pmbuild/src/libprojectM/Audio/CMakeFiles/Audio.dir/*.cpp.o -o target/audio-test/ref
target/audio-test/ref <target/compare/music.f32 >target/audio-test/pm.bin
rustc --edition 2021 -O tools/compare/audio_rust.rs -o target/audio-test/rust
target/audio-test/rust <target/compare/music.f32 >target/audio-test/rust.bin
python3 tools/compare/audio_metrics.py
for script in run report viewer delta gallery; do python3 tools/compare/$script.py || exit 1; done
```

Fișierul audio.csv conține cele opt niveluri pentru fiecare motor, diferențele absolute și eroarea maximă pe cadru pentru FFT și undă. Pragurile numerice din audio_metrics.py se aplică acestui fragment de 360 de cadre.

## Comparația grilei projectM

Se folosesc comenzile pentru testul vizual de mai sus cu `BV_WORK=target/grid-test`, `BV_REPORT=comparison-grid`, `BV_FIXED_PM=1` și `BV_BASELINE=comparison-audio`. Creează în noul director de lucru aceleași legături la music.f32 și la cele cinci fișiere *pm.rgba. Rulează run.py, report.py, viewer.py, delta.py și gallery.py. Cele trei runde de performanță rulează ambele motoare fără limitare. Cronologia simulată rămâne la 60 Hz.

Grila și transformările au ca referință PerPixelMesh.cpp și Shaders/PresetWarpVertexShaderGlsl330.vert din src/libprojectM/MilkdropPreset la revizia 569b46e. Comparăm imaginea finală, deci SSIM include și efectele diferențelor de rasterizare, ale undelor și ale compoziției.

projectM inițializează aleatoriu cele patru offset-uri de nuanță ale compoziției la încărcarea fiecărei presetări, deci două rulări ale referinței diferă cromatic. BelViz folosește offset-uri zero deterministe. Pentru măsurători reproductibile ale fidelității structurale, fixează offset-urile din build-ul local projectM la {0, 0, 0, 0} sau păstrează aceeași captură de referință pentru toate rundele.

## Clasament SSIM pentru toate presetările

`rank_presets.py` rulează toate fișierele `examples/*.milk` prin ambele motoare, trimite cadrele direct prin FIFO în filtrul SSIM al FFmpeg (fără fișiere RGBA intermediare) și scrie rezultatele ordonate crescător după SSIM mediu. Rulează din rădăcina proiectului:

```sh
cargo build --release --example compare_belviz
python3 tools/compare/rank_presets.py --jobs 2 --pm-lib /tmp/bv-fixedlib --output comparison-rank
# fără build fixat, projectM are offset-uri de nuanță aleatorii:
python3 tools/compare/rank_presets.py --jobs 2 --output comparison-rank
```

Rezultatele sunt în `comparison-rank/ranking.csv`, `results.json` și `ranking.html`. `results.jsonl` permite reluarea; `--force` reia tot, `--limit N` și `--filter text` limitează rularea, iar `--retry-errors` reîncearcă doar presetările eșuate. Fiecare presetare are timeout propriu (`--timeout`, implicit 90 s).

## Seeded comparison on macOS

This is a local testing build of LGPL-2.1 projectM. The patch also changes
the pinned projectm-eval submodule. Apply it **after** checking out the
submodule, from a clean reference tree. Keep the unmodified installation
in target/projectm or target/projectm-reference for control runs.

```sh
mkdir -p target/compare
git clone --no-checkout https://github.com/projectM-visualizer/projectm.git target/pm-src
git -C target/pm-src checkout 569b46e305eeb7c4c23ba09cd24a471c1e940d90
git -C target/pm-src submodule update --init --recursive
git -C target/pm-src apply "$PWD/tools/compare/projectm-seed.patch"
cmake -S target/pm-src -B target/pm-build -DCMAKE_BUILD_TYPE=Release \
  -DENABLE_PLAYLIST=OFF -DENABLE_SYSTEM_PROJECTM_EVAL=OFF \
  -DCMAKE_INSTALL_PREFIX="$PWD/target/projectm-seeded"
cmake --build target/pm-build -j4 --target install
export BV_PM_LIB="$PWD/target/projectm-seeded/lib"
clang++ -O3 -std=c++17 tools/compare/projectm.cpp -Itarget/projectm-seeded/include \
  -L"$BV_PM_LIB" -lprojectM-4 -Wl,-rpath,"$BV_PM_LIB" -framework OpenGL -o target/compare/projectm
cargo build --release --example compare_belviz
rustc --edition 2021 -O tools/compare/noise.rs -o target/compare/noise
```

Use a dedicated directory containing the projectM texture pack and the
repository's filament.png. Both scripts link the same directory into the
scratch working directory as examples/textures. The PCM below has SHA-256
`eca52849199eb88114d94beaf8c891954f7fec222ea70d5ef4e59de11b91a0b9`
for the local song and FFmpeg build used in this audit.

```sh
git clone https://github.com/projectM-visualizer/presets-milkdrop-texture-pack target/texture-pack
export BELVIZ_TEXTURES="$PWD/target/compare/textures"
mkdir -p "$BELVIZ_TEXTURES"
cp -R target/texture-pack/textures/. "$BELVIZ_TEXTURES/"
cp examples/textures/filament.png "$BELVIZ_TEXTURES/"
export BV_MUSIC="$PWD/target/compare/fresh.f32"
ffmpeg -ss 30 -i "/path/to/song.mp3" \
  -t 6 -ar 48000 -ac 2 -f f32le "$BV_MUSIC"
export BELVIZ_SEED=1 BELVIZ_NOISE_DIR="$PWD/target/compare"
target/compare/noise
python3 tools/compare/check_noise.py
find examples -type f \( -iname '*Acid Sunrise*' -o -iname '*Washing Machine*V2*' \
  -o -iname '*Skin Dots Multi-layer 3*' -o -iname '*Ritual Halostar*' \
  -o -iname '*Thumbdrum Tokamak*' -o -iname '*Psychotic Roulette*' \
  -o -iname '* - predator-prey-spirals.milk' \) -print0 | \
  xargs -0 -n1 python3 tools/compare/diag.py --self
python3 tools/compare/rank_presets.py --music "$BV_MUSIC" --output target/compare/seeded-rank --jobs 4
python3 tools/compare/verify_self.py --jobs 4 --output target/compare/seeded-self.jsonl
```

Use a fresh output directory for changed binaries, presets or texture
contents. The rank cache checks the seed, music digest and input paths.
verify_self.py compares SHA-256 of all 331,776,000 RGBA bytes per render.
check_noise.py reads RGB and alpha separately at texel centres, including
every Z slice. Filtered sample results can still differ by rounding.
Unset BELVIZ_SEED for ordinary rendering. Use an unpatched BV_PM_LIB
for a reference control. Do not mix the two runs in one output directory.

### Comparison PRNG

Use a canonical decimal unsigned 32-bit BELVIZ_SEED. Each stream starts at
`BELVIZ_SEED XOR FNV1a32(name) XOR index`, replacing zero with one.
Hash the ASCII bytes without a terminator. Start at 2166136261 and for
each byte XOR it in, then multiply by 16777619 modulo 2³². Index is zero
except for rand_frame, where it is the zero-based frame number. Each draw
updates the unsigned state in order with XOR of itself shifted left 13,
right 17, then left 5, truncating to 32 bits after each operation. The
new state is the output. Use `output % max(1, floor(n))` for integer
rand(n), and `(output >> 8) / 16777216` for a float in [0,1).
Seed 1 on stream eel gives 15, 7, 94, 93, 50, 0 for six rand(100) calls.
This generator is only for reproducible comparisons.

| Stream | projectM patch | BelViz |
|---|---|---|
| noise_lq, noise_lq_lite, noise_mq, noise_hq | MilkdropNoise.cpp reads raw GL_RGBA unsigned bytes | milk_textures.rs reads Rgba8Unorm, generated by noise.rs on 256, 32, 64, 32 grids with output sides 256, 32, 256, 256 |
| noisevol_lq, noisevol_hq | Same loader with GL_TEXTURE_3D | 32³ and 8³ grids, both output 32³ |
| randNN[_prefix] | TextureManager.cpp hashes the lowercase key | milk_textures.rs uses the same sorted unique lowercase stems, filtered by prefix |
| rand_preset and rand_frame | MilkdropShader.cpp supplies four floats per vector | milk_seed.rs fills the frame buffer, hlsl.rs binds the vectors for both stages |
| hue | PresetState.cpp consumes four integers | milk_echo.wgsl uses the same offsets, bounds 64841, 53751, 42661, 31571 times 0.01 |
| eel | TreeFunctions.c advances one stream per process | expr.rs advances a renderer-owned stream during draw, shared by frame and custom object scripts |
| rotations | MilkdropShader.cpp uses a separate stream | rotation matrices remain unsupported |
| initial time | TimeKeeper.cpp starts exactly at zero | compare_belviz supplies i/60 |
| particles | outside reference | native simulation stays independent of BELVIZ_SEED |

Noise lattices take the high byte per channel in RGBA order and use periodic
Catmull-Rom interpolation before rounding. Files are named SEED-NAME.rgba
with X fastest, followed by Y and Z. Never reinterpret as host uint32.
The comparison process loads one preset. Skipped statements, different
branch decisions or different object counts can desynchronise EEL calls.
Per-pixel rand remains unsupported on the GPU and is reported as skipped.
The reference evaluates frame, mesh, shapes, custom waves and standard
waveform in that order. In BelViz the mesh's independent shader expressions
cannot consume the sequential CPU stream. Do not infer cross-engine equality
from exact self-repeats.

## Frame audit at projectM 569b46e305eeb7c4c23ba09cd24a471c1e940d90

Use a fresh 30 s offset cut from BelutAI - Marele Premiu al Romaniei.mp3 and
the projectM texture pack plus filament.png for both engines. Set BV_MUSIC
to the absolute PCM path. With --self, diag.py now compares all 360 RGB
frames twice per engine and exits nonzero on any difference. Run serially
because captures share one directory. A printed zero on sampled frames
alone does not establish repeatability.

The reference order comes from MilkdropPreset.cpp. BelViz draws into history
in lib.rs and composites separately. A means source alpha and one minus
source alpha on RGBA in GL. Add replaces the destination factor with one.
With premultiplied source RGB, the equivalent RGB source factor is one.
Alpha still requires separate handling. Status covers the listed behavior.

| Order and reference → BelViz | Blend incl. alpha | Read and sampler | Colour and alpha | Y and aspect | Status |
|---|---|---|---|---|---|
| 1 MotionVectors → milk_fx.rs | A vs overlay | previous UV map vs previous grid snapshot | vector tint | viewport grid | differs |
| 2 PerPixelMesh → milk_grid.rs, milk_warp.wgsl | replace | previous, wrap/clamp by preset | decay or shader | GL flips input, WGSL handles origin in UV, 32×24 aspect corrected | differs for ordered locals |
| 2a BlurTexture → milk_blur.rs | replace | GL updates from previous attachment after warp, BelViz uses updated history after overlays | separable filtered RGB | texture UV | differs, timing and intermediate sampling |
| 3 CustomShape → custom.wgsl | A/Add vs premultiplied and custom alpha | previous, repeat linear | texture multiplies RGBA | flipped V, U scaled by height/width | differs at polygon edges |
| 4 CustomWaveform → custom.wgsl | A/Add vs premultiplied and custom alpha | audio, no sampler | interpolated RGBA | viewport coordinates | differs, both draw four offsets for thick lines, WGSL uses capsules instead of smoothed GL line strips |
| 5 Waveform → milk_wave.rs | A/Add vs premultiplied over alpha | audio, no sampler | mode dependent | mode dependent aspect | differs |
| 6 DarkenCenter → milk_border.wgsl | A vs overlay | none | black diamond | aspect scaled | differs, combined with border |
| 7 Border → milk_border.wgsl | A vs overlay | none | outer then inner RGBA | normalized distance to nearest edge | same in isolated 640×360 edge test |
| 8 FinalComposite → milk_comp.wgsl | replace, output alpha one in BelViz | current warped frame, shader samplers | enabled empty stage copies RGB | GL flips input, both offset shader UV by half a texel | same for empty stage selection |
| 8a VideoEcho → milk_echo.wgsl | GL passes vs RGB mix, opaque output | current, linear | gamma and hue | reflected UV around centre | differs, hue offsets |
| 8b Filters → milk_echo.wgsl | GL blending vs arithmetic | echo result | legacy filters | screen space | differs, intermediate rounding |

### Script audit

| Scope | projectM → BelViz | Status |
|---|---|---|
| Per frame | init then persistent user variables, q1..q32 restored from init in milk.rs before frame code | same within slot budget |
| Per pixel | mesh traversal vs independent GPU vertices with limited ordered locals in milk_grid.rs | differs |
| First reads | EEL creates variables at zero. Pixel compiler emits zero for unknown bare locals, custom.rs predeclares assignments | differs for cross-vertex persistence |
| Builtins | writable x, y, rad, ang, pi, grid and viewport dimensions in pixel expressions | differs for restricted destinations |
| Shape and wave | custom.rs keeps instance locals, restores t1..t8 from init and copies frame q values | differs for separate point and frame user contexts |
| Per point | ordered CPU evaluation with local bank and shared registers | differs for unsupported statements |
| Operators | expr.rs low to high logical OR, logical AND, equality, comparisons, bitwise AND/OR, shifts, addition/subtraction, multiplication/division/remainder, power | differs for GPU rand and unsupported EEL constructs |

The pinned projectm-eval Compiler.y separates bitwise OR and AND below
equality, orders greater-than below less-than and gives remainder higher
precedence than multiplication. The shared native expression parser keeps
its existing precedence. Avoid relying on mixed unparenthesized operations
for parity. The reference does not declare shift tokens in that grammar.

### Random sources before seeding

| Source | projectM | BelViz |
|---|---|---|
| Four noise maps and two volumes | Renderer/MilkdropNoise.cpp, system clock per default engine | milk_textures.rs xorshift32 initial 0x9e3779b9 XOR grid XOR (side shifted left 16) XOR volume flag |
| randNN texture | Renderer/TextureManager.cpp random_device → default engine | milk_textures.rs fresh RandomState per selection |
| Hue | PresetState.cpp random_device → MT19937 | milk_echo.wgsl fixed phases |
| rand_preset, rand_frame and rotations | MilkdropShader.cpp C rand modulo 7381 divided by 7380 | milk_hlsl.hlsl md_random with constant or frame input |
| EEL rand | projectm-eval/TreeFunctions.c MT seeded **0x4141f00d** | expr.rs thread local xorshift32 seeded 0x91e10da5, GPU calls skipped |
| Native particles | outside reference preset | simulate.wgsl hashes index and clock, outside comparison scope |

The pinned PerFrameContext does not register rand_start or rand_preset.
The fixed EEL seed means different runs alone cannot implicate EEL rand.
Check clock-seeded textures, hue and random file selection separately.

### Import warnings across 558 example files

The CLI import scan counted each reported Skipped line once per file.
Affected files fell from 85 to 16. All 558 conversions exited successfully.

| Stage | Before | After |
|---|---:|---:|
| Frame init and frame | 8 | 8 |
| Pixel | 51 | 4 |
| Wave | 56 | 11 |
| Shape | 23 | 0 |
| Warp shader | 9 | 0 |
| Composite shader | 4 | 0 |
| Total | 151 | 23 |

Three remaining pixel warnings involve GPU rand. The other is a write to
vol in ddg_phat_mix - Bitcore Tweak. Remaining object warnings include three
incomplete init statements and eight long xdriftinc expressions. The importer
keeps the existing native limits on expression size and instruction budgets.

### Deterministic diagnostics

The fixtures below use the pinned build, pack and song described above.
These are single-frame RGB MAE probes on the unseeded control. The reference
itself can vary between runs.

- **Kaleidoscope template [commented composite shader]** isolated the
  half-texel offset applied by FinalComposite. With warp and comp bodies
  removed, the four sampled frames matched to one decimal place. The
  remaining large error came from the sampler on unit zero. PerPixelMesh
  reapplies the preset wrap flag after loading shader bindings. With the
  full preset restored, frame 100 went from 216.8 to 2.4.
- **Cell Tissue** went from 12.4 to 0.2 on frame zero after the same
  composite correction. A direct q1..q3 colour probe agreed at frames
  0, 1, 10 and 100. Maximum absolute differences in the independent audio
  test were 0.00000334 for levels, 0.0000614 for FFT bins and zero for PCM.
  Removing the ax and ay recurrences isolated the next fault. Carrying these
  ordered locals over the 33×25 mesh vertices lowered frame 1 from 28.4 to
  0.5. Later feedback still amplifies small numeric differences.
- **Oldschool Tree** uses inverse aspect and four thick line offsets.
  BelViz keeps segment geometry. Smoothed GL strip rasterisation remains
  approximate.
- **Babylon** runs four 512-point waves. Fusing straight-line variable and
  constant operations in custom wave assignments lets it complete within
  the original two-million-instruction frame budget. Branches retain their
  original instruction offsets.
- **Ritual Halostar** needs simple sampler aliases and literal preprocessor
  branches. The importer resolves only the supported forms itself. Includes
  and arbitrary preprocessor expressions stay disabled.
- **Ocular Anima**, **Sandblade**, **funky illusions** and **ferrofluid**
  exercise scalar normalization, flat float4 tables, q-dependent globals
  and helper-function samplers, and float1 conversion, respectively.
