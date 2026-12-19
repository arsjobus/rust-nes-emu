# Bug tracker

Open issues found by the community ROM regression suite. Re-run `./scripts/run_rom_tests.sh` from the repository root after fixes. The list below reflects the run on 2026-10-03 (updated after the ROM sweep described under BUG-020 to BUG-024, and the follow-up sweep under BUG-025 and BUG-026); ROM output is recorded so failures can be compared after changes.

## Open

`./scripts/run_rom_tests.sh` passes all 41 ROMs in `tests/rom-tests.tsv` as of 2026-10-03. The ROMs below, from the same collection, still fail. Status codes are the `$6000` result unless noted.

### OPEN-001: DMC DMA only approximates the hardware (`sprdma_and_dmc_dma`, `sprdma_and_dmc_dma_512`, `dmc_dma_during_read4`)

- **ROM output:** `sprdma_and_dmc_dma` and `_512` status `0x01` (the clock table prints 528/529 alternating; the `_512` variant 528/529 as well). `dmc_dma_during_read4`: `dma_4016_read` prints "Failed"; `dma_2007_read`, `dma_2007_write` and `double_2007_read` print the wrong values; `read_write_2007` passes.
- **Status:** each DMC fetch now stalls the CPU for 4 cycles (BUG-020), but that is the common-case average only.
- **Cause:** The halt, dummy-read and alignment cycles are not modelled individually. Real hardware (a) takes fewer extra cycles when the fetch lands inside an OAM DMA, and (b) repeats the CPU's current read during the halt cycles, which double-clocks `$2007`/`$4016` reads. An attempt to special-case "2 cycles inside an OAM DMA" changed only the `_512` numbers and was reverted because it could not be verified. Needed for exact `cpu_interrupts_v2/4-irq_and_dma` as well.

### OPEN-002: Interrupt polling is instruction-granular (`cpu_interrupts_v2` 2, 3, 4, 5)

- **ROM output:** status `0x01` for each of `2-nmi_and_brk`, `3-nmi_and_irq`, `4-irq_and_dma`, `5-branch_delays_irq`.
- **Cause:** The CPU executes whole instructions. NMI hijacking of BRK/IRQ vectors, IRQ sampling on the penultimate cycle, and the branch-delay IRQ quirk need per-cycle (or at least per-poll-point) modelling.

### OPEN-003: Open bus when executing from I/O space (`cpu_exec_space`)

- **ROM output:** `test_cpu_exec_space_apu` status `0x02`; `test_cpu_exec_space_ppuio` status `0x05`.
- **Note:** the ppuio variant moved from `0x03` to `0x05` after the open-bus changes, so it may be partly fixed or may have regressed; not investigated.
- **Cause:** Not investigated beyond the status codes. Likely related to what the CPU fetches from `$2000-$401F` as opcodes/operands (open bus, `$4015` side effects).

### OPEN-004: MMC3 revision behaviour in the ROM suite (`mmc3_test/6-MMC6`, `mmc3_irq_tests/5`)

- **Status:** the scanline timing ROMs now pass (BUG-041). `5-MMC3` and `6-MMC3_alt` are mutually exclusive revisions:
  header NES 2.0 submapper 0 gives the first, submapper 4 the second (BUG-042). The collection's ROMs have iNES 1.0
  headers, so `6-MMC3_alt`/`6-MMC6` only pass when the header is patched to submapper 4 (see `roadmap-mappers.md`,
  phase 5); they are not in the manifest. Blargg's pathological `$C001` double-write case is not modelled.
- **Not checkable here:** `mmc3_irq_tests` report on screen only; their result needs a frame dump.

### OPEN-005: Reset is not reachable from the application

- `Cpu::reset`, `Nes::reset`, `Apu::reset`, `Ppu::reset` and `Bus::reset_timing` are `#[cfg(test)]`, so the shipped binary has no warm-reset path. The ROM harness uses them; the frontend does not.

### OPEN-006: There is no second controller

- `$4017` always reads 0 in bit 0 (`src/bus.rs`), so no game can see player 2. Affects every two-player game,
  and possibly *Crazy Climber*'s controls. Found while auditing mapper 180; not a mapper fault.

### Limitations seen in the wider ROM collection (not bugs per the README's scope)

- **PAL:** `pal_apu_tests` 01-03 pass and 04-11 fail (NTSC timing only).
- **Dot-accurate PPU writes:** `scanline/scanline.nes` shows errors in every area; it needs mid-scanline `$2001/$2000/$2005/$2006` effects that a scanline renderer cannot produce.
- **Mappers:** `m22chrbankingtest` stops with "Unsupported mapper 22". `other/test28.nes` and `other/Streemerz_bundle.nes` now load (mapper 28, Action 53) but their results are not yet verified.
- **`dmc_tests`** (`status`, `status_irq`, `latency`, `buffer_retained`) report only by beeps; the harness cannot score them yet, so they end in a `JMP *` loop with a blank screen and no verdict.

### Follow-up sweep (2026-10-03, second pass)

The whole `nes-test-roms` collection (263 ROMs) and `nestest` were run after BUG-025 and BUG-026. Nothing new failed beyond the OPEN items above:

- All 41 manifest ROMs and all 50 `instr_test-v3`, `instr_test-v5`, `nes_instr_test`, `instr_misc` and `instr_timing` ROMs report status `0x00`.
- Screen-reporting ROMs read from a frame dump pass: `sprite_hit_tests` (11), `vbl_nmi_timing` (7), `branch_timing_tests` (3), `cpu_timing_test6`, `blargg_nes_cpu_test5` (`official.nes` and `cpu.nes`, which needs about 2500 frames), `cpu_dummy_reads`, the `blargg_ppu_tests` (`$01`), and `mmc3_irq_tests` 1-4 and 6.
- `nestest` matches `nestest.log` for PC, A, X, Y, P, SP and cycle count on every line (run `cargo test nestest_log -- --ignored --nocapture`).

