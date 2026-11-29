# victory-mopsbb4

An Xbox Series compatibility layer tuned for a low-end PC: an RTX 2080 Ti, a 6-core CPU and
**16 GB of RAM**. A fork of [WASDeKeys/victory-low-end-pc](https://github.com/WASDeKeys/victory-low-end-pc)
(itself on [codec-d/cool_fox](https://github.com/codec-d/cool_fox), a fork of
[Marvisak/VIctory](https://github.com/Marvisak/VIctory)), with fixes and ports from many other forks,
each credited below.

It runs the Xbox Series build of the title from **your own dump**. This repository contains **no game
files, code or assets, and no NVIDIA, AMD or OptiScaler files**. It is not affiliated with or endorsed
by the title's developer or publisher, NVIDIA, AMD, or the authors of the forks it builds on.

## Tested on

| | |
|---|---|
| GPU | NVIDIA RTX 2080 Ti 11 GB (Turing) |
| CPU | Intel i5-12400F, 6 cores / 12 threads |
| RAM | 16 GB |
| OS | Windows 11 |
| Profile | Series S, 1080p output, DLSS (via OptiScaler) + FSR 3 frame generation |

| Scene | Real frames a second | On screen with frame generation |
|---|---|---|
| Balcony (open world) | ~15 (66-76 ms) | ~30 |
| Open sea on a jet ski | 18-22 | 36-44 |
| City, driving | ~11-13 | ~22-26 |

The limit is the CPU and memory, not the card: preparing a frame (keeping the title's memory and the
card's copies in step) takes most of the frame time.

## How to run

1. Install [Rust](https://rustup.rs) and the Visual Studio Build Tools with "Desktop development with C++".
2. Build, in `cool_fox`:
   ```powershell
   cargo build --release -p victory
   ```
3. Put this repository in a folder next to your dump, or set `GAME_DIR` at the top of the launcher to the
   folder with `game_scarlett_master.exe`.
4. Run **`launchers\PLAY.bat`** (the title's own upscaling), or for DLSS and frame generation
   **`launchers\PLAY (framegen).bat`**: that one needs a folder `cool_fox\target\release\opti` with a
   copy of `victory.exe`, [OptiScaler](https://github.com/optiscaler/OptiScaler) (FGInput Upscaler,
   FGOutput FSRFG, the Unity/Unreal flip hacks off), NVIDIA's DLSS DLL and AMD's
   `amd_fidelityfx_dx12.dll`, all from their owners.

The launchers press Enter through the start screens by themselves and title the window with fps,
frame time, draws and RAM. A DualShock 4 or DualSense works as the first pad. The first start after a
build is slow while shaders and pipelines are made.

The title's `settings.xml` with `lodScale` 0.7 and `vehicleHDCount` 1 kept the city within 16 GB.

## What this fork changes

Every change is behind an environment switch, set in the launchers.

### Picture
- **Black faces and an empty phone screen fixed.** Pipelines with static samplers were loaded from the
  previous run's pipeline library and read another run's samplers (`VICTORY_SAMPLERS_MADE=1`, from
  Op-lite/victory-scarlett). Their samplers live in a sampler-heap table so they stay in the library
  (`VICTORY_PIPELINE_SAMPLER_TABLE=1`, `VICTORY_SAMPLER_TAIL=1024`, from Kemerd/VIctory-NVIDIA-RT).
- **Exact 64-lane shaders on 32-lane hosts** (`VICTORY_WAVE64_PAIRED=1`, from VIctoryUnified / kelvaroq).
  Water: strict wave mode with listed exceptions (`VICTORY_WAVE_LOOSE`).
- **FSR frame generation no longer shakes or twists.** The title passes its camera planes reversed
  (near 10000, far 0.05); the PC DLL gets them in order (`VICTORY_FSR_SWAP_PLANES`, on).
- FSR calls go to a PC FidelityFX DLL (`VICTORY_FSR_DLL`, from Neptune VE), which is what lets
  OptiScaler put DLSS and frame generation in.
- Audio: TVs, phone calls and reverb (DSP convolutions, from trustno1-coder/VIctory-NVIDIA).

### Memory (16 GB of RAM)
- **City crash after 8-11 minutes fixed.** Copies of title memory ("windows") duplicated the same bytes
  (4.9 GB of copies for 2.7 GB of data) until shared GPU memory (half of RAM) ran out. Windows in one
  4 MiB cell now share one heap (`VICTORY_WINDOW_CELLS=1`).
- **Placed-view leak fixed** (`VICTORY_PLACED_NORMAL`, on, from VIctory-LITE / VIctory-NVIDIA): view
  shapes kept after 5 minutes went from 101,000 to 15,000.
- Shared GPU memory guard (from VIctory-LITE): at 88 % shared use retired buffers go at once; an
  out-of-memory error first reclaims, then retries.
- Idle windows let go after 2.5 s, and after 2 s at 70 % shared use (`VICTORY_WINDOW_IDLE_MS`, after
  VIctory-LITE); freed physical pages are reset.

### Speed
- **84 → 76 ms a frame** from settings found by LinkoArts and Yaekai: `VICTORY_CARD_AWAKE=0`,
  `VICTORY_COPY_BESIDE=1`, `VICTORY_STORE_BESIDE=1`, `VICTORY_FILL_TITLE=1`,
  `VICTORY_TEXTURE_HASH_EVERY=24`, `VICTORY_CARD_STEPS_MOST=65536`, and the biggest,
  `VICTORY_GPU_BACK_MAX_KB=4096`: shader writes over 4 MiB are not copied back into title memory
  (copy-back 10.6 → 2.7 MB a frame). That is a hack; if something looks wrong, remove that line.
  Checked: balcony, driving, a jet ski on waves.
- `VICTORY_TEXTURE_GUARD=1` (re-reading every texture each frame cost 10 %), `VICTORY_THIN=1` with
  6 threads (−7 %).

### Other
- Pads read as untouched while another window has focus (`VICTORY_PAD_FOCUS`, on).
- Window title with stats; DualShock 4 / DualSense as the first pad.

### Tried, measured, left off (switches kept for others to check)
`VICTORY_INPLACE` (zero-copy title memory: the busy memory is in the page pool, which Direct3D cannot
open in place), `VICTORY_RESET_ASIDE`, `VICTORY_WIDE_CHUNK` (trustno1 #126), `VICTORY_REFRESH_LOCKLESS`
(trustno1 #59, slower here), `VICTORY_PLANE_NOW`, `VICTORY_WINDOW_SHARE`, the `mimalloc` feature
(same speed, 1.5 GB more working set), render scale 0.5, renaming `victory.exe` (helps RTX 40 cards).
`VICTORY_PIPELINE_PIECES` (pipelines the title makes from loose pieces, from Kemerd, extended here: NGG mesh
programs from the extra slot, `VICTORY_PIECES_MESH`, and mesh and compute pipelines taken from the title's own
containers in the pipeline book by program hash, `VICTORY_PIECES_STOCK`; 13,000+ pipelines made, picture clean,
but no visible gain, so off).

## Known problems
- ~~Black sand near the camera on beaches~~: **fixed** with ports of trustno1-coder/VIctory-NVIDIA #996 (the
  console gives mesh dispatches only X; `(X, 0, 0)` cancelled the terrain's draw) and #1183 (the terrain's
  virtual-texture page table, a small unordered-access texture no list names, gets its host copy with its view).
- Stretched triangles now and then; noisy reflections on glass, floors and the phone indoors by day.

## More
- [docs/README-victory-low-end-pc.md](docs/README-victory-low-end-pc.md): the base's own README,
  measurements and Linux notes.
- Diagnostics build: `cargo build --release -p victory --features diagnostics --target-dir target-diag`.

## Licence
GPL-3.0-or-later, as VIctory and the forks it is built from (see [LICENSE](LICENSE)). The title, its
files, NVIDIA's, AMD's and OptiScaler's files are not part of this and must come from their owners.
