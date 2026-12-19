use super::*;
use crate::cartridge::test_support::{load_image, make_cart, make_nrom_program, raw_ines};

/// Hand-assembled program, loaded at $8000:
///
///   8000: LDA #$5A       ; PRG RAM round trip through the CPU
///   8002: STA $6000
///   8005: LDA $6000
///   8008: STA $00
///   800A: LDA #$80       ; enable NMI
///   800C: STA $2000
///   800F: JMP $800F      ; spin
///
///   8020: INC $01        ; NMI handler counts frames
///   8022: RTI
fn program() -> Vec<u8> {
    let mut code = vec![
        0xa9, 0x5a, 0x8d, 0x00, 0x60, 0xad, 0x00, 0x60, 0x85, 0x00, 0xa9, 0x80, 0x8d, 0x00, 0x20,
        0x4c, 0x0f, 0x80,
    ];
    code.resize(0x20, 0xea);
    code.extend_from_slice(&[0xe6, 0x01, 0x40]);
    code
}

#[test]
fn runs_program_with_prg_ram_and_one_nmi_per_frame() {
    let cart = make_nrom_program(&program(), 0x8020, 0x8000, 0x8000);
    let mut nes = Nes::new(cart);

    // The first call only runs to the end of the power-on
    // pre-render line; after that each call is a full frame.
    for _ in 0..31 {
        nes.run_frame();
    }

    // Fix 1, through real CPU instructions: PRG RAM works and
    // nothing panicked reading/writing $6000.
    assert_eq!(nes.bus.ram[0], 0x5a);

    // Fix 2, end to end: exactly one NMI per vblank is
    // delivered now that `nmi_fired` is gone (30 full frames).
    let nmis = nes.bus.ram[1];
    assert!(
        (29..=30).contains(&nmis),
        "expected ~30 NMIs over 30 frames, got {nmis}"
    );
}

/// Regression: a main loop that polls $2002 for vblank while the NMI
/// handler also reads $2002 (clearing the flag) must still make
/// progress. On hardware the flag is set part-way through an
/// instruction, so a poll can see it just before the NMI is taken, and
/// RTI restores the N flag from that poll.
///
/// Because the CPU only notices an NMI raised before the last cycle of
/// an instruction, a poll that straddles the vblank edge loses that
/// frame to the handler. The loop therefore settles into a steady
/// pattern (about two frames in nine), which is why the run below is
/// long enough to show repeated progress rather than a stall.
///
///   8000: LDA #$80 ; STA $2000       ; enable NMI
///   8005: LDA $2002 ; BPL $8005      ; wait for vblank
///   800A: INC $01                    ; one step per vblank seen
///   800C: JMP $8005
///
///   8020: LDA $2002 ; RTI            ; NMI handler clears the flag
#[test]
fn vblank_poll_loop_progresses_when_nmi_handler_reads_ppustatus() {
    let mut code = vec![
        0xa9, 0x80, 0x8d, 0x00, 0x20, 0xad, 0x02, 0x20, 0x10, 0xfb, 0xe6, 0x01, 0x4c, 0x05, 0x80,
    ];
    code.resize(0x20, 0xea);
    code.extend_from_slice(&[0xad, 0x02, 0x20, 0x40]);

    let cart = make_nrom_program(&code, 0x8020, 0x8000, 0x8000);
    let mut nes = Nes::new(cart);

    for _ in 0..90 {
        nes.run_frame();
    }

    assert!(
        nes.bus.ram[1] >= 10,
        "main loop stalled: saw vblank only {} times in 90 frames",
        nes.bus.ram[1]
    );
}

/// Regression for the Action 53 "crash after Start": the register
/// select of mapper 28 is `$5000`, which the bus used to claim for the
/// MMC5 audio registers on every board, so the select never reached
/// the mapper and the game launch wrote its bank registers blind.
#[test]
fn action53_register_select_reaches_the_mapper_through_the_bus() {
    let mut nes = Nes::new(make_cart(28, 16, 0, false));
    nes.bus.write(0x5000, 0x01);
    nes.bus.write(0x8000, 0x03);
    assert_eq!(nes.bus.read(0x8000), 3);
    nes.bus.write(0x5010, 0x01); // inside the old MMC5 audio window
    nes.bus.write(0x8000, 0x05);
    assert_eq!(nes.bus.read(0x8000), 5);
}

#[test]
fn mmc5_audio_registers_are_only_visible_on_an_mmc5_board() {
    // $5010 reads back with bit 0 set on the MMC5 PCM register...
    let mut mmc5 = Nes::new(make_cart(5, 8, 8, false));
    assert_eq!(mmc5.bus.read(0x5010) & 1, 1);

    // ...but other boards must not answer from the MMC5 APU: nothing
    // drives the bus there, so the last value on it floats through.
    for mapper in [0u8, 28, 34] {
        let mut nes = Nes::new(make_cart(mapper, 4, 0, false));
        nes.bus.write(0x0200, 0x5a);
        assert_eq!(nes.bus.read(0x5010), 0x5a, "mapper {mapper}");
        assert_eq!(nes.bus.read(0x5015), 0x5a, "mapper {mapper}");
    }
}

