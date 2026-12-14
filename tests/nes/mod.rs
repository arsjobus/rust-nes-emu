use super::*;
use crate::cartridge::test_support::{make_cart, make_nrom_program};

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

    // ...but other boards must not answer from the MMC5 APU.
    for mapper in [0u8, 28, 34] {
        let mut nes = Nes::new(make_cart(mapper, 4, 0, false));
        assert_eq!(nes.bus.read(0x5010), 0, "mapper {mapper}");
        assert_eq!(nes.bus.read(0x5015), 0, "mapper {mapper}");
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
