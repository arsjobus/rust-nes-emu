## Rust-NES-Emu

![Rust-NES-Emu cover](cover.png)

New here? Start with the [Getting Started guide](docs/GETTING_STARTED.md) for build instructions, controls, and troubleshooting.

## Philosophy

See:
https://github.com/arsjobus/intentional-computing

## Features

- **Turbo buttons:** Toggle A-button turbo with the gamepad's **left trigger**
  or **Left Shift** key, and B-button turbo with its **right trigger** or **Right Shift**.
  The corresponding button pulses while held. On-screen `TURBO`
  labels show A turbo at the upper left and B turbo at the upper right.
- **ROM browser:** Start without a ROM to open an animated TV-static screen and
  choose a `.nes` file found in the current directory or recursively under
  `roms/`.
- **Gamepad and keyboard controls:** Play with the keyboard or a USB gamepad.
  Return to the ROM menu and rescan for games without restarting the emulator.
  Hold **Start** for three seconds to return to the ROM menu.
- **Full-screen mode:** Start in desktop full-screen mode with `--full-screen`.
- **Video and audio recording:** Record gameplay to MP4 with game audio using
  **0**. FFmpeg with `libx264` support is required to finalize recordings.
- **Visual effects:** Configure post-processing from the command line, including
  NTSC signal simulation, CRT phosphor and scanlines, curvature, bloom,
  persistence, vignette, color correction, and LUT presets. The gamepad's **X**
  button toggles the CRT effect during play; **Y** cycles color correction and
  LUT presets.
- **Battery saves:** Load and save battery-backed PRG RAM in a `.sav` file beside
  the ROM.
- **Mapper support:** Supports the cartridge mappers listed below, including
  MMC3 and MMC5 features.

## Compatibility (Mapper)

Games which have mappers as:

- Mapper 0 (NROM) - including NROM-368 and NES 2.0 PRG RAM sizes
- Mapper 1 (MMC1B) - serial port with the consecutive-write rule, PRG/CHR modes, 512 KiB SUROM/SXROM,
  banked PRG RAM (SOROM/SXROM/SZROM), unbanked 32 KiB boards, SNROM RAM disable, NES 2.0 submapper 7
- Mapper 2 (UxROM) - NES 2.0 submapper 2 bus conflicts; PRG RAM as the header declares it
- Mapper 3 (CNROM) - bus conflicts (off with NES 2.0 submapper 1), oversize CHR, PRG RAM as the header declares it
- Mapper 4 (MMC3) - scanline IRQ clocked by A12 (8x8 and 8x16 sprites), NES 2.0 submapper 4 (MMC3A) for the
  alternate IRQ, submapper 1 (MMC6, 1 KiB PRG RAM); `$A001` write protect is ignored on the plain MMC3
- Mapper 5 (MMC5) - PRG/CHR banking, ExRAM and fill nametables, extended attributes,
  vertical split, scanline IRQs, multiplier, PRG RAM protection, and expansion audio
  (scanline features follow the emulator's scanline-level PPU timing)
- Mapper 7 (AxROM; bus conflicts for NES 2.0 submapper 2)
- Mapper 9 (MMC2)
- Mapper 66 (GxROM) - NES 2.0 submapper 2 bus conflicts; PRG RAM as the header declares it
- Mapper 11 (Color Dreams) - NES 2.0 submapper 2 bus conflicts; PRG RAM as the header declares it
- Mapper 28 (Action 53) - PRG modes and outer banks, 32 KiB CHR RAM, mirroring
- Mapper 34 (BNROM / NINA-001) - NES 2.0 submappers select the board; without
  one, banked CHR ROM over 8 KiB means NINA-001 and CHR RAM or a single 8 KiB
  CHR ROM means BNROM. BNROM bus conflicts are modelled for submapper 2.
  iNES 1.0 NINA-001 images also accept the BNROM register at `$8000+`
- Mapper 69 (Sunsoft FME-7) - PRG/CHR banking, ROM/RAM at `$6000`, mirroring and
  the cycle-driven IRQ counter (Sunsoft 5B expansion audio is not emulated)
- Mapper 71 (Camerica/Codemasters) - BF9093 and BF9097; NES 2.0 submapper 1 is *Fire Hawk* (3-bit
  bank register, one-screen mirroring at `$8000-$9FFF`); other headers switch mirroring on the first
  `$9000-$9FFF` write; no PRG RAM unless the header declares it
- Mapper 79 (NINA-03/06) and 146 (Sachen 3015, the same board) - register at `$4100-$5FFF`; no PRG RAM unless the header declares it
- Mapper 87 (Jaleco/Konami CHR latch)
- Mapper 118 (TxSROM)
- Mapper 119 (TQROM) - CHR ROM and CHR RAM mixed by CHR bank bit 6
- Mapper 140 [partial] (Jaleco JF-11/14)
- Mapper 155 (MMC1A) - always-on PRG RAM and the `$E000` bit 4 fixed-bank behaviour
- Mapper 180 (UxROM, fixed first bank)
- Mapper 206 (DxROM/Namco 108)

Four-screen cartridges (iNES flags 6 bit 3) get 4 KiB of nametable RAM.

Directory: https://nesdir.github.io/

### Quick Start

`cargo run --release -- path/to/game.nes`

Add `--full-screen` to start in desktop full-screen mode:

`cargo run --release -- path/to/game.nes --full-screen`

Start without a ROM to show animated TV static and a ROM picker:

`cargo run --release`

The idle screen lists `.nes` files in the current folder and searches `roms/` recursively. Use **Up/Down** or the controller **D-pad/left stick** to choose a game; press **Enter** or controller **A/Start** to launch it. While playing, press **0** to start or stop an MP4 recording with game audio; recordings are saved in the command's current directory at 1152×1080, preserving the game's near-square shape. Use the controller's **left trigger** or keyboard **Left Shift** to toggle A-button turbo, and the **right trigger** or **Right Shift** to toggle B-button turbo. An on-screen `TURBO` label appears at the upper left for A turbo and the upper right for B turbo. Press **Y** to enable color correction and cycle through the available LUT presets; each press selects the next preset. Press controller **X** to toggle the CRT phosphor, scanline, and edge-shading effect. Hold **Start** for three seconds (or press **R**) to return to the ROM menu. Press **O** to rescan the ROM list. The image is enlarged with nearest-neighbor sampling. Video uses standard H.264 MP4 encoding for wider player compatibility, and audio uses ALAC. FFmpeg with `libx264` support must be installed and available on `PATH` to finalize the MP4. A red border appears around the game window while recording and is not included in the recording. **Esc** quits.

### Battery Saves

For ROMs marked as battery-backed in the iNES header, the emulator loads PRG RAM from a `.sav` file beside the ROM (for example, `game.nes` uses `game.sav`). RAM is saved when you quit, return to the ROM menu, or load another game. ROMs without the battery flag do not use save files.

### Build Release

1) `cargo build --release`
2) `./target/release/runes roms/{game}.nes`

