# Agent notes for BelViz

## What this project is

BelViz is a Rust/wgpu audio visualizer library plus a desktop player. Its own preset
format is TOML with a WGSL `visualize(uv)` function, optional `[feedback]` history
traces, shapes, particles, post effects and playlists (see `README.md`). The library
exposes `Preset::load`, `Renderer::new` and `Renderer::draw` for a host-provided wgpu
texture. That native engine is the main goal; Android and a C interface are planned.

MilkDrop import (`src/milk*.rs`, `src/hlsl.rs`, `src/custom.rs`, parts of `src/expr.rs`
and `src/eel.rs`) is a **small, partial side feature**. It is not the project's purpose
and is not a reason to reshape the core engine.

## Working rules for the core

- Prioritise the native preset format, host API, performance, stability and tests.
- MilkDrop work must not change native preset behaviour. Several modules are shared
  (`expr.rs`, `eel.rs`, `shape.rs`, `script.rs`, `lib.rs` rendering paths). After any
  change in them, run `cargo test -- --include-ignored` and check native presets still
  render the same.
- Do not chase 100% MilkDrop parity. Stop when a preset needs random-driven noise,
  pixel-exact rasterisation or other engine-specific behaviour. Prefer a clear warning
  ("Skipped ...") over a risky hack.
- Never add Claude attribution or a `Co-Authored-By` line to commits or PRs. Commit as the
  repo's configured git user.
- Keep changes small. Add a unit test next to every parser or conversion fix. Do not loosen
  a test threshold to make a change pass; find out why it moved.
- Scratch files go in a temp directory, not the repo. Use `find ... -print0 | xargs -0`
  for preset names (spaces, quotes, `&`).

# MilkDrop compatibility notes (side feature)

The notes below record one pass of work that compared BelViz against projectM on the
example presets. Use them only when working on MilkDrop import.

## How to compare with projectM

1. Follow the seeded comparison section of `tools/compare/README.md`. Patch only
   the local reference at `569b46e305eeb7c4c23ba09cd24a471c1e940d90` after
   initializing projectm-eval. Keep a separate clean reference for controls.
2. Cut 6 seconds at 30 s from
   `/path/to/song.mp3`
   into `target/compare/fresh.f32` as stereo float32 at 48 kHz. Verify its
   digest against the README before reusing a cached clip.
3. Put projectM's texture pack plus `examples/textures/filament.png` in
   `target/compare/textures`. The harness links this directory for projectM.
4. In the comparison shell only, set the following variables and regenerate
   all six shared files whenever the seed changes.

   ```sh
   export BELVIZ_SEED=1 BELVIZ_NOISE_DIR="$PWD/target/compare"
   export BV_PM_LIB="$PWD/target/projectm-seeded/lib"
   export BV_MUSIC="$PWD/target/compare/fresh.f32"
   export BELVIZ_TEXTURES="$PWD/target/compare/textures"
   target/compare/noise
   python3 tools/compare/check_noise.py
   ```

5. Run `python3 tools/compare/diag.py PRESET --self` on each case before
   interpreting cross-engine error. It checks all 360 RGB frames in both
   engines. Use a fresh output directory for the final
   `python3 tools/compare/rank_presets.py --music "$BV_MUSIC" --output DIR --jobs 4`.
   Unset BELVIZ_SEED after comparison. Native particles must remain independent.

## Method that works

- Take the worst deterministic preset, find the cause, fix it, then move on. One cause
  usually fixes many presets.
- A nonzero self-error with seeding enabled needs investigation. Verify
  the loaded dylib, shared noise files and texture directory before drawing
  conclusions about the preset. The pinned projectm-eval already uses a fixed
  MT seed by default. Clock-seeded textures, hue offsets and the initial frame
  time can still change unpatched reference runs.
