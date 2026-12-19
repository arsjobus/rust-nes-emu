# Mapper roadmap

Goal: every mapper in `mapper::SUPPORTED` runs **exactly as the hardware does**, with no in-game
glitches, crashes or silent mis-decoding, and every claim is backed by a test or a ROM result.

This file is a working checklist. Work **one phase (one mapper) at a time**: tick boxes as they are
done, put a phase down by leaving its `Status` line and unticked boxes as they are, and pick it up
later from the first unticked box. Bugs found go into `BUGS.md` (next free `BUG-0NN`), and each fix
gets a regression test named after the behaviour it protects.

Primary reference for every phase: the [NESdev Wiki](https://www.nesdev.org/wiki/Nesdev_Wiki)
(mapper page, its "Reference implementations" / "Tricky-to-emulate games" notes where they exist,
and the NESdev forum threads linked from the page). ROM binaries are never committed
(`tests/README.md`).

## Resume point

| Phase | Mapper(s) | Status |
|------:|-----------|--------|
| 0 | Cross-cutting: bus/cartridge routing, loader, tooling | in progress (trace, open bus, bus routing tests, reset policy done; loader sizes, bus-conflict policy and CI open) |
| 1 | **Action 53 (28)** | code and tests done; waiting for ROM verification on a real `action_53_volume_1.nes` |
| 2 | BNROM / NINA-001 (34) | code and tests done; waiting for `mosh_lift.nes` with a trace |
| 3 | Sunsoft FME-7 (69) | audit, fixes and tests done; open: Sunsoft 5B audio, IRQ poll point, ROM check with `Bobl.nes` |
| 4 | MMC1 (1, 155) | audit, fixes and tests done; waiting for ROM verification (Shinsenden, Dr. Mario, an SXROM/SZROM game) |
| 5 | **MMC3 family (4, 118, 119, 206)** | IRQ timing, revisions, MMC6, TQROM, 8x16 A12 done; open: game checks, 4 KiB-sprite edge cases, mappers 118/206 audit items |
| 6 | NROM (0) | audit, fixes and tests done; open: game checks |
| 7 | UxROM (2, 180) | audit, fixes, tests and test ROM done; open: game checks |
| 8 | CNROM (3) | audit, fixes, tests and test ROM done; open: game checks |
| 9 | AxROM (7) | audit, fixes, tests and test ROM done; open: game checks |
| 10 | GxROM (66) | audit, fixes, tests and Holy Mapperel M66 done; open: game checks, GNROM-size test ROM |
| 11 | Color Dreams (11) | audit, fixes, tests and Holy Mapperel M11 done; open: game checks |
| 12 | Camerica / Codemasters (71) | audit, fixes and tests done; open: game checks (no Holy Mapperel board exists) |
| 13 | NINA-03 / NINA-06 (79, 146) | audit, fixes and tests done; open: game checks, a test ROM |
| 14 | Jaleco (87, 140) | **next to pick up** |
| 15 | MMC2 (9) | not started |
| 16 | MMC5 (5) | not started |
| 17 | Backlog: mappers not supported yet | not started |

Order rationale: boards with an open user report first (28, 34, 69), then the widely used boards
with real complexity (1, 4), then the simple discrete boards, then the rare complex ones.

## What "100% working" means (the exit gate for every phase)

A phase is finished only when all of these hold for its mapper:

- [ ] **Spec audit:** every register, bit, address decode, power-up value and reset behaviour on the
      NESdev page is listed in the phase and matches the code.
- [ ] **Hardware quirks:** bus conflicts, open bus, mirroring, PRG/CHR RAM and IRQ timing are handled
      the way the board does, or the deviation is documented with a reason.
- [ ] **Tests:** unit tests at `Cartridge` level, at least one test driven **through `Bus`/`Nes`**
      (so address routing is covered), the wiki's reference formula as an oracle where one exists,
      and the mapper is in the hostile-input sweep.
- [ ] **ROMs:** every relevant test ROM passes, and at least one real game per board variant plays
      through its first levels with no visible glitch (manual check, recorded in `BUGS.md`).
- [ ] **Docs:** README row, `mapper/mod.rs` table, `ROADMAP.md` and `BUGS.md` updated.

Each phase below repeats only what is specific to its mapper; the generic gate above applies to all.

---

## Phase 0 - Cross-cutting (do alongside any phase)

Found while auditing Action 53: mapper tests drove `Cartridge::cpu_write` directly, so a bug in the
bus in front of the cartridge went unnoticed.

- [x] `$5000-$5015` is claimed for the MMC5 audio registers **only** when the board is an MMC5
      (`Cartridge::has_mmc5_audio`); before, every board lost writes there (BUG-030).
- [x] Audited every other `Bus` arm in front of `$4020-$FFFF`; through-the-bus tests exist for every board that
      decodes below `$8000`: NINA-03 (`nina03_register_decodes_a8_and_reaches_the_mapper_through_the_bus`), Jaleco 87
      and 140 (`jaleco_registers_in_the_6000_window_...`), NINA-001, FME-7 and Action 53.
- [ ] MMC5 registers (`$5100-$5206`, `$5C00-$5FFF`) through the bus: only the audio-window visibility is covered
      (moved to Phase 16).
- [x] Reads nothing drives return the open-bus value instead of `0` (BUG-034): unmapped `$4020-$5FFF` and PRG RAM
      that a register disabled or deselected. `Cartridge::cpu_read_driven` is the source of truth; the full test
      suite passes, so no board relied on the `0`.
- [x] Mapper-write trace for bug reports: `RUNES_MAPPER_TRACE=1` prints `frame, scanline, address, value`
      for every write that reaches the cartridge (`Bus::trace_mapper_write`; PC is not available at the bus).
- [x] Policy: `Nes::reset` never touches the cartridge (no supported board wires its registers to the CPU reset
      line), so mapper registers survive it. Tested for Action 53, FME-7 and MMC3
      (`warm_reset_keeps_mapper_registers`). MMC1's shift register and the IRQ counters are covered in their phases.
- [ ] Reset is `#[cfg(test)]` only (`BUGS.md` OPEN-005): the shipped binary has no warm reset to exercise this.
- [x] NES 2.0 exponent-multiplier ROM sizes (whole banks, plus 8 KiB PRG on NROM; BUG-047).
- [ ] ROM loader: non-power-of-two PRG/CHR sizes, remaining NES 2.0 size fields, PRG-RAM/CHR-RAM/battery sizes
      taken from the header, trainer, and clear errors for unsupported variants (also in `ROADMAP.md`).
- [x] Bus-conflict policy: NES 2.0 submapper 2 means AND-type conflicts; submapper 0, 1 and iNES 1.0 mean none.
      Applied to BNROM and UxROM.
- [x] CNROM has its own policy (Phase 8): conflicts unless submapper 1, because a licensed game needs them.
- [x] AxROM (Phase 9): conflicts only for submapper 2.
- [x] GxROM policy (Phase 10): conflicts only for NES 2.0 submapper 2, like UxROM and AxROM.
- [x] Color Dreams policy (Phase 11): conflicts only for NES 2.0 submapper 2, like UxROM, AxROM, BNROM and GxROM, because the wiki
      says *Free Fall* breaks if they are emulated.
- [ ] Mapper writes are not synced to the PPU dot (`$2000-$3FFF` accesses are). Left alone on purpose: the renderer
      draws a whole line at dot 0, so syncing would delay a CHR or PRG switch early in a line by one line. Revisit
      with a dot-level renderer.
- [ ] CI runs `cargo test` (mapper sweep and bus tests) and `./scripts/run_rom_tests.sh`.

---

## Phase 1 - Action 53 (iNES 28)

Spec: <https://www.nesdev.org/wiki/Action_53_mapper> and its
[Reference implementations](https://www.nesdev.org/wiki/Action_53_mapper/Reference_implementations).
Code: `src/cartridge/mapper/action53.rs`. Status: **code and tests done; ROM verification pending.**

Reported symptom: `action_53_volume_1.nes` works until Start is pressed, then seems to crash.

### 1A - Spec audit

- [x] Register select at `$5000-$5FFF`, bit 7 = user/supervisor, bit 0 = register; other bits ignored.
- [x] `$00` CHR RAM bank (D1-D0), `$01` inner PRG bank (D3-D0), `$80` mode, `$81` outer PRG bank (8 bits).
- [x] Mirroring: 0/1 one-screen lower/upper, 2 vertical, 3 horizontal; **D4 of writes to `$00`/`$01`
      sets mirroring bit 0 only in the one-screen modes**; bit 0 of `$80` is the third place it is written.
- [x] PRG: 32 KiB modes (0, 1), UNROM-like fixed `$8000` (2) and fixed `$C000` (3); outer size 32/64/128/256 KiB;
      all 12 mode/size rows of the wiki table.
- [x] **The fixed bank takes every bit of `$81` (not masked to the game size)**, as in the wiki's formula.
- [x] No bus conflicts; no IRQ, audio or PRG RAM.
- [x] Power-up: last 16 KiB at `$C000`; reset leaves the mapper state alone.
- [x] CHR is always 32 KiB of RAM in four 8 KiB banks.
- [x] A write to `$4444` (a debugging address in the menu source; hardware ignores it) is harmless (`action53_ignores_writes_to_4444`).

### 1B - Bugs found and fixed

- [x] **BUG-030** The bus gave `$5000-$5015` to the MMC5 audio registers for every board, so the register
      select never reached the mapper: it stayed on register `$00`, and the `$80`/`$81`/`$01` writes that a
      game launch needs were applied to the CHR register. This matches "works until Start". Fixed in
      `src/bus.rs` and `Cartridge::has_mmc5_audio`.
- [x] **BUG-031** In PRG modes 2 and 3 the fixed bank was derived from the *masked* outer bank, so
      outer-bank values that do not line up with the game size (wiki: 16 KiB banks 1, 3 or 5 in `$C000`
      mode, 128 KiB) gave the wrong bank.
- [x] **BUG-032** A NES 2.0 header stating less than 32 KiB of CHR RAM made the four CHR banks alias each other
      (breaks CNROM-style games such as the Vol. 3 game that needs 32 KiB). The size is now at least 32 KiB.
- [x] **BUG-036** Non-power-of-two PRG images: until the first `$80`/`$81` write the `$C000` half is the image's real
      last bank (a trimmed dump still finds its reset vector); afterwards banks wrap on the next power of two and a
      bank past the end of the image reads `$FF`.

### 1C - Tests

- [x] `action53_prg_banking_matches_the_reference_formula_in_every_mode` (oracle: the wiki formula, all 64
      modes x 10 outer values x 16 inner banks x both halves)
- [x] `action53_fixed_bank_takes_every_outer_bank_bit`
- [x] `action53_register_select_decodes_bits_7_and_0_anywhere_in_5000_to_5fff`
- [x] `action53_d4_picks_the_one_screen_page_only_in_one_screen_modes`
- [x] `action53_has_four_distinct_chr_ram_banks_even_if_the_header_says_8k`
- [x] `action53_has_no_bus_conflicts`
- [x] Through the bus: `action53_register_select_reaches_the_mapper_through_the_bus`
- [x] End to end: `action53_launcher_hands_over_to_the_game_through_the_reset_vector` (a launcher copies a stub
      to RAM, selects `$81`/`$80` through `$5000`, jumps through `$FFFC` of the new bank)
- [x] `mmc5_audio_registers_are_only_visible_on_an_mmc5_board` (the fix must not disturb MMC5)
- [x] Mapper 28 with odd PRG sizes and CHR-ROM headers is in the hostile-input sweep (it loops over `SUPPORTED_MAPPERS`).
- [x] `warm_reset_keeps_mapper_registers` (Action 53 part): `Nes::reset` leaves the registers unchanged.
- [x] `action53_odd_sized_image_boots_from_its_real_last_bank`

### 1D - ROM verification (needs files that are not in the repo)

- [ ] `action_53_volume_1.nes`: from the menu, Start launches each of the first ten games; each runs for at
      least a minute with correct graphics and input. Record the result and any failing game in `BUGS.md`.
- [ ] Return to the menu if the build supports it (a reset into the menu with mapper state kept).
- [ ] `other/test28.nes` and `other/Streemerz_bundle.nes` from the `nes-test-roms` collection (load, but are
      unverified per `BUGS.md`), plus Tepples's *test28* and *Holy Mapperel* if available: the wiki says the
      reference routine appears in both.
- [ ] Volumes 2-4 and a NESDev Compo cart: exercises the BNROM, UNROM, AOROM and CNROM modes.
- [ ] If any of these report through `$6000`, add them to `tests/rom-tests.tsv`.

### 1E - Docs

- [x] Module comment in `action53.rs` explains the formula, the select address and the bus requirement.
- [x] `BUGS.md` entries for BUG-030 to BUG-032; `ROADMAP.md` links this file.

**Done when:** 1D is ticked (or any failure there has become a new BUG item and been fixed).

---

## Phase 2 - BNROM / NINA-001 (iNES 34)

Spec: <https://www.nesdev.org/wiki/INES_Mapper_034>, <https://www.nesdev.org/wiki/BNROM>. Code: `bnrom_nina001.rs`.
Open report: `mosh_lift.nes` (NESDev Compo 2023) is still glitched after BUG-027; never checked against the ROM.
Status: **code and tests done; ROM verification pending.**

- [x] Submapper rules: 1 = NINA-001/002, 2 = BNROM; iNES 1.0 fallback is BNROM for 0-8 KiB CHR, NINA-001 above 8 KiB.
- [x] Policy (bus conflicts): explicit submapper 2 models AND-type conflicts; submapper 0 does not. A game that is
      correct on real hardware writes a value equal to the ROM byte, so conflict-free emulation can only help.
- [x] Policy (both register sets): iNES 1.0 NINA-001 images also decode `$8000+` as the BNROM register (BUG-033);
      submapper 1 is strict.
- [x] BNROM: 8-bit register with wrap by image size; no NINA registers at `$7FFD-$7FFF`.
- [x] NINA-001: `$7FFD` PRG, `$7FFE/$7FFF` 4 KiB CHR banks, registers overlay PRG RAM and read back; power-up PRG 0, CHR 0/1.
- [x] Mirroring is header-fixed on both boards (`mapper_34_mirroring_is_fixed_by_the_header`).
- [x] Through-the-bus test (`mapper_34_registers_reach_the_mapper_through_the_bus`).
- [ ] Run `mosh_lift.nes` with `RUNES_MAPPER_TRACE=1`; check header (mapper, CHR size, submapper, mirroring bits),
      the register addresses it writes, and whether the glitch is in mapper state or elsewhere (PPU scroll splits).
- [ ] Game checks: `mosh_lift.nes` plus one BNROM (Deadly Towers) and one NINA-001 (Impossible Mission II) title.
- [ ] Power-up bank for BNROM is bank 0 (matches FCEUX and Mesen); confirm no compo ROM relies on another value.

**Done when:** the ROM checks are ticked, or each failure has become a BUG item and been fixed.

## Phase 3 - Sunsoft FME-7 (iNES 69)

Spec: <https://www.nesdev.org/wiki/Sunsoft_FME-7> (and the Sunsoft 5B page for the audio chip). Code: `fme7.rs`.
Open report: `Bobl.nes`. Status: **audit, fixes and tests done; ROM check and 5B audio open.**

### 3A - Spec audit

- [x] Command port `$8000-$9FFF` (low four bits select the command) and parameter port `$A000-$BFFF`: the whole 8 KiB
      of each decodes (`fme7_ports_decode_the_whole_8k_and_the_command_is_four_bits`).
- [x] Commands 0-7: eight 1 KiB CHR banks (ROM or RAM). Commands 9-B: three 8 KiB PRG banks (6 bits), `$E000-$FFFF`
      fixed to the last bank.
- [x] Command 8 and the `$6000-$7FFF` window: bits 0-5 bank, bit 6 RAM select, bit 7 RAM enable (ignored for ROM);
      ROM ignores writes; **RAM selected but disabled reads open bus and ignores writes** (BUG-034).
- [x] Command C: mirroring 0 vertical, 1 horizontal, 2 one-screen lower, 3 one-screen upper; only two bits count.
- [x] Command D: bit 0 IRQ enable, bit 7 counter enable, any write acknowledges the IRQ. E/F: counter low/high.
- [x] IRQ counter: 16-bit down counter, one decrement per CPU cycle while the counter bit is set, the IRQ is raised
      on the wrap `$0000 -> $FFFF` and only while the IRQ bit is set; the counter keeps wrapping every 65536
      cycles (`fme7_irq_enable_and_counter_enable_are_separate_bits`).
- [x] `$C000-$FFFF` writes are the 5B audio ports and never touch the banking.
- [x] PRG RAM battery and size come from the header (shared `Cartridge` code, not mapper specific).

### 3B - Bugs found and fixed

- [x] **BUG-034** a disabled `$6000` RAM returned `0` instead of the open-bus value.
- [x] **BUG-035** a counter write was charged the cycles of its whole instruction; the bus now runs the counter up to
      the cycle of the write (`Mapper::needs_cycle_sync`).
- [ ] The IRQ line is sampled after the whole instruction, not one cycle before its end like the APU's
      (`Nes::run_frame`): an IRQ raised on the final cycle is taken one instruction early. Compare with Tepples's
      FME-7 timer test before changing it, because the MMC3 path shares the sample.

### 3C - Tests

- [x] Unit: `fme7_banks_prg_chr_and_mirroring`, `fme7_6000_window_switches_between_rom_and_ram`,
      `fme7_irq_fires_on_counter_wrap_and_is_acknowledged`, `fme7_counter_is_independent_of_how_cycles_are_chunked`,
      `fme7_irq_enable_and_counter_enable_are_separate_bits`, `fme7_ports_decode_the_whole_8k_and_the_command_is_four_bits`.
- [x] Through the bus: `fme7_irq_interrupts_the_cpu_once_through_the_bus` (a real program programs the counter,
      `CLI`s, takes exactly one IRQ and acknowledges it), `fme7_counter_enable_lands_on_the_cycle_of_the_write`,
      `fme7_disabled_ram_window_reads_open_bus_through_the_bus`.
- [x] Mapper 69 is in the hostile-input sweep; `warm_reset_keeps_mapper_registers` covers reset.

### 3D - Still open

- [ ] Sunsoft 5B expansion audio (`$C000` register select, `$E000` data): three square channels, noise and envelope
      on the YM2149-derived chip, mixed into the APU output like the MMC5 pulses. Only *Gimmick!* (Japan) used it on
      a retail cartridge; a homebrew like `Bobl.nes` may. Run it with `RUNES_MAPPER_TRACE=1`: writes to `$C000/$E000`
      mean the game expects audio.
- [ ] Game check: `Bobl.nes`, then one more FME-7 game (*Batman: Return of the Joker* or *Hebereke*).
- [ ] If `Bobl.nes` still glitches: attach the trace (command/parameter sequence per frame) to `BUGS.md`.

**Done when:** 3D is ticked (5B audio may be dropped with a note if no game in scope uses it).

## Phase 4 - MMC1 (iNES 1, 155)

Spec: <https://www.nesdev.org/wiki/MMC1> (registers, connection variants, revisions),
[Programming MMC1](https://www.nesdev.org/wiki/Programming_MMC1), [SxROM](https://www.nesdev.org/wiki/SxROM),
[NES 2.0 submappers](https://www.nesdev.org/wiki/NES_2.0_submappers#001:_MMC1). Code: `mmc1.rs`.
Status: **audit, fixes and tests done; ROM verification pending.**

### 4A - Spec audit

- [x] Serial port: five writes with bit 7 clear, LSB first; the fifth write copies `D0:SR` into the register chosen by
      address bits 14-13 and clears the shift register; the earlier writes can be anywhere in `$8000-$FFFF`
      (`mmc1_address_bits_14_and_13_pick_the_register_on_the_fifth_write_only`).
- [x] Reset write (bit 7): clears the shift register, ORs `$0C` into Control, leaves CHR mode, mirroring and the bank
      registers alone (`mmc1_reset_leaves_chr_mode_and_mirroring_alone`, `mmc1_reset_restores_switchable_first_prg_bank_mode`).
- [x] Control: mirroring 0/1 one-screen, 2 vertical, 3 horizontal; PRG modes 0/1 32 KiB (low bit ignored), 2 first bank
      fixed, 3 last bank fixed; CHR mode 8 KiB/4 KiB (`mmc1_prg_modes_follow_the_wiki_table`).
- [x] CHR: 8 KiB mode ignores bit 0 of CHR bank 0; 8 KiB of CHR (ROM or RAM) uses only the low bit
      (`mmc1_chr_ram_8k_ignores_the_high_bank_bits`).
- [x] PRG register: 4-bit bank; bit 4 is the MMC1B RAM disable (RAM then reads open bus and ignores writes).
- [x] **Consecutive-cycle writes:** the data bit of the second write is ignored, its bit 7 reset never is (BUG-037).
- [x] **SEROM / SHROM / SH1ROM (32 KiB PRG):** unbanked, `$E000` has no function (BUG-039).
- [x] **SUROM / SXROM (512 KiB):** CHR bank 0 bit 4 is PRG A18 for every slot including the fixed bank
      (`mmc1_outer_prg_bank_applies_to_every_prg_mode_and_the_fixed_bank`).
- [x] **PRG RAM banking:** SXROM bits 3-2, SOROM bit 3, SZROM bit 4, chosen from the header's PRG RAM size (BUG-038).
- [x] **SNROM:** CHR bank 0 bit 4 also disables PRG RAM; SKROM and SUROM are not affected (BUG-040).
- [x] **MMC1A (mapper 155):** RAM always enabled; `$E000` bit 4 makes bit 3 drive A17 for the fixed bank (BUG-040).
- [x] NES 2.0 submapper 7 (KS-7058): mirroring stays as the header says.
- [x] Power-up: Control `$0C` plus the header mirroring bit, PRG mode 3, bank 0 (`mmc1_power_up_state_is_prg_mode_3_bank_0`).
- [x] Reset policy: `Nes::reset` does not touch the cartridge, so the shift register and registers survive it, as on the
      board (nothing in the MMC1 is wired to the CPU reset line).

### 4B - Bugs found and fixed

- [x] **BUG-037** the whole second write of a read-modify-write was dropped, including a bit 7 reset (*Shinsenden*).
- [x] **BUG-038** no PRG RAM banking for SOROM, SXROM, SZROM.
- [x] **BUG-039** PRG ROM banking applied to the 32 KiB boards that do not connect it.
- [x] **BUG-040** no MMC1A, no SNROM RAM disable, no submapper 7 mirroring.

### 4C - Tests

- [x] 19 new tests (names in `BUGS.md`); 12 of them fail on the previous code, the rest guard behaviour that must not
      change (SKROM and SUROM bit 4, 8 KiB RAM stability, the data bit staying ignored).
- [x] Through the bus: `mmc1_rmw_second_write_keeps_its_reset_through_the_bus`,
      `mmc1_rmw_second_write_data_bit_is_dropped_through_the_bus` (go through `Bus::write_rmw`).
- [x] Mapper 1 and 155 are in the hostile-input sweep (it loops over `SUPPORTED_MAPPERS`).
- [ ] Through the bus with a real instruction stream: assemble `INC abs` on a `$FF` byte (*Bill & Ted*) and `RRA abs,X`
      (*Shinsenden*) and run them on `Nes`. The bus-level tests cover `write_rmw`; this would also cover the CPU's
      write order for the illegal opcode.
- [ ] `warm_reset_keeps_mapper_registers`: add an MMC1 part with a half-loaded shift register.

### 4D - Still open

- [ ] **MMC1A or MMC1B for iNES 1.0 mapper 1:** the wiki lists two games that need MMC1A behaviour (their `nescartdb`
      profiles 3736 and 3458). Identify them (header CRC or name), then either give them mapper 155 in the loader or
      keep documenting that such dumps must be tagged 155.
- [ ] **4 KiB CHR mode:** the outer-bank, RAM-bank and SNROM RAM-disable bits are read from CHR register 0 only. A
      board reads whichever register the PPU address selects at that instant. Software must write the same value to
      both (wiki), so this matters only for software that does not.
- [ ] **PRG RAM battery with 16 KiB (SOROM):** only the second RAM chip is battery-backed on hardware; this emulator
      saves the first `save_size` bytes in bank order.
- [ ] Mapper 105 (NES-EVENT, Nintendo World Championships 1990) and NES 2.0 submapper 6 (2ME, Famicom Network System):
      not implemented; both go to Phase 17.
- [ ] Wiki test ROM for the MMC1A fixed-bank difference (forum topic linked from the MMC1 page), and Tepples's
      *Holy Mapperel* if available: run both, add them to `tests/rom-tests.tsv` if they report through `$6000`.

### 4E - ROM verification (needs files that are not in the repo)

- [ ] *Shinsenden*: take the "look" option, which used to crash with the lost reset.
- [ ] *Bill & Ted's Excellent Adventure*: boots and plays (its reset is an `INC` on a `$FF` byte).
- [ ] *Dr. Mario* (32 KiB, unbanked): plays a full game with music and menus.
- [ ] One SNROM title with a battery save: save, quit, reload.
- [ ] One SXROM or SOROM title with a battery save, plus *A Ressha de Ikou* (SZROM) if available.
- [ ] One 512 KiB SUROM title: both 256 KiB halves reachable, no garbage at bank switches.
- [ ] One split-screen or CHR-switching title for 4 KiB CHR mode glitches.
- [ ] Record each result, and any glitch as a new `BUG-0NN`, in `BUGS.md`.

### 4F - Docs

- [x] Module comment in `mmc1.rs` lists the board variants and the one simplification (4D).
- [x] `mapper/mod.rs` table, `README.md` (mappers 1 and 155), `ROADMAP.md` and `BUGS.md` updated.

**Done when:** 4C and 4D items are ticked or turned into BUG entries, and 4E is ticked.

## Phase 5 - MMC3 family (iNES 4, 118, 119, 206)

Spec: [MMC3](https://www.nesdev.org/wiki/MMC3), [MMC6](https://www.nesdev.org/wiki/MMC6),
[Programming MMC3](https://www.nesdev.org/wiki/Programming_MMC3), [iNES 118](https://www.nesdev.org/wiki/INES_Mapper_118),
[iNES 119](https://www.nesdev.org/wiki/INES_Mapper_119), [iNES 206](https://www.nesdev.org/wiki/INES_Mapper_206),
[NES 2.0 submappers](https://www.nesdev.org/wiki/NES_2.0_submappers#004:_1_MMC6), blargg's `mmc3_test` / `mmc3_test_2`
readmes. Code: `src/cartridge/mapper/mmc3.rs`, A12 model in `src/ppu/mod.rs`, IRQ poll in `src/nes.rs`.
Status: **code and tests done; game checks pending.**

### 5A - Spec audit

- [x] `$8000/$8001` (even/odd, whole `$8000-$9FFF`): bank select bits 2-0, PRG mode bit 6, CHR inversion bit 7; R0/R1 ignore
      bit 0; PRG modes swap `$8000`/`$C000` with the second-last bank; `$E000` fixed to the last
      (`mmc3_prg_and_chr_banking_in_both_modes`).
- [x] `$A000` mirroring (0 vertical, 1 horizontal); four-screen headers are never overridden.
- [x] `$A001`: bit 7 chip enable (disabled = open bus). **Bit 6 write protect is deliberately ignored** (BUG-043).
- [x] `$C000/$C001/$E000/$E001` decode and semantics; the counter keeps running while IRQs are disabled.
- [x] IRQ revisions: submapper 0 "normal" (IRQ whenever the counter is 0 after a clock), submapper 4 and 1 "alternate" (BUG-042).
- [x] MMC6 (submapper 1): `$7000-$7FFF` 1 KiB, `$8000` bit 5, `$A001` `HhLl`, zero-reading half, open bus rules (BUG-043).
- [x] TxSROM 118: nametable page = bit 7 of the bank register that covers that nametable's slot, both inversion states.
- [x] TQROM 119: bit 6 selects the 8 KiB CHR RAM (bank & 7), ROM uses bits 5-0 (BUG-044).
- [x] Namco 108 206: only `$8000/$8001`, three/six/four-bit masks, fixed header mirroring, no IRQ.
- [x] No PRG RAM when a NES 2.0 header says 0 (*Low G Man*).
- [ ] R6/R7 are 8 bits wide on purpose (over-sized ROM hacks); revisit if a real board needs the 6-bit wrap.
- [ ] Power-up values of R0-R7 are all zero (hardware: unspecified); some emulators use `0,2,4,5,6,7,0,1`. Only a game that
      jumps out of the fixed bank before initialising would care.
- [ ] 206 keeps PRG RAM for iNES 1.0 images (hardware has none); only a NES 2.0 size of 0 removes it.
- [ ] `$C001` "reload glitch" (double write with no clock between): not modelled, no known game triggers it.
- [ ] Variants not implemented: 37, 47, 48, 74, 191, 192, 194, 195, 245 and the MC-ACC chip (phase 17).

### 5B - A12 / IRQ timing

- [x] Rising-edge clock with a 10-dot low filter, `$2006/$2007` clocking outside rendering, pre-render line clock.
- [x] **BUG-041** IRQ polled one cycle before the end of the instruction like the APU/NMI: both `4-scanline_timing` ROMs pass.
- [x] **BUG-044** 8x16 sprites replay the eight slot fetches (unused slot = tile `$FF`): up to four clocks a line, none
      when a game keeps BG at `$1000` and every slot high.
- [ ] Pre-render line with 8x16 sprites: all slots assumed unused. Hardware likely keeps the previous secondary OAM.
- [ ] *Wario's Woods* extra clock on the pre-render line on alternate frames (M2 filter phase); not modelled.
- [ ] Sprite fetch while `$2001` bit 4 is clear and OAM was being written mid-line: OAM is read at the fetch dot.

### 5C - Tests

- [x] ROMs in `tests/rom-tests.tsv`: `mmc3_test` 1-5 and `mmc3_test_2` 1-5 (all pass).
- [x] Unit: normal vs alternate IRQ, MMC6 RAM gating, PRG RAM absent, TQROM RAM/ROM, existing banking/TxSROM/Namco tests.
- [x] PPU: 8x16 slot levels, free/full lines, four clocks a line, BG `$1000`, 8x8 unaffected.
- [x] Mappers 4, 118, 119, 206 are in the hostile-input sweep.
- [ ] Through the bus with a real instruction stream: program an IRQ, `CLI`, take exactly one IRQ, acknowledge (like FME-7's).
- [ ] `warm_reset_keeps_mapper_registers`: add an MMC3 part (counter and latch survive reset).
- [ ] Header-patched `6-MMC3_alt.nes`: cannot be committed (ROM); document the 5-line patch in `tests/README.md`.

### 5D - ROM and game checks (files not in the repo)

- [x] `6-MMC3_alt` and `6-MMC6` with header patched to submapper 4 (pass); submapper 1 cannot report through `$6000`
      (MMC6 has no RAM there).
- [ ] `mmc3_irq_tests` 1-6: screen-reported; compare a frame dump.
- [ ] *Super Mario Bros. 3* (status bar split), *Kirby's Adventure*, *Mega Man 3-6* (8x16?), *Crystalis* (alternate IRQ).
- [ ] *StarTropics* and *Zoda's Revenge* with a battery save (BUG-043 untested on the ROM).
- [ ] *High Speed* / *Pin-Bot* (TQROM, mapper 119); *Low G Man* (NES 2.0 no-RAM header or open bus).
- [ ] A TxSROM game (*NES Play Action Football*, *Armadillo*) and a DxROM game (*Gauntlet* four-screen, *Rolling Thunder*).
- [ ] *Wario's Woods*, *Klax*: confirm no IRQ shake worse than hardware.
- [ ] Record each result, and any glitch as a new `BUG-0NN`, in `BUGS.md`.

### 5E - Docs

- [x] Module comment in `mmc3.rs` (variants, deliberate deviations), `mapper/mod.rs` table, README (4, 119), `ROADMAP.md`, `BUGS.md`.

**Done when:** 5A/5B open items are ticked or turned into BUG entries, and 5C-5D are ticked.

## Phase 6 - NROM (iNES 0)

Spec: <https://www.nesdev.org/wiki/NROM>, <https://www.nesdev.org/wiki/INES_Mapper_000>,
<https://www.nesdev.org/wiki/NROM-368>. Code: `nrom.rs`, size parsing in `header.rs`.
Status: **audit, fixes and tests done; game checks pending.**

### 6A - Spec audit

- [x] 16 KiB PRG mirrored into `$C000`; 32 KiB direct; writes to `$8000-$FFFF` change nothing.
- [x] 8 KiB PRG (*Galaxian*, NES 2.0 exponent size) mirrored four times (BUG-047).
- [x] NROM-368: 48 KiB image, first 2 KiB ignored, the rest at `$4800-$FFFF` (BUG-045).
- [x] Family BASIC PRG RAM: 2 or 4 KiB mirrored through `$6000-$7FFF`; none means open bus (BUG-046).
- [x] iNES 1.0 images keep 8 KiB of PRG RAM (the wiki notes most emulators provide it; test ROMs report there).
- [x] CHR: 8 KiB ROM is read-only; CHR RAM (homebrew) is writable.
- [x] Mirroring from the header: horizontal, vertical, four-screen.
- [x] No IRQ, audio or registers, so bus conflicts have no effect.
- [ ] Family BASIC RAM write-protect switch: not modelled (no frontend control for it).
- [ ] A 2/4 KiB battery RAM is saved as an 8 KiB `.sav` (first bytes used). Decide whether to match the chip size.

### 6B - Tests

- [x] Cartridge level: `nrom_128_mirrors_and_nrom_256_maps_both_halves`, `nrom_chr_rom_is_read_only_and_chr_ram_is_writable`,
      `nrom_ines_1_has_8k_of_prg_ram`, `nrom_family_basic_ram_is_mirrored_through_the_window`,
      `nrom_without_declared_prg_ram_leaves_the_window_floating`, `nrom_battery_flag_or_trainer_keeps_ram_despite_a_zero_size`,
      `nrom_368_maps_47k_from_4800`, `nrom_accepts_the_8k_galaxian_prg_in_nes2_exponent_form`,
      `unusable_exponent_rom_sizes_are_rejected_without_panicking`.
- [x] Through `Nes`/`Bus`: `nrom_header_mirroring_reaches_the_ppu_through_the_bus`, `nrom_368_runs_code_below_8000`,
      `nrom_absent_prg_ram_reads_open_bus_through_the_bus`.
- [x] Mapper 0 is in the hostile-input sweep (3 PRG units there exercises NROM-368).
- [x] `./scripts/run_rom_tests.sh`: 47 of 47 pass.

### 6C - Game checks (files not in the repo)

- [ ] *Super Mario Bros.*: status bar split steady while scrolling (sprite 0 hit).
- [ ] *Donkey Kong*, *Excitebike*, *Ice Climber*: play the first levels with sound.
- [ ] *Galaxian* (iNES overdump, or the 8 KiB NES 2.0 image).
- [ ] A CHR RAM homebrew and `roms/pong.nes` in the window.
- [ ] Record each result, and any glitch as a new `BUG-0NN`, in `BUGS.md`.

**Done when:** 6C is ticked and the open items in 6A are fixed or accepted.

## Phase 7 - UxROM (iNES 2, 180)

Spec: <https://www.nesdev.org/wiki/UxROM>, <https://www.nesdev.org/wiki/INES_Mapper_180>,
[NES 2.0 submappers](https://www.nesdev.org/wiki/NES_2.0_submappers#002.2C_003.2C_007:_UxROM.2C_CNROM.2C_AxROM),
[Bus conflict](https://www.nesdev.org/wiki/Bus_conflict). Code: `uxrom.rs`.
Status: **audit, fixes, tests and test ROM done; game checks pending.**

### 7A - Spec audit

- [x] `$8000-$BFFF` switchable and `$C000-$FFFF` fixed to the last bank (mapper 2); first bank fixed at `$8000` and
      `$C000` switchable (mapper 180).
- [x] One register anywhere in `$8000-$FFFF`. UNROM wires 3 bits and UOROM 4; all 8 are kept (4 MiB boards) and the
      ROM size wraps the number.
- [x] Bus conflicts: submapper 2 ANDs the value with the ROM byte; submappers 0 and 1 have none. The submapper page
      suggests enforcing them for submapper 0; we deliberately do not (UxROM page: emulators usually leave them out),
      so compatible boards and old homebrew keep working.
- [x] CHR is one unbanked 8 KiB (RAM on real boards); mirroring comes from the header.
- [x] PRG RAM only when the header declares it (*Alwa's Awakening*); iNES 1.0 images keep 8 KiB.
- [x] No IRQ or audio. Power-up bank is 0 (hardware: unspecified); `Nes::reset` leaves the register alone.
- [ ] A PRG size that is not a power of two wraps by modulo, not by address lines. No known cartridge needs more.

### 7B - Bugs found and fixed

- [x] **BUG-048** submapper 2 bus conflicts were ignored.
- [x] **BUG-049** a NES 2.0 header with no PRG RAM still got 8 KiB at `$6000-$7FFF`.

### 7C - Tests

- [x] Cartridge level: `uxrom_bank_select_matches_the_or_and_and_gate_circuits` (all 256 values, 2-128 banks),
      `uxrom_powers_up_on_bank_0`, `uxrom_register_decodes_all_of_8000_to_ffff_and_nothing_below`,
      `uxrom_submapper_2_ands_the_value_with_the_rom_byte`, `uxrom_submappers_0_and_1_have_no_bus_conflicts`,
      `uxrom_chr_ram_is_one_fixed_8k_bank_and_chr_rom_is_read_only`, `uxrom_mirroring_is_fixed_by_the_header`,
      `uxrom_prg_ram_follows_the_header`.
- [x] Through `Nes`/`Bus`: `uxrom_program_switches_banks_through_the_bus`,
      `uxrom_without_prg_ram_reads_open_bus_through_the_bus`, `warm_reset_keeps_the_uxrom_bank`.
- [x] Mappers 2 and 180 are in the hostile-input sweep.
- [x] *Holy Mapperel* `M2_P128K_CR8K_V` and `M180_P128K_CR8K_H`, as built and patched to submapper 2: detailed
      result `0000`, CHR RAM OK (build steps in `tests/README.md`).
- [x] `./scripts/run_rom_tests.sh`: 47 of 47 pass.

### 7D - Game checks (files not in the repo)

- [ ] *Mega Man*, *Castlevania*, *Contra*: first two levels, watching CHR RAM graphics after room transitions.
- [ ] A UOROM (256 KiB) title, and a 512 KiB homebrew such as *Battle Kid 2* if available.
- [ ] *Alwa's Awakening*: save, quit, reload.
- [ ] *Crazy Climber* (180): boot and title screen. Full play may need controller 2 (`BUGS.md` OPEN-006).
- [ ] Record each result, and any glitch as a new `BUG-0NN`, in `BUGS.md`.

**Done when:** 7D is ticked.

## Phase 8 - CNROM (iNES 3)

Spec: <https://www.nesdev.org/wiki/CNROM> (also the [iNES 003](https://www.nesdev.org/wiki/INES_Mapper_003) link),
<https://www.nesdev.org/wiki/Bus_conflict>. Code: `cnrom.rs`.
Status: **audit, fixes, tests and test ROM done; game checks pending.**

### 8A - Spec audit

- [x] One register anywhere in `$8000-$FFFF`; all 8 bits kept (2 bits on CNROM, 4 or more on oversize boards); the
      CHR size wraps the number. Power-up bank 0 (hardware: unspecified).
- [x] AND-type bus conflicts for submappers 0 and 2 (and 3); none for submapper 1. *Cybernoid* needs them. The wiki
      says the only images known to need them off are mapper hacks.
- [x] PRG is fixed: 32 KiB direct, 16 KiB mirrored.
- [x] CHR ROM is read-only; CHR RAM (homebrew) is banked and writable.
- [x] Mirroring from the header.
- [x] PRG RAM only as declared: none, 2 KiB mirrored (*Hayauchi Super Igo*), or 8 KiB for iNES 1.0 images.
- [x] Security diodes (D4/D5): the wiki says emulators need not model them; the bits select nothing extra.
- [x] No IRQ. Action 53's CNROM mode is separate code (Phase 1).
- [ ] Submapper 3 (*Family Trainer: Aerobics Studio*) speech chip at `$6000-$7FFF`: not implemented, no voice.
- [ ] CNROM-368 (proposed 46 KiB PRG): not implemented.
- [ ] Mapper 185 (CHR disable copy protection) is a separate mapper: see Phase 17.

### 8B - Bugs found and fixed

- [x] **BUG-050** bus conflicts were not modelled, although `ROADMAP.md` said they were.
- [x] **BUG-051** 8 KiB of PRG RAM was always present.

### 8C - Tests

- [x] Cartridge level: the `cnrom_*` tests in `tests/cartridge/mod.rs` (banking on all three PPU read paths, bus
      conflicts per submapper and for iNES 1.0, diode bits, PRG mirroring, register decode, CHR ROM/RAM, PRG RAM,
      mirroring).
- [x] Through `Nes`/`Bus`: `cnrom_program_switches_chr_banks_through_the_bus` (includes a read-modify-write),
      `cnrom_without_prg_ram_reads_open_bus_through_the_bus`, `warm_reset_keeps_the_cnrom_bank`.
- [x] Mapper 3 is in the hostile-input sweep.
- [x] *Holy Mapperel* `M3_P32K_C32K_H`, as built (NES 2.0, submapper 0) and patched to submapper 2: detailed result
      `0000`. The line near the bottom of its screen is the ROM's own "floor".
- [x] `./scripts/run_rom_tests.sh`: 47 of 47 pass.

### 8D - Game checks (files not in the repo)

- [ ] *Cybernoid*: start a game and change the sound/music option; graphics stay correct.
- [ ] *Gradius*, *Paperboy*, *Solomon's Key*: title screen and first level.
- [ ] An oversize image (*Family Trainer: Jogging Race*) if available.
- [ ] Record each result, and any glitch as a new `BUG-0NN`, in `BUGS.md`.

**Done when:** 8D is ticked and the open items in 8A are fixed or accepted.

## Phase 9 - AxROM (iNES 7)

Spec: <https://www.nesdev.org/wiki/AxROM>,
[NES 2.0 submappers](https://www.nesdev.org/wiki/NES_2.0_submappers#002,_003,_007:_UxROM,_CNROM,_AxROM),
[Bus conflict](https://www.nesdev.org/wiki/Bus_conflict). Code: `axrom.rs`.
Status: **audit, fixes, tests and test ROM done; game checks pending.**

### 9A - Spec audit

- [x] One register anywhere in `$8000-$FFFF`: bits 0-3 pick the 32 KiB PRG bank, bit 4 the nametable page. Real
      boards reach 256 KiB; bit 3 is for 512 KiB hacks and wraps away on smaller images.
- [x] One-screen mirroring at all times; the header mirroring bit has no effect.
- [x] Bus conflicts: submapper 2 ANDs the value with the ROM byte; submappers 0 and 1 have none (*Double Dare* and
      *Wheel of Fortune* glitch with conflicts).
- [x] CHR is one fixed 8 KiB bank of RAM.
- [x] No PRG RAM on the boards: present only when the header declares it (iNES 1.0 images keep 8 KiB).
- [x] No IRQ or audio. Power-up bank 0, lower page (hardware: unspecified); `Nes::reset` leaves the register alone.
- [x] README "partial" marker removed.
- [ ] A header with the four-screen flag set still overrides the one-screen page. AxROM has no cartridge VRAM, so such
      a header is wrong; decide whether the loader should ignore the flag for mapper 7.
- [ ] Mid-frame page switches take effect per scanline, because the renderer draws a whole line at dot 0 (see Phase 0).

### 9B - Bugs found and fixed

- [x] **BUG-052** submapper 2 bus conflicts were ignored.
- [x] **BUG-053** only 3 bank bits were kept, so half of a 512 KiB image was unreachable.
- [x] **BUG-054** a header with no PRG RAM still got 8 KiB at `$6000-$7FFF`.

### 9C - Tests

- [x] Cartridge level: the `axrom_*` tests in `tests/cartridge/mod.rs` (all 256 register values on 1-16 banks,
      power-up, register decode, bus conflicts per submapper, CHR RAM, PRG RAM).
- [x] Through `Nes`/`Bus`: `axrom_program_switches_banks_and_nametable_pages_through_the_bus`,
      `axrom_without_prg_ram_reads_open_bus_through_the_bus`, `warm_reset_keeps_the_axrom_register`.
- [x] Mapper 7 is in the hostile-input sweep.
- [x] *Holy Mapperel* `M7_P128K_CR8K`, as built and patched to submapper 2: detected as ANROM, detailed result
      `0000`, CHR RAM OK. Before the fix it also reported 8K PRG RAM.

### 9D - Game checks (files not in the repo)

- [ ] *Battletoads*: levels 1 and 2 (timing-sensitive: sprite 0 hit and mid-frame tricks).
- [ ] *Wizards & Warriors*, *R.C. Pro-Am*, *Marble Madness*: first levels, watching for flicker at status bars.
- [ ] *Double Dare* or *Wheel of Fortune*: no glitches (no bus conflicts).
- [ ] Record each result, and any glitch as a new `BUG-0NN`, in `BUGS.md`.

**Done when:** 9D is ticked and the open items in 9A are fixed or accepted.

## Phase 10 - GxROM (iNES 66)

Spec: <https://www.nesdev.org/wiki/GxROM> (the same page answers to GNROM), [Bus conflict](https://www.nesdev.org/wiki/Bus_conflict),
[Comparison of Nintendo mappers](https://www.nesdev.org/wiki/Comparison_of_Nintendo_mappers). Code: `gxrom.rs`.
Status: **audit, fixes, tests and Holy Mapperel M66 done; game checks pending.**

### 10A - Spec audit

- [x] One register anywhere in `$8000-$FFFF`, `xxPP xxCC`: bits 5-4 pick the 32 KiB PRG bank, bits 1-0 the 8 KiB CHR bank;
      bits 2, 3, 6 and 7 are not connected (`gxrom_register_matches_the_wiki_layout_for_every_value_and_size`: all 256 values
      on 1-4 PRG and 1, 2, 4 CHR banks, against the wiki layout as the oracle).
- [x] Nothing decodes below `$8000` (`gxrom_register_decodes_all_of_8000_to_ffff_and_nothing_below`).
- [x] MHROM (64 KiB PRG): bit 5 selects nothing, the image wraps (`gxrom_mhrom_64k_prg_ignores_bit_5`); 16 KiB images
      mirror (`gxrom_16k_prg_is_mirrored_through_the_window`).
- [x] Mirroring is fixed by the solder pads, so the header decides (`gxrom_mirroring_is_fixed_by_the_header`).
- [x] CHR is ROM and read-only; homebrew CHR RAM is one fixed, writable 8 KiB bank
      (`gxrom_chr_rom_is_read_only`, `gxrom_chr_ram_is_one_fixed_8k_bank`, `gxrom_small_chr_ram_never_indexes_past_its_end`).
- [x] **Bus conflicts:** the wiki says the boards have them. Policy: AND-type only for NES 2.0 submapper 2 (no submapper is
      defined for mapper 66; this reuses the convention of UxROM, AxROM and BNROM), none for submappers 0 and 1 and for iNES 1.0.
      A game that works on hardware writes the byte it reads, so emulating no conflicts cannot break it, while a homebrew written
      against emulators that skip them would break (BUG-056).
- [x] **PRG RAM:** the boards have none. `$6000-$7FFF` is RAM only as the header declares it (mirrored if under 8 KiB), open bus
      otherwise; iNES 1.0 images keep 8 KiB like the other discrete boards (BUG-055).
- [x] No IRQ or audio. Power-up bank 0/0 (the 74HC161 has no defined value); `Nes::reset` leaves the register alone.
- [ ] "Oversize" images (more than 128 KiB of PRG or 32 KiB of CHR, the wiki's 74HC377 idea): banks past the fourth are
      unreachable (`gxrom_oversize_images_reach_only_four_banks_of_each` pins this). No bit layout is documented and no game
      uses it; revisit only if a real image appears.
- [ ] A PRG size that is not a multiple of 32 KiB wraps by modulo (`prg_read`), not by address lines. No known cartridge needs more.

### 10B - Bugs found and fixed

- [x] **BUG-055** the board always had 8 KiB of PRG RAM at `$6000-$7FFF`, even for a NES 2.0 header that declares none
      (*Holy Mapperel* reported "G*ROM, 8K PRG RAM OK" instead of "MHROM, PRG RAM missing").
- [x] **BUG-056** NES 2.0 submapper 2 bus conflicts were ignored.

### 10C - Tests

- [x] Cartridge level: the `gxrom_*` tests in `tests/cartridge/mod.rs` (register layout oracle, power-up, decode window, MHROM wrap,
      16 KiB mirror, conflicts per submapper and for iNES 1.0, mirroring, CHR ROM/RAM, PRG RAM, oversize limit) plus the older
      `gxrom_ignores_writes_below_8000`. Four of them fail on the code before this phase (PRG RAM x2, bus conflicts x2).
- [x] Through `Nes`/`Bus`: `gxrom_program_switches_prg_and_chr_banks_through_the_bus` (a real program writes the register four
      times, reads the PRG marker and CHR byte 0 through `$2007` after each, and includes a bus conflict),
      `gxrom_without_prg_ram_reads_open_bus_through_the_bus`, `warm_reset_keeps_the_gxrom_register`.
- [x] Mapper 66 is in the hostile-input sweep and in `chr_addresses_are_masked_to_the_pattern_table_range`.
- [x] *Holy Mapperel* `M66_P64K_C16K_V` (MHROM, NES 2.0): detailed result `0000`, "16K CHR ROM OK", PRG RAM missing. Before the
      fix it read "G*ROM" with "8K PRG RAM OK". Build steps in `tests/README.md`; it reports on screen only, so it is not in
      `tests/rom-tests.tsv`.
- [ ] A GNROM-size Holy Mapperel image (128 KiB PRG, 32 KiB CHR): the stock set has only the MHROM one. Add a spec to its
      `tools/make_roms.py` and run it; the unit tests already cover all four PRG and CHR banks.
- [x] `cargo test`: 257 pass, `cargo fmt --check` clean.
- [ ] `./scripts/run_rom_tests.sh`: not run in this phase (the `test-roms/` collection was not available). Run it once before merging.

### 10D - Game checks (files not in the repo)

- [ ] *Thunder & Lightning* (GNROM, 128 KiB): title, first levels, music.
- [ ] *Dragon Power* or *Doraemon*: first stage, watching for wrong tiles after bank switches.
- [ ] *Paris-Dakar Rally Special!* or *Takahashi Meijin no Bugutte Honey*: boot and play a stage.
- [ ] *Super Mario Bros. + Duck Hunt* (MHROM): the menu and the Mario half. The Duck Hunt half and *Gumshoe* need a Zapper,
      which the frontend does not have.
- [ ] Record each result, and any glitch as a new `BUG-0NN`, in `BUGS.md`.

### 10E - Docs

- [x] Module comment in `gxrom.rs` (register, boards, conflict and PRG RAM policy, power-up); README line; `BUGS.md`
      BUG-055 and BUG-056; `ROADMAP.md`; `tests/README.md` (Holy Mapperel M66).

**Done when:** 10D and the GNROM-size ROM item in 10C are ticked, and the open items in 10A are fixed or accepted.

## Phase 11 - Color Dreams (iNES 11)

Spec: <https://www.nesdev.org/wiki/Color_Dreams>, [Bus conflict](https://www.nesdev.org/wiki/Bus_conflict),
[INES Mapper 144](https://www.nesdev.org/wiki/INES_Mapper_144) (the *Death Race* variant). Code: `color_dreams.rs`.
Status: **audit, fixes, tests and Holy Mapperel M11 done; game checks pending.**

### 11A - Spec audit

- [x] One register anywhere in `$8000-$FFFF`, `CCCC LLPP`: bits 1-0 pick the 32 KiB PRG bank, bits 7-4 the 8 KiB CHR bank
      (`color_dreams_register_matches_the_wiki_layout_for_every_value_and_size`: all 256 values on 1, 2 and 4 PRG banks and 1, 2, 4,
      8 and 16 CHR banks, against the wiki layout as the oracle).
- [x] Bits 3-2 (`LL`) only drive the lockout-defeat charge pump; the wiki says an emulator does not need it. They select nothing
      (`color_dreams_lockout_defeat_bits_select_nothing`).
- [x] Nothing decodes below `$8000` (`color_dreams_register_decodes_all_of_8000_to_ffff_and_nothing_below`).
- [x] Smaller images: 64 KiB PRG ignores bit 1 (`color_dreams_64k_prg_wraps_on_bit_1`), a 16 KiB image mirrors
      (`color_dreams_16k_prg_is_mirrored_through_the_window`).
- [x] Mirroring is fixed by solder pads, so the header decides (`color_dreams_mirroring_is_fixed_by_the_header`, iNES 1.0 and NES 2.0).
- [x] CHR is ROM and read-only; homebrew CHR RAM is banked by the same bits and wraps by its size (a 32 KiB RAM has four banks, bank
      4 aliases 0; a RAM under 8 KiB never indexes past its end).
- [x] **Bus conflicts:** the wiki says the board has them, and that *Free Fall* has none and breaks if they are emulated. Policy:
      AND-type only for NES 2.0 submapper 2 (the wiki lists no submapper for mapper 11; this reuses the convention of UxROM, AxROM,
      BNROM and GxROM), none for submappers 0 and 1 and for iNES 1.0. A game that works on hardware writes the byte it reads, so
      conflict-free emulation cannot break it.
- [x] **PRG RAM:** the board has none. `$6000-$7FFF` is RAM only as the header declares it (mirrored if under 8 KiB), open bus otherwise;
      iNES 1.0 images keep 8 KiB like the other discrete boards (BUG-057).
- [x] No IRQ or audio. Power-up bank 0/0 (the 74LS377 has no defined value; the wiki warns that Firebug's initial-state notes are
      inaccurate); `Nes::reset` leaves the register alone.
- [ ] "Oversize" images (more than 128 KiB of PRG or 128 KiB of CHR): banks past the fourth PRG and sixteenth CHR bank are
      unreachable (`color_dreams_oversize_images_reach_only_four_prg_and_sixteen_chr_banks` pins this). No known game uses it.
- [ ] A PRG size that is not a multiple of 32 KiB wraps by modulo (`prg_read`), not by address lines. No known cartridge needs more.
- [ ] *Death Race* (iNES 144) needs the ROM's bit 0 to win every bus conflict. It is a different mapper number and is not
      supported (phase 17).

### 11B - Bugs found and fixed

- [x] **BUG-057** the board always had 8 KiB of PRG RAM at `$6000-$7FFF`, even for a NES 2.0 header that declares none (*Holy Mapperel*
      reported "8K PRG RAM OK" instead of "PRG RAM missing").
- [x] **BUG-058** NES 2.0 submapper 2 bus conflicts were ignored.

### 11C - Tests

- [x] Cartridge level: the `color_dreams_*` tests in `tests/cartridge/mod.rs` (register layout oracle, lockout bits, power-up, decode
      window, 64 KiB wrap, 16 KiB mirror, conflicts per submapper and for iNES 1.0, mirroring, CHR ROM/RAM, small CHR RAM, PRG RAM,
      oversize limit) plus the older `color_dreams_selects_prg_and_chr_from_one_register`. Two of them fail on the code before this
      phase (PRG RAM, bus conflicts).
- [x] Through `Nes`/`Bus`: `color_dreams_program_switches_prg_and_chr_banks_through_the_bus` (a real program writes the register four
      times, reads the PRG marker and CHR byte 0 through `$2007` after each, with the lockout bits set once),
      `color_dreams_submapper_2_bus_conflict_is_seen_through_the_bus`, `color_dreams_without_prg_ram_reads_open_bus_through_the_bus`,
      `warm_reset_keeps_the_color_dreams_register`. Two of them fail on the code before this phase.
- [x] Mapper 11 is in the hostile-input sweep and in `chr_addresses_are_masked_to_the_pattern_table_range`.
- [x] *Holy Mapperel* `M11_P64K_C64K_V` (CHR ROM) and `M11_P64K_CR32K_V` (32 KiB CHR RAM), both NES 2.0: detailed result `0000`,
      "PRG RAM missing", CHR OK, also with header byte 8 set to `0x20` (submapper 2, so the ROM is conflict-safe). Before the fix the
      board line read "8K PRG RAM OK". Build steps in `tests/README.md`; it reports on screen only, so it is not in
      `tests/rom-tests.tsv`.
- [x] `cargo test`: 275 pass, `cargo fmt --check` clean. (`cargo clippy --all-targets` was not available where this phase was done;
      run it once.)
- [ ] `./scripts/run_rom_tests.sh`: not run in this phase (the `test-roms/` collection was not available). Run it once before merging.

### 11D - Game checks (files not in the repo)

- [ ] *Crystal Mines* and *Bible Adventures*: title, first levels, music; watch for wrong tiles after bank switches.
- [ ] *Metal Fighter* or *Menace Beach*: boot and play a stage.
- [ ] *Chiller* (American Game Cartridges port) or *Captain Comic*: boot and play.
- [ ] *Free Fall* (the conflict-free prototype, if you have the image): must boot as submapper 0 or iNES 1.0, which is the
      reason the default has no conflicts.
- [ ] Wisdom Tree *Spiritual Warfare* or *Exodus*: they use this board; check the title and first screen.
- [ ] Record each result, and any glitch as a new `BUG-0NN`, in `BUGS.md`.

### 11E - Docs

- [x] Module comment in `color_dreams.rs` (register, boards, conflict and PRG RAM policy, power-up); README line; `BUGS.md`
      BUG-057 and BUG-058; `ROADMAP.md`; `tests/README.md` (Holy Mapperel M11).

**Done when:** 11D is ticked and the open items in 11A are fixed or accepted.

## Phase 12 - Camerica / Codemasters (iNES 71)

Spec: <https://www.nesdev.org/wiki/INES_Mapper_071> (BF9093, BF9096, BF9097; Kevin Horton's *Camerica Mappers* is linked from it).
Code: `camerica.rs`. Status: **audit, fixes and tests done; game checks pending.**

### 12A - Spec audit

- [x] Bank register `$C000-$FFFF` (whole range, any address) selects the 16 KiB bank at `$8000`; `$C000` is fixed to the last bank
      (`camerica_bank_register_matches_the_wiki_for_every_value_and_size`: all 256 values, 2-16 banks, four write addresses).
- [x] Bank bits: 4 on the BF9093, 3 on the BF9097 (submapper 1); high bits wrap away by image size.
- [x] Nothing below `$C000` touches the bank (`camerica_bank_register_is_c000_to_ffff_only`).
- [x] **No bus conflicts** (wiki): the value is taken as written (`camerica_has_no_bus_conflicts`). Unlike UxROM there is no submapper
      to gate them.
- [x] Mirroring: header-fixed on most boards. Submapper 1 (*Fire Hawk*): bit 4 selects the one-screen page, register decodes
      `$8000-$9FFF` from power-up. Submapper 0 / iNES 1.0: FCEUX's rule, header mirroring until `$9000-$9FFF` is first written,
      `$8000-$8FFF` ignored (*Micro Machines*, *Ultimate Stuntman*).
- [x] **PRG RAM:** none on the boards; present only as the header declares it, iNES 1.0 keeps 8 KiB (BUG-059).
- [x] CHR: one fixed 8 KiB of RAM; a CHR ROM header is read-only (`camerica_chr_is_one_fixed_8k_bank`).
- [x] CIC stun latch (`$E000-$FFFF` A0): not needed by an emulator; the write still loads the bank register as on the board.
- [x] No IRQ or audio. Power-up bank 0; `Nes::reset` leaves the registers alone (`warm_reset_keeps_the_camerica_register_and_mirroring`).
- [x] Quattro multicarts (outer 64 KiB register) are **mapper 232**, not this mapper: see Phase 17.
- [ ] Submapper 0 images of *Fire Hawk* only get one-screen mirroring after the first `$9000` write; a game that needs it earlier
      would show the header mirroring until then. Retag such dumps as submapper 1.
- [ ] *Fire Hawk* "strange timing code" around mirroring changes: unknown whether special timing is needed (wiki). Mapper writes are
      not synced to the PPU dot (Phase 0).

### 12B - Bugs found and fixed

- [x] **BUG-059** 8 KiB of PRG RAM always present.
- [x] **BUG-060** no BF9097 behaviour: 3-bit bank register, mirroring register over `$8000-$9FFF`.

### 12C - Tests

- [x] Cartridge level: the `camerica_*` tests in `tests/cartridge/mod.rs` (register oracle, power-up, decode window, no bus conflicts,
      mirroring per submapper, CHR, PRG RAM, odd-sized images). Five of them fail on the code before this phase.
- [x] Through `Nes`/`Bus`: `camerica_program_switches_banks_and_mirroring_through_the_bus` (a real program in the fixed bank switches
      banks and flips vertical to one-screen, checked through `$2006/$2007`), `camerica_without_prg_ram_reads_open_bus_through_the_bus`,
      `warm_reset_keeps_the_camerica_register_and_mirroring`.
- [x] Mapper 71 is in the hostile-input sweep.
- [x] `cargo test`: 287 pass, `cargo fmt --check` clean.
- [ ] *Holy Mapperel* has **no mapper 71 board** (checked its `tools/make_roms.py` and sources), so there is no test ROM to run.
      Look for a homebrew Codemasters-style test ROM, or write a tiny one.
- [ ] `./scripts/run_rom_tests.sh` and `cargo clippy --all-targets`: not run in this phase (no ROM collection; clippy not installed).

### 12D - Game checks (files not in the repo)

- [ ] *Fire Hawk* (submapper 1): title, first mission, mirroring changes at the status area.
- [ ] *The Fantastic Adventures of Dizzy* or *Micro Machines*: boot and play a level; *Micro Machines* must keep header mirroring.
- [ ] *Bee 52* (sprite overflow flag) and *MiG 29* (needs DMC IRQ timing, see `BUGS.md` OPEN-001): note timing glitches as BUG items.
- [ ] Record each result, and any glitch as a new `BUG-0NN`, in `BUGS.md`.

**Done when:** 12D is ticked and the open items in 12A are fixed or accepted.

## Phase 13 - NINA-03 / NINA-06 (iNES 79, 146)

Spec: <https://www.nesdev.org/wiki/NINA-003-006> (the same page covers iNES 79, the 60-pin Sachen 3015 as 146, and the
variants 113 and 148). Code: `nina03.rs`. Status: **audit, fixes and tests done; game checks pending.**

### 13A - Spec audit

- [x] One register, decoded where the address matches `010x xxx1 xxxx xxxx` (`addr & 0xE100 == 0x4100`): `$4100-$41FF`,
      `$4300-$43FF`, `$45xx` ... `$5Dxx`, `$5Fxx`. Pinned over **every** address from `$4020` to `$FFFF`
      (`nina03_register_decodes_exactly_the_wiki_address_pattern`).
- [x] Bits `xxxx PCCC`: bit 3 = 32 KiB PRG bank, bits 2-0 = 8 KiB CHR bank, bits 7-4 not connected; the image size wraps both
      (`nina03_register_matches_the_wiki_layout_for_every_value_and_size`: all 256 values on 1-2 PRG and 1, 2, 4, 8 CHR banks,
      six addresses of the decode, both mapper numbers, wiki layout as the oracle). A 16 KiB PRG image is mirrored.
- [x] **No bus conflicts** (wiki), no IRQ, no audio (`nina03_has_no_bus_conflicts`).
- [x] **No PRG RAM** on the boards: `$6000-$7FFF` is RAM only as the header declares it (mirrored if under 8 KiB), open bus
      otherwise; iNES 1.0 images keep 8 KiB like the other discrete boards (BUG-061).
- [x] The register window is write-only: reads give open bus (`nina03_register_window_reads_open_bus`, and through the bus).
- [x] Mirroring is fixed by solder pads: the header decides and no write moves it (`nina03_mirroring_is_fixed_by_the_header`).
- [x] CHR ROM is read-only; homebrew CHR RAM is banked by the same bits and wraps by its size.
- [x] Power-up bank 0/0 (hardware: unspecified); `Nes::reset` leaves the register alone (`warm_reset_keeps_the_nina03_register`).
- [x] **Mapper 146** (Sachen 3015) is functionally identical: same board code and the same tests (BUG-062).
- [x] FCEUX's extra CNROM register at `$8000-$FFFF` for mapper 79 is a workaround for mis-tagged mapper 3 dumps; real hardware
      has nothing there, so it is deliberately not modelled (`nina03_ignores_writes_in_rom_space`).
- [ ] **Variants as separate mappers (Phase 17):** 113 (HES/AVE multicarts of NINA-06 games: 256 KiB PRG, 128 KiB CHR, run-time
      mirroring) and 148 (same bit layout, register moved to `$8000-$FFFF`, with bus conflicts).

### 13B - Bugs found and fixed

- [x] **BUG-061** the board always had 8 KiB of PRG RAM at `$6000-$7FFF`, even for a NES 2.0 header that declares none.
- [x] **BUG-062** mapper 146 was rejected as unsupported although the wiki says it is the same board.
- [x] The decode, bank bits, mirroring and power-up were already right; the new tests pin them so they stay that way.

### 13C - Tests

- [x] Cartridge level: `nina03_register_matches_the_wiki_layout_for_every_value_and_size`,
      `nina03_register_decodes_exactly_the_wiki_address_pattern`, `nina03_powers_up_on_bank_0`,
      `nina03_register_window_reads_open_bus`, `nina03_ignores_writes_in_rom_space`, `nina03_has_no_bus_conflicts`,
      `nina03_16k_prg_is_mirrored_through_the_window`, `nina03_mirroring_is_fixed_by_the_header`,
      `nina03_chr_rom_is_read_only_and_chr_ram_is_banked`, `nina03_prg_ram_follows_the_header`, `mapper_146_is_supported`,
      plus the older `nina03_registers_decode_in_the_4100_window`.
- [x] Through `Nes`/`Bus`: `nina03_program_switches_prg_and_chr_banks_through_the_bus` (a real program writes the register at
      `$4100`, `$5FFF` and `$41FF`, reads the PRG marker and CHR byte 0 through `$2007` after each, and writes `$8000` to prove
      nothing is there; run for 79 and 146), `nina03_without_prg_ram_reads_open_bus_through_the_bus`,
      `warm_reset_keeps_the_nina03_register`, and the older `nina03_register_decodes_a8_and_reaches_the_mapper_through_the_bus`.
- [x] Mappers 79 and 146 are in the hostile-input sweep (it loops over `SUPPORTED_MAPPERS`).
- [x] `cargo test`: 301 pass, `cargo fmt --check` clean.
- [ ] `cargo clippy --all-targets` and `./scripts/run_rom_tests.sh`: not run in this phase (clippy not installed, no ROM collection).
      Run both once before merging.
- [ ] No mapper 79 test ROM is in the manifest: *Holy Mapperel* has no NINA-03 board in its stock set (check `tools/make_roms.py`);
      add a spec for one (32 KiB PRG, 32 KiB CHR) if you want a ROM check.

### 13D - Game checks (files not in the repo)

- [ ] *Tiles of Fate* or *Krazy Kreatures* (AVE, NINA-06): title screen, first level, no wrong tiles after bank switches.
- [ ] *Dudes with Attitude* or *F-15 City War* (NINA-03): boot and play a stage.
- [ ] Any Sachen 3015 game tagged mapper 146, if an image is available: boot and title screen.
- [ ] A dump that only boots with FCEUX's `$8000` CNROM hack: confirm it is a mapper 3 game and retag it.
- [ ] Record each result, and any glitch as a new `BUG-0NN`, in `BUGS.md`.

### 13E - Docs

- [x] Module comment in `nina03.rs` (register decode, bits, PRG RAM and conflict policy, power-up, the FCEUX deviation); README
      line; `mapper/mod.rs` table and `SUPPORTED`; `BUGS.md` BUG-061 and BUG-062; `ROADMAP.md`.

**Done when:** 13D is ticked and the open items in 13A are fixed or accepted.

## Phase 14 - Jaleco (iNES 87, 140)

Spec: <https://www.nesdev.org/wiki/INES_Mapper_087>, <https://www.nesdev.org/wiki/INES_Mapper_140>. Code: `jaleco.rs`.

- [ ] Mapper 87: CHR bit swap; mapper 140: PRG bits 4-5 / CHR bits 0-3.
- [ ] `README.md` marks 140 "partial": find out what is missing.
- [ ] Register writes at `$6000-$7FFF` also land in PRG RAM and read back; check what the boards really do.
- [ ] Unit tests (through-the-bus tests exist), game checks.

## Phase 15 - MMC2 (iNES 9)

Spec: <https://www.nesdev.org/wiki/MMC2>. Code: `mmc2.rs`.

- [ ] CHR latches triggered by the `$0FD8/$0FE8` and `$1FD8-$1FDF/$1FE8-$1FEF` tile fetches: check the renderer
      calls the mapper at the right moment (including sprite fetches and `$2007` reads).
- [ ] PRG 8 KiB switchable plus three fixed banks; mirroring register.
- [ ] Unit and through-the-bus tests; game check: watch for flickering CHR.

## Phase 16 - MMC5 (iNES 5)

Spec: <https://www.nesdev.org/wiki/MMC5>. Code: `mmc5.rs`.

- [ ] Through-the-bus test for the `$5100-$5206` / `$5C00-$5FFF` registers (from Phase 0).
- [ ] Register-by-register audit: PRG/CHR modes, PRG RAM banking and protection, ExRAM modes, fill mode, split
      screen, multiplier, scanline IRQ and in-frame flag.
- [ ] Expansion audio (pulse x2 and PCM): its through-the-bus path is MMC5-only (BUG-030), keep that test.
- [ ] Battery RAM size (`battery_ram_size`) against the header.
- [ ] ROMs: any MMC5 test ROM in the collection, plus games that use ExRAM and split screens.

## Phase 17 - Backlog: mappers not supported yet

Each needs a spec audit, tests and ROM check before it is added to `SUPPORTED`; prioritise by requested games.

- [ ] 113 (HES / AVE NINA-06 multicarts) and 148 (NINA-06 bit layout at `$8000-$FFFF` with bus conflicts): reuse `nina03.rs`
- [ ] 232 (Camerica Quattro: mapper 71 plus an outer 64 KiB bank register at `$8000-$BFFF`)
- [ ] 10 (MMC4)
- [ ] 185 (CNROM with CHR disable copy protection, submappers 4-7)
- [ ] 144 (*Death Race*: Color Dreams board where the ROM's bit 0 always wins a bus conflict; the wiki gives Nestopia's formula
      `(written & rom) | (rom & 1)`, FCEUX ignores writes to `$8000`). Reuse `color_dreams.rs`.
- [ ] 46 (multicart based on Color Dreams, outer bank register at `$6000-$7FFF`)
- [ ] 94 (UN1ROM, *Senjou no Ookami*: UxROM with the bank bits in D4-D2)
- [ ] MMC3 relatives: 37, 47, 48, 74, 191, 192, 194, 195, 245; MC-ACC (submapper 3)
- [ ] 22 (the `m22chrbankingtest` ROM in `BUGS.md` stops with "Unsupported mapper 22")
- [ ] 21 / 23 / 25 (VRC2/VRC4)
- [ ] 24 / 26 (VRC6)
- [ ] 19, 33, 48, 65, 68, 75, 78, 152, 184, 228, 232