/// A 512 KiB mapper 28 image that behaves like the Action 53 menu
/// handing over to a game: the launcher in the last bank (fixed at
/// `$C000` at power-on) copies a stub to RAM, the stub selects
/// registers `$81` and `$80` through `$5000` and jumps through the
/// reset vector of the freshly mapped 32 KiB game bank.
fn action53_launch_image() -> Vec<u8> {
    let mut data = crate::cartridge::test_support::raw_ines(32, 0, 0xc0, 0x10);
    let bank = |n: usize| 16 + n * 0x4000;

    // Launcher at $C000 in bank 31: copy 32 bytes from $C020 to $0200.
    let launcher = [
        0xa2, 0x00, // LDX #$00
        0xbd, 0x20, 0xc0, // loop: LDA $C020,X
        0x9d, 0x00, 0x02, // STA $0200,X
        0xe8, // INX
        0xe0, 0x20, // CPX #$20
        0xd0, 0xf5, // BNE loop
        0x4c, 0x00, 0x02, // JMP $0200
    ];
    data[bank(31)..bank(31) + launcher.len()].copy_from_slice(&launcher);

    // Stub that runs from RAM: outer bank 2 (banks 4/5), 32 KiB mode.
    let stub = [
        0xa9, 0x81, 0x8d, 0x00, 0x50, // LDA #$81 : STA $5000
        0xa9, 0x02, 0x8d, 0x00, 0x80, // LDA #$02 : STA $8000
        0xa9, 0x80, 0x8d, 0x00, 0x50, // LDA #$80 : STA $5000
        0xa9, 0x02, 0x8d, 0x00, 0x80, // LDA #$02 : STA $8000 (vertical, 32 KiB)
        0x6c, 0xfc, 0xff, // JMP ($FFFC)
    ];
    data[bank(31) + 0x20..bank(31) + 0x20 + stub.len()].copy_from_slice(&stub);
    for (vector, target) in [(0x3ffau16, 0xc000u16), (0x3ffc, 0xc000), (0x3ffe, 0xc000)] {
        let at = bank(31) + vector as usize;
        data[at..at + 2].copy_from_slice(&target.to_le_bytes());
    }

    // The "game": bank 4 at $8000, vectors at the end of bank 5.
    let game = [0xa9, 0x42, 0x85, 0x00, 0x4c, 0x04, 0x80]; // LDA #$42 : STA $00 : JMP *
    data[bank(4)..bank(4) + game.len()].copy_from_slice(&game);
    for (vector, target) in [(0x3ffau16, 0x8004u16), (0x3ffc, 0x8000), (0x3ffe, 0x8004)] {
        let at = bank(5) + vector as usize;
        data[at..at + 2].copy_from_slice(&target.to_le_bytes());
    }
    data
}

#[test]
fn action53_launcher_hands_over_to_the_game_through_the_reset_vector() {
    let cart = crate::cartridge::test_support::load_image(&action53_launch_image()).unwrap();
    let mut nes = Nes::new(cart);
    for _ in 0..3 {
        nes.run_frame();
    }
    assert_eq!(nes.bus.ram[0], 0x42, "the game never started");
    assert_eq!(
        nes.cpu.pc, 0x8004,
        "the game should be spinning in its loop"
    );
}

/// Mapper 34 registers must be reachable through the real bus: NINA-001
/// at `$7FFD-$7FFF` (inside the PRG RAM window), BNROM at `$8000+`.
#[test]
fn mapper_34_registers_reach_the_mapper_through_the_bus() {
    // CHR ROM of four 8 KiB units: NINA-001.
    let mut nes = Nes::new(make_cart(34, 8, 4, false));
    assert_eq!(nes.bus.read(0x8000), 0);
    nes.bus.write(0x7ffd, 2); // 32 KiB bank 2 = 16 KiB units 4 and 5
    assert_eq!(nes.bus.read(0x8000), 4);
    assert_eq!(nes.bus.read(0xc000), 5);
    assert_eq!(nes.bus.read(0x7ffd), 2, "register reads back as PRG RAM");

    // CHR RAM: BNROM.
    let mut nes = Nes::new(make_cart(34, 8, 0, false));
    nes.bus.write(0x8000, 1);
    assert_eq!(nes.bus.read(0x8000), 2);
    assert_eq!(nes.bus.read(0xc000), 3);
    nes.bus.write(0x7ffd, 3);
    assert_eq!(nes.bus.read(0x8000), 2, "BNROM has no register at $7FFD");
}

/// A harmless write to Action 53's debug address `$4444` must not disturb
/// the mapper (hardware ignores it), and the register select must still work.
#[test]
fn action53_ignores_writes_to_4444() {
    let mut nes = Nes::new(make_cart(28, 16, 0, false));
    nes.bus.write(0x5000, 0x01);
    nes.bus.write(0x8000, 0x03);
    let before = nes.bus.read(0x8000);
    for value in [0x00u8, 0x01, 0x80, 0xff] {
        nes.bus.write(0x4444, value);
    }
    assert_eq!(nes.bus.read(0x8000), before);
    nes.bus.write(0x8000, 0x04);
    assert_eq!(nes.bus.read(0x8000), 4);
}

#[test]
fn mapper_trace_lines_name_frame_line_address_and_value() {
    use crate::bus::format_mapper_trace;
    assert_eq!(
        format_mapper_trace(12, 241, 0x7ffd, 0x03, false),
        "[mapper] frame=12 line=241 $7FFD <- $03"
    );
    assert!(format_mapper_trace(0, 0, 0x8000, 0xff, true).ends_with("(rmw)"));
}

// ---- Phase 0 / 3: registers below $8000 and cycle-driven counters ------

/// A 32 KiB mapper 69 image with CHR RAM whose fixed last bank (`$E000`)
/// programs the IRQ counter for 1000 CPU cycles, enables the IRQ and the
/// counter, runs `CLI` and spins. The handler at `$E100` counts the IRQ in
/// `$00`, then acknowledges it and stops the counter through command 13.
fn fme7_irq_image() -> Vec<u8> {
    let mut data = crate::cartridge::test_support::raw_ines(2, 0, 0x50, 0x40);
    let last_bank = 16 + 3 * 0x2000; // 8 KiB bank 3, mapped at $E000
    let main = [
        0xa9, 0x40, 0x8d, 0x17, 0x40, // LDA #$40 : STA $4017  (no APU frame IRQ)
        0xa9, 0x0e, 0x8d, 0x00, 0x80, // LDA #$0E : STA $8000  (command 14: counter low)
        0xa9, 0xe8, 0x8d, 0x00, 0xa0, // LDA #$E8 : STA $A000
        0xa9, 0x0f, 0x8d, 0x00, 0x80, // LDA #$0F : STA $8000  (command 15: counter high)
        0xa9, 0x03, 0x8d, 0x00, 0xa0, // LDA #$03 : STA $A000  => 1000
        0xa9, 0x0d, 0x8d, 0x00, 0x80, // LDA #$0D : STA $8000  (command 13: control)
        0xa9, 0x81, 0x8d, 0x00, 0xa0, // LDA #$81 : STA $A000  IRQ + counter on
        0x58, // CLI
        0x4c, 0x24, 0xe0, // JMP $E024
    ];
    data[last_bank..last_bank + main.len()].copy_from_slice(&main);
    let handler = [
        0xe6, 0x00, // INC $00
        0xa9, 0x0d, 0x8d, 0x00, 0x80, // LDA #$0D : STA $8000
        0xa9, 0x00, 0x8d, 0x00, 0xa0, // LDA #$00 : STA $A000  acknowledge, stop counter
        0x40, // RTI
    ];
    data[last_bank + 0x100..last_bank + 0x100 + handler.len()].copy_from_slice(&handler);
    for (vector, target) in [(0x1ffau16, 0xe024u16), (0x1ffc, 0xe000), (0x1ffe, 0xe100)] {
        let at = last_bank + vector as usize;
        data[at..at + 2].copy_from_slice(&target.to_le_bytes());
    }
    data
}