## Fixed

### BUG-001: Dummy read behavior fails `instr_dummy_reads`

- **Fix:** Indexed reads/stores now perform the dummy read at the uncorrected address (`src/cpu/addressing.rs`, `src/cpu/mod.rs`). Plain loads do it only on a page cross; stores and read-modify-write always do.

### BUG-002: VBL set boundary differs in `ppu_vbl_set_time`

- **Fix:** A `$2002` read on the dot just before vblank now suppresses the flag for that frame (`src/ppu/mod.rs`).

### BUG-003: NMI timing is early in `ppu_nmi_timing`

- **Fix:** The CPU's NMI poll now happens before the last cycle of an instruction, so an NMI raised later waits one more instruction (`src/nes.rs`, `src/ppu/mod.rs`, `src/bus.rs`).

### BUG-004: NMI suppression window differs in `ppu_nmi_suppression`

- **Fix:** A `$2002` read on the vblank-set dot or the one after returns the flag but cancels the NMI (`src/ppu/mod.rs`).

### BUG-005: NMI enable timing fails `ppu_nmi_on_timing`

- **Fix:** PPU register writes are now applied at the cycle they happen in, not at the start of the instruction, and enabling NMI on the final vblank dot is too late to raise one.

### BUG-006: NMI disable timing fails `ppu_nmi_off_timing`

- **Fix:** Same poll/write timing change as BUG-003 and BUG-005: an NMI already seen by the poll survives the `$2000` write that disables it.

### BUG-007: Odd-frame clock skip behavior fails `ppu_even_odd_frames`

- **Fix:** Odd frames drop the last pre-render dot when background rendering is on (`src/ppu/mod.rs`).

### BUG-008: Odd-frame skip occurs too early in `ppu_even_odd_timing`

- **Fix:** The odd-frame skip decision is taken at a fixed dot of the pre-render line, so it reacts to `$2001` writes at the right moment.

### BUG-009: `$4017` write took effect immediately (`apu_test` 4-jitter, 5-len_timing, 6-irq_flag_timing)

- **ROM output (before):** 4-jitter and 5-len_timing returned `0x02`; 6-irq_flag_timing returned `0x02`. 5-len_timing: "First length of mode 0 is too soon".
- **Fix:** A `$4017` write restarts the frame sequencer 3 CPU cycles later on an even cycle, 4 on an odd one; the IRQ-inhibit bit still applies at once. In 4-step mode the frame IRQ flag is now held set on cycles 29828-29830 instead of only 29829 (`src/apu/frame_counter.rs`).

### BUG-010: APU register accesses landed at the start of the instruction

- **Found by:** same ROMs as BUG-009; cycle-exact `$4015` reads were off by up to the instruction's length.
- **Fix:** `Bus::sync_apu_to_access` runs the APU up to the access cycle before any `$4000-$4017` read/write, the same approach already used for the PPU. `Nes::step_instruction` and the harness subtract the cycles already run (`src/bus.rs`, `src/nes.rs`, `src/rom_harness.rs`).

### BUG-011: Frame sequencer power-on/reset phase (`apu_reset/4017_timing`, `4017_written`)

- **ROM output (before):** `4017_timing` `0x03` ("Frame IRQ flag should be set sooner after power/reset"); `4017_written` `0x02`.
- **Fix:** The sequencer starts 8 cycles into its count after power-on and after reset (as if `$4017` had been written just before the first instruction), and a reset replays the last `$4017` value (`src/apu/frame_counter.rs`). The head start of 8 was tuned against the ROM.

### BUG-012: Reset behaved like power-on (`cpu_reset/registers`, `apu_reset/*`)

- **Fix:** Added `Cpu::power_on` (cleared registers, SP=$FD) and made `Cpu::reset` a warm reset: registers kept, SP-=3, I set. Added `Nes::reset`, `Apu::reset` (`$4015`=0, flag cleared) and `Ppu::reset`. The ROM harness now performs the reset when a test reports status `0x81`.

### BUG-013: DMC fetched its next byte a timer period late (`apu_test/8-dmc_rates`)

- **ROM output (before):** status `0x02`, "Rate 0's period is too short".
- **Fix:** The memory reader requests a byte as soon as the sample buffer is empty (on `$4015` start and the moment the output unit takes the buffer), so the sample-end IRQ lands at the right time (`src/apu/dmc.rs`).

### BUG-014: PPU I/O bus had no open-bus behaviour (`ppu_open_bus`)

- **Fix:** Added a PPU I/O latch with per-bit decay (about 0.6 s of dots; value tuned against the ROM). Write-only registers read the latch; `$2002` bits 0-4 and palette reads of `$2007` bits 6-7 come from it; `$2004` reads of a sprite's attribute byte mask the unimplemented bits 2-4 (`src/ppu/mod.rs`).

### BUG-015: Sprite overflow flag ignored the hardware bug and its timing (`sprite_overflow_tests` 1-5)

- **ROM output (before):** `1.Basics` "FAILED: #7"; all five failed.
- **Fix:** The flag now comes from `Ppu::overflow_set_dot`, which reproduces the real evaluation, including the diagonal byte-offset bug after eight sprites, and sets the flag on the dot it would happen on during the previous scanline (`src/ppu/renderer.rs`, `src/ppu/mod.rs`). Unit test added.