- Bisect by **editing a copy of the preset**: delete `warp_`/`comp_` blocks, disable
  shapes (`shapecode_N_enabled=0`), replace shader bodies with trivial ones, replace
  `rand()` and audio terms with constants. Run both engines on each variant and
  compare frame means and MAE. Build a minimal case that reproduces, fix it, confirm.
- Compare numbers, then look at images (`cmp.png` side by side) for the shape of the
  error. Frame 0 and frame 1 tell you whether the bug is static or in feedback.
- Read projectM's source at commit `569b46e305eeb7c4c23ba09cd24a471c1e940d90`
  (raw.githubusercontent.com). Useful files under `src/libprojectM/MilkdropPreset/`:
  `CustomShape.cpp`, `MilkdropPreset.cpp` (frame order), `PerPixelMesh.cpp`,
  `FinalComposite.cpp`, `Border.cpp`, `Shaders/*.frag|*.vert`. Do not guess from
  MilkDrop memory; the code is the spec.

## Findings so far (all fixed unless noted)

- **Custom shape polygons:** projectM puts the first vertex at `ang + pi/4`, `rad` is in
  clip units (1 = half the height), x is scaled by aspect. Fixed in `src/custom.rs`
  and `src/custom.wgsl`.
- **Textured shapes:** UV is `0.5 + 0.5*cos/tex_zoom` at the vertex, u times aspectY,
  rotated by `tex_ang - ang`, vertical flip, REPEAT, output is `color * texture` including
  alpha. projectM blends alpha with `SRC_ALPHA/ONE_MINUS_SRC_ALPHA`, so the stored
  frame's alpha drops under translucent shapes and later textured shapes scale by it.
  BelViz now uses a separate alpha blend for custom objects.
- **Expression parser (`src/expr.rs`):** EEL2 bitwise `& | << >>` and `&& ||` were
  missing, which made presets skip their per-pixel code. Precedence: `|| < && < ==,!= <
  comparisons < &,| < shifts < +,- < *,/,% < ^`.
- **Per-pixel variables:** `x`, `y`, `rad`, `ang` and `pi` are assignable. projectM lets
  presets assign `pi` and uses the new value.
- **Blur1:** the horizontal blur samples only taps 0 and 1 but normalises over four. A
  review flagged this as a bug, but projectM comparison did not support changing it.
  Left as is, with a comment. Re-check against projectM source before touching it.
- **Loops in imported HLSL:** allowed, but every loop shares one 512-iteration budget
  (`src/hlsl.rs`), and `do` is rejected.
- **Missing preset version header:** treated as version 100, so warp/comp shaders are
  dropped. Not confirmed against projectM; do not change without evidence.

- **Custom wave/shape scripts:** reading a variable that is assigned later (or on the
  previous point/frame) must see zero, not fail. Statements were being skipped, which made
  `oldschool tree` draw a raw audio scribble instead of a leaf. Fixed by `predeclare` in
  `src/custom.rs`. Always check the "Skipped ..." warnings in `diag.py` output first; a
  skipped statement is the most common cause of a large mismatch.

## Follow-up findings

- Empty enabled composite stages copy the frame. The half-texel offset belongs
  in FinalComposite, including the default copy. Legacy VideoEcho uses its own quad.
- Kaleidoscope also relies on PerPixelMesh rebinding unit zero with the preset
  wrap flag, even for an explicitly qualified sampler.
- Cell Tissue's frame and audio probes agree closely. Its late mesh accumulators
  need row-major evaluation. Precision drift remains possible over many frames.
- Thick custom lines now use four offsets and inverse aspect. The geometry
  still differs from projectM's smoothed GL line strips.
- GPU per-pixel rand, some script and HLSL constructs and exact rasterisation
  remain outside the supported subset. Read the Skipped lines first.

## MilkDrop-specific rules

- Do not trust earlier ranking results; they depended on which textures and song were used.
  Always state the song, texture pack and projectM commit when quoting scores.
- Do not rerun the full ranking after every edit; iterate on one preset with `diag.py`.
