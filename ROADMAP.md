# Roadmap

This roadmap tracks practical improvements to **runes**, a Rust NES emulator. Items are proposals, not release promises; mapper support means a mapper is implemented and verified with suitable ROMs, not that every game using it is guaranteed to work.

## Near term

- [X] **Launch without a ROM:** open the emulator window with a classic untuned-TV screen (animated snow/static and subtle flicker or hum). Keep `runes <game.nes>` as the direct-to-game path, and provide a clear way to choose or open a ROM from the idle screen.
- [X] **ROM selection and library:** let users browse for a ROM, show recently played games, and explain unsupported or invalid ROM errors in the UI.
- [X] **Save RAM persistence:** load and save battery-backed cartridge RAM beside the ROM, with safe writes on exit.
- [ ] **Input configuration:** support remapping keyboard and gamepad buttons, and show connected controller status.
- [ ] **Configuration and presentation:** save preferences for display effects, scaling, audio, and controls; make effects easy to enable from the UI as well as command-line flags.

## Cartridge compatibility

The supported mapper numbers are listed in the README and in `mapper::SUPPORTED`. Add mapper support incrementally, with focused tests for banking, mirroring, RAM, and IRQ behavior where applicable.

- [X] **Mapper 1 — MMC1 (and 155, MMC1A):** serial register writes, PRG/CHR banking, mirroring modes, PRG RAM enable and banking (SOROM/SXROM/SZROM), 32 KiB boards, and the consecutive-write rule.
- [X] **Mapper 4 — MMC3 (and 118, 119, 206):** PRG/CHR banking, mirroring, PRG RAM enable, A12-clocked scanline IRQ with cycle-accurate timing (both `4-scanline_timing` ROMs pass), MMC3A/MMC6 submappers, TQROM.
- [X] **Mapper 3 — CNROM:** CHR bank switching and bus-conflict behavior where required by the board.
- [X] **Mapper 7 — AxROM:** PRG banking and one-screen mirroring.
- [ ] **Additional common mappers:** prioritize based on test ROM availability and requested games; candidates include 23/25 (VRC) and Sunsoft 5B expansion audio for mapper 69. Mappers 28 (Action 53), 34 (BNROM/NINA-001), 69 (FME-7), 11 and 71 are implemented.
- [X] **Mapper module layout:** each board family lives in its own module under `src/cartridge/mapper/`, iNES parsing is in `src/cartridge/header.rs`, and shared code treats every mapper through the `Mapper` trait; a sweep test runs every supported mapper with odd ROM sizes and hostile register writes.
- [ ] **Mapper verification phases:** [roadmap-mappers.md](roadmap-mappers.md) breaks the review of every supported mapper into phases with checklists (phase 1, Action 53, is code-complete and waiting for ROM verification; phase 3, FME-7, has its audit and tests done except Sunsoft 5B audio; phase 4, MMC1 and MMC1A, has its audit, fixes and tests done and waits for ROM verification; phase 5, the MMC3 family, has its IRQ timing, revisions, MMC6, TQROM and 8x16 A12 work done and waits for game checks; phase 6, NROM, is done apart from game checks; phase 7, UxROM, is done apart from game checks; phase 8, CNROM, is done apart from game checks; phase 9, AxROM, is done apart from game checks; phase 10, GxROM, is done apart from game checks and a GNROM-size test ROM; phase 11, Color Dreams, is done apart from game checks; phase 12, Camerica, is done apart from game checks; phase 13, NINA-03/06 and 146, is done apart from game checks; phase 14, Jaleco, is next).
- [ ] **ROM format coverage:** improve NES 2.0 header parsing and report unsupported board variants or malformed images clearly.

## Accuracy and reliability

- [ ] Expand CPU, PPU, APU, and mapper verification with established test ROMs and document results.
- [ ] Improve PPU timing and edge cases, including sprite hit/overflow, odd-frame timing, and mapper-visible PPU address activity.
- [ ] Refine CPU bus timing, interrupts, DMA, and open-bus behavior against hardware references.
- [ ] Improve APU timing and audio quality, including frame sequencing, DMC interactions, and sample-rate consistency.
- [ ] Add deterministic save states after cartridge and machine state can be serialized safely.

## User experience and platform support

- [ ] Add pause, reset, and quit controls with visible feedback.
- [ ] Add display scaling and fullscreen options, plus presets for common CRT-style effects.
- [ ] Improve startup diagnostics for missing audio devices and controller connection issues.
- [ ] Document supported platforms, controls, command-line options, and known compatibility limits.
- [ ] Package reproducible release builds for supported desktop platforms.

## Completion criteria

For each feature, update the README and add focused automated coverage where practical. For mapper work, record mapper-specific test ROMs and results, and avoid committing copyrighted ROM files. Keep gameplay, rendering, and audio changes gated on manual checks with public-domain or otherwise authorized test material when available.