### BUG-016: Read-modify-write to device registers wrote only once (`cpu_dummy_writes_oam`, `cpu_dummy_writes_ppumem`)

- **ROM output (before):** status `0x05` and `0x09`.
- **Fix:** RMW instructions to `$2000-$7FFF` now write the unmodified value back before the new one (`src/cpu/addressing.rs`); previously only cartridge space double-wrote.

### BUG-017: Unstable store opcodes paid a page-cross cycle (`instr_timing/1-instr_timing`)

- **ROM output (before):** status `0x04`.
- **Fix:** `$93`, `$9B` and `$9F` are a distinct `Unstable` op with fixed 6/5/5 cycles (`src/cpu/mod.rs`, `src/cpu/instructions.rs`).

### BUG-018: OAM DMA always took 513 cycles (`oam_stress` and others)

- **Fix:** 514 cycles when the transfer starts on an odd CPU cycle (`src/bus.rs`).

### BUG-019: CPU bus open bus not modelled

- **Fix:** Reads of `$4000-$4014`, `$4018-$401F`, `$4015` bit 5 and the upper bits of `$4016/$4017` return the last value on the data bus (`src/bus.rs`).

### BUG-020: DMC sample fetches did not stall the CPU

- **Fix:** every DMC fetch adds 4 CPU cycles to the DMA stall (`Bus::DMC_DMA_STALL`, `src/bus.rs`). This is the common-case cost; see OPEN-001 for what is still approximate. No manifest ROM changed result.

### BUG-021: Halt-flag writes took effect immediately (`blargg_apu_2005.07.30/10.len_halt_timing`)

- **ROM output (before):** screen `$03` (halting on the same cycle as a length clock must be too late).
- **Fix:** pulse, triangle and noise keep a separate `length_halt` that follows the `$4000/$4004/$4008/$400C` halt bit one clock later, after the length clock of the following cycle (`apply_halt`, called from `Apu::step_cycle`). The envelope-loop flag is unaffected.

### BUG-022: Length reload on a length-clock cycle was not special-cased (`blargg_apu_2005.07.30/11.len_reload_timing`)

- **ROM output (before):** screen `$04`.
- **Fix:** a `$4003/$4007/$400B/$400F` (and MMC5 `$5003/$5007`) write that lands on the cycle before a half-frame step is ignored if the counter was non-zero; if it was zero the reload happens but that step does not clock it (`write_timed`, `FrameCounter::half_frame_next`, `src/apu/`).

### BUG-023: Frame IRQ was taken one cycle too early (`blargg_apu_2005.07.30/08.irq_timing`)

- **ROM output (before):** screen `$02` (handler entered 29832 cycles after the `$4017` write; hardware needs at least 29833).
- **Fix:** the CPU's interrupt poll now samples the APU IRQ line before the instruction's last cycle and sees it one cycle late (`Apu::irq_line_polled`, `src/nes.rs`). Before, the line was read after the whole instruction had run.

### BUG-024: Palette RAM started zeroed (`blargg_ppu_tests_2005.09.15b/power_up_palette`)

- **ROM output (before):** screen `$02`.
- **Fix:** palette RAM starts with the commonly documented power-on table (`Ppu::POWER_UP_PALETTE`, `src/ppu/mod.rs`). Real consoles vary; the ROM's own readme says its table is probably unique to the author's unit.

### BUG-025: Green flash at start-up (regression from BUG-024)

- **Symptom:** the first frames of most games (for example `roms/pong.nes`, frames 0 and 1 were `0x083a00`) showed dark green before the game's own picture appeared.
- **Cause:** BUG-024 started palette RAM at the power-on table, whose entry 0 (`$09`) is a dark green. Games keep rendering off during boot, so the renderer drew that backdrop until the game wrote `$3F00`.
- **Fix:** `Ppu::backdrop_written` is set by the first write to `$3F00`/`$3F10`; until then the picture shows black (`$0F`). Palette RAM itself is unchanged, so `power_up_palette` still passes (`src/ppu/mod.rs`, `src/ppu/renderer.rs`). Unit test added.

### BUG-026: AHX, TAS, LAS and XAA were stubs (found by code review; formerly OPEN-005)

- **Fix:** `$93`/`$9F` (AHX) store `A & X & (H+1)`, `$9B` (TAS) sets `SP = A & X` and stores `SP & (H+1)`, `$BB` (LAS) sets `A = X = SP = mem & SP`, and `$8B` (XAA) sets `A = X & imm` (magic constant `$FF`). The stores replace the target's high byte on a page cross, like SHX/SHY. Cycle counts are unchanged (BUG-017), LAS pays the usual page-cross cycle (`src/cpu/mod.rs`, `src/cpu/instructions.rs`). Unit tests added for each. Real hardware results of XAA and the AHX/TAS masking vary between consoles, so the common-emulator behaviour is used.
- **Tooling:** added the ignored `nestest_log` test (`src/rom_harness.rs`) that compares every `nestest.log` line.

### BUG-027: Mapper 34 BNROM images with an 8 KiB CHR ROM were run as NINA-001

- **Symptom:** a mapper-34 game built as BNROM but shipped with one 8 KiB CHR ROM bank (instead of CHR RAM) loaded as NINA-001, so its writes to `$8000-$FFFF` selected nothing and the game ran on bank 0 with broken graphics and logic.
- **Cause:** without a NES 2.0 submapper the board was chosen from "CHR RAM or not". NINA-001 is the only mapper-34 board with banked CHR ROM, so only CHR ROM larger than 8 KiB identifies it.
- **Fix:** `src/cartridge/mapper/bnrom_nina001.rs` picks NINA-001 for submapper 1 or CHR ROM over 8 KiB, BNROM for submapper 2, CHR RAM or an 8 KiB CHR ROM. Unit tests cover both. Not verified against `mosh_lift.nes` itself (no copy in the repository).