#[test]
fn fme7_irq_interrupts_the_cpu_once_through_the_bus() {
    let cart = crate::cartridge::test_support::load_image(&fme7_irq_image()).unwrap();
    let mut nes = Nes::new(cart);
    nes.run_frame();
    assert_eq!(nes.bus.ram[0], 1, "the IRQ never reached the CPU");
    for _ in 0..3 {
        nes.run_frame();
    }
    assert_eq!(nes.bus.ram[0], 1, "the acknowledge must stop the IRQ line");
}

/// A counter write made on the last cycle of an instruction must not be
/// charged the cycles that came before it: the bus brings the counter up
/// to the write first (`needs_cycle_sync`).
#[test]
fn fme7_counter_enable_lands_on_the_cycle_of_the_write() {
    let mut nes = Nes::new(make_cart(69, 8, 8, false));
    nes.bus.write(0x8000, 14);
    nes.bus.write(0xa000, 10); // counter = 10
    nes.bus.write(0x8000, 15);
    nes.bus.write(0xa000, 0);
    nes.bus.write(0x8000, 13);

    // `STA $A000` (4 cycles) enabling the counter writes on its last
    // cycle: three cycles pass first, then one remains afterwards.
    nes.bus.set_access_cycle(3, false);
    nes.bus.write(0xa000, 0x81);
    let ahead = nes.bus.take_apu_advanced();
    assert_eq!(ahead, 3);
    nes.bus.clock_apu(4 - ahead);

    // One cycle has counted (10 -> 9); nine more reach 0, the tenth wraps.
    nes.bus.clock_apu(9);
    assert!(!nes.bus.ppu.cart.irq_pending(), "fired a cycle too early");
    nes.bus.clock_apu(1);
    assert!(nes.bus.ppu.cart.irq_pending(), "fired a cycle too late");
}

#[test]
fn fme7_disabled_ram_window_reads_open_bus_through_the_bus() {
    let mut nes = Nes::new(make_cart(69, 8, 8, false));
    nes.bus.write(0x8000, 8);
    nes.bus.write(0xa000, 0xc0); // RAM selected and enabled
    nes.bus.write(0x6000, 0x3c);
    assert_eq!(nes.bus.read(0x6000), 0x3c);

    nes.bus.write(0x8000, 8);
    nes.bus.write(0xa000, 0x40); // RAM selected, disabled
    nes.bus.write(0x0200, 0xa5); // the last value on the bus
    assert_eq!(
        nes.bus.read(0x6000),
        0xa5,
        "a disabled RAM does not drive the bus"
    );
}

#[test]
fn unmapped_cartridge_space_reads_the_last_bus_value() {
    for mapper in [0u8, 1, 4, 34, 69] {
        let mut nes = Nes::new(make_cart(mapper, 4, 0, false));
        for addr in [0x4020u16, 0x4fff, 0x5fff] {
            nes.bus.write(0x0300, 0x6e);
            assert_eq!(nes.bus.read(addr), 0x6e, "mapper {mapper} at {addr:#06x}");
        }
    }
}

/// Reset does not touch the cartridge: no board in `SUPPORTED` has its
/// registers wired to the CPU reset line.
#[test]
fn warm_reset_keeps_mapper_registers() {
    // Action 53: outer bank 2, 32 KiB mode.
    let mut nes = Nes::new(make_cart(28, 16, 0, false));
    nes.bus.write(0x5000, 0x81);
    nes.bus.write(0x8000, 2);
    nes.bus.write(0x5000, 0x80);
    nes.bus.write(0x8000, 0x30);
    let before = (nes.bus.read(0x8000), nes.bus.read(0xc000));
    nes.reset();
    assert_eq!((nes.bus.read(0x8000), nes.bus.read(0xc000)), before);

    // FME-7: PRG bank and the IRQ counter.
    let mut nes = Nes::new(make_cart(69, 8, 8, false));
    nes.bus.write(0x8000, 9);
    nes.bus.write(0xa000, 4);
    nes.reset();
    assert_eq!(nes.bus.read(0x8000), 2);

    // MMC3: R6.
    let mut nes = Nes::new(make_cart(4, 8, 4, true));
    nes.bus.write(0x8000, 6);
    nes.bus.write(0x8001, 3);
    nes.reset();
    assert_eq!(nes.bus.read(0x8000), 1);
}

#[test]
fn nina03_register_decodes_a8_and_reaches_the_mapper_through_the_bus() {
    let mut nes = Nes::new(make_cart(79, 4, 8, false)); // 2 x 32 KiB, 8 CHR units
    // The register answers where A15-A13 = 010 and A8 = 1; the other
    // address bits are not decoded.
    nes.bus.write(0x4200, 0x0b); // A8 clear: not the register
    assert_eq!(nes.bus.read(0x8000), 0);
    nes.bus.write(0x4000, 0x0b); // below the expansion window
    assert_eq!(nes.bus.read(0x8000), 0);
    nes.bus.write(0x6100, 0x0b); // A13 set: not the register
    assert_eq!(nes.bus.read(0x8000), 0);
    nes.bus.write(0x41ff, 0x0b); // PRG bank 1, CHR 3
    assert_eq!(nes.bus.read(0x8000), 2);
    assert_eq!(nes.bus.ppu.cart.chr_read(0), 3);
    nes.bus.write(0x5100, 0x00); // mirrored at $5100
    assert_eq!(nes.bus.read(0x8000), 0);
    assert_eq!(nes.bus.ppu.cart.chr_read(0), 0);
}