SDL2 is built from source and linked statically through the Rust SDL2 bindings. Building requires a C compiler and CMake; no separate SDL2 installation is needed.

## Project Structure

```
.
├── docs/
│   └── GETTING_STARTED.md
├── extras/
├── roms/                  # Local/sample ROMs; user ROMs are not required
├── src/
│   ├── main.rs            # Application entry point and command-line setup
│   ├── nes.rs             # Top-level emulator coordination
│   ├── bus.rs             # CPU memory and device bus
│   ├── audio.rs
│   ├── recorder.rs        # Audio/video recording
│   ├── video.rs           # Window and frame presentation
│   ├── apu/               # Audio processing unit channels and timing
│   ├── cartridge/         # iNES header, Cartridge, and mapper/ (one module per board)
│   ├── cpu/               # CPU core, instructions, and addressing
│   ├── input/             # Keyboard, controller, and input mapping
│   ├── ppu/               # Picture processing and rendering
│   └── postprocess/       # Display effects and image processing
├── tests/                 # Integration tests grouped by subsystem
├── Cargo.toml
└── README.md
```

## Debugging a mapper problem

Set `RUNES_MAPPER_TRACE=1` to print every CPU write that reaches the cartridge
(`$4020-$FFFF`) to stderr, one line each, for example
`[mapper] frame=12 line=241 $7FFD <- $03`. Attach that output to a bug report:
it shows the exact register sequence a game used.

## Post Processing Effect Switches

Pass `--full-screen` to start in desktop full-screen mode. It can be combined
with a ROM path and any display effects, for example:

```sh
cargo run --release -- path/to/game.nes --full-screen --scanlines
cargo run --release -- --full-screen
```

1. --ntsc
2. --persistence
3. --bloom
4. --color-correction
5. --lut
6. --curvature
7. --auto-gradient
8. --scanlines
9. --vignette
10. --crt

Effects accept configurable values using either `--option value` or
`--option=value`. For example, `--bloom --bloom-strength 0.4` adjusts bloom
intensity, while `--lut cool-crt --lut-strength 0.8` selects and blends a LUT.
Available LUT presets are `identity`, `warm-crt`, `cool-crt`, `composite`,
`gameboy`, `amber`, and `high-contrast`.

Other parameters include `--bloom-threshold`, `--bloom-radius`,
`--ntsc-strength`, `--ntsc-bleed`, `--persistence-amount`,
`--persistence-frames`, `--color-brightness`, `--color-contrast`,
`--color-saturation`, `--color-gamma`, `--curvature-strength`,
`--auto-gradient-strength`, `--auto-gradient-vertical`,
`--auto-gradient-horizontal`, `--scanlines-strength`, `--vignette-strength`,
and `--crt-strength`.

## Input Devices

Keyboard controls:

| NES button | Key |
| --- | --- |
| A | X |
| B | Z |
| Select | Space |
| Start | Enter |
| D-pad | Arrow keys |

Logitech gamepad controllers are also supported.

## Useful Links

- https://www.nesdev.org/wiki/Nesdev_Wiki
- E2E Tests: https://www.nesdev.org/wiki/Emulator_tests