### BUG-028: Mirroring was re-read only after writes to `$8000-$FFFF`

- **Fix:** `Cartridge::cpu_write` re-reads the mapper's mirroring after any write that reaches a mapper (`$4100-$FFFF`), so boards that decode registers at `$4100-$7FFF` cannot leave a stale mirroring mode.

### BUG-029: Out-of-range pattern-table addresses could index past CHR

- **Fix:** `Cartridge` masks every CHR address to 13 bits before it reaches a mapper, so no mapper can be indexed past its CHR data by a stray address. A sweep test now runs every supported mapper with 1-16 PRG units, no/odd CHR sizes and random register writes.

### BUG-030: Action 53 register select never reached the mapper (`action_53_volume_1.nes` stops after Start)

- **Symptom:** the Action 53 menu runs, but pressing Start to launch a game crashed or ran garbage.
- **Cause:** `Bus` sent every read and write of `$5000-$5015` to the MMC5 audio registers, whatever the cartridge
  was. Action 53 selects its registers by writing the register number to `$5000-$5FFF`, so the select never
  changed (it stayed on register `$00`, CHR) and the `$80` mode, `$81` outer bank and `$01` inner bank writes a
  game launch needs were applied to the CHR register instead. The menu itself needs none of them, which is why it
  appeared to work. The existing mapper tests wrote to `Cartridge` directly and so never crossed the bus.
- **Fix:** the `$5000-$5015` arms in `src/bus.rs` apply only when `Cartridge::has_mmc5_audio()` is true (MMC5);
  other boards see those accesses. Reads there on other boards now come from the cartridge (`0`) instead of the
  MMC5 APU. Tests: `action53_register_select_reaches_the_mapper_through_the_bus`,
  `action53_launcher_hands_over_to_the_game_through_the_reset_vector`,
  `mmc5_audio_registers_are_only_visible_on_an_mmc5_board`.
- **Not verified against `action_53_volume_1.nes` itself** (no copy in the repository); see
  `roadmap-mappers.md`, phase 1D.

### BUG-031: Action 53 fixed PRG bank ignored the low bits of the outer bank register

- **Cause:** in PRG modes 2 and 3 the fixed half was computed from the outer bank *masked to the game size*. The
  NESdev reference formula passes every bit of `$81` through for the fixed half, which is how a build tool points
  it at an arbitrary 16 KiB bank (for example 1, 3 or 5 in `$C000` mode with 128 KiB games).
- **Fix:** `Action53Mapper::prg_bank` now follows the reference formula exactly. Tests:
  `action53_prg_banking_matches_the_reference_formula_in_every_mode` (all 64 modes) and
  `action53_fixed_bank_takes_every_outer_bank_bit`.

### BUG-032: NES 2.0 CHR RAM size below 32 KiB aliased the Action 53 CHR banks

- **Cause:** a header stating 8 KiB of CHR RAM was taken at face value, but the board always has four 8 KiB banks.
- **Fix:** `Cartridge::from_bytes` uses at least the board's default CHR RAM size (`default_chr_ram_size`). Test:
  `action53_has_four_distinct_chr_ram_banks_even_if_the_header_says_8k`.

### BUG-033: iNES 1.0 mapper-34 images with banked CHR ROM ignored the BNROM register

- **Cause:** an image without a NES 2.0 submapper and with more than 8 KiB of CHR ROM was run as strict NINA-001,
  so a homebrew game that banks PRG through `$8000-$FFFF` (BNROM style) never switched banks. The NESdev
  mapper 34 page notes that many emulators decode both register sets and that this is safe for the two commercial games.
- **Fix:** `Nina001Mapper` takes a `hybrid_bnrom` flag, set for submapper 0 only; submapper 1 stays strict.
  Tests: `nina_001_without_a_submapper_also_honours_the_bnrom_register`, `nina_001_submapper_1_ignores_writes_to_8000`,
  plus register read-back, power-up banks, fixed mirroring and through-the-bus tests.
- **Status:** not verified against `mosh_lift.nes` (not in the repository). Run it with `RUNES_MAPPER_TRACE=1` and
  attach the output if it is still wrong.

### BUG-034: reads nothing drives returned `0` instead of the open-bus value

- **Cause:** `Cartridge::cpu_read` answered `0` for unmapped `$4020-$5FFF` and for PRG RAM that a mapper register had
  disabled or deselected (FME-7 command 8). Hardware leaves the data bus floating, so the CPU reads the last value on
  it; code that probes those addresses (or reads a disabled RAM) saw a constant instead.
- **Fix:** `Cartridge::cpu_read_driven` returns `None` when no chip drives the bus, and `Bus` substitutes its open-bus
  latch. `Cartridge::cpu_read` keeps returning `0` for peeks and unit tests.
  Tests: `unmapped_cartridge_space_reads_the_last_bus_value`, `fme7_disabled_ram_window_reads_open_bus_through_the_bus`,
  `cartridge_reports_which_reads_nothing_drives`.

### BUG-035: FME-7 counter writes were charged the cycles of the whole instruction

- **Cause:** the cartridge was clocked only after an instruction (or at an APU access), so `STA $A000` that enabled the
  IRQ counter counted all four of its cycles after the write although three of them came before it.