#[test]
fn jaleco_registers_in_the_6000_window_reach_the_mapper_through_the_bus() {
    // Mapper 87: bits 0 and 1 swapped.
    let mut nes = Nes::new(make_cart(87, 2, 4, false));
    nes.bus.write(0x6000, 0x01);
    assert_eq!(nes.bus.ppu.cart.chr_read(0), 2);
    nes.bus.write(0x7fff, 0x02);
    assert_eq!(nes.bus.ppu.cart.chr_read(0), 1);
    nes.bus.write(0x8000, 0x03); // no register up here
    assert_eq!(nes.bus.ppu.cart.chr_read(0), 1);

    // Mapper 140: PRG in bits 4-5, CHR in bits 0-3.
    let mut nes = Nes::new(make_cart(140, 16, 8, false));
    nes.bus.write(0x6000, 0x23);
    assert_eq!(nes.bus.read(0x8000), 4);
    assert_eq!(nes.bus.read(0xc000), 5);
    assert_eq!(nes.bus.ppu.cart.chr_read(0), 3);
    nes.bus.write(0x8000, 0x10);
    assert_eq!(nes.bus.read(0x8000), 4, "no register at $8000");
}

fn mmc1_prg_mode_2_nes() -> Nes {
    // PRG mode 2: first bank fixed at $8000, bank 3 switchable at $C000.
    let mut nes = Nes::new(make_cart(1, 8, 1, false));
    for (addr, value) in [(0x8000u16, 0x08u8), (0xe000, 0x03)] {
        for bit in 0..5 {
            nes.bus.write(addr, (value >> bit) & 1);
        }
    }
    assert_eq!((nes.bus.read(0x8000), nes.bus.read(0xc000)), (0, 3));
    nes
}

/// Read-modify-write instructions reach the cartridge as two writes on
/// consecutive cycles (`Bus::write_rmw`): the old value, then the new one.
/// The MMC1 drops the data bit of the second but never its bit 7 reset
/// (*Shinsenden* resets with `RRA abs,X`).
#[test]
fn mmc1_rmw_second_write_keeps_its_reset_through_the_bus() {
    let mut nes = mmc1_prg_mode_2_nes();
    // The old value at $8000 is ROM bank 0 ($00): a harmless first bit. The
    // new value has bit 7 set and must still reset the port into mode 3.
    nes.bus.write_rmw(0x8000, 0x80);
    assert_eq!(nes.bus.read(0xc000), 7, "the reset reached the mapper");
    assert_eq!(
        nes.bus.read(0x8000),
        3,
        "mode 3 switches $8000, bank 3 is still selected"
    );
}

#[test]
fn mmc1_rmw_second_write_data_bit_is_dropped_through_the_bus() {
    let mut nes = Nes::new(make_cart(1, 8, 1, false));
    // $E000 holds bank 7 ($07, bit 0 set), so the write-back shifts in a 1.
    // The new value $01 must not be shifted as well.
    nes.bus.write_rmw(0xe000, 0x01);
    // Four more writes complete the five-bit value %00101 = 5.
    for bit in [0u8, 1, 0, 0] {
        nes.bus.write(0xe000, bit);
    }
    assert_eq!(nes.bus.read(0x8000), 5);
}

/// Each header arrangement must reach the PPU: write one byte into every
/// nametable through `$2006/$2007` and see which ones share memory.
#[test]
fn nrom_header_mirroring_reaches_the_ppu_through_the_bus() {
    for (flags6, pages) in [
        (0u8, [0u8, 0, 1, 1]), // horizontal mirroring
        (1, [0, 1, 0, 1]),     // vertical mirroring
        (8, [0, 1, 2, 3]),     // four-screen
    ] {
        let mut nes = Nes::new(load_image(&raw_ines(1, 1, flags6, 0)).unwrap());
        let mut last_written = [0u8; 4];
        for table in 0..4u8 {
            nes.bus.write(0x2006, 0x20 + table * 4);
            nes.bus.write(0x2006, 0);
            nes.bus.write(0x2007, table + 1);
            last_written[pages[table as usize] as usize] = table + 1;
        }
        for table in 0..4u8 {
            nes.bus.write(0x2006, 0x20 + table * 4);
            nes.bus.write(0x2006, 0);
            let _ = nes.bus.read(0x2007); // buffered
            assert_eq!(
                nes.bus.read(0x2007),
                last_written[pages[table as usize] as usize],
                "flags6 {flags6} table {table}"
            );
        }
    }
}

/// An NROM-368 program boots from the right reset vector and executes code
/// placed below `$8000`.
#[test]
fn nrom_368_runs_code_below_8000() {
    let mut data = raw_ines(3, 1, 0, 0);
    let at = |addr: usize| 16 + addr - 0x4000;
    // $4800: LDA #$5A / STA $00 / JMP $4804
    data[at(0x4800)..at(0x4800) + 7].copy_from_slice(&[0xa9, 0x5a, 0x85, 0x00, 0x4c, 0x04, 0x48]);
    data[at(0xfffc)..at(0xfffc) + 2].copy_from_slice(&0x4800u16.to_le_bytes());
    let mut nes = Nes::new(load_image(&data).unwrap());
    nes.run_frame();
    assert_eq!(nes.bus.read(0x0000), 0x5a);
}

#[test]
fn nrom_absent_prg_ram_reads_open_bus_through_the_bus() {
    let mut data = raw_ines(2, 1, 0, 0x08); // NES 2.0, no PRG RAM
    data[10] = 0;
    let mut nes = Nes::new(load_image(&data).unwrap());
    nes.bus.write(0x0000, 0xc3);
    let _ = nes.bus.read(0x0000);
    assert_eq!(nes.bus.read(0x6000), 0xc3);
}

/// A mapper 2.2 image whose fixed bank walks banks 0-6 through a bus
/// conflict table, then writes a value the ROM disagrees with.
fn uxrom_conflict_image() -> Vec<u8> {
    let code = [
        0xa2, 0x00, // LDX #0
        0x8a, // TXA
        0x9d, 0x00, 0xc1, // STA $C100,X   ; ROM holds X there
        0xad, 0x00, 0x80, // LDA $8000
        0x9d, 0x00, 0x03, // STA $0300,X
        0xe8, // INX
        0xe0, 0x07, // CPX #7
        0xd0, 0xf1, // BNE $C002
        0xa9, 0x05, // LDA #5
        0x8d, 0x03, 0xc1, // STA $C103     ; 5 & 3 = 1
        0xad, 0x00, 0x80, // LDA $8000
        0x85, 0x10, // STA $10
        0x4c, 0x1b, 0xc0, // JMP *
    ];
    let mut data = raw_ines(8, 0, 0x20, 0x08);
    data[8] = 2 << 4;
    data[11] = 7;
    for (bank, bytes) in data[16..].chunks_mut(0x4000).enumerate() {
        bytes.fill(bank as u8);
    }
    let last = 16 + 7 * 0x4000;
    data[last..last + code.len()].copy_from_slice(&code);
    for i in 0..8 {
        data[last + 0x100 + i] = i as u8;
    }
    data[last + 0x3ffc..last + 0x3ffe].copy_from_slice(&0xc000u16.to_le_bytes());
    data
}

