# Darner — mops build (16 GB RAM / RTX 2080 Ti tuning)

A personal build of **Darner**, an emulator that runs Xbox Series X|S games on Windows PCs
(original project: TrustNo1/Darner on CodeFloe, GPL-3.0). The upstream README is kept in
[docs/darner-README.md](docs/darner-README.md); its relative links point to files in `docs/`.

> **Legally obtained games only.** This repository contains no game files, code or assets.
> You need a game you own, dumped by you from your own console. We don't say where to get games.

This build targets a mid-range PC: **i5-12400F, 16 GB DDR4, RTX 2080 Ti 11 GB, Windows 11**.
Base: Darner `4db98e0` (2026-12-02) plus the commits below.

## Easier and faster now: larp (guide in Russian)

On this PC the play build is now **larp** (gamingwithhomie/larp, another open VIctory fork):
20-24 real frames a second in the city, few freezes, and its own frame generation at 3x with
the fewest artifacts we have seen. Step-by-step guide (in Russian): what to download, our
settings for a DualShock and frame generation, avoiding crashes, and playing on a Steam Deck
through Sunshine + Moonlight: **[docs/larp-guide-ru.md](docs/larp-guide-ru.md)**.

**Гайд на русском: как поставить larp и настроить как у нас — [docs/larp-guide-ru.md](docs/larp-guide-ru.md).**

## What this build adds

Measured on a scripted city run (same save copy, same route, 4-6 minutes, frame medians;
run-to-run noise is about ±5 %).

| Change | Switch | Effect |
|---|---|---|
| Buffer copies find the card copies they land in by address (sorted spans) instead of checking every card copy | always on | copies 17.6 → 15.5 ms a frame |
| Title memory not written for 120 frames is made read-only and left out of the write-watch questions; a write unparks it | `DARNER_QUIET_PARK=1` | kernel walk 53k → 15-18k blocks a frame, asking 9-10 → 7.5 ms |
| Keep 256 command allocators for reuse (default 32 under 24 GB RAM) | `DARNER_PRELUDES_KEPT=256` (env only) | submitting thread 53 → 39-43 ms a frame |
| Card copies and sending on a second thread | `DARNER_SUBMIT_SPLIT=2` (env only) | about 9 ms a frame off the submitting thread |
| FSR 3 frame-generation pacing may sleep instead of spinning | `DARNER_FSR_PACING=1` / `2` (off) | about +5 % with 1, but one of two runs lost the device; 2 shows no clear gain. Left off |
| Window title: `mopsbb4 | Darner <fps> (frame gen fps) <ms/frame> | <draws> | ram <GB> | up <m:ss>` | always on | as the mopsbb4 builds |
| Upstream shader fix (cafe, 6f070e3): RDNA_FLOAT's host-neutral legacy products on every card, ported alone | always on | card time per frame 34-41 → ~32 ms in the city; frame time unchanged here (the CPU holds the frame) |
| Keyboard/mouse/pad tape from the world's first frame, for repeatable runs | `DARNER_MNK_RECORD` / `DARNER_MNK_REPLAY` | tooling |
| `DARNER_KEEP_RAM_GB` also applies to `darner run` | — | — |

Together the first four take the city frame from about 64-66 ms to 61-63 ms on this PC.
Pictures checked on screenshots: faces, trees, cars and asphalt clean.

### Where the time goes now

On a 6-core CPU the frame is held by the game's own threads (40-50 ms a frame) and by threads
waiting for a free core (2-8 ms); the card runs the game's lists in about 33-38 ms. DLSS mode
barely changes that (Performance 62.4 ms vs Quality 63.5). Tried and rejected here: page
buffers mode 4 (hot pages; card time got worse), lower helper thread priority (slower),
asking the write watch ahead (`DARNER_ASK_LINE=1`, slower).

## Playing

Build (Rust toolchain from `rust-toolchain.toml`):

```
cargo build --release -p darner
```

Then run [Play-Quietpark.cmd](Play-Quietpark.cmd). It expects the game's
`game_scarlett_master.exe` in the folder above this repository (or set `GAME_EXE` to its
path) and keeps its settings and logs in `darner-home` next to this repository.
It starts Series S mode, DLSS Quality and AMD FSR 3 frame generation (see
`Get-AMD-FSR.cmd` and `Get-NVIDIA-DLSS.cmd` for the signed vendor DLLs).

## License

GPL-3.0, as the original project. See [LICENSE](LICENSE) and [CREDITS.md](CREDITS.md).