- **Fix:** a mapper whose counter is visible through its registers returns `true` from `Mapper::needs_cycle_sync`; the
  bus then runs the counter up to the cycle of the write first (the same mechanism the APU registers use). Only the
  FME-7 asks for it.
  Tests: `fme7_counter_enable_lands_on_the_cycle_of_the_write`, `fme7_irq_interrupts_the_cpu_once_through_the_bus`,
  `fme7_counter_is_independent_of_how_cycles_are_chunked`, `fme7_irq_enable_and_counter_enable_are_separate_bits`.
- **Limit:** the IRQ line is still sampled after the whole instruction rather than one cycle before its end, so an IRQ
  raised on an instruction's final cycle is taken one instruction early. Tepples's FME-7 timer test would show it.

### BUG-036: Action 53 images that are not a power of two booted from a wrong bank

- **Cause:** bank numbers wrapped by modulo of the image's bank count, so for a 192 KiB image the power-up outer bank
  `$FF` did not select the last bank where the reset vector lives.
- **Fix:** until a game writes `$80` or `$81` the `$C000` half is the image's real last bank; afterwards bank numbers
  wrap on the next power of two (address lines) and a bank past the end of the image reads `$FF` (blank flash).
  Test: `action53_odd_sized_image_boots_from_its_real_last_bank`.

### BUG-037: MMC1 dropped the bit 7 reset on the second cycle of a read-modify-write

- **Cause:** `Cartridge::cpu_write_consecutive` discarded the whole second write of a read-modify-write instruction for
  any board that asked for it. The MMC1 only ignores the *data bit* of a consecutive-cycle write; the reset (bit 7) is
  never ignored. *Shinsenden* resets the port with `RRA abs,X`, whose second write has bit 7 set, and the wiki records
  that it crashes after the "look" option when that reset is lost.
- **Fix:** the hook is now `Mapper::ignores_consecutive_write(value)`; the MMC1 returns `value & 0x80 == 0`. The write
  still goes through the normal register path, so the reset behaves exactly like a reset on any other cycle.
  Tests: `mmc1_reset_write_on_a_consecutive_cycle_is_not_ignored`, `mmc1_rmw_second_write_keeps_its_reset_through_the_bus`,
  and the existing `mmc1_ignores_the_second_write_of_a_read_modify_write` plus
  `mmc1_rmw_second_write_data_bit_is_dropped_through_the_bus` guard the part that must stay ignored.

### BUG-038: MMC1 had no PRG RAM banking (SOROM, SXROM, SZROM)

- **Cause:** `$6000-$7FFF` always mapped the first 8 KiB of PRG RAM. Boards with 16 or 32 KiB select the 8 KiB bank with
  CHR register bits that the mapper never looked at, so every bank aliased bank 0.
- **Fix:** `Mmc1Mapper::cpu_ram_index` selects the bank from CHR bank 0: SXROM (32 KiB) bits 3-2, SOROM (16 KiB, 8 KiB
  CHR) bit 3, SZROM (16 KiB, more CHR) bit 4. Whether a board banks is decided by the PRG RAM size in the header
  (`RomHeader::prg_ram_size`: NES 2.0 volatile plus battery, iNES 1.0 byte 8), so an 8 KiB image never moves its RAM when
  a game scribbles in the unused CHR bits. The flat layout (bank n at `n * 8 KiB`) is the `.sav` layout.
  Tests: `mmc1_sxrom_banks_32k_of_prg_ram_with_chr_bits_2_and_3`, `mmc1_sorom_banks_16k_of_prg_ram_with_chr_bit_3`,
  `mmc1_szrom_banks_16k_of_prg_ram_with_chr_bit_4_and_keeps_64k_of_chr`, `mmc1_with_8k_prg_ram_ignores_chr_bits_2_and_3_for_ram`,
  `mmc1_ram_size_comes_from_the_header_for_ines_and_nes2`.
- **Limit:** an iNES 1.0 image of a banked-RAM board whose header says 8 KiB cannot be told from SNROM and keeps one bank.

### BUG-039: MMC1 banked the PRG ROM of 32 KiB boards (SEROM, SHROM, SH1ROM)

- **Cause:** these boards wire PRG A14 to the CPU, so `$E000` and the PRG mode have no effect and the 32 KiB are unbanked.
  The mapper applied the registers anyway: on a 32 KiB image, writing PRG bank 1 (or any odd number) mapped the second
  16 KiB at `$8000`, and PRG mode 2 or the 32 KiB modes moved halves around, so code and vectors seen by the game changed.
- **Fix:** a PRG image of 32 KiB or less is read directly. Test: `mmc1_32k_boards_are_unbanked`.

### BUG-040: MMC1A, SNROM RAM disable and KS-7058 mirroring were not modelled

- **Cause:** only the MMC1B behaviour existed, and the SNROM `E` bit (CHR bank 0 bit 4 also disables PRG RAM) and
  NES 2.0 submapper 7 (hard-wired nametable arrangement) were missing.
- **Fix:** mapper 155 is the MMC1A: PRG RAM is always enabled and, with `$E000` bit 4 set, the fixed bank forces only
  A16-A14 so bit 3 drives A17. SNROM (PRG at most 256 KiB, CHR at most 8 KiB, PRG RAM at most 8 KiB) hides PRG RAM while
  CHR bank 0 bit 4 is set; SKROM and SUROM are not affected because bit 4 means something else there. Submapper 7 keeps
  the header mirroring.
  Tests: `mmc1b_disables_prg_ram_with_bit_4_and_mmc1a_does_not`, `mmc1a_fixed_bank_leaves_a17_to_the_register_when_bit_4_is_set`,
  `mmc1_snrom_chr_bit_4_write_protects_and_hides_prg_ram`, `mmc1_submapper_7_keeps_the_header_mirroring`.