#[test]
fn uxrom_program_switches_banks_through_the_bus() {
    let mut nes = Nes::new(load_image(&uxrom_conflict_image()).unwrap());
    nes.run_frame();
    assert_eq!(nes.bus.ram[0x300..0x307], [0, 1, 2, 3, 4, 5, 6]);
    assert_eq!(nes.bus.ram[0x10], 1);
}

#[test]
fn uxrom_without_prg_ram_reads_open_bus_through_the_bus() {
    let mut data = raw_ines(4, 0, 0x20, 0x08);
    data[11] = 7;
    let mut nes = Nes::new(load_image(&data).unwrap());
    nes.bus.write(0x6000, 0x11);
    nes.bus.write(0x0000, 0xa7); // last value on the data bus
    assert_eq!(nes.bus.read(0x6000), 0xa7);
}

#[test]
fn warm_reset_keeps_the_uxrom_bank() {
    for (mapper, window) in [(2u8, 0x8000u16), (180, 0xc000)] {
        let mut nes = Nes::new(make_cart(mapper, 8, 0, false));
        nes.bus.write(0x8000, 3);
        nes.reset();
        assert_eq!(nes.bus.read(window), 3, "mapper {mapper}");
    }
}

/// CNROM, 32 KiB PRG, four CHR banks each filled with `bank + 1`. The program
/// reads CHR byte 0 through `$2007` after each of three bank switches and
/// stores what it saw at `$0300-$0302`.
fn cnrom_program_image() -> Vec<u8> {
    let mut code = vec![0x78]; // SEI
    for (slot, store) in [
        // LDA #2, STA over a $FF ROM byte: no conflict.
        [0xa9, 0x02, 0x8d, 0x00, 0x90],
        // LDA #3, STA over a $01 ROM byte: the board sees 1.
        [0xa9, 0x03, 0x8d, 0x01, 0x90],
        // INC on that byte: writes $01, then $02, each ANDed with $01.
        [0xee, 0x01, 0x90, 0xea, 0xea],
    ]
    .iter()
    .enumerate()
    {
        code.extend_from_slice(store);
        // LDA #0, STA $2006 twice, LDA $2007 (buffer), LDA $2007, STA $030n.
        code.extend_from_slice(&[0xa9, 0x00, 0x8d, 0x06, 0x20, 0x8d, 0x06, 0x20]);
        code.extend_from_slice(&[0xad, 0x07, 0x20, 0xad, 0x07, 0x20]);
        code.extend_from_slice(&[0x8d, slot as u8, 0x03]);
    }
    let end = 0x8000 + code.len() as u16;
    code.push(0x4c); // JMP *
    code.extend_from_slice(&end.to_le_bytes());

    let mut data = raw_ines(2, 4, 0x30, 0);
    let (prg, chr) = data[16..].split_at_mut(0x8000);
    prg.fill(0xff);
    prg[..code.len()].copy_from_slice(&code);
    prg[0x1001] = 0x01;
    prg[0x7ffc..0x7ffe].copy_from_slice(&0x8000u16.to_le_bytes());
    for (bank, bytes) in chr.chunks_mut(0x2000).enumerate() {
        bytes.fill(bank as u8 + 1);
    }
    data
}

#[test]
fn cnrom_program_switches_chr_banks_through_the_bus() {
    let mut nes = Nes::new(load_image(&cnrom_program_image()).unwrap());
    nes.run_frame();
    // Banks 2, 1 and 0, seen as fill values 3, 2 and 1.
    assert_eq!(nes.bus.ram[0x300..0x303], [3, 2, 1]);
}

#[test]
fn cnrom_without_prg_ram_reads_open_bus_through_the_bus() {
    let mut data = raw_ines(2, 4, 0x30, 0x08);
    data[10] = 0;
    let mut nes = Nes::new(load_image(&data).unwrap());
    nes.bus.write(0x6000, 0x11);
    nes.bus.write(0x0000, 0xa7); // last value on the data bus
    assert_eq!(nes.bus.read(0x6000), 0xa7);
}

#[test]
fn warm_reset_keeps_the_cnrom_bank() {
    let mut nes = Nes::new(load_image(&cnrom_program_image()).unwrap());
    nes.bus.write(0x9000, 3);
    nes.reset();
    assert_eq!(nes.bus.ppu.cart.chr_read(0), 4);
}

/// A mapper 7.2 image with the same program in all four 32 KiB banks, as a
/// real AxROM game needs: the whole CPU window switches at once. It puts a
/// marker in each nametable page, reads both back through another nametable,
/// then visits bank 3 and records the bank byte.
fn axrom_program_image() -> Vec<u8> {
    let code = [
        0x78, // SEI
        0xa9, 0x00, 0x8d, 0x00, 0x81, // lower page   (STA $8100 holds $FF)
        0xa9, 0x20, 0x8d, 0x06, 0x20, 0xa9, 0x00, 0x8d, 0x06, 0x20, // $2000
        0xa9, 0xaa, 0x8d, 0x07, 0x20, // marker A
        0xa9, 0x10, 0x8d, 0x00, 0x81, // upper page
        0xa9, 0x20, 0x8d, 0x06, 0x20, 0xa9, 0x00, 0x8d, 0x06, 0x20, // $2000
        0xa9, 0xbb, 0x8d, 0x07, 0x20, // marker B
        0xa9, 0x2c, 0x8d, 0x06, 0x20, 0xa9, 0x00, 0x8d, 0x06, 0x20, // $2C00
        0xad, 0x07, 0x20, 0xad, 0x07, 0x20, 0x8d, 0x00, 0x03, // STA $0300
        0xa9, 0x00, 0x8d, 0x00, 0x81, // lower page
        0xa9, 0x2c, 0x8d, 0x06, 0x20, 0xa9, 0x00, 0x8d, 0x06, 0x20, // $2C00
        0xad, 0x07, 0x20, 0xad, 0x07, 0x20, 0x8d, 0x01, 0x03, // STA $0301
        0xa9, 0x03, 0x8d, 0x00, 0x81, // bank 3
        0xad, 0x00, 0x90, 0x8d, 0x02, 0x03, // LDA $9000, STA $0302
    ];
    let mut data = raw_ines(8, 0, 0x70, 0x08);
    data[8] = 2 << 4;
    data[11] = 7;
    for (bank, bytes) in data[16..].chunks_mut(0x8000).enumerate() {
        bytes.fill(0xff);
        bytes[..code.len()].copy_from_slice(&code);
        let end = 0x8000 + code.len() as u16;
        bytes[code.len()] = 0x4c; // JMP *
        bytes[code.len() + 1..code.len() + 3].copy_from_slice(&end.to_le_bytes());
        bytes[0x1000] = 0xd0 + bank as u8;
        bytes[0x7ffc..0x7ffe].copy_from_slice(&0x8000u16.to_le_bytes());
    }
    data
}

#[test]
fn axrom_program_switches_banks_and_nametable_pages_through_the_bus() {
    let mut nes = Nes::new(load_image(&axrom_program_image()).unwrap());
    nes.run_frame();
    assert_eq!(nes.bus.ram[0x300..0x303], [0xbb, 0xaa, 0xd3]);
}

#[test]
fn axrom_without_prg_ram_reads_open_bus_through_the_bus() {
    let mut nes = Nes::new(load_image(&axrom_program_image()).unwrap());
    nes.bus.write(0x6000, 0x11);
    nes.bus.write(0x0000, 0xa7); // last value on the data bus
    assert_eq!(nes.bus.read(0x6000), 0xa7);
}

#[test]
fn warm_reset_keeps_the_axrom_register() {
    let mut nes = Nes::new(load_image(&axrom_program_image()).unwrap());
    nes.bus.write(0x8100, 0x12); // bank 2, upper page
    nes.reset();
    assert_eq!(nes.bus.read(0x9000), 0xd2);
}

/// A mapper 66.2 image (128 KiB PRG, 32 KiB CHR) with the same program in all
/// four PRG banks, since the whole CPU window switches at once. CHR bank `n`
/// is filled with `n + 1`. The program writes the register four times, each
/// time recording the PRG marker at `$9000` (`$D0 + bank`) at `$0300+n` and
/// CHR byte 0, read through `$2007`, at `$0310+n`. The last write is a bus
/// conflict: `$33` over the ROM byte `$21` at `$9001` is seen as `$21`.
fn gxrom_program_image() -> Vec<u8> {
    let mut code = vec![0x78]; // SEI
    for (n, store) in [
        // STA $8100 holds $FF in every bank: no conflict.
        [0xa9, 0x21, 0x8d, 0x00, 0x81],
        [0xa9, 0x32, 0x8d, 0x00, 0x81],
        [0xa9, 0x03, 0x8d, 0x00, 0x81],
        // STA $9001 over $21: the board sees $33 & $21 = $21.
        [0xa9, 0x33, 0x8d, 0x01, 0x90],
    ]
    .iter()
    .enumerate()
    {
        code.extend_from_slice(store);
        code.extend_from_slice(&[0xad, 0x00, 0x90, 0x8d, n as u8, 0x03]); // LDA $9000, STA $030n
        // LDA #0, STA $2006 twice, LDA $2007 (buffer), LDA $2007, STA $031n.
        code.extend_from_slice(&[0xa9, 0x00, 0x8d, 0x06, 0x20, 0x8d, 0x06, 0x20]);
        code.extend_from_slice(&[0xad, 0x07, 0x20, 0xad, 0x07, 0x20]);
        code.extend_from_slice(&[0x8d, 0x10 + n as u8, 0x03]);
    }
    let end = 0x8000 + code.len() as u16;
    code.push(0x4c); // JMP *
    code.extend_from_slice(&end.to_le_bytes());

    let mut data = raw_ines(8, 4, 0x20, 0x48);
    data[8] = 2 << 4;
    let (prg, chr) = data[16..].split_at_mut(0x20000);
    for (bank, bytes) in prg.chunks_mut(0x8000).enumerate() {
        bytes.fill(0xff);
        bytes[..code.len()].copy_from_slice(&code);
        bytes[0x1000] = 0xd0 + bank as u8;
        bytes[0x1001] = 0x21;
        bytes[0x7ffc..0x7ffe].copy_from_slice(&0x8000u16.to_le_bytes());
    }
    for (bank, bytes) in chr.chunks_mut(0x2000).enumerate() {
        bytes.fill(bank as u8 + 1);
    }
    data
}

#[test]
fn gxrom_program_switches_prg_and_chr_banks_through_the_bus() {
    let mut nes = Nes::new(load_image(&gxrom_program_image()).unwrap());
    nes.run_frame();
    // PRG 2/CHR 1, PRG 3/CHR 2, PRG 0/CHR 3, then the conflict: PRG 2/CHR 1.
    assert_eq!(nes.bus.ram[0x300..0x304], [0xd2, 0xd3, 0xd0, 0xd2]);
    assert_eq!(nes.bus.ram[0x310..0x314], [2, 3, 4, 2]);
}

#[test]
fn gxrom_without_prg_ram_reads_open_bus_through_the_bus() {
    let mut nes = Nes::new(load_image(&gxrom_program_image()).unwrap());
    nes.bus.write(0x6000, 0x11);
    nes.bus.write(0x0000, 0xa7); // last value on the data bus
    assert_eq!(nes.bus.read(0x6000), 0xa7);
}

#[test]
fn warm_reset_keeps_the_gxrom_register() {
    let mut nes = Nes::new(load_image(&gxrom_program_image()).unwrap());
    nes.bus.write(0x8100, 0x23); // PRG bank 2, CHR bank 3
    nes.reset();
    assert_eq!(nes.bus.read(0x9000), 0xd2);
    assert_eq!(nes.bus.ppu.cart.chr_read(0), 4);
}