- **Limit:** mapper 1 stays an MMC1B. The wiki names two games that need MMC1A behaviour (they write `$10-$1F` to the PRG
  register and expect `$6000` writes to succeed); until they are identified, such images need mapper 155 in the header.

### BUG-041: the MMC3 IRQ was polled after the whole instruction (`mmc3_test/4-scanline_timing`, `mmc3_test_2/4-scanline_timing`)

- **ROM output (before):** status `0x02`, "Failed #2": the IRQ arrived a CPU cycle early or late for every `$2000` mode.
- **Cause:** the CPU sampled the cartridge line after the instruction's last cycle, while the APU and NMI paths poll
  one cycle earlier. An edge raised in the last cycle was taken one instruction too early.
- **Fix:** `Ppu::mapper_irq_raised_at` records the dot of the A12 clock that raised the line, and
  `Nes::run_frame` takes the IRQ only if that edge is at least one dot (`MAPPER_IRQ_POLL_LEAD`) before the poll dot.
  Offsets 0 and 2 both fail the ROM, 1 passes all twelve sub-tests. Boards that raise IRQs another way (FME-7, MMC5)
  keep the old sampling (timestamp 0). Both ROMs are in `tests/rom-tests.tsv`.

### BUG-042: no alternate (MMC3A / NEC) IRQ behaviour

- **Cause:** only the "new" behaviour existed: a latch of 0 interrupted on every clock, which breaks games and ROMs
  written for the old chip (`6-MMC3_alt`: "IRQ shouldn't be set when reloading to 0 due to counter naturally reaching 0").
- **Fix:** NES 2.0 mapper 4 submapper 4 (and 1, the MMC6) use the alternate rule: an IRQ only when the counter changes
  to zero, or when a `$C001` reload brings it to zero. Tests: `mmc3_normal_irq_fires_on_every_clock_when_the_latch_is_zero`,
  `mmc3_alternate_irq_fires_once_when_the_latch_is_zero`,
  `mmc3_alternate_irq_fires_when_a_c001_reload_brings_the_counter_to_zero`,
  `mmc3_alternate_irq_still_counts_down_and_honours_enable`. ROM: `6-MMC3_alt` and `6-MMC6` pass with the header
  patched to submapper 4.

### BUG-043: MMC3 write protect broke MMC6 games; no MMC6; PRG RAM presence ignored

- **Cause:** `$A001` bit 6 was honoured as the MMC3 write protect. *StarTropics* (iNES 1.0 mapper 4) writes the MMC6
  value to it, so its save RAM was write-protected. There was no MMC6 at all and a NES 2.0 header that says "no PRG RAM"
  (*Low G Man*, which relies on open bus there) still got RAM.
- **Fix:** bit 6 is ignored on the plain MMC3 (the wiki's recommendation; bit 7 still disables and floats the bus).
  Submapper 1 is a real MMC6: 1 KiB at `$7000-$7FFF` mirrored, `$8000` bit 5 enable, per-half read/write bits in
  `$A001`, an unreadable half reads 0 while the other is readable, neither readable floats the bus, `$6000-$6FFF` floats.
  Mapper 4/118/119/206 with a NES 2.0 PRG RAM size of 0 leave `$6000-$7FFF` floating. Tests:
  `mmc3_prg_ram_is_usable_at_power_on`, `mmc6_prg_ram_is_one_kib_gated_by_8000_bit_5_and_a001`,
  `mmc3_without_a_declared_prg_ram_leaves_the_window_floating`.
- **Limit:** not run against *StarTropics* (no ROM here).

### BUG-044: 8x16 sprites were treated as "sprite table always high" for the MMC3 clock; mapper 119 missing

- **Cause:** with 8x16 sprites each sprite picks its table from tile bit 0 and unused slots fetch tile `$FF`, so A12
  can rise up to four times a line or not at all. The PPU modelled one rise at dot 261, and none at all with the
  background at `$1000` (the IRQ would never fire in that configuration).
- **Fix:** `Ppu::a12_events_8x16` replays the eight sprite-slot fetches (`sprite_slot_a12_8x16`); the existing
  three-dot filter decides which rises clock. 8x8 sprites keep the three-event model. Tests in `tests/ppu/mod.rs`
  (`mmc3_counts_8x16_lines_...`, `mmc3_can_count_four_times_...`, `mmc3_8x16_with_the_background_at_1000_...`).
- **Also:** mapper 119 (TQROM, *High Speed*, *Pin-Bot*): CHR bank bit 6 selects the board's 8 KiB CHR RAM
  (`tqrom_chr_bank_bit_6_selects_the_board_chr_ram`).
- **Not modelled on purpose:** the *Wario's Woods* flicker (an extra clock on the pre-render line on every other frame,
  caused by the M2 filter phase) and the MC-ACC chip (falling-edge clock with a /8 prescaler).


### BUG-045: NROM-368 images read the wrong bytes

- **Cause:** a 48 KiB mapper-0 image was read from its start at `$8000`, so the vectors came from the middle of the file
  and nothing answered at `$4800-$7FFF`.
- **Fix:** the image is mapped from `$4800` (its first 2 KiB are padding), through the new `Mapper::cpu_read_low_rom`
  hook below `$6000`. Tests: `nrom_368_maps_47k_from_4800`, `nrom_368_runs_code_below_8000`.

### BUG-046: NROM ignored the PRG RAM size in a NES 2.0 header

- **Cause:** every mapper-0 cartridge had a flat 8 KiB at `$6000-$7FFF`, so 2/4 KiB Family BASIC RAM was not mirrored and
  boards without RAM did not float the bus.
- **Fix:** the declared size is used and mirrored. iNES 1.0, battery and trainer images still get RAM. Tests:
  `nrom_family_basic_ram_is_mirrored_through_the_window`, `nrom_without_declared_prg_ram_leaves_the_window_floating`,
  `nrom_absent_prg_ram_reads_open_bus_through_the_bus`.

### BUG-047: NES 2.0 exponent-notation ROM sizes were rejected

- **Cause:** the loader did not implement the form, which is how the 8 KiB *Galaxian* PRG is described.
- **Fix:** `header.rs` decodes `2^E * (M * 2 + 1)`. Sizes must be whole banks (PRG 16 KiB, CHR 8 KiB), except an 8 KiB
  PRG on mapper 0; anything else is an error. Tests: `nrom_accepts_the_8k_galaxian_prg_in_nes2_exponent_form`,
  `unusable_exponent_rom_sizes_are_rejected_without_panicking`.

### BUG-048: UxROM submapper 2 had no bus conflicts

- **Cause:** mappers 2 and 180 ignored the NES 2.0 submapper, so a submapper 2 image, which declares AND-type bus
  conflicts, got the written value unchanged.
- **Fix:** `uxrom.rs` ANDs the value with the ROM byte at the written address for submapper 2. Submappers 0 and 1
  are unchanged. Tests: `uxrom_submapper_2_ands_the_value_with_the_rom_byte`,
  `uxrom_program_switches_banks_through_the_bus`.

### BUG-049: UxROM always had 8 KiB of PRG RAM

- **Cause:** the board used the default `$6000-$7FFF` RAM even when a NES 2.0 header declared none, where the
  stock boards leave the bus floating (*Holy Mapperel* reported 8K PRG RAM).
- **Fix:** RAM is present only as declared, and mirrored if under 8 KiB. iNES 1.0 images keep 8 KiB. Tests:
  `uxrom_prg_ram_follows_the_header`, `uxrom_without_prg_ram_reads_open_bus_through_the_bus`.

### BUG-050: CNROM had no bus conflicts

- **Cause:** mapper 3 stored the written value unchanged. The board ANDs it with the ROM byte at that address, and
  *Cybernoid* depends on this (it loads the wrong CHR bank without it).
- **Fix:** `cnrom.rs` applies the AND unless the NES 2.0 submapper is 1. iNES 1.0 images get conflicts; a mapper
  hack that needs them off must be tagged NES 2.0 submapper 1. Tests:
  `cnrom_bus_conflicts_and_the_value_with_the_rom_byte`, `cnrom_ines_1_images_have_bus_conflicts_like_the_real_board`,
  `cnrom_program_switches_chr_banks_through_the_bus`.

### BUG-051: CNROM always had 8 KiB of PRG RAM

- **Cause:** the board used the default `$6000-$7FFF` RAM even when a NES 2.0 header declared none or 2 KiB.
- **Fix:** RAM is present only as declared, and mirrored if under 8 KiB. iNES 1.0 images keep 8 KiB. Tests:
  `cnrom_prg_ram_follows_the_header`, `cnrom_without_prg_ram_reads_open_bus_through_the_bus`.

### BUG-052: AxROM submapper 2 had no bus conflicts

- **Cause:** mapper 7 ignored the NES 2.0 submapper.
- **Fix:** `axrom.rs` ANDs the value with the ROM byte at the written address for submapper 2 only. Test:
  `axrom_submapper_2_ands_the_value_with_the_rom_byte`.

### BUG-053: AxROM kept only three PRG bank bits

- **Cause:** the bank was `register & 0x07`, so banks 8-15 of a 512 KiB hack or homebrew were unreachable.
- **Fix:** four bits; the ROM size wraps smaller images as before. Test:
  `axrom_register_picks_the_bank_and_the_nametable_page`.

### BUG-054: AxROM always had 8 KiB of PRG RAM

- **Cause:** the board used the default `$6000-$7FFF` RAM even when a NES 2.0 header declared none (*Holy Mapperel*
  reported 8K PRG RAM).
- **Fix:** RAM is present only as declared, and mirrored if under 8 KiB. iNES 1.0 images keep 8 KiB. Tests:
  `axrom_prg_ram_follows_the_header`, `axrom_without_prg_ram_reads_open_bus_through_the_bus`.

### BUG-055: GxROM always had 8 KiB of PRG RAM

- **Cause:** the board used the default `$6000-$7FFF` RAM even when a NES 2.0 header declared none. The stock GNROM and MHROM
  boards have none (*Holy Mapperel* `M66_P64K_C16K_V` reported "G*ROM, 8K PRG RAM OK" instead of "MHROM, PRG RAM missing").
- **Fix:** RAM is present only as declared, and mirrored if under 8 KiB. iNES 1.0 images keep 8 KiB. Tests:
  `gxrom_prg_ram_follows_the_header`, `gxrom_without_prg_ram_reads_open_bus_through_the_bus`.

### BUG-056: GxROM submapper 2 had no bus conflicts

- **Cause:** mapper 66 stored the written value unchanged and ignored the NES 2.0 submapper. The boards AND the value with the
  ROM byte at that address.
- **Fix:** `gxrom.rs` applies the AND for submapper 2 only (NES 2.0 defines no submapper for mapper 66; this follows UxROM, AxROM
  and BNROM). Submappers 0 and 1 and iNES 1.0 images stay conflict-free so homebrew written for emulators keeps working. Tests:
  `gxrom_submapper_2_ands_the_value_with_the_rom_byte`, `gxrom_submappers_0_and_1_and_ines_1_have_no_bus_conflicts`,
  `gxrom_program_switches_prg_and_chr_banks_through_the_bus`.