/// A mapper 11 image (128 KiB PRG, 128 KiB CHR) with the same program in all
/// four PRG banks, since the whole CPU window switches at once. CHR bank `n`
/// is filled with `n + 1`. The program writes the register four times, each
/// time recording the PRG marker at `$9000` (`$D0 + bank`) at `$0300+n` and
/// CHR byte 0, read through `$2007`, at `$0310+n`. The last write is the one
/// that tells the policies apart: `$FF` over the ROM byte `$21` at `$9001` is a
/// bus conflict, seen as `$21` by a board with conflicts and as `$FF` by one
/// without.
fn color_dreams_program_image(submapper: u8) -> Vec<u8> {
    let mut code = vec![0x78]; // SEI
    for (n, store) in [
        // STA $8100 holds $FF in every bank: no conflict either way.
        [0xa9, 0x21, 0x8d, 0x00, 0x81], // PRG 1, CHR 2
        [0xa9, 0xe2, 0x8d, 0x00, 0x81], // PRG 2, CHR 14
        [0xa9, 0xff, 0x8d, 0x00, 0x81], // PRG 3, CHR 15, lockout bits set
        // STA $9001 over $21.
        [0xa9, 0xff, 0x8d, 0x01, 0x90],
    ]
    .iter()
    .enumerate()
    {
        code.extend_from_slice(store);
        code.extend_from_slice(&[0xad, 0x00, 0x90, 0x8d, n as u8, 0x03]); // LDA $9000, STA $030n
        // LDA #0, STA $2006 twice, LDA $2007 (buffer), LDA $2007, STA $031n.
        code.extend_from_slice(&[0xa9, 0x00, 0x8d, 0x06, 0x20, 0x8d, 0x06, 0x20]);
        code.extend_from_slice(&[0xad, 0x07, 0x20, 0xad, 0x07, 0x20]);
        code.extend_from_slice(&[0x8d, 0x10 + n as u8, 0x03]);
    }
    let end = 0x8000 + code.len() as u16;
    code.push(0x4c); // JMP *
    code.extend_from_slice(&end.to_le_bytes());

    let mut data = raw_ines(8, 16, 0xb0, 0x08);
    data[8] = submapper << 4;
    let (prg, chr) = data[16..].split_at_mut(0x20000);
    for (bank, bytes) in prg.chunks_mut(0x8000).enumerate() {
        bytes.fill(0xff);
        bytes[..code.len()].copy_from_slice(&code);
        bytes[0x1000] = 0xd0 + bank as u8;
        bytes[0x1001] = 0x21;
        bytes[0x7ffc..0x7ffe].copy_from_slice(&0x8000u16.to_le_bytes());
    }
    for (bank, bytes) in chr.chunks_mut(0x2000).enumerate() {
        bytes.fill(bank as u8 + 1);
    }
    data
}

#[test]
fn color_dreams_program_switches_prg_and_chr_banks_through_the_bus() {
    let mut nes = Nes::new(load_image(&color_dreams_program_image(0)).unwrap());
    nes.run_frame();
    // PRG 1/CHR 2, PRG 2/CHR 14, PRG 3/CHR 15 (the lockout bits change nothing),
    // then no conflict: $FF is taken as written, PRG 3/CHR 15.
    assert_eq!(nes.bus.ram[0x300..0x304], [0xd1, 0xd2, 0xd3, 0xd3]);
    assert_eq!(nes.bus.ram[0x310..0x314], [3, 15, 16, 16]);
}

#[test]
fn color_dreams_submapper_2_bus_conflict_is_seen_through_the_bus() {
    let mut nes = Nes::new(load_image(&color_dreams_program_image(2)).unwrap());
    nes.run_frame();
    // The last write is $FF & $21 = $21: PRG 1/CHR 2.
    assert_eq!(nes.bus.ram[0x300..0x304], [0xd1, 0xd2, 0xd3, 0xd1]);
    assert_eq!(nes.bus.ram[0x310..0x314], [3, 15, 16, 3]);
}

#[test]
fn color_dreams_without_prg_ram_reads_open_bus_through_the_bus() {
    let mut nes = Nes::new(load_image(&color_dreams_program_image(0)).unwrap());
    nes.bus.write(0x6000, 0x11);
    nes.bus.write(0x0000, 0xa7); // last value on the data bus
    assert_eq!(nes.bus.read(0x6000), 0xa7);
}

#[test]
fn warm_reset_keeps_the_color_dreams_register() {
    let mut nes = Nes::new(load_image(&color_dreams_program_image(0)).unwrap());
    nes.bus.write(0x8100, 0x32); // PRG bank 2, CHR bank 3
    nes.reset();
    assert_eq!(nes.bus.read(0x9000), 0xd2);
    assert_eq!(nes.bus.ppu.cart.chr_read(0), 4);
}

/// A mapper 71 image (128 KiB PRG, CHR RAM, vertical mirroring, NES 2.0 with no
/// PRG RAM). Each 16 KiB bank is filled with `$D0 + bank`; the program sits in
/// the fixed last bank at `$C000`, which the reset vector points at. It
/// selects bank 2 and then bank 3 (`$1B`: the high bits are not connected),
/// recording `$8000` after each at `$0300/$0301`. Then it writes `$AA` to
/// nametable `$2000` and reads `$2400` (vertical mirroring: not the same page)
/// at `$0302`, writes `$10` to the mirroring register at `$9000`, writes `$BB`
/// to `$2000` and reads `$2400` again at `$0303` (one-screen upper: same page).
fn camerica_program_image(submapper: u8) -> Vec<u8> {
    let ppu_read = |hi: u8| {
        [
            0xa9, hi, 0x8d, 0x06, 0x20, 0xa9, 0x00, 0x8d, 0x06, 0x20, // set $2006
            0xad, 0x07, 0x20, 0xad, 0x07, 0x20, // buffered read, then the value
        ]
    };
    let ppu_write = |value: u8| {
        [
            0xa9, 0x20, 0x8d, 0x06, 0x20, 0xa9, 0x00, 0x8d, 0x06, 0x20, // $2006 = $2000
            0xa9, value, 0x8d, 0x07, 0x20, // STA $2007
        ]
    };
    let mut code = vec![0x78]; // SEI
    code.extend_from_slice(&[0xa9, 0x02, 0x8d, 0x00, 0xc0]); // bank 2
    code.extend_from_slice(&[0xad, 0x00, 0x80, 0x8d, 0x00, 0x03]);
    code.extend_from_slice(&[0xa9, 0x1b, 0x8d, 0x00, 0xc0]); // bank 3 (high bits unused)
    code.extend_from_slice(&[0xad, 0x00, 0x80, 0x8d, 0x01, 0x03]);
    code.extend_from_slice(&ppu_write(0xaa));
    code.extend_from_slice(&ppu_read(0x24));
    code.extend_from_slice(&[0x8d, 0x02, 0x03]);
    code.extend_from_slice(&[0xa9, 0x10, 0x8d, 0x00, 0x90]); // one-screen upper
    code.extend_from_slice(&ppu_write(0xbb));
    code.extend_from_slice(&ppu_read(0x24));
    code.extend_from_slice(&[0x8d, 0x03, 0x03]);
    let end = 0xc000 + code.len() as u16;
    code.push(0x4c); // JMP *
    code.extend_from_slice(&end.to_le_bytes());

    let mut data = raw_ines(8, 0, 0x71, 0x48);
    data[8] = submapper << 4;
    for (bank, bytes) in data[16..].chunks_mut(0x4000).enumerate() {
        bytes.fill(0xd0 + bank as u8);
    }
    let last = &mut data[16 + 7 * 0x4000..];
    last.fill(0xff);
    last[..code.len()].copy_from_slice(&code);
    last[0x3ffc..0x3ffe].copy_from_slice(&0xc000u16.to_le_bytes());
    data
}