### BUG-057: Color Dreams always had 8 KiB of PRG RAM

- **Cause:** the board used the default `$6000-$7FFF` RAM even when a NES 2.0 header declared none. The Color Dreams board has no
  PRG RAM (*Holy Mapperel* `M11_P64K_C64K_V` reported "8K PRG RAM OK" instead of "PRG RAM missing").
- **Fix:** RAM is present only as declared, and mirrored if under 8 KiB. iNES 1.0 images keep 8 KiB. Tests:
  `color_dreams_prg_ram_follows_the_header`, `color_dreams_without_prg_ram_reads_open_bus_through_the_bus`.

### BUG-058: Color Dreams submapper 2 had no bus conflicts

- **Cause:** mapper 11 stored the written value unchanged and ignored the NES 2.0 submapper. The board ANDs the value with the ROM
  byte at that address.
- **Fix:** `color_dreams.rs` applies the AND for submapper 2 only (the wiki lists no submapper for mapper 11; this follows UxROM,
  AxROM, BNROM and GxROM). Submappers 0 and 1 and iNES 1.0 images stay conflict-free, because the wiki says *Free Fall* breaks if
  conflicts are emulated and iNES 1.0 cannot tell the boards apart. Tests:
  `color_dreams_submapper_2_ands_the_value_with_the_rom_byte`,
  `color_dreams_submappers_0_and_1_and_ines_1_have_no_bus_conflicts`,
  `color_dreams_submapper_2_bus_conflict_is_seen_through_the_bus`.
- **Not modelled:** *Death Race* (iNES mapper 144) is a Color Dreams board with a resistor on D0, so the ROM's bit 0 always wins a
  conflict. It is a separate mapper number (`roadmap-mappers.md`, phase 17).

### BUG-059: Camerica always had 8 KiB of PRG RAM

- **Cause:** the board used the default `$6000-$7FFF` RAM even when a NES 2.0 header declared none. The Camerica boards have no PRG
  RAM (wiki: "PRG RAM: None").
- **Fix:** RAM is present only as declared, and mirrored if under 8 KiB. iNES 1.0 images keep 8 KiB. Tests:
  `camerica_prg_ram_follows_the_header`, `camerica_without_prg_ram_reads_open_bus_through_the_bus`.

### BUG-060: Camerica ignored the BF9097 (Fire Hawk) differences

- **Cause:** every image was a BF9093: four bank bits, and a mirroring register only at `$9000-$9FFF`. The wiki says the BF9097 keeps
  three bank bits and decodes the mirroring register over all of `$8000-$9FFF`, and that NES 2.0 submapper 1 marks it.
- **Fix:** submapper 1 uses a 3-bit bank register and decodes `$8000-$9FFF` from power-up. Submapper 0 and iNES 1.0 keep FCEUX's rule
  (header mirroring until `$9000-$9FFF` is first written, `$8000-$8FFF` ignored because *Micro Machines* and *Ultimate Stuntman* write
  `$00` there). Tests: `camerica_bank_register_matches_the_wiki_for_every_value_and_size`,
  `camerica_submapper_0_keeps_header_mirroring_until_9000_is_written`,
  `camerica_submapper_1_mirroring_register_decodes_8000_to_9fff`, `camerica_program_switches_banks_and_mirroring_through_the_bus`.
- **Checked, no change:** no bus conflicts (`camerica_has_no_bus_conflicts`), bank register at `$C000-$FFFF` only, fixed last bank,
  unbanked 8 KiB CHR RAM, warm reset keeps the registers.

### BUG-061: NINA-03 / NINA-06 always had 8 KiB of PRG RAM

- **Cause:** the board used the default `$6000-$7FFF` RAM even when a NES 2.0 header declared none. The wiki says the boards have no
  PRG RAM ("PRG RAM capacity: None"), so a test ROM or game that probes the window saw RAM where hardware floats.
- **Fix:** RAM is present only as declared, and mirrored if under 8 KiB. iNES 1.0 images keep 8 KiB, like the other discrete boards.
  Tests: `nina03_prg_ram_follows_the_header`, `nina03_without_prg_ram_reads_open_bus_through_the_bus`.
- **Checked, no change:** the register decode (`addr & 0xE100 == 0x4100`, now pinned over every address from `$4020` to `$FFFF` by
  `nina03_register_decodes_exactly_the_wiki_address_pattern`), PRG bit 3, CHR bits 2-0, bits 7-4 unconnected, no bus conflicts,
  header-fixed mirroring, fixed power-up bank 0, warm reset keeps the register, write-only register window reads open bus.

### BUG-062: Sachen 3015 (iNES 146) was rejected as unsupported

- **Cause:** the wiki lists mapper 146 as functionally identical to the NINA-03/06 (60-pin board), but only 79 was registered.
- **Fix:** 146 uses the same board (`MapperKind::Nina03`) and is in `SUPPORTED`; every mapper 79 test that is about the board also runs
  for 146. Test: `mapper_146_is_supported` plus the `[79, 146]` loops of the other `nina03_*` tests.
- **Not modelled on purpose:** FCEUX's extra CNROM register at `$8000-$FFFF` for mapper 79, which exists only to run mapper 3 games that
  GoodNES 3.23b mis-tagged as 79. Real hardware ignores those writes (`nina03_ignores_writes_in_rom_space`); retag such dumps as mapper 3.