#[test]
fn camerica_program_switches_banks_and_mirroring_through_the_bus() {
    for submapper in [0u8, 1] {
        let mut nes = Nes::new(load_image(&camerica_program_image(submapper)).unwrap());
        nes.run_frame();
        assert_eq!(
            nes.bus.ram[0x300..0x304],
            [0xd2, 0xd3, 0x00, 0xbb],
            "submapper {submapper}"
        );
    }
}

#[test]
fn camerica_without_prg_ram_reads_open_bus_through_the_bus() {
    let mut nes = Nes::new(load_image(&camerica_program_image(0)).unwrap());
    nes.bus.write(0x6000, 0x11);
    nes.bus.write(0x0000, 0xa7); // last value on the data bus
    assert_eq!(nes.bus.read(0x6000), 0xa7);
}

#[test]
fn warm_reset_keeps_the_camerica_register_and_mirroring() {
    let mut nes = Nes::new(load_image(&camerica_program_image(0)).unwrap());
    nes.bus.write(0xc000, 0x05);
    nes.bus.write(0x9000, 0x10);
    nes.reset();
    assert_eq!(nes.bus.read(0x8000), 0xd5);
    assert_eq!(
        nes.bus.ppu.cart.mirroring,
        crate::cartridge::Mirroring::OneScreenUpper
    );
}

/// A mapper 79 image (2 x 32 KiB PRG, 8 CHR banks, NES 2.0 with no PRG RAM). Each
/// PRG bank is `$FF` except for a marker `$D0 + bank` at `$9000` and the program at
/// `$8000`, which the reset vector points at. The program writes the register
/// through `$4100` (PRG 1, CHR 2), `$5FFF` (PRG 0, CHR 7) and `$41FF` (PRG 1, CHR 5),
/// reading the marker into `$0300+n` and CHR byte 0 through `$2007` into `$0310+n`
/// after each; then it writes `$00` to `$8000`, which must change nothing, and
/// records the marker again at `$0303`.
fn nina03_program_image(mapper: u16) -> Vec<u8> {
    let mut code = vec![0x78]; // SEI
    for (n, (addr, value)) in [(0x4100u16, 0x0au8), (0x5fff, 0x07), (0x41ff, 0x0d)]
        .into_iter()
        .enumerate()
    {
        code.extend_from_slice(&[0xa9, value, 0x8d, addr as u8, (addr >> 8) as u8]); // LDA #v, STA addr
        code.extend_from_slice(&[0xad, 0x00, 0x90, 0x8d, n as u8, 0x03]); // LDA $9000, STA $030n
        code.extend_from_slice(&[0xa9, 0x00, 0x8d, 0x06, 0x20, 0x8d, 0x06, 0x20]); // $2006 = $0000
        code.extend_from_slice(&[0xad, 0x07, 0x20, 0xad, 0x07, 0x20]); // buffered read, value
        code.extend_from_slice(&[0x8d, 0x10 + n as u8, 0x03]);
    }
    code.extend_from_slice(&[0xa9, 0x00, 0x8d, 0x00, 0x80]); // STA $8000: not a register
    code.extend_from_slice(&[0xad, 0x00, 0x90, 0x8d, 0x03, 0x03]);
    let end = 0x8000 + code.len() as u16;
    code.push(0x4c); // JMP *
    code.extend_from_slice(&end.to_le_bytes());

    let flags6 = ((mapper & 0x0f) as u8) << 4;
    let flags7 = (mapper & 0xf0) as u8 | 0x08;
    let mut data = raw_ines(4, 8, flags6, flags7);
    let (prg, chr) = data[16..].split_at_mut(0x10000);
    for (bank, bytes) in prg.chunks_mut(0x8000).enumerate() {
        bytes.fill(0xff);
        bytes[..code.len()].copy_from_slice(&code);
        bytes[0x1000] = 0xd0 + bank as u8;
        bytes[0x7ffc..0x7ffe].copy_from_slice(&0x8000u16.to_le_bytes());
    }
    for (bank, bytes) in chr.chunks_mut(0x2000).enumerate() {
        bytes.fill(bank as u8 + 1);
    }
    data
}

#[test]
fn nina03_program_switches_prg_and_chr_banks_through_the_bus() {
    for mapper in [79u16, 146] {
        let mut nes = Nes::new(load_image(&nina03_program_image(mapper)).unwrap());
        nes.run_frame();
        // PRG 1/CHR 2, PRG 0/CHR 7, PRG 1/CHR 5; the write to $8000 changes nothing.
        assert_eq!(
            nes.bus.ram[0x300..0x304],
            [0xd1, 0xd0, 0xd1, 0xd1],
            "mapper {mapper}"
        );
        assert_eq!(nes.bus.ram[0x310..0x313], [3, 8, 6], "mapper {mapper}");
    }
}

#[test]
fn nina03_without_prg_ram_reads_open_bus_through_the_bus() {
    let mut nes = Nes::new(load_image(&nina03_program_image(79)).unwrap());
    nes.bus.write(0x6000, 0x11);
    nes.bus.write(0x0000, 0xa7); // last value on the data bus
    assert_eq!(nes.bus.read(0x6000), 0xa7);
    // The register window is write-only: a read floats as well.
    assert_eq!(nes.bus.read(0x4100), 0xa7);
}

#[test]
fn warm_reset_keeps_the_nina03_register() {
    let mut nes = Nes::new(load_image(&nina03_program_image(79)).unwrap());
    nes.bus.write(0x4100, 0x0b); // PRG bank 1, CHR bank 3
    nes.reset();
    assert_eq!(nes.bus.read(0x9000), 0xd1);
    assert_eq!(nes.bus.ppu.cart.chr_read(0), 4);
}
