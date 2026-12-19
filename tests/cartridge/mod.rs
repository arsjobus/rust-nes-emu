use super::test_support::make_cart;

/// Fix 1: reads below $8000 used to underflow and panic on
/// NROM, UxROM and GxROM.
#[test]
fn low_addresses_do_not_panic_on_any_mapper() {
    let carts = [
        make_cart(0, 2, 1, false),
        make_cart(2, 8, 0, false),
        make_cart(66, 8, 4, false),
        make_cart(7, 8, 1, false),
        make_cart(9, 8, 8, false),
        make_cart(4, 8, 8, false),
        make_cart(28, 16, 0, false),
        make_cart(34, 4, 0, false),
        make_cart(69, 8, 8, false),
    ];

    for cart in carts.iter() {
        for addr in [0x4020u16, 0x5fff, 0x6000, 0x7fff] {
            let _ = cart.cpu_read(addr);
        }
    }
}

#[test]
fn axrom_switches_32k_prg_banks_and_single_screen_mirroring() {
    let mut cart = make_cart(7, 8, 1, true);

    // Each 32 KiB bank contains adjacent 16 KiB units.
    assert_eq!(cart.cpu_read(0x8000), 0);
    assert_eq!(cart.cpu_read(0xc000), 1);
    assert_eq!(cart.mirroring, super::Mirroring::OneScreenLower);

    cart.cpu_write(0x8000, 2);
    assert_eq!(cart.cpu_read(0x8000), 4);
    assert_eq!(cart.cpu_read(0xc000), 5);
    assert_eq!(cart.mirroring, super::Mirroring::OneScreenLower);

    cart.cpu_write(0xffff, 0x13); // bank 3, upper single-screen page
    assert_eq!(cart.cpu_read(0x8000), 6);
    assert_eq!(cart.cpu_read(0xc000), 7);
    assert_eq!(cart.mirroring, super::Mirroring::OneScreenUpper);
}

#[test]
fn mmc3_banks_prg_chr_and_generates_irq() {
    let mut cart = make_cart(4, 8, 4, true);
    // MMC3 starts with R6/R7 at zero and the last two slots fixed.
    assert_eq!(cart.cpu_read(0x8000), 0);
    assert_eq!(cart.cpu_read(0xa000), 0);
    assert_eq!(cart.cpu_read(0xc000), 7);
    assert_eq!(cart.cpu_read(0xe000), 7);

    cart.cpu_write(0x8000, 6);
    cart.cpu_write(0x8001, 3);
    assert_eq!(cart.cpu_read(0x8000), 1);
    cart.cpu_write(0x8000, 0x46); // PRG mode 1
    assert_eq!(cart.cpu_read(0x8000), 7);
    assert_eq!(cart.cpu_read(0xc000), 1);

    cart.cpu_write(0x8000, 2);
    cart.cpu_write(0x8001, 16);
    assert_eq!(cart.chr_read(0x1000), 2);
    cart.cpu_write(0x8000, 0x82); // invert CHR mapping
    assert_eq!(cart.chr_read(0x0000), 2);

    cart.cpu_write(0xc000, 2);
    cart.cpu_write(0xc001, 0);
    cart.cpu_write(0xe001, 0);
    cart.clock_scanline();
    assert!(!cart.irq_pending());
    cart.clock_scanline();
    cart.clock_scanline();
    assert!(cart.irq_pending());
    cart.cpu_write(0xe000, 0);
    assert!(!cart.irq_pending());
}

#[test]
fn prg_ram_round_trips_and_is_isolated_from_mappers() {
    let mut cart = make_cart(0, 2, 1, false);

    cart.cpu_write(0x6000, 0xab);
    cart.cpu_write(0x7fff, 0xcd);

    assert_eq!(cart.cpu_read(0x6000), 0xab);
    assert_eq!(cart.cpu_read(0x7fff), 0xcd);

    // Unmapped space reads as 0 and ignores writes.
    cart.cpu_write(0x5000, 0xff);
    assert_eq!(cart.cpu_read(0x5000), 0);
}

/// Writes to PRG RAM must not reach mapper registers.
#[test]
fn gxrom_ignores_writes_below_8000() {
    let mut cart = make_cart(66, 8, 4, false); // 4 x 32 KiB PRG

    assert_eq!(cart.cpu_read(0x8000), 0); // bank 0 (16K units 0,1)

    cart.cpu_write(0x6000, 0x10); // PRG RAM area: no bank change
    assert_eq!(cart.cpu_read(0x8000), 0);

    cart.cpu_write(0x8000, 0x10); // real register: PRG bank 1
    assert_eq!(cart.cpu_read(0x8000), 2);
}

#[test]
fn uxrom_bank_switching_still_works() {
    let mut cart = make_cart(2, 8, 0, false);

    assert_eq!(cart.cpu_read(0xc000), 7); // fixed last bank
    cart.cpu_write(0x8000, 3);
    assert_eq!(cart.cpu_read(0x8000), 3);
    assert_eq!(cart.cpu_read(0xc000), 7);
}

/// MMC2 latch 0 responds to exactly $0FD8 / $0FE8 (nesdev MMC2
/// page); it used to respond to the whole $0FD8-$0FDF range.
#[test]
fn mmc2_latch0_only_triggers_on_exact_addresses() {
    // 128 KiB PRG, 32 KiB CHR = eight 4 KiB banks, each 4 KiB
    // bank's bytes are its 8 KiB unit number, so use the
    // registers to pick distinguishable banks (0, 2, 4, 6).
    let mut cart = make_cart(9, 8, 4, true);

    cart.cpu_write(0xb000, 2); // latch0 = $FD -> 4KiB bank 2
    cart.cpu_write(0xc000, 4); // latch0 = $FE -> 4KiB bank 4

    let power_on = cart.chr_read(0x0000); // power-on: latch $FE
    assert_eq!(power_on, 2); // 4 KiB bank 4 lives in 8K unit 2

    // A read inside the old (wrong) range must NOT flip it.
    let _ = cart.chr_read(0x0fd9);
    assert_eq!(cart.chr_read(0x0000), 2);

    // The exact address flips to $FD (bank 2 = 8K unit 1)...
    let _ = cart.chr_read(0x0fd8);
    assert_eq!(cart.chr_read(0x0000), 1);

    // ...and $0FE8 flips it back.
    let _ = cart.chr_read(0x0fe8);
    assert_eq!(cart.chr_read(0x0000), 2);
}

/// Latch 1 keeps its full $1FD8-$1FDF / $1FE8-$1FEF range.
#[test]
fn mmc2_latch1_triggers_across_range() {
    let mut cart = make_cart(9, 8, 4, true);

    cart.cpu_write(0xd000, 2); // latch1 = $FD -> 4KiB bank 2
    cart.cpu_write(0xe000, 4); // latch1 = $FE -> 4KiB bank 4

    assert_eq!(cart.chr_read(0x1000), 2);
    let _ = cart.chr_read(0x1fdf);
    assert_eq!(cart.chr_read(0x1000), 1);
    let _ = cart.chr_read(0x1fef);
    assert_eq!(cart.chr_read(0x1000), 2);
}

#[test]
fn mmc2_mirroring_register_still_syncs() {
    let mut cart = make_cart(9, 8, 4, true);
    assert!(cart.mirroring_vertical);
    cart.cpu_write(0xf000, 1); // bit 0 set = horizontal
    assert!(!cart.mirroring_vertical);
    cart.cpu_write(0xf000, 0);
    assert!(cart.mirroring_vertical);
}

fn mmc1_write_register(cart: &mut super::Cartridge, addr: u16, value: u8) {
    for bit in 0..5 {
        cart.cpu_write(addr, (value >> bit) & 1);
    }
}

#[test]
fn mmc1_serial_writes_select_prg_banks_and_modes() {
    let mut cart = make_cart(1, 8, 1, true);

    // Default mode fixes the last bank at $C000 and switches $8000.
    mmc1_write_register(&mut cart, 0xe000, 2);
    assert_eq!(cart.cpu_read(0x8000), 2);
    assert_eq!(cart.cpu_read(0xc000), 7);

    // Mode 2 fixes bank 0 at $8000 and switches the upper bank.
    mmc1_write_register(&mut cart, 0x8000, 0x08);
    mmc1_write_register(&mut cart, 0xe000, 3);
    assert_eq!(cart.cpu_read(0x8000), 0);
    assert_eq!(cart.cpu_read(0xc000), 3);

    // Modes 0/1 switch an aligned 32 KiB pair; bit 0 is ignored.
    mmc1_write_register(&mut cart, 0x8000, 0x00);
    mmc1_write_register(&mut cart, 0xe000, 3);
    assert_eq!(cart.cpu_read(0x8000), 2);
    assert_eq!(cart.cpu_read(0xc000), 3);
}

#[test]
fn mmc1_reset_restores_switchable_first_prg_bank_mode() {
    let mut cart = make_cart(1, 8, 1, true);
    mmc1_write_register(&mut cart, 0xe000, 2);
    assert_eq!(cart.cpu_read(0x8000), 2);

    cart.cpu_write(0x8000, 0x80);
    // Reset forces mode 3 but preserves the selected PRG bank.
    assert_eq!(cart.cpu_read(0x8000), 2);
    assert_eq!(cart.cpu_read(0xc000), 7);

    // It also discards an incomplete serial value.
    cart.cpu_write(0xe000, 1);
    cart.cpu_write(0xe000, 0x80);
    for bit in 0..5 {
        cart.cpu_write(0xe000, (1 >> bit) & 1);
    }
    assert_eq!(cart.cpu_read(0x8000), 1);
}

#[test]
fn mmc1_selects_chr_in_8k_and_4k_modes() {
    let mut cart = make_cart(1, 2, 4, false);

    // In 8 KiB mode, bit 0 of CHR bank 0 is ignored.
    mmc1_write_register(&mut cart, 0xa000, 3);
    assert_eq!(cart.chr_read(0x0000), 1);
    assert_eq!(cart.chr_read(0x1000), 1);

    // In 4 KiB mode the two halves can select separate banks.
    mmc1_write_register(&mut cart, 0x8000, 0x1c);
    mmc1_write_register(&mut cart, 0xa000, 2);
    mmc1_write_register(&mut cart, 0xc000, 4);
    assert_eq!(cart.chr_read(0x0000), 1);
    assert_eq!(cart.chr_read(0x1000), 2);
}

#[test]
fn mmc1_mirroring_and_prg_ram_enable_follow_registers() {
    let mut cart = make_cart(1, 2, 1, false);

    mmc1_write_register(&mut cart, 0x8000, 0x0c); // one-screen lower
    assert_eq!(cart.mirroring, super::Mirroring::OneScreenLower);
    mmc1_write_register(&mut cart, 0x8000, 0x0d); // one-screen upper
    assert_eq!(cart.mirroring, super::Mirroring::OneScreenUpper);
    mmc1_write_register(&mut cart, 0x8000, 0x0e); // vertical
    assert_eq!(cart.mirroring, super::Mirroring::Vertical);
    mmc1_write_register(&mut cart, 0x8000, 0x0f); // horizontal
    assert_eq!(cart.mirroring, super::Mirroring::Horizontal);

    cart.cpu_write(0x6000, 0x5a);
    assert_eq!(cart.cpu_read(0x6000), 0x5a);
    mmc1_write_register(&mut cart, 0xe000, 0x10); // disable PRG RAM
    cart.cpu_write(0x6000, 0xa5);
    assert_eq!(cart.cpu_read(0x6000), 0);
    mmc1_write_register(&mut cart, 0xe000, 0);
    assert_eq!(cart.cpu_read(0x6000), 0x5a);
}

/// MMC3 boards power on with PRG RAM accessible; games (and test
/// ROMs) use $6000-$7FFF before ever writing $A001.
#[test]
fn mmc3_prg_ram_is_usable_at_power_on() {
    let mut cart = make_cart(4, 8, 8, false);

    cart.cpu_write(0x6000, 0x5a);
    assert_eq!(cart.cpu_read(0x6000), 0x5a);

    // ...and $A001 can still disable / write-protect it.
    // Bit 6 is the MMC3's write protect but the MMC6's "write $7200-$73FF"
    // enable, so a plain MMC3 image leaves RAM writable (StarTropics).
    cart.cpu_write(0xa001, 0xc0);
    cart.cpu_write(0x6000, 0x11);
    assert_eq!(cart.cpu_read(0x6000), 0x11);

    cart.cpu_write(0xa001, 0x00); // disabled
    assert_eq!(cart.cpu_read(0x6000), 0);
    cart.cpu_write(0x6000, 0x22); // ignored while disabled
    cart.cpu_write(0xa001, 0x80);
    assert_eq!(cart.cpu_read(0x6000), 0x11);
}

/// Writes to the unmapped $4020-$5FFF window must not reach mappers
/// that decode only $8000 and above.
#[test]
fn unmapped_writes_do_not_clock_mapper_registers() {
    // MMC1: five stray writes of 1 must not load the shift register.
    let mut mmc1 = make_cart(1, 8, 0, false);
    let before = mmc1.cpu_read(0x8000);
    for _ in 0..5 {
        mmc1.cpu_write(0x4020, 0x01);
        mmc1.cpu_write(0x5000, 0x01);
    }
    // Would have selected PRG bank 0b11111 = 15 -> bank 7 after modulo.
    assert_eq!(mmc1.cpu_read(0x8000), before);

    // GxROM / AxROM: a stray write must not switch banks.
    let mut gxrom = make_cart(66, 8, 4, false);
    let before = gxrom.cpu_read(0x8000);
    gxrom.cpu_write(0x5fff, 0x33);
    assert_eq!(gxrom.cpu_read(0x8000), before);

    let mut axrom = make_cart(7, 8, 1, false);
    axrom.cpu_write(0x5fff, 0x13);
    assert_eq!(axrom.cpu_read(0x8000), 0);
    assert_eq!(axrom.mirroring, super::Mirroring::OneScreenLower);
}

fn ines_image(mapper_low: u8, flags7: u8, tail: [u8; 4]) -> std::path::PathBuf {
    let mut data = vec![0u8; 16];
    data[0..4].copy_from_slice(b"NES\x1a");
    data[4] = 2;
    data[5] = 1;
    data[6] = mapper_low << 4;
    data[7] = flags7;
    data[12..16].copy_from_slice(&tail);
    data.extend(std::iter::repeat(0u8).take(2 * 0x4000 + 0x2000));

    let path = std::env::temp_dir().join(format!(
        "runes_header_{}_{}_{}.nes",
        std::process::id(),
        mapper_low,
        flags7
    ));
    std::fs::write(&path, &data).unwrap();
    path
}

/// Old dumps carry junk ("DiskDude!") in header bytes 7-15. That
/// used to turn mapper 1 into a bogus high-nibble mapper.
#[test]
fn dirty_ines_header_ignores_high_mapper_nibble() {
    let path = ines_image(1, 0x44, *b"Dude");
    let cart = super::Cartridge::load(path.to_str().unwrap());
    let _ = std::fs::remove_file(&path);
    assert!(matches!(
        cart.expect("loads as mapper 1").mapper_kind,
        super::MapperKind::Mmc1
    ));

    // A clean header still honours flags 7.
    let path = ines_image(1, 0x40, [0; 4]);
    let cart = super::Cartridge::load(path.to_str().unwrap());
    let _ = std::fs::remove_file(&path);
    assert!(cart.is_err(), "mapper 65 is unsupported");
}

#[test]
fn mmc1_ignores_the_second_write_of_a_read_modify_write() {
    let mut cart = make_cart(1, 8, 1, true);
    mmc1_write_register(&mut cart, 0xe000, 2);
    assert_eq!(cart.cpu_read(0x8000), 2);

    // First write of an RMW (the old value, bit 7 set) resets the shift
    // register and control; the second (new value) must be dropped.
    cart.cpu_write(0x8000, 0x80);
    cart.cpu_write_consecutive(0x8000, 0x01);
    // A clean 5-write sequence still works, proving the shift register
    // did not pick up the stray bit.
    mmc1_write_register(&mut cart, 0xe000, 5);
    assert_eq!(cart.cpu_read(0x8000), 5);

    // Other mappers accept the second write.
    let mut uxrom = make_cart(2, 4, 0, false);
    uxrom.cpu_write(0x8000, 1);
    uxrom.cpu_write_consecutive(0x8000, 2);
    assert_eq!(uxrom.cpu_read(0x8000), 2);
}

#[test]
fn mmc1_512k_surom_uses_chr_bit_4_as_outer_prg_bank() {
    let mut cart = make_cart(1, 32, 0, false); // 512 KiB PRG
    assert_eq!(cart.cpu_read(0xc000), 15); // last bank of the low half
    mmc1_write_register(&mut cart, 0xe000, 3);
    assert_eq!(cart.cpu_read(0x8000), 3);

    mmc1_write_register(&mut cart, 0xa000, 0x10); // outer bank -> upper half
    assert_eq!(cart.cpu_read(0x8000), 19);
    assert_eq!(cart.cpu_read(0xc000), 31);
}

#[test]
fn color_dreams_selects_prg_and_chr_from_one_register() {
    let mut cart = make_cart(11, 4, 4, false); // 2 x 32K PRG (16K units: 4)
    cart.cpu_write(0x8000, 0x21); // PRG 1, CHR 2
    assert_eq!(cart.cpu_read(0x8000), 2); // 32K bank 1 starts at 16K unit 2
    assert_eq!(cart.chr_read(0x0000), 2);
}

#[test]
fn nina03_registers_decode_in_the_4100_window() {
    let mut cart = make_cart(79, 4, 4, false);
    cart.cpu_write(0x4100, 0x0a); // PRG bank 1, CHR 2
    assert_eq!(cart.cpu_read(0x8000), 2);
    assert_eq!(cart.chr_read(0), 2);
    cart.cpu_write(0x4000, 0x00); // outside the window: ignored
    cart.cpu_write(0x4200, 0x00); // bit 8 clear: ignored
    assert_eq!(cart.chr_read(0), 2);
}

#[test]
fn camerica_fixes_last_bank_and_switches_first() {
    let mut cart = make_cart(71, 8, 0, false);
    assert_eq!(cart.cpu_read(0xc000), 7);
    cart.cpu_write(0xc000, 3);
    assert_eq!(cart.cpu_read(0x8000), 3);
    assert_eq!(cart.cpu_read(0xc000), 7);
    cart.cpu_write(0x9000, 0x10);
    assert_eq!(cart.mirroring, super::Mirroring::OneScreenUpper);
}

#[test]
fn uxrom_180_fixes_the_first_bank() {
    let mut cart = make_cart(180, 4, 0, false);
    cart.cpu_write(0x8000, 2);
    assert_eq!(cart.cpu_read(0x8000), 0);
    assert_eq!(cart.cpu_read(0xc000), 2);
}

#[test]
fn mapper_87_and_140_use_registers_in_the_prg_ram_window() {
    let mut cart = make_cart(87, 2, 4, false);
    cart.cpu_write(0x6000, 0x01); // bits swapped: CHR bank 2
    assert_eq!(cart.chr_read(0), 2);

    let mut cart = make_cart(140, 4, 4, false);
    cart.cpu_write(0x6000, 0x13); // PRG 1, CHR 3
    assert_eq!(cart.cpu_read(0x8000), 2);
    assert_eq!(cart.chr_read(0), 3);
}

#[test]
fn namco_108_has_no_irq_or_mirroring_registers() {
    let mut cart = make_cart(206, 8, 8, true);
    cart.cpu_write(0x8000, 6);
    cart.cpu_write(0x8001, 0x02);
    assert_eq!(cart.cpu_read(0x8000), 1); // 8K bank 2 lives in 16K unit 1
    cart.cpu_write(0xa000, 1); // MMC3 mirroring register: ignored
    assert!(cart.mirroring_vertical);
    cart.cpu_write(0xc000, 0);
    cart.cpu_write(0xc001, 0);
    cart.cpu_write(0xe001, 0);
    for _ in 0..4 {
        cart.clock_scanline();
    }
    assert!(!cart.irq_pending());
}

#[test]
fn txsrom_takes_nametable_page_from_chr_bank_bit_7() {
    let mut cart = make_cart(118, 8, 8, false);
    cart.cpu_write(0x8000, 0); // select R0
    cart.cpu_write(0x8001, 0x80); // bit 7 => page 1 for $2000/$2400
    assert_eq!(cart.nametable_ciram_page(0), Some(1));
    assert_eq!(cart.nametable_ciram_page(1), Some(1));
    assert_eq!(cart.nametable_ciram_page(2), Some(0));
}

fn mmc5_set(cart: &mut super::Cartridge, mode: u8, regs: [u8; 4]) {
    cart.cpu_write(0x5100, mode);
    for (i, reg) in regs.iter().enumerate() {
        cart.cpu_write(0x5114 + i as u16, *reg);
    }
}

/// 256 KiB PRG = 32 x 8 KiB banks; the helper fills each 16 KiB unit with
/// its own number, so 8 KiB bank n reads as n / 2.
fn mmc5_cart() -> super::Cartridge {
    make_cart(5, 16, 0, false)
}

#[test]
fn mmc5_prg_mode_0_maps_32k_from_5117_and_is_always_rom() {
    let mut cart = mmc5_cart();
    // Bit 7 clear on $5117 must NOT turn the window into RAM.
    mmc5_set(&mut cart, 0, [0, 0, 0, 0x0c]); // 32K bank 3 => 8K banks 12..15
    assert_eq!(cart.cpu_read(0x8000), 6);
    assert_eq!(cart.cpu_read(0xa000), 6);
    assert_eq!(cart.cpu_read(0xc000), 7);
    assert_eq!(cart.cpu_read(0xe000), 7);
}

#[test]
fn mmc5_prg_mode_1_maps_two_16k_halves() {
    let mut cart = mmc5_cart();
    mmc5_set(&mut cart, 1, [0, 0x84, 0, 0x0a]); // $8000: 8K bank 4 (ROM); $C000: 8K bank 10
    assert_eq!(cart.cpu_read(0x8000), 2);
    assert_eq!(cart.cpu_read(0xa000), 2);
    assert_eq!(cart.cpu_read(0xc000), 5);
    assert_eq!(cart.cpu_read(0xe000), 5);
}

#[test]
fn mmc5_prg_mode_2_maps_16k_then_two_8k() {
    let mut cart = mmc5_cart();
    mmc5_set(&mut cart, 2, [0, 0x84, 0x8b, 0x1f]); // 16K@4 ; $C000: bank 11 ; $E000: last
    assert_eq!(cart.cpu_read(0x8000), 2);
    assert_eq!(cart.cpu_read(0xa000), 2);
    assert_eq!(cart.cpu_read(0xc000), 5); // 8K bank 11 => unit 5
    assert_eq!(cart.cpu_read(0xe000), 15); // 8K bank 31 => unit 15, not bank 0
}

#[test]
fn mmc5_prg_mode_3_maps_four_8k_banks_and_5117_is_rom() {
    let mut cart = mmc5_cart();
    mmc5_set(&mut cart, 3, [0x82, 0x84, 0x86, 0x08]);
    assert_eq!(cart.cpu_read(0x8000), 1);
    assert_eq!(cart.cpu_read(0xa000), 2);
    assert_eq!(cart.cpu_read(0xc000), 3);
    assert_eq!(cart.cpu_read(0xe000), 4); // bit 7 clear on $5117 still ROM
}

/// 128 KiB CHR = 16 x 8 KiB; each 8 KiB unit is filled with its number.
fn mmc5_chr_cart(mode: u8) -> super::Cartridge {
    let mut cart = make_cart(5, 4, 16, false);
    cart.cpu_write(0x5101, mode);
    cart
}

#[test]
fn mmc5_chr_mode_0_uses_5127_for_the_sprite_set() {
    let mut cart = mmc5_chr_cart(0);
    cart.cpu_write(0x5127, 2); // 8 KiB unit 2
    assert_eq!(cart.chr_read(0x0000), 2);
    assert_eq!(cart.chr_read(0x1fff), 2);
}

#[test]
fn mmc5_chr_mode_1_sprite_set_uses_5123_and_5127() {
    let mut cart = mmc5_chr_cart(1);
    cart.cpu_write(0x5123, 2); // 4 KiB unit 2 => 8 KiB unit 1
    cart.cpu_write(0x5127, 6); // 4 KiB unit 6 => 8 KiB unit 3
    assert_eq!(cart.chr_read(0x0000), 1);
    assert_eq!(cart.chr_read(0x1000), 3);
}

/// Background fetch with 8x16 sprites enabled (separate register set).
fn bg(cart: &super::Cartridge, addr: u16) -> u8 {
    cart.bg_chr_read(addr, 0, 0, true, (0, 0))
}

#[test]
fn mmc5_background_set_in_4k_mode_uses_512b_for_both_tables() {
    let mut cart = mmc5_chr_cart(1);
    cart.cpu_write(0x512b, 6); // 4 KiB unit 6 => 8 KiB unit 3
    assert_eq!(bg(&cart, 0x0000), 3);
    assert_eq!(bg(&cart, 0x1000), 3);
}

#[test]
fn mmc5_background_set_in_2k_mode_repeats_across_both_tables() {
    let mut cart = mmc5_chr_cart(2);
    cart.cpu_write(0x5129, 4); // 2 KiB unit 4 => 8 KiB unit 1
    cart.cpu_write(0x512b, 8); // 2 KiB unit 8 => 8 KiB unit 2
    assert_eq!(bg(&cart, 0x0000), 1);
    assert_eq!(bg(&cart, 0x0800), 2);
    assert_eq!(bg(&cart, 0x1000), 1);
    assert_eq!(bg(&cart, 0x1800), 2);
}

#[test]
fn mmc5_background_set_in_8k_mode_uses_512b() {
    let mut cart = mmc5_chr_cart(0);
    cart.cpu_write(0x512b, 5);
    assert_eq!(bg(&cart, 0x0000), 5);
}

#[test]
fn mmc5_background_set_in_1k_mode_cycles_5128_to_512b() {
    let mut cart = mmc5_chr_cart(3);
    for (i, bank) in [0u8, 8, 16, 24].iter().enumerate() {
        cart.cpu_write(0x5128 + i as u16, *bank); // 1 KiB banks => 8 KiB units 0..3
    }
    assert_eq!(bg(&cart, 0x0000), 0);
    assert_eq!(bg(&cart, 0x0400), 1);
    assert_eq!(bg(&cart, 0x0800), 2);
    assert_eq!(bg(&cart, 0x0c00), 3);
    assert_eq!(bg(&cart, 0x1400), 1); // $1000 table repeats the same four
}

// ---- header handling -------------------------------------------------

use super::test_support::{load_image, raw_ines, unique_path};

#[test]
fn four_screen_flag_selects_four_screen_mirroring_and_survives_mapper_writes() {
    // Mapper 4 (flags6 high nibble) with the four-screen bit set, as on
    // DRROM-style boards. MMC3's $A000 mirroring register must not win.
    let mut cart = load_image(&raw_ines(2, 1, 0x48, 0)).unwrap();
    assert_eq!(cart.mirroring, super::Mirroring::FourScreen);

    cart.cpu_write(0xa000, 1);
    assert_eq!(cart.mirroring, super::Mirroring::FourScreen);
}

#[test]
fn nes2_exponent_notation_sizes_are_rejected() {
    let mut data = raw_ines(1, 1, 0, 0x08);
    data[9] = 0x0f; // PRG size nibble 0xF = exponent-multiplier form
    assert!(load_image(&data).is_err());
}

#[test]
fn trainer_is_loaded_at_7000() {
    let cart = load_image(&raw_ines(1, 1, 0x04, 0)).unwrap();
    assert_eq!(cart.cpu_read(0x7000), 1);
    assert_eq!(cart.cpu_read(0x7001), 2);
    assert_eq!(cart.cpu_read(0x71ff), ((511 % 251) + 1) as u8);
}

#[test]
fn battery_file_is_sized_from_the_header_not_the_64k_window() {
    // iNES 1.0 byte 8 = number of 8 KiB PRG RAM units.
    let mut data = raw_ines(1, 1, 0x02, 0);
    data[8] = 4;
    let path = unique_path();
    std::fs::write(&path, &data).unwrap();
    let cart = super::Cartridge::load(path.to_str().unwrap()).unwrap();
    cart.save_battery_ram().unwrap();
    let len = std::fs::metadata(path.with_extension("sav")).unwrap().len();
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("sav"));
    assert_eq!(len, 4 * 8192);

    // No PRG RAM size in the header means the usual 8 KiB.
    let cart = load_image(&raw_ines(1, 1, 0x02, 0)).unwrap();
    assert_eq!(cart.save_size, 8192);
}

// ---- MMC5 ------------------------------------------------------------

#[test]
fn mmc5_status_register_reports_irq_pending_in_bit_7_and_in_frame_in_bit_6() {
    let mut cart = mmc5_cart();
    cart.cpu_write(0x5203, 2); // IRQ on scanline 2
    cart.cpu_write(0x5204, 0x80); // enable

    cart.clock_mmc5_scanline(0, true);
    assert_eq!(cart.cpu_read(0x5204), 0x40, "in frame, nothing pending yet");

    cart.clock_mmc5_scanline(1, true);
    cart.clock_mmc5_scanline(2, true);
    assert_eq!(
        cart.cpu_read(0x5204),
        0xc0,
        "pending (bit 7) + in frame (bit 6)"
    );
}

// ---- MMC3 index math -------------------------------------------------

/// The slot-by-slot index helpers must behave exactly like the old
/// table-building versions in every PRG/CHR mode.
#[test]
fn mmc3_prg_and_chr_banking_in_both_modes() {
    // 128 KiB PRG (16 x 8 KiB), 64 KiB CHR (64 x 1 KiB); each 16 KiB PRG unit
    // reads as its unit number, each 8 KiB CHR unit as its unit number.
    let mut cart = make_cart(4, 8, 8, false);
    let prg = |c: &super::Cartridge, a: u16| c.cpu_read(a);
    let reg = |c: &mut super::Cartridge, r: u8, v: u8, mode: u8| {
        c.cpu_write(0x8000, r | mode);
        c.cpu_write(0x8001, v);
    };

    // PRG mode 0: R6 @ $8000, R7 @ $A000, (-2) @ $C000, (-1) @ $E000.
    reg(&mut cart, 6, 2, 0); // 8K bank 2 => unit 1
    reg(&mut cart, 7, 5, 0); // 8K bank 5 => unit 2
    assert_eq!(prg(&cart, 0x8000), 1);
    assert_eq!(prg(&cart, 0xa000), 2);
    assert_eq!(prg(&cart, 0xc000), 7); // 8K bank 14 => unit 7
    assert_eq!(prg(&cart, 0xe000), 7); // 8K bank 15 => unit 7

    // PRG mode 1 swaps $8000 and $C000.
    reg(&mut cart, 6, 2, 0x40);
    assert_eq!(prg(&cart, 0x8000), 7);
    assert_eq!(prg(&cart, 0xc000), 1);
    assert_eq!(prg(&cart, 0xa000), 2);

    // CHR: R0 (2 KiB) @ $0000, R2 (1 KiB) @ $1000 without inversion...
    cart.cpu_write(0x8000, 0);
    cart.cpu_write(0x8001, 8);
    reg(&mut cart, 2, 17, 0);
    assert_eq!(cart.chr_read(0x0000), 1); // 1 KiB bank 8 => unit 1
    assert_eq!(cart.chr_read(0x0400), 1); // bank 9 => unit 1
    assert_eq!(cart.chr_read(0x1000), 2); // bank 17 => unit 2

    // ...and swapped with CHR inversion.
    cart.cpu_write(0x8000, 0x80);
    assert_eq!(cart.chr_read(0x1000), 1);
    assert_eq!(cart.chr_read(0x1400), 1);
    assert_eq!(cart.chr_read(0x0000), 2);
}

// ---- mapper 34 (BNROM / NINA-001) ------------------------------------

/// 128 KiB BNROM image (four 32 KiB banks) in NES 2.0 form with the
/// given submapper. Bank 0 starts with 0x01 at $8000 so a write of 2
/// there is changed by a bus conflict; offset $100 of every bank holds
/// 0x10 + bank number.
fn bnrom_image(submapper: u8) -> Vec<u8> {
    let mut data = raw_ines(8, 0, 0x20, 0x28);
    data[8] = submapper << 4;
    data[16] = 0x01;
    for bank in 0..4usize {
        data[16 + bank * 0x8000 + 0x100] = 0x10 + bank as u8;
    }
    data
}

#[test]
fn mapper_34_submapper_selects_the_board() {
    use super::MapperKind;
    let cart = load_image(&bnrom_image(2)).unwrap();
    assert!(matches!(cart.mapper_kind, MapperKind::Bnrom));
    let cart = load_image(&bnrom_image(1)).unwrap();
    assert!(matches!(cart.mapper_kind, MapperKind::Nina001));
    // Without a submapper CHR RAM still means BNROM.
    let cart = load_image(&bnrom_image(0)).unwrap();
    assert!(matches!(cart.mapper_kind, MapperKind::Bnrom));
}

#[test]
fn bnrom_submapper_2_models_bus_conflicts() {
    let mut cart = load_image(&bnrom_image(2)).unwrap();
    cart.cpu_write(0x8000, 2); // 2 & rom(0x01) = 0
    assert_eq!(cart.cpu_read(0x8100), 0x10);

    // The conflict-free default lets the written value win.
    let mut cart = load_image(&bnrom_image(0)).unwrap();
    cart.cpu_write(0x8000, 2);
    assert_eq!(cart.cpu_read(0x8100), 0x12);
}

// ---- mapper 69 (Sunsoft FME-7) ---------------------------------------

fn fme7(cart: &mut super::Cartridge, command: u8, value: u8) {
    cart.cpu_write(0x8000, command);
    cart.cpu_write(0xa000, value);
}

#[test]
fn fme7_banks_prg_chr_and_mirroring() {
    // 16 x 8 KiB PRG (each 16 KiB unit reads as its number), 8 x 8 KiB CHR.
    let mut cart = make_cart(69, 8, 8, false);
    fme7(&mut cart, 9, 4);
    fme7(&mut cart, 10, 7);
    fme7(&mut cart, 11, 2);
    assert_eq!(cart.cpu_read(0x8000), 2);
    assert_eq!(cart.cpu_read(0xa000), 3);
    assert_eq!(cart.cpu_read(0xc000), 1);
    assert_eq!(cart.cpu_read(0xe000), 7, "last bank is fixed");

    fme7(&mut cart, 3, 24); // 1 KiB bank 24 => 8 KiB unit 3
    assert_eq!(cart.chr_read(0x0c00), 3);
    assert_eq!(cart.chr_read(0x0800), 0);

    fme7(&mut cart, 12, 1);
    assert_eq!(cart.mirroring, super::Mirroring::Horizontal);
    fme7(&mut cart, 12, 0);
    assert_eq!(cart.mirroring, super::Mirroring::Vertical);
    fme7(&mut cart, 12, 3);
    assert_eq!(cart.mirroring, super::Mirroring::OneScreenUpper);
}

#[test]
fn fme7_6000_window_switches_between_rom_and_ram() {
    let mut cart = make_cart(69, 8, 8, false);
    fme7(&mut cart, 8, 6); // ROM bank 6 => unit 3
    assert_eq!(cart.cpu_read(0x6000), 3);
    cart.cpu_write(0x6000, 0x5a);
    assert_eq!(cart.cpu_read(0x6000), 3, "ROM ignores writes");

    fme7(&mut cart, 8, 0xc0); // RAM selected and enabled
    cart.cpu_write(0x6000, 0x5a);
    assert_eq!(cart.cpu_read(0x6000), 0x5a);

    fme7(&mut cart, 8, 0x40); // RAM selected but disabled
    assert_eq!(cart.cpu_read(0x6000), 0);
    cart.cpu_write(0x6000, 0x11);
    fme7(&mut cart, 8, 0xc0);
    assert_eq!(cart.cpu_read(0x6000), 0x5a);
}

#[test]
fn fme7_irq_fires_on_counter_wrap_and_is_acknowledged() {
    let mut cart = make_cart(69, 8, 8, false);
    fme7(&mut cart, 14, 2);
    fme7(&mut cart, 15, 0);
    fme7(&mut cart, 13, 0x81); // IRQ + counter enabled

    cart.clock_cpu(2);
    assert!(!cart.irq_pending(), "counter reached 0 but has not wrapped");
    cart.clock_cpu(1);
    assert!(cart.irq_pending());

    fme7(&mut cart, 13, 0x81); // any write to $D acknowledges
    assert!(!cart.irq_pending());

    // A disabled counter does not run.
    fme7(&mut cart, 14, 0);
    fme7(&mut cart, 13, 0x01);
    cart.clock_cpu(10);
    assert!(!cart.irq_pending());
}

// ---- mapper 28 (Action 53) -------------------------------------------

fn action53(cart: &mut super::Cartridge, register: u8, value: u8) {
    cart.cpu_write(0x5000, register);
    cart.cpu_write(0x8000, value);
}

#[test]
fn action53_powers_on_with_the_last_bank_at_c000() {
    // 16 x 16 KiB = 256 KiB.
    let cart = make_cart(28, 16, 0, false);
    assert_eq!(cart.cpu_read(0xc000), 15);
}

#[test]
fn action53_prg_modes_and_outer_banks() {
    let mut cart = make_cart(28, 16, 0, false);

    // UNROM-like: 256 KiB game, $C000 fixed to its last bank.
    action53(&mut cart, 0x80, 0x3c);
    action53(&mut cart, 0x01, 5);
    assert_eq!(cart.cpu_read(0x8000), 5);
    assert_eq!(cart.cpu_read(0xc000), 15);

    // 32 KiB mode: inner bank 3 => 16 KiB banks 6 and 7.
    action53(&mut cart, 0x80, 0x30);
    action53(&mut cart, 0x01, 3);
    assert_eq!(cart.cpu_read(0x8000), 6);
    assert_eq!(cart.cpu_read(0xc000), 7);

    // $8000 fixed to the first bank, $C000 switchable.
    action53(&mut cart, 0x80, 0x38);
    action53(&mut cart, 0x81, 0);
    action53(&mut cart, 0x01, 9);
    assert_eq!(cart.cpu_read(0x8000), 0);
    assert_eq!(cart.cpu_read(0xc000), 9);

    // 32 KiB games selected by the outer bank register.
    action53(&mut cart, 0x80, 0x00);
    action53(&mut cart, 0x81, 3);
    assert_eq!(cart.cpu_read(0x8000), 6);
    assert_eq!(cart.cpu_read(0xc000), 7);
}

#[test]
fn action53_chr_ram_banks_and_mirroring() {
    let mut cart = make_cart(28, 16, 0, false);
    action53(&mut cart, 0x00, 1);
    cart.chr_write(0x0000, 0xaa);
    action53(&mut cart, 0x00, 2);
    assert_eq!(cart.chr_read(0x0000), 0, "bank 2 is a different 8 KiB");
    action53(&mut cart, 0x00, 1);
    assert_eq!(cart.chr_read(0x0000), 0xaa);

    action53(&mut cart, 0x80, 0x32);
    assert_eq!(cart.mirroring, super::Mirroring::Vertical);
    action53(&mut cart, 0x80, 0x33);
    assert_eq!(cart.mirroring, super::Mirroring::Horizontal);

    // One-screen: bit 4 of CHR/inner PRG writes picks the page.
    action53(&mut cart, 0x80, 0x30);
    assert_eq!(cart.mirroring, super::Mirroring::OneScreenLower);
    action53(&mut cart, 0x00, 0x11);
    assert_eq!(cart.mirroring, super::Mirroring::OneScreenUpper);
}

/// The NESdev wiki's reference formula ("Action 53 mapper / Reference
/// implementations") for the 16 KiB PRG bank on A20-A14. `a14` is CPU
/// A14, `mode`/`outer`/`inner` the last values written to `$80`/`$81`/`$01`.
fn action53_reference_bank(a14: usize, mode: u8, outer: u8, inner: u8) -> usize {
    let outer_bank = (outer as usize) << 1;
    let mut bank_mode = (mode as usize & 0x3f) >> 2;
    let mut current = inner as usize & 0x0f;
    if (bank_mode ^ a14) & 3 == 2 {
        bank_mode = 0; // inside the fixed bank of an UNROM mode
    }
    if bank_mode & 2 == 0 {
        current = (current << 1) | a14; // 32 KiB mode
    }
    let mask = (2usize << ((bank_mode >> 2) & 3)) - 1;
    (current & mask) | (outer_bank & !mask)
}

#[test]
fn action53_prg_banking_matches_the_reference_formula_in_every_mode() {
    // 128 x 16 KiB = 2 MiB, each bank filled with its own number.
    let mut cart = make_cart(28, 128, 0, false);
    for mode in 0..0x40u8 {
        for outer in [0x00u8, 0x01, 0x02, 0x03, 0x07, 0x2a, 0x3c, 0x3f, 0x55, 0xff] {
            action53(&mut cart, 0x80, mode);
            action53(&mut cart, 0x81, outer);
            for inner in 0..16u8 {
                action53(&mut cart, 0x01, inner);
                for (a14, addrs) in [(0usize, [0x8000u16, 0xbfff]), (1, [0xc000, 0xffff])] {
                    let expected = (action53_reference_bank(a14, mode, outer, inner) % 128) as u8;
                    for addr in addrs {
                        assert_eq!(
                            cart.cpu_read(addr),
                            expected,
                            "mode {mode:#04x} outer {outer:#04x} inner {inner} addr {addr:#06x}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn action53_fixed_bank_takes_every_outer_bank_bit() {
    let mut cart = make_cart(28, 16, 0, false);

    // 128 KiB game, UNROM #2 style: the fixed $C000 bank is 16 KiB
    // bank 1, 3, 5 or 7 depending on the outer bank register.
    action53(&mut cart, 0x80, 0x2c);
    for (outer, bank) in [(0u8, 1u8), (1, 3), (2, 5), (3, 7)] {
        action53(&mut cart, 0x81, outer);
        assert_eq!(cart.cpu_read(0xc000), bank, "outer {outer}");
    }

    // The switchable half stays inside the game's 128 KiB.
    action53(&mut cart, 0x81, 3);
    action53(&mut cart, 0x01, 1);
    assert_eq!(cart.cpu_read(0x8000), 1);

    // UNROM #180 style: $8000 fixed to bank 0, 2, 4 or 6.
    action53(&mut cart, 0x80, 0x28);
    for (outer, bank) in [(0u8, 0u8), (1, 2), (2, 4), (3, 6)] {
        action53(&mut cart, 0x81, outer);
        assert_eq!(cart.cpu_read(0x8000), bank, "outer {outer}");
    }
}

#[test]
fn action53_register_select_decodes_bits_7_and_0_anywhere_in_5000_to_5fff() {
    let mut cart = make_cart(28, 16, 0, false);

    // Bits 6-1 of the select value are ignored, and any address in
    // $5000-$5FFF will do.
    cart.cpu_write(0x5fff, 0x7f); // register $01
    cart.cpu_write(0x8000, 3);
    assert_eq!(cart.cpu_read(0x8000), 3, "inner bank");

    cart.cpu_write(0x5123, 0x7e); // register $00 (CHR)
    cart.cpu_write(0x8000, 2);
    assert_eq!(cart.cpu_read(0x8000), 3, "CHR write must not move PRG");

    // Writes below $5000 are not a register select.
    cart.cpu_write(0x5000, 0x01);
    cart.cpu_write(0x4fff, 0x80);
    cart.cpu_write(0x8000, 5);
    assert_eq!(cart.cpu_read(0x8000), 5, "$4FFF must not have selected $80");

    // Bit 7 chooses the supervisor registers: $81 here, whose value
    // reaches PRG A22-A15 at once.
    cart.cpu_write(0x5000, 0xff);
    cart.cpu_write(0x8000, 0x00);
    action53(&mut cart, 0x80, 0x00);
    assert_eq!(cart.cpu_read(0x8000), 0, "outer bank 0, 32 KiB game");
    assert_eq!(cart.cpu_read(0xc000), 1);
}

#[test]
fn action53_has_no_bus_conflicts() {
    // Bank 0 is mapped at $8000 at power-on and its ROM byte is 0;
    // a bus-conflict board would AND the written 5 with it.
    let mut cart = make_cart(28, 16, 0, false);
    assert_eq!(cart.cpu_read(0x8000), 0);
    cart.cpu_write(0x5000, 0x01);
    cart.cpu_write(0x8000, 5);
    assert_eq!(cart.cpu_read(0x8000), 5);
}

#[test]
fn action53_d4_picks_the_one_screen_page_only_in_one_screen_modes() {
    let mut cart = make_cart(28, 16, 0, false);

    // Mirroring mode 0: D4 of a write to $00 or $01 sets mode bit 0.
    action53(&mut cart, 0x80, 0x30);
    assert_eq!(cart.mirroring, super::Mirroring::OneScreenLower);
    action53(&mut cart, 0x01, 0x10);
    assert_eq!(cart.mirroring, super::Mirroring::OneScreenUpper);
    action53(&mut cart, 0x00, 0x00);
    assert_eq!(cart.mirroring, super::Mirroring::OneScreenLower);

    // Bit 0 of $80 is the third place the page can be written.
    action53(&mut cart, 0x80, 0x31);
    assert_eq!(cart.mirroring, super::Mirroring::OneScreenUpper);

    // Vertical and horizontal ignore D4.
    for (mode, expected) in [
        (0x32u8, super::Mirroring::Vertical),
        (0x33, super::Mirroring::Horizontal),
    ] {
        action53(&mut cart, 0x80, mode);
        action53(&mut cart, 0x01, 0x10);
        action53(&mut cart, 0x00, 0x10);
        assert_eq!(cart.mirroring, expected, "mode {mode:#04x}");
        action53(&mut cart, 0x01, 0x00);
        action53(&mut cart, 0x00, 0x00);
        assert_eq!(cart.mirroring, expected, "mode {mode:#04x}");
    }
}

#[test]
fn action53_has_four_distinct_chr_ram_banks_even_if_the_header_says_8k() {
    // NES 2.0 header (flags 7 = $18) whose CHR RAM size byte says 8 KiB.
    let mut image = super::test_support::raw_ines(2, 0, 0xc0, 0x18);
    image[11] = 7; // 64 << 7 = 8192 bytes
    let mut cart = super::test_support::load_image(&image).unwrap();

    for bank in 0..4u8 {
        action53(&mut cart, 0x00, bank);
        cart.chr_write(0x0000, 0xa0 + bank);
        cart.chr_write(0x1fff, 0xb0 + bank);
    }
    for bank in 0..4u8 {
        action53(&mut cart, 0x00, bank);
        assert_eq!(cart.chr_read(0x0000), 0xa0 + bank, "bank {bank}");
        assert_eq!(cart.chr_read(0x1fff), 0xb0 + bank, "bank {bank}");
    }
    // Only D1-D0 select the CHR bank.
    action53(&mut cart, 0x00, 0x05);
    assert_eq!(cart.chr_read(0x0000), 0xa1);
}

// ---- mapper-agnostic robustness --------------------------------------

/// Small deterministic generator so the sweep below is repeatable.
struct XorShift(u32);

impl XorShift {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
}

/// Whatever the board and however trimmed or oddly sized the dump, the
/// CPU and PPU sides of every supported mapper must never panic, no
/// matter what a game (or a runaway program) writes to the bus.
#[test]
fn every_supported_mapper_survives_odd_rom_sizes_and_hostile_writes() {
    for &(mapper, name) in super::SUPPORTED_MAPPERS {
        for prg_units in [1u8, 2, 3, 4, 8, 16] {
            for chr_units in [0u8, 1, 2, 3, 8] {
                let mut cart = make_cart(mapper as u8, prg_units, chr_units, false);
                let mut rng = XorShift(0x9e37_79b9 ^ (mapper as u32) << 8 ^ prg_units as u32);
                for round in 0..400 {
                    // Register writes anywhere a board might decode them.
                    let addr = match rng.next() % 4 {
                        0 => 0x4100 + (rng.next() % 0x1f00) as u16,
                        1 => 0x6000 + (rng.next() % 0x2000) as u16,
                        _ => 0x8000 + (rng.next() % 0x8000) as u16,
                    };
                    let value = rng.next() as u8;
                    cart.cpu_write(addr, value);
                    if round % 3 == 0 {
                        cart.cpu_write_consecutive(addr, value);
                    }

                    for _ in 0..16 {
                        let read = 0x4020 + (rng.next() % 0xbfe0) as u16;
                        let _ = cart.cpu_read(read);
                        let _ = cart.cpu_read_mut(read);
                    }
                    for _ in 0..16 {
                        let chr_addr = (rng.next() % 0x2000) as u16;
                        let _ = cart.chr_read(chr_addr);
                        let _ = cart.chr_io_read(chr_addr);
                        let _ = cart.sprite_chr_read(chr_addr);
                        cart.chr_write(chr_addr, rng.next() as u8);
                        cart.chr_io_write(chr_addr, rng.next() as u8);
                    }
                    cart.clock_scanline();
                    cart.clock_cpu(1 + rng.next() % 200);
                    let _ = cart.irq_pending();
                }
                // Mirroring must always resolve to something the PPU knows.
                let _ = (name, cart.mirroring);
            }
        }
    }
}

/// PPU pattern-table addresses past $1FFF (a buggy caller) are folded
/// into range instead of indexing past the end of CHR.
#[test]
fn chr_addresses_are_masked_to_the_pattern_table_range() {
    for mapper in [0u8, 3, 66, 69] {
        let cart = make_cart(mapper, 4, 4, false);
        assert_eq!(cart.chr_read(0x2000), cart.chr_read(0x0000));
        assert_eq!(cart.chr_io_read(0xffff), cart.chr_io_read(0x1fff));
    }
}

#[test]
fn unsupported_mapper_error_names_the_mapper_and_lists_supported_ones() {
    let mut data = raw_ines(2, 1, 0xf0, 0xf0); // mapper 255
    data[8] = 0;
    let error = load_image(&data)
        .err()
        .expect("mapper 255 is not supported");
    assert!(error.starts_with("Unsupported mapper 255"), "{error}");
    assert!(error.contains("34") && error.contains("69"), "{error}");
}

// ---- header parsing ---------------------------------------------------

#[test]
fn header_parses_ines_and_nes2_fields() {
    use super::header::RomHeader;

    let ines = RomHeader::parse(&raw_ines(2, 1, 0x23, 0x00)).unwrap();
    assert_eq!(ines.mapper, 2);
    assert!(ines.vertical && ines.battery && !ines.trainer);
    assert_eq!((ines.prg_size(), ines.chr_size()), (0x8000, 0x2000));
    assert_eq!(ines.save_size, 8192);

    // NES 2.0: mapper 0x122 (bits 8-11 in byte 8), submapper 2, CHR RAM 8 KiB.
    let mut nes2 = raw_ines(1, 0, 0x20, 0x28);
    nes2[8] = 0x21; // submapper 2, mapper bits 8-11 = 1
    nes2[11] = 0x07; // 64 << 7 = 8 KiB
    let header = RomHeader::parse(&nes2).unwrap();
    assert_eq!(header.mapper, 0x122);
    assert_eq!(header.submapper, 2);
    assert_eq!(header.chr_ram_size, 8192);

    assert!(RomHeader::parse(b"NOPE").is_err());
    assert!(RomHeader::parse(&raw_ines(0, 1, 0, 0)).is_err());
}

// ---- mapper 34 board detection ---------------------------------------

/// 128 KiB mapper-34 image whose 32 KiB PRG banks start with their bank
/// number + 1, with `chr_units` 8 KiB CHR units (unit n filled with n).
fn mapper_34_image(chr_units: u8, submapper: u8) -> Vec<u8> {
    let nes2 = submapper != 0;
    // Mapper 34 = 0x22: low nibble in flags 6, high nibble in flags 7.
    let mut data = raw_ines(8, chr_units, 0x20, 0x20 | if nes2 { 0x08 } else { 0x00 });
    data[8] = submapper << 4;
    for bank in 0..4usize {
        data[16 + bank * 0x8000] = bank as u8 + 1;
    }
    let chr_start = 16 + 8 * 0x4000;
    for unit in 0..chr_units as usize {
        data[chr_start + unit * 0x2000..chr_start + (unit + 1) * 0x2000].fill(unit as u8);
    }
    data
}

#[test]
fn bnrom_with_a_single_8k_chr_rom_is_not_mistaken_for_nina_001() {
    use super::MapperKind;
    let mut cart = load_image(&mapper_34_image(1, 0)).unwrap();
    assert!(matches!(cart.mapper_kind, MapperKind::Bnrom));
    assert_eq!(cart.cpu_read(0x8000), 1);
    cart.cpu_write(0x8000, 3);
    assert_eq!(cart.cpu_read(0x8000), 4);
    // The CHR ROM stays readable and fixed.
    assert_eq!(cart.chr_read(0x0123), 0);
}

#[test]
fn banked_chr_rom_over_8k_selects_nina_001() {
    use super::MapperKind;
    let mut cart = load_image(&mapper_34_image(4, 0)).unwrap();
    assert!(matches!(cart.mapper_kind, MapperKind::Nina001));
    // Registers live in the $6000 window.
    cart.cpu_write(0x7ffd, 2);
    assert_eq!(cart.cpu_read(0x8000), 3);
    cart.cpu_write(0x7ffe, 3); // 4 KiB bank 3 = second half of unit 1
    cart.cpu_write(0x7fff, 4); // 4 KiB bank 4 = first half of unit 2
    assert_eq!(cart.chr_read(0x0000), 1);
    assert_eq!(cart.chr_read(0x1000), 2);
}

#[test]
fn nina_001_without_a_submapper_also_honours_the_bnrom_register() {
    // iNES 1.0: both register sets decode (the wiki calls this safe).
    let mut cart = load_image(&mapper_34_image(4, 0)).unwrap();
    cart.cpu_write(0x8000, 2);
    assert_eq!(cart.cpu_read(0x8000), 3);
    cart.cpu_write(0xffff, 1);
    assert_eq!(cart.cpu_read(0x8000), 2);
}

#[test]
fn nina_001_submapper_1_ignores_writes_to_8000() {
    let mut cart = load_image(&mapper_34_image(4, 1)).unwrap();
    cart.cpu_write(0x8000, 2);
    assert_eq!(cart.cpu_read(0x8000), 1);
    cart.cpu_write(0x7ffd, 2);
    assert_eq!(cart.cpu_read(0x8000), 3);
}

#[test]
fn nina_001_registers_overlay_prg_ram_and_read_back() {
    let mut cart = load_image(&mapper_34_image(4, 1)).unwrap();
    for (addr, value) in [(0x7ffd, 1u8), (0x7ffe, 2), (0x7fff, 3), (0x7ffc, 9)] {
        cart.cpu_write(addr, value);
        assert_eq!(cart.cpu_read(addr), value, "${addr:04x}");
    }
    // $7FFC is plain RAM and must not have touched a register.
    assert_eq!(cart.cpu_read(0x8000), 2);
}

#[test]
fn nina_001_power_up_banks_are_prg_0_and_chr_0_1() {
    let cart = load_image(&mapper_34_image(4, 1)).unwrap();
    assert_eq!(cart.cpu_read(0x8000), 1);
    assert_eq!(cart.chr_read(0x0000), 0);
    assert_eq!(cart.chr_read(0x1000), 0); // 4 KiB bank 1 is still unit 0
    assert_eq!(cart.chr_read(0x1fff), 0);
}

#[test]
fn mapper_34_mirroring_is_fixed_by_the_header() {
    for submapper in [0u8, 1, 2] {
        for chr_units in [0u8, 4] {
            for vertical in [false, true] {
                let mut data = mapper_34_image(chr_units, submapper);
                data[6] |= vertical as u8;
                let mut cart = load_image(&data).unwrap();
                let before = cart.mirroring;
                for addr in [0x6000u16, 0x7ffd, 0x7ffe, 0x7fff, 0x8000, 0xc000, 0xffff] {
                    for value in [0u8, 1, 0x10, 0xff] {
                        cart.cpu_write(addr, value);
                        assert_eq!(cart.mirroring, before, "sub {submapper} ${addr:04x}");
                    }
                }
            }
        }
    }
}

#[test]
fn bnrom_ignores_the_nina_registers_and_uses_all_eight_bits() {
    let mut cart = load_image(&bnrom_image(2)).unwrap();
    for addr in [0x7ffdu16, 0x7ffe, 0x7fff] {
        cart.cpu_write(addr, 3);
        assert_eq!(cart.cpu_read(0x8100), 0x10, "${addr:04x} must not bank PRG");
    }
    // 128 KiB image: bank number wraps by the image size (oversize BNROM).
    let mut cart = load_image(&bnrom_image(0)).unwrap();
    cart.cpu_write(0x8000, 0x05);
    assert_eq!(cart.cpu_read(0x8100), 0x11);
    cart.cpu_write(0x8000, 0xfe);
    assert_eq!(cart.cpu_read(0x8100), 0x12);
}

// ---- open bus, odd-sized Action 53 images, FME-7 counter ----------------

#[test]
fn cartridge_reports_which_reads_nothing_drives() {
    for mapper in [0u8, 1, 4, 28, 34, 69] {
        let cart = make_cart(mapper, 4, 0, false);
        for addr in [0x4020u16, 0x4fff, 0x5fff] {
            assert_eq!(
                cart.cpu_read_driven(addr),
                None,
                "mapper {mapper} {addr:#06x}"
            );
            assert_eq!(cart.cpu_read(addr), 0, "peeks stay deterministic");
        }
        assert!(cart.cpu_read_driven(0x8000).is_some());
    }
    // FME-7 with RAM selected but disabled.
    let mut cart = make_cart(69, 8, 8, false);
    fme7(&mut cart, 8, 0x40);
    assert_eq!(cart.cpu_read_driven(0x6000), None);
    fme7(&mut cart, 8, 0xc0);
    assert!(cart.cpu_read_driven(0x6000).is_some());
}

#[test]
fn action53_odd_sized_image_boots_from_its_real_last_bank() {
    // 12 x 16 KiB (192 KiB): not a power of two.
    let mut cart = make_cart(28, 12, 0, false);
    assert_eq!(cart.cpu_read(0xc000), 11, "reset vector bank at power-up");

    // Once programmed the board wraps like address lines: bank 15 of the
    // 256 KiB chip is past the end of the image and reads as blank flash.
    action53(&mut cart, 0x81, 0xff);
    action53(&mut cart, 0x80, 0x3c);
    assert_eq!(cart.cpu_read(0xc000), 0xff);
    // Banks inside the image still map normally.
    action53(&mut cart, 0x81, 0x04); // 16 KiB banks 8..=9 in 32 KiB mode
    action53(&mut cart, 0x80, 0x00); // 32 KiB game size: the outer bank passes through
    action53(&mut cart, 0x01, 0);
    assert_eq!(cart.cpu_read(0x8000), 8);
    assert_eq!(cart.cpu_read(0xc000), 9);
}

#[test]
fn fme7_counter_is_independent_of_how_cycles_are_chunked() {
    for chunks in [vec![1u32; 40], vec![4; 10], vec![40], vec![7, 13, 20]] {
        let mut cart = make_cart(69, 8, 8, false);
        fme7(&mut cart, 14, 39);
        fme7(&mut cart, 15, 0);
        fme7(&mut cart, 13, 0x81);
        for cycles in &chunks {
            cart.clock_cpu(*cycles);
        }
        assert!(
            cart.irq_pending(),
            "{chunks:?}: 40 cycles wrap a counter of 39"
        );
        let mut cart = make_cart(69, 8, 8, false);
        fme7(&mut cart, 14, 39);
        fme7(&mut cart, 15, 0);
        fme7(&mut cart, 13, 0x81);
        for cycles in &chunks {
            cart.clock_cpu(*cycles);
        }
        fme7(&mut cart, 13, 0x81);
        assert!(!cart.irq_pending());
    }
}

#[test]
fn fme7_irq_enable_and_counter_enable_are_separate_bits() {
    // Counter runs, IRQ masked: the counter wraps silently.
    let mut cart = make_cart(69, 8, 8, false);
    fme7(&mut cart, 14, 0);
    fme7(&mut cart, 15, 0);
    fme7(&mut cart, 13, 0x80);
    cart.clock_cpu(5);
    assert!(!cart.irq_pending());

    // Counter wraps every 65536 cycles while the IRQ stays enabled.
    fme7(&mut cart, 13, 0x81);
    cart.clock_cpu(65536 - 5 + 1 - 1); // counter is 0xFFFB; one short of the wrap
    assert!(!cart.irq_pending());
    cart.clock_cpu(1);
    assert!(cart.irq_pending());
}

#[test]
fn fme7_ports_decode_the_whole_8k_and_the_command_is_four_bits() {
    let mut cart = make_cart(69, 8, 8, false);
    // Command port anywhere in $8000-$9FFF, parameter port anywhere in $A000-$BFFF.
    cart.cpu_write(0x9fff, 0x09);
    cart.cpu_write(0xbfff, 0x05); // PRG bank at $8000 = 8 KiB bank 5 => 16 KiB unit 2
    assert_eq!(cart.cpu_read(0x8000), 2);

    // Only the low four bits of the command select a command: $1A = command $A.
    cart.cpu_write(0x8000, 0x1a);
    cart.cpu_write(0xa000, 0x06); // bank 6 at $A000 => unit 3
    assert_eq!(cart.cpu_read(0xa000), 3);

    // All four mirroring values, including both one-screen pages.
    for (value, expected) in [
        (0u8, super::Mirroring::Vertical),
        (1, super::Mirroring::Horizontal),
        (2, super::Mirroring::OneScreenLower),
        (3, super::Mirroring::OneScreenUpper),
    ] {
        fme7(&mut cart, 12, value);
        assert_eq!(cart.mirroring, expected, "value {value}");
    }
    // Only the low two bits count.
    fme7(&mut cart, 12, 0xfd);
    assert_eq!(cart.mirroring, super::Mirroring::Horizontal);

    // $C000-$FFFF are the 5B audio ports: they must not disturb the banking.
    cart.cpu_write(0xc000, 0x09);
    cart.cpu_write(0xe000, 0x00);
    assert_eq!(cart.cpu_read(0x8000), 2);
}

// ---- MMC1 (Phase 4 of roadmap-mappers.md) -------------------------------

/// A NES 2.0 MMC1 image: every 16 KiB PRG bank holds its own number, every
/// 8 KiB CHR unit its own number. `ram` is the raw header byte 10 (low nibble
/// volatile, high nibble battery PRG RAM, each `64 << n` bytes).
fn mmc1_nes2(
    mapper: u16,
    submapper: u8,
    prg_units: u8,
    chr_units: u8,
    ram: u8,
    flags6: u8,
) -> Vec<u8> {
    let mut data = vec![0u8; 16];
    data[0..4].copy_from_slice(b"NES\x1a");
    data[4] = prg_units;
    data[5] = chr_units;
    data[6] = ((mapper as u8 & 0x0f) << 4) | flags6;
    data[7] = (mapper as u8 & 0xf0) | 0x08;
    data[8] = (submapper << 4) | ((mapper >> 8) as u8 & 0x0f);
    data[10] = ram;
    for bank in 0..prg_units {
        data.extend(std::iter::repeat_n(bank, 0x4000));
    }
    for unit in 0..chr_units {
        data.extend(std::iter::repeat_n(unit, 0x2000));
    }
    data
}

#[test]
fn mmc1_reset_write_on_a_consecutive_cycle_is_not_ignored() {
    // Shinsenden resets the mapper with RRA abs,X: the first write is the old
    // value, the second one has bit 7 set. Only the data bit is ignored.
    let mut cart = make_cart(1, 8, 1, true);
    mmc1_write_register(&mut cart, 0x8000, 0x08); // PRG mode 2: first bank fixed
    assert_eq!(cart.cpu_read(0xc000), 0);
    cart.cpu_write(0x8000, 0x01); // a half-loaded shift register
    cart.cpu_write_consecutive(0x8000, 0x80);
    assert_eq!(cart.cpu_read(0x8000), 0, "mode 3 again: switchable bank 0");
    assert_eq!(
        cart.cpu_read(0xc000),
        7,
        "reset forces the last bank at $C000"
    );

    // ...and the shift register really is empty afterwards.
    mmc1_write_register(&mut cart, 0xe000, 5);
    assert_eq!(cart.cpu_read(0x8000), 5);
}

#[test]
fn mmc1_reset_leaves_chr_mode_and_mirroring_alone() {
    let mut cart = make_cart(1, 8, 4, false);
    mmc1_write_register(&mut cart, 0x8000, 0x10); // 4 KiB CHR, one-screen lower, PRG mode 0
    assert_eq!(cart.mirroring, super::Mirroring::OneScreenLower);
    cart.cpu_write(0xe000, 0x80);
    assert_eq!(cart.mirroring, super::Mirroring::OneScreenLower);
    mmc1_write_register(&mut cart, 0xa000, 2);
    mmc1_write_register(&mut cart, 0xc000, 4);
    assert_eq!(
        (cart.chr_read(0x0000), cart.chr_read(0x1000)),
        (1, 2),
        "still 4 KiB mode"
    );
}

#[test]
fn mmc1_address_bits_14_and_13_pick_the_register_on_the_fifth_write_only() {
    let mut cart = make_cart(1, 8, 4, false);
    // The first four writes can go anywhere; only the fifth decides.
    for (addr, bit) in [
        (0x8123u16, 0u8),
        (0xfffe, 1),
        (0xa000, 0),
        (0xc5aa, 1),
        (0xe000, 0),
    ] {
        cart.cpu_write(addr, bit);
    }
    // Value %01010 = 10 went to the register of the fifth write ($E000: PRG).
    assert_eq!(cart.cpu_read(0x8000), 2, "bank 10 wraps on 8 banks");
}

#[test]
fn mmc1_prg_modes_follow_the_wiki_table() {
    let mut cart = make_cart(1, 16, 0, false); // 256 KiB
    mmc1_write_register(&mut cart, 0xe000, 5);
    for (control, lo, hi) in [(0x00u8, 4, 5), (0x04, 4, 5), (0x08, 0, 5), (0x0c, 5, 15)] {
        mmc1_write_register(&mut cart, 0x8000, control);
        assert_eq!(
            (cart.cpu_read(0x8000), cart.cpu_read(0xc000)),
            (lo, hi),
            "control {control:#x}"
        );
    }
}

#[test]
fn mmc1_32k_boards_are_unbanked() {
    // SEROM / SHROM / SH1ROM (Dr. Mario): PRG A14 is wired to the CPU, so the
    // PRG register is not connected and neither is the PRG mode.
    let mut cart = make_cart(1, 2, 1, false);
    for control in [0x00u8, 0x04, 0x08, 0x0c] {
        mmc1_write_register(&mut cart, 0x8000, control);
        for bank in [0u8, 1, 2, 3, 15] {
            mmc1_write_register(&mut cart, 0xe000, bank);
            assert_eq!(cart.cpu_read(0x8000), 0, "control {control:#x} bank {bank}");
            assert_eq!(cart.cpu_read(0xc000), 1, "control {control:#x} bank {bank}");
        }
    }
}

#[test]
fn mmc1b_disables_prg_ram_with_bit_4_and_mmc1a_does_not() {
    let mut b = make_cart(1, 8, 1, false);
    let mut a = make_cart(155, 8, 1, false);
    for cart in [&mut a, &mut b] {
        cart.cpu_write(0x6000, 0x11);
        mmc1_write_register(cart, 0xe000, 0x10);
        cart.cpu_write(0x6000, 0x22);
    }
    // MMC1B: disabled, reads float and the write was lost.
    assert_eq!(b.cpu_read_driven(0x6000), None);
    mmc1_write_register(&mut b, 0xe000, 0);
    assert_eq!(b.cpu_read(0x6000), 0x11);
    // MMC1A: the RAM stays enabled and took the write (two games rely on this).
    assert_eq!(a.cpu_read_driven(0x6000), Some(0x22));
}

#[test]
fn mmc1a_fixed_bank_leaves_a17_to_the_register_when_bit_4_is_set() {
    // 256 KiB, MMC1A, PRG mode 3 ($C000 fixed to the last bank).
    let mut a = make_cart(155, 16, 0, false);
    assert_eq!(a.cpu_read(0xc000), 15);
    mmc1_write_register(&mut a, 0xe000, 0x10); // R=1, bank 0: A17 = bit 3 = 0
    assert_eq!(a.cpu_read(0xc000), 7);
    assert_eq!(a.cpu_read(0x8000), 0);
    mmc1_write_register(&mut a, 0xe000, 0x18); // R=1, bit 3 set: A17 = 1
    assert_eq!(a.cpu_read(0xc000), 15);
    assert_eq!(a.cpu_read(0x8000), 8);
    // Mode 2 fixes the first bank at $8000 the same way.
    mmc1_write_register(&mut a, 0x8000, 0x08);
    assert_eq!(a.cpu_read(0x8000), 8);
    mmc1_write_register(&mut a, 0xe000, 0x10);
    assert_eq!(a.cpu_read(0x8000), 0);

    // MMC1B ignores the bit for ROM banking: the fixed bank always forces A17.
    let mut b = make_cart(1, 16, 0, false);
    mmc1_write_register(&mut b, 0xe000, 0x08);
    assert_eq!(b.cpu_read(0xc000), 15);
    mmc1_write_register(&mut b, 0x8000, 0x08);
    assert_eq!(b.cpu_read(0x8000), 0);
}

#[test]
fn mmc1_sxrom_banks_32k_of_prg_ram_with_chr_bits_2_and_3() {
    // 512 KiB PRG, 8 KiB CHR RAM, 32 KiB battery RAM (header byte 10 = 9 << 4).
    let mut cart = load_image(&mmc1_nes2(1, 0, 32, 0, 0x90, 0x02)).unwrap();
    for bank in 0..4u8 {
        mmc1_write_register(&mut cart, 0xa000, bank << 2);
        cart.cpu_write(0x6000, 0x10 + bank);
        cart.cpu_write(0x7fff, 0x20 + bank);
    }
    for bank in 0..4u8 {
        mmc1_write_register(&mut cart, 0xa000, bank << 2);
        assert_eq!(cart.cpu_read(0x6000), 0x10 + bank);
        assert_eq!(cart.cpu_read(0x7fff), 0x20 + bank);
        assert_eq!(
            cart.prg_ram[bank as usize * 0x2000],
            0x10 + bank,
            "flat layout for .sav files"
        );
    }
    // The RAM bits do not touch PRG ROM (only bit 4 does) or CHR RAM banking.
    assert_eq!(cart.cpu_read(0x8000), 0);
    mmc1_write_register(&mut cart, 0xa000, 0x10 | 0x0c);
    assert_eq!(cart.cpu_read(0x8000), 16, "outer PRG bank");
    assert_eq!(
        cart.cpu_read_driven(0x6000),
        Some(0x13),
        "bit 4 is not a RAM disable on SUROM/SXROM"
    );
}

#[test]
fn mmc1_sorom_banks_16k_of_prg_ram_with_chr_bit_3() {
    // 8 KiB volatile + 8 KiB battery (header byte 10 = 0x77).
    let mut cart = load_image(&mmc1_nes2(1, 0, 16, 0, 0x77, 0x02)).unwrap();
    for bank in 0..2u8 {
        mmc1_write_register(&mut cart, 0xa000, bank << 3);
        cart.cpu_write(0x6000, 0x40 + bank);
    }
    for bank in 0..2u8 {
        mmc1_write_register(&mut cart, 0xa000, bank << 3);
        assert_eq!(cart.cpu_read(0x6000), 0x40 + bank);
    }
    // Bit 2 is not connected to the RAM on SOROM.
    mmc1_write_register(&mut cart, 0xa000, 0x04);
    assert_eq!(cart.cpu_read(0x6000), 0x40);
}

#[test]
fn mmc1_szrom_banks_16k_of_prg_ram_with_chr_bit_4_and_keeps_64k_of_chr() {
    // 64 KiB CHR ROM (8 units of 8 KiB), 16 KiB PRG RAM.
    let mut cart = load_image(&mmc1_nes2(1, 0, 16, 8, 0x77, 0x02)).unwrap();
    mmc1_write_register(&mut cart, 0xa000, 0x00);
    cart.cpu_write(0x6000, 0x51);
    mmc1_write_register(&mut cart, 0xa000, 0x10);
    cart.cpu_write(0x6000, 0x52);
    assert_eq!(cart.cpu_read(0x6000), 0x52);
    mmc1_write_register(&mut cart, 0xa000, 0x00);
    assert_eq!(cart.cpu_read(0x6000), 0x51);
    // 4 KiB CHR bank 4 is 8 KiB unit 2, and the RAM bit does not touch it.
    mmc1_write_register(&mut cart, 0xa000, 0x04);
    assert_eq!(cart.chr_read(0x0000), 2);
    mmc1_write_register(&mut cart, 0xa000, 0x14);
    assert_eq!(
        cart.chr_read(0x0000),
        2,
        "bit 4 is the RAM bank, CHR wraps on 64 KiB"
    );
}

#[test]
fn mmc1_with_8k_prg_ram_ignores_chr_bits_2_and_3_for_ram() {
    // An iNES 1.0 image has 8 KiB; garbage in the unused CHR bits must not
    // move the save data away.
    let mut cart = make_cart(1, 16, 0, false);
    cart.cpu_write(0x6000, 0x77);
    for chr in [0x04u8, 0x08, 0x0c] {
        mmc1_write_register(&mut cart, 0xa000, chr);
        assert_eq!(cart.cpu_read(0x6000), 0x77, "chr bank 0 = {chr:#x}");
    }
}

#[test]
fn mmc1_snrom_chr_bit_4_write_protects_and_hides_prg_ram() {
    // SNROM: 256 KiB PRG, 8 KiB CHR RAM, 8 KiB PRG RAM.
    let mut cart = make_cart(1, 16, 0, false);
    cart.cpu_write(0x6000, 0x33);
    mmc1_write_register(&mut cart, 0xa000, 0x10);
    cart.cpu_write(0x6000, 0x44);
    assert_eq!(cart.cpu_read_driven(0x6000), None);
    mmc1_write_register(&mut cart, 0xa000, 0x00);
    assert_eq!(cart.cpu_read(0x6000), 0x33);

    // SKROM (128 KiB CHR ROM): bit 4 is a CHR bank bit and must not disable RAM.
    let mut skrom = make_cart(1, 16, 16, false);
    skrom.cpu_write(0x6000, 0x33);
    mmc1_write_register(&mut skrom, 0xa000, 0x10);
    assert_eq!(skrom.cpu_read_driven(0x6000), Some(0x33));

    // SUROM (512 KiB): bit 4 is the outer PRG bank.
    let mut surom = make_cart(1, 32, 0, false);
    surom.cpu_write(0x6000, 0x33);
    mmc1_write_register(&mut surom, 0xa000, 0x10);
    assert_eq!(surom.cpu_read_driven(0x6000), Some(0x33));
}

#[test]
fn mmc1_outer_prg_bank_applies_to_every_prg_mode_and_the_fixed_bank() {
    let mut cart = make_cart(1, 32, 0, false); // 512 KiB
    mmc1_write_register(&mut cart, 0xa000, 0x10);
    mmc1_write_register(&mut cart, 0xe000, 2);
    for (control, lo, hi) in [(0x00u8, 18, 19), (0x08, 16, 18), (0x0c, 18, 31)] {
        mmc1_write_register(&mut cart, 0x8000, control);
        assert_eq!(
            (cart.cpu_read(0x8000), cart.cpu_read(0xc000)),
            (lo, hi),
            "control {control:#x}"
        );
    }
    mmc1_write_register(&mut cart, 0xa000, 0x00);
    mmc1_write_register(&mut cart, 0x8000, 0x08);
    assert_eq!(cart.cpu_read(0x8000), 0);
    mmc1_write_register(&mut cart, 0x8000, 0x0c);
    assert_eq!(cart.cpu_read(0xc000), 15);
}

#[test]
fn mmc1_chr_ram_8k_ignores_the_high_bank_bits() {
    let mut cart = make_cart(1, 16, 0, false);
    // 4 KiB mode, bank 0x1d at $0000 is bank 1 of the two available.
    mmc1_write_register(&mut cart, 0x8000, 0x1c);
    mmc1_write_register(&mut cart, 0xa000, 0x1d);
    mmc1_write_register(&mut cart, 0xc000, 0x00);
    cart.chr_write(0x0000, 0xaa);
    mmc1_write_register(&mut cart, 0xa000, 0x01);
    assert_eq!(cart.chr_read(0x0000), 0xaa, "same physical 4 KiB bank");
    mmc1_write_register(&mut cart, 0xa000, 0x00);
    assert_ne!(cart.chr_read(0x0000), 0xaa);
}

#[test]
fn mmc1_submapper_7_keeps_the_header_mirroring() {
    let mut cart = load_image(&mmc1_nes2(1, 7, 8, 1, 0, 0x01)).unwrap(); // vertical
    assert_eq!(cart.mirroring, super::Mirroring::Vertical);
    mmc1_write_register(&mut cart, 0x8000, 0x0c);
    assert_eq!(cart.mirroring, super::Mirroring::Vertical);
    mmc1_write_register(&mut cart, 0x8000, 0x0f);
    assert_eq!(cart.mirroring, super::Mirroring::Vertical);

    // Submapper 0 still switches.
    let mut cart = load_image(&mmc1_nes2(1, 0, 8, 1, 0, 0x01)).unwrap();
    mmc1_write_register(&mut cart, 0x8000, 0x0f);
    assert_eq!(cart.mirroring, super::Mirroring::Horizontal);
}

#[test]
fn mmc1_power_up_state_is_prg_mode_3_bank_0() {
    for mapper in [1u8, 155] {
        let cart = make_cart(mapper, 8, 1, false);
        assert_eq!(
            (cart.cpu_read(0x8000), cart.cpu_read(0xc000)),
            (0, 7),
            "mapper {mapper}"
        );
    }
}

#[test]
fn mmc1_ram_size_comes_from_the_header_for_ines_and_nes2() {
    // iNES 1.0: byte 8 counts 8 KiB units; a 32 KiB SXROM image banks.
    let mut data = raw_ines(32, 0, 0x12, 0);
    data[8] = 4;
    let mut cart = load_image(&data).unwrap();
    mmc1_write_register(&mut cart, 0xa000, 0x00);
    cart.cpu_write(0x6000, 1);
    mmc1_write_register(&mut cart, 0xa000, 0x08);
    assert_eq!(cart.cpu_read(0x6000), 0, "second 8 KiB bank is separate");
}

// ---- MMC3 family: IRQ revisions, MMC6, TQROM, PRG RAM -----------------

/// 128 KiB PRG, 64 KiB CHR ROM, NES 2.0 mapper 4 with the given submapper
/// and the PRG RAM size nibbles of byte 10 (`0` = no PRG RAM at all).
fn mmc3_nes2(submapper: u8, ram_nibbles: u8) -> Vec<u8> {
    let mut data = raw_ines(8, 8, 0x40, 0x08);
    data[8] = submapper << 4;
    data[10] = ram_nibbles;
    data
}

fn mmc3_irq_setup(cart: &mut super::Cartridge, latch: u8) {
    cart.cpu_write(0xc000, latch);
    cart.cpu_write(0xc001, 0);
    cart.cpu_write(0xe000, 0); // disable and acknowledge
    cart.cpu_write(0xe001, 0); // enable
}

/// Clocks the counter and reports whether it raised the line, then
/// acknowledges so the next clock starts from a clear line.
fn mmc3_clock_irq(cart: &mut super::Cartridge) -> bool {
    cart.clock_scanline();
    let raised = cart.irq_pending();
    cart.cpu_write(0xe000, 0);
    cart.cpu_write(0xe001, 0);
    raised
}

/// blargg `mmc3_test_2/5-MMC3`: a latch of 0 interrupts on every clock.
#[test]
fn mmc3_normal_irq_fires_on_every_clock_when_the_latch_is_zero() {
    for submapper in [0u8, 2, 3] {
        let mut cart = load_image(&mmc3_nes2(submapper, 0x07)).unwrap();
        mmc3_irq_setup(&mut cart, 0);
        for clock in 0..4 {
            assert!(
                mmc3_clock_irq(&mut cart),
                "submapper {submapper}, clock {clock}"
            );
        }
        // Reloading to 0 after the counter reached 0 by counting down.
        mmc3_irq_setup(&mut cart, 1);
        assert!(!mmc3_clock_irq(&mut cart)); // reload 1
        assert!(mmc3_clock_irq(&mut cart)); // 1 -> 0
        cart.cpu_write(0xc000, 0);
        assert!(mmc3_clock_irq(&mut cart), "reload 0 after reaching 0");
    }
}

/// blargg `mmc3_test_2/6-MMC3_alt`, test 2: no IRQ for a natural reload to 0.
#[test]
fn mmc3_alternate_irq_fires_once_when_the_latch_is_zero() {
    for submapper in [4u8, 1] {
        let mut cart = load_image(&mmc3_nes2(submapper, 0x07)).unwrap();
        mmc3_irq_setup(&mut cart, 2);
        assert!(!mmc3_clock_irq(&mut cart)); // reload 2
        assert!(!mmc3_clock_irq(&mut cart)); // 1
        assert!(mmc3_clock_irq(&mut cart), "2 -> 1 -> 0 is a change to zero");
        cart.cpu_write(0xc000, 0);
        for clock in 0..4 {
            assert!(
                !mmc3_clock_irq(&mut cart),
                "submapper {submapper}: reload 0 -> 0, clock {clock}"
            );
        }
    }
}

/// blargg `mmc3_test_2/6-MMC3_alt`, test 3: a `$C001` reload to 0 does count.
#[test]
fn mmc3_alternate_irq_fires_when_a_c001_reload_brings_the_counter_to_zero() {
    let mut cart = load_image(&mmc3_nes2(4, 0x07)).unwrap();
    mmc3_irq_setup(&mut cart, 2);
    for _ in 0..3 {
        mmc3_clock_irq(&mut cart); // 2, 1, 0
    }
    cart.cpu_write(0xc000, 0);
    assert!(!mmc3_clock_irq(&mut cart));
    assert!(!mmc3_clock_irq(&mut cart));
    cart.cpu_write(0xc001, 0); // reload requested
    assert!(
        mmc3_clock_irq(&mut cart),
        "reload due to $C001, counter already 0"
    );
    assert!(!mmc3_clock_irq(&mut cart), "the next one is natural again");
}

#[test]
fn mmc3_alternate_irq_still_counts_down_and_honours_enable() {
    let mut cart = load_image(&mmc3_nes2(4, 0x07)).unwrap();
    cart.cpu_write(0xc000, 1);
    cart.cpu_write(0xc001, 0);
    cart.cpu_write(0xe000, 0); // disabled: the counter runs, nothing is raised
    for _ in 0..3 {
        cart.clock_scanline(); // reload 1, 1 -> 0, reload 1
        assert!(!cart.irq_pending());
    }
    cart.cpu_write(0xe001, 0);
    cart.clock_scanline(); // 1 -> 0 is a change to zero: raised
    assert!(cart.irq_pending());
}

#[test]
fn mmc6_prg_ram_is_one_kib_gated_by_8000_bit_5_and_a001() {
    // 1 KiB battery-backed PRG RAM, as on HKROM.
    let mut cart = load_image(&mmc3_nes2(1, 0x40)).unwrap();
    // Powers on disabled; $6000-$6FFF never answers.
    assert_eq!(cart.cpu_read_driven(0x7000), None);
    cart.cpu_write(0x7000, 0x11);
    cart.cpu_write(0x8000, 0x20); // RAM enable, but $A001 is still zero
    assert_eq!(cart.cpu_read_driven(0x7000), None);

    cart.cpu_write(0xa001, 0xf0); // both halves readable and writable
    assert_eq!(cart.cpu_read_driven(0x6000), None, "$6000-$6FFF has no RAM");
    cart.cpu_write(0x7000, 0xaa);
    cart.cpu_write(0x7200, 0x55);
    assert_eq!(cart.cpu_read_driven(0x7000), Some(0xaa));
    assert_eq!(cart.cpu_read_driven(0x7200), Some(0x55));
    // 1 KiB, mirrored every 1 KiB through $7000-$7FFF.
    assert_eq!(cart.cpu_read_driven(0x7400), Some(0xaa));
    assert_eq!(cart.cpu_read_driven(0x7e00), Some(0x55));

    // Upper half unreadable: it answers zero, the lower half is untouched,
    // and writes to the unreadable half are lost.
    cart.cpu_write(0xa001, 0x30);
    assert_eq!(cart.cpu_read_driven(0x7200), Some(0));
    cart.cpu_write(0x7200, 0x99);
    cart.cpu_write(0x7000, 0xbb);
    assert_eq!(cart.cpu_read_driven(0x7000), Some(0xbb));

    // A write-enable bit means nothing while the half cannot be read, and
    // with neither half readable the whole window floats.
    cart.cpu_write(0xa001, 0x50);
    assert_eq!(cart.cpu_read_driven(0x7000), None);
    cart.cpu_write(0x7000, 0xcc);
    cart.cpu_write(0xa001, 0xa0); // readable, write-protected
    assert_eq!(cart.cpu_read_driven(0x7000), Some(0xbb));
    cart.cpu_write(0x7000, 0xdd);
    assert_eq!(cart.cpu_read_driven(0x7000), Some(0xbb));
    assert_eq!(
        cart.cpu_read_driven(0x7200),
        Some(0x55),
        "upper half kept its data"
    );

    // Disabling through $8000 holds $A001 at zero, so enabling again leaves
    // the RAM unreadable until $A001 is written once more.
    cart.cpu_write(0x8000, 0x00);
    cart.cpu_write(0xa001, 0xf0);
    cart.cpu_write(0x8000, 0x20);
    assert_eq!(cart.cpu_read_driven(0x7000), None);
    cart.cpu_write(0xa001, 0xa0);
    assert_eq!(cart.cpu_read_driven(0x7000), Some(0xbb));
}

#[test]
fn mmc3_without_a_declared_prg_ram_leaves_the_window_floating() {
    // NES 2.0 says no PRG RAM (Low G Man style board).
    let mut cart = load_image(&mmc3_nes2(0, 0x00)).unwrap();
    cart.cpu_write(0x6000, 0x42);
    assert_eq!(cart.cpu_read_driven(0x6000), None);
    assert_eq!(cart.cpu_read_driven(0x7fff), None);

    // With RAM declared (and for every iNES 1.0 image) it answers.
    let mut cart = load_image(&mmc3_nes2(0, 0x07)).unwrap();
    cart.cpu_write(0x6000, 0x42);
    assert_eq!(cart.cpu_read_driven(0x6000), Some(0x42));
    let mut cart = make_cart(4, 8, 8, false);
    cart.cpu_write(0x6000, 0x42);
    assert_eq!(cart.cpu_read_driven(0x6000), Some(0x42));
}

#[test]
fn tqrom_chr_bank_bit_6_selects_the_board_chr_ram() {
    // 64 KiB CHR ROM; every 8 KiB unit reads as its unit number.
    let mut cart = make_cart(119, 8, 8, false);
    let select = |c: &mut super::Cartridge, register: u8, value: u8| {
        c.cpu_write(0x8000, register);
        c.cpu_write(0x8001, value);
    };

    // R2 maps 1 KiB at $1000. Bank 0x43 is CHR RAM bank 3.
    select(&mut cart, 2, 0x43);
    assert_eq!(cart.chr_read(0x1000), 0);
    cart.chr_write(0x1000, 0x77);
    cart.chr_write(0x13ff, 0x78);
    assert_eq!((cart.chr_read(0x1000), cart.chr_read(0x13ff)), (0x77, 0x78));

    // A ROM bank ignores writes and shows ROM (1 KiB bank 40 = 8 KiB unit 5).
    select(&mut cart, 2, 40);
    assert_eq!(cart.chr_read(0x1000), 5);
    cart.chr_write(0x1000, 0xee);
    assert_eq!(cart.chr_read(0x1000), 5);

    // The RAM kept its data, and only the low three bits pick the RAM bank.
    select(&mut cart, 2, 0x4b);
    assert_eq!(cart.chr_read(0x1000), 0x77);
    select(&mut cart, 2, 0x44);
    assert_eq!(cart.chr_read(0x1000), 0);

    // A 2 KiB register carries the bit for both halves: R0 = 0x42 is RAM
    // banks 2 and 3, so the byte written above shows at $0400.
    select(&mut cart, 0, 0x42);
    assert_eq!(cart.chr_read(0x0400), 0x77);
    assert_eq!(cart.chr_read(0x07ff), 0x78);

    // Bit 6 of ROM-side banks is not part of the ROM address (64 KiB only).
    select(&mut cart, 3, 0x3f);
    assert_eq!(cart.chr_read(0x1400), 7);
}

#[test]
fn tqrom_is_an_mmc3_for_everything_but_chr() {
    let mut cart = make_cart(119, 8, 8, false);
    cart.cpu_write(0x8000, 6);
    cart.cpu_write(0x8001, 3);
    assert_eq!(cart.cpu_read(0x8000), 1);
    cart.cpu_write(0xa000, 0);
    assert_eq!(cart.mirroring, super::Mirroring::Vertical);
    cart.cpu_write(0xa000, 1);
    assert_eq!(cart.mirroring, super::Mirroring::Horizontal);
    mmc3_irq_setup(&mut cart, 0);
    cart.clock_scanline();
    assert!(cart.irq_pending());
}

// ---- mapper 0 (NROM) -------------------------------------------------

/// Mapper 0 image whose PRG and CHR bytes are given by their file offset.
fn nrom_image(prg_units: u8, chr_units: u8, flags6: u8, flags7: u8) -> Vec<u8> {
    let mut data = raw_ines(prg_units, chr_units, flags6, flags7);
    let start = 16 + if flags6 & 4 != 0 { 512 } else { 0 };
    for (i, byte) in data[start..].iter_mut().enumerate() {
        // Differs between any two 2 KiB pages and between bytes of a page.
        *byte = (i / 0x800) as u8 ^ (i % 251) as u8;
    }
    data
}

fn pattern(offset: usize) -> u8 {
    (offset / 0x800) as u8 ^ (offset % 251) as u8
}

/// NES 2.0 mapper 0 image with the given PRG RAM shift nibbles (byte 10).
fn nrom_nes2(ram_shifts: u8, flags6: u8) -> Vec<u8> {
    let mut data = nrom_image(2, 1, flags6, 0x08);
    data[10] = ram_shifts;
    data
}

#[test]
fn nrom_128_mirrors_and_nrom_256_maps_both_halves() {
    for (units, len) in [(1u8, 0x4000usize), (2, 0x8000)] {
        let mut cart = load_image(&nrom_image(units, 1, 0, 0)).unwrap();
        // Writes must change nothing: NROM has no registers.
        cart.cpu_write(0x8000, 0xff);
        cart.cpu_write(0xffff, 0x55);
        for addr in 0x8000..=0xffffu16 {
            let offset = (addr as usize - 0x8000) % len;
            assert_eq!(cart.cpu_read(addr), pattern(offset), "{units} {addr:04X}");
        }
    }
}

#[test]
fn nrom_chr_rom_is_read_only_and_chr_ram_is_writable() {
    let mut rom = load_image(&nrom_image(1, 1, 0, 0)).unwrap();
    let before = rom.chr_read(0x1234);
    rom.chr_write(0x1234, !before);
    rom.chr_io_write(0x1234, !before);
    assert_eq!(rom.chr_read(0x1234), before);

    let mut ram = load_image(&nrom_image(1, 0, 0, 0)).unwrap();
    for addr in [0u16, 0x0fff, 0x1000, 0x1fff] {
        ram.chr_write(addr, (addr >> 4) as u8 ^ 0x5a);
    }
    for addr in [0u16, 0x0fff, 0x1000, 0x1fff] {
        assert_eq!(ram.chr_read(addr), (addr >> 4) as u8 ^ 0x5a);
    }
}

#[test]
fn nrom_ines_1_has_8k_of_prg_ram() {
    let mut cart = load_image(&nrom_image(2, 1, 0, 0)).unwrap();
    for addr in 0x6000..=0x7fffu16 {
        cart.cpu_write(addr, (addr >> 8) as u8 ^ addr as u8);
    }
    for addr in 0x6000..=0x7fffu16 {
        assert_eq!(cart.cpu_read(addr), (addr >> 8) as u8 ^ addr as u8);
    }
}

#[test]
fn nrom_family_basic_ram_is_mirrored_through_the_window() {
    // Shift 5 = 2 KiB volatile, shift 6 = 4 KiB battery-backed.
    for (shifts, flags6, size) in [(0x05u8, 0u8, 0x800u16), (0x60, 2, 0x1000)] {
        let mut cart = load_image(&nrom_nes2(shifts, flags6)).unwrap();
        cart.cpu_write(0x6001, 0xa7);
        for mirror in (0x6001..0x8000u16).step_by(size as usize) {
            assert_eq!(cart.cpu_read(mirror), 0xa7, "{size:X} {mirror:04X}");
        }
        cart.cpu_write(0x6000 + size + 2, 0x39);
        assert_eq!(cart.cpu_read(0x6002), 0x39);
    }
}

#[test]
fn nrom_without_declared_prg_ram_leaves_the_window_floating() {
    let mut cart = load_image(&nrom_nes2(0, 0)).unwrap();
    cart.cpu_write(0x6000, 0x12);
    assert_eq!(cart.cpu_read_driven(0x6000), None);
    assert_eq!(cart.cpu_read_driven(0x7fff), None);
}

#[test]
fn nrom_battery_flag_or_trainer_keeps_ram_despite_a_zero_size() {
    for flags6 in [2u8, 4] {
        let mut cart = load_image(&nrom_nes2(0, flags6)).unwrap();
        cart.cpu_write(0x6000, 0x12);
        assert_eq!(cart.cpu_read_driven(0x6000), Some(0x12), "flags6 {flags6}");
    }
}

#[test]
fn nrom_368_maps_47k_from_4800() {
    let mut cart = load_image(&nrom_image(3, 1, 0, 0)).unwrap();
    cart.cpu_write(0x4800, 0xee);
    cart.cpu_write(0x6000, 0xee);
    assert_eq!(cart.cpu_read_driven(0x47ff), None);
    for addr in 0x4800..=0xffffu16 {
        // The first 2 KiB of the image are padding.
        let expected = pattern(addr as usize - 0x4000);
        assert_eq!(cart.cpu_read(addr), expected, "{addr:04X}");
        assert_eq!(cart.cpu_read_mut(addr), Some(expected), "{addr:04X}");
    }
}

/// NES 2.0 image with an exponent-notation PRG size of 2^`exponent` bytes.
fn exponent_image(mapper: u8, exponent: u8) -> Vec<u8> {
    let mut data = vec![0u8; 16];
    data[0..4].copy_from_slice(b"NES\x1a");
    data[4] = exponent << 2;
    data[5] = 1;
    data[6] = mapper << 4;
    data[7] = (mapper & 0xf0) | 0x08;
    data[9] = 0x0f;
    data.extend((0..1usize << exponent).map(pattern));
    data.extend(std::iter::repeat(0x77).take(0x2000));
    data
}

#[test]
fn nrom_accepts_the_8k_galaxian_prg_in_nes2_exponent_form() {
    let cart = load_image(&exponent_image(0, 13)).unwrap();
    for addr in 0x8000..=0xffffu16 {
        assert_eq!(cart.cpu_read(addr), pattern(addr as usize % 0x2000));
    }
    assert_eq!(cart.chr_read(0), 0x77);
}

#[test]
fn unusable_exponent_rom_sizes_are_rejected_without_panicking() {
    // Too small for any board, and 8 KiB is only valid on NROM.
    assert!(load_image(&exponent_image(0, 3)).is_err());
    assert!(load_image(&exponent_image(4, 13)).is_err());
    let mut huge = exponent_image(0, 14);
    huge[4] = 0xff; // 2^63 * 7 bytes
    assert!(load_image(&huge).is_err());
}

// ---- UxROM (mappers 2 and 180) --------------------------------------

/// A NES 2.0 UxROM image with CHR RAM. Every byte of 16 KiB PRG bank `n`
/// is `n`. `ram_shift` is header byte 10 (0: no PRG RAM, 7: 8 KiB).
fn uxrom_image(mapper: u8, submapper: u8, prg_units: u8, ram_shift: u8) -> Vec<u8> {
    let mut data = raw_ines(prg_units, 0, mapper << 4, (mapper & 0xf0) | 0x08);
    data[8] = submapper << 4;
    data[10] = ram_shift;
    data[11] = 7; // 8 KiB of CHR RAM
    for (bank, bytes) in data[16..].chunks_mut(0x4000).enumerate() {
        bytes.fill(bank as u8);
    }
    data
}

#[test]
fn uxrom_bank_select_matches_the_or_and_and_gate_circuits() {
    // Wiki circuit: the register drives the upper address lines, except
    // that 74HC32 (mapper 2) forces them high for $C000-$FFFF and 74HC08
    // (mapper 180) forces them low for $8000-$BFFF.
    for units in [2u8, 4, 8, 16, 32, 64, 128] {
        let lines = units - 1;
        let mut uxrom = make_cart(2, units, 0, false);
        let mut inverted = make_cart(180, units, 0, false);
        for value in 0..=255u8 {
            uxrom.cpu_write(0x8000, value);
            inverted.cpu_write(0x8000, value);
            for offset in [0u16, 0x3fff] {
                assert_eq!(uxrom.cpu_read(0x8000 + offset), value & lines);
                assert_eq!(uxrom.cpu_read(0xc000 + offset), lines);
                assert_eq!(inverted.cpu_read(0x8000 + offset), 0);
                assert_eq!(inverted.cpu_read(0xc000 + offset), value & lines);
            }
        }
    }
}

#[test]
fn uxrom_powers_up_on_bank_0() {
    let uxrom = make_cart(2, 8, 0, false);
    assert_eq!((uxrom.cpu_read(0x8000), uxrom.cpu_read(0xc000)), (0, 7));
    let inverted = make_cart(180, 8, 0, false);
    assert_eq!(
        (inverted.cpu_read(0x8000), inverted.cpu_read(0xc000)),
        (0, 0)
    );
}

#[test]
fn uxrom_register_decodes_all_of_8000_to_ffff_and_nothing_below() {
    let mut cart = make_cart(2, 8, 0, false);
    for addr in [0x8000u16, 0x9abc, 0xc000, 0xffff] {
        cart.cpu_write(addr, 3);
        assert_eq!(cart.cpu_read(0x8000), 3, "${addr:04x}");
        cart.cpu_write(addr, 0);
    }
    for addr in [0x4100u16, 0x5000, 0x6000, 0x7fff] {
        cart.cpu_write(addr, 5);
        assert_eq!(cart.cpu_read(0x8000), 0, "${addr:04x}");
    }
}

#[test]
fn uxrom_submapper_2_ands_the_value_with_the_rom_byte() {
    for mapper in [2u8, 180] {
        let mut cart = load_image(&uxrom_image(mapper, 2, 8, 0)).unwrap();
        // The window that switches, and one that stays put.
        let (switched, fixed, fixed_byte) = if mapper == 2 {
            (0x8000u16, 0xc000u16, 7u8)
        } else {
            (0xc000, 0x8000, 0)
        };
        // Writing over the fixed bank ANDs with its bank number.
        cart.cpu_write(fixed, 0xff);
        assert_eq!(cart.cpu_read(switched), fixed_byte, "mapper {mapper}");
        // Writing over the switched bank uses the bank mapped right now.
        let mut cart = load_image(&uxrom_image(mapper, 2, 8, 0)).unwrap();
        cart.cpu_write(switched, 5); // bank 0 is mapped: 5 & 0
        assert_eq!(cart.cpu_read(switched), 0, "mapper {mapper}");
    }
}

#[test]
fn uxrom_submappers_0_and_1_have_no_bus_conflicts() {
    for (mapper, window) in [(2u8, 0x8000u16), (180, 0xc000)] {
        for submapper in [0, 1] {
            let mut cart = load_image(&uxrom_image(mapper, submapper, 8, 0)).unwrap();
            cart.cpu_write(window, 5); // the ROM byte there is 0
            assert_eq!(cart.cpu_read(window), 5, "mapper {mapper}.{submapper}");
        }
    }
}

#[test]
fn uxrom_chr_ram_is_one_fixed_8k_bank_and_chr_rom_is_read_only() {
    for mapper in [2u8, 180] {
        let mut cart = make_cart(mapper, 8, 0, false);
        cart.chr_write(0x0000, 0x11);
        cart.chr_write(0x1fff, 0x22);
        cart.cpu_write(0x8000, 3);
        assert_eq!((cart.chr_read(0), cart.chr_read(0x1fff)), (0x11, 0x22));

        let mut rom = make_cart(mapper, 8, 1, false);
        rom.chr_write(0, 0x99);
        assert_eq!(rom.chr_read(0), 0);
    }
}

#[test]
fn uxrom_mirroring_is_fixed_by_the_header() {
    for mapper in [2u8, 180] {
        for (vertical, expected) in [
            (false, super::Mirroring::Horizontal),
            (true, super::Mirroring::Vertical),
        ] {
            let mut cart = make_cart(mapper, 4, 0, vertical);
            cart.cpu_write(0x8000, 0xff);
            assert_eq!(cart.mirroring, expected);
        }
    }
}

#[test]
fn uxrom_prg_ram_follows_the_header() {
    for mapper in [2u8, 180] {
        // NES 2.0 with no PRG RAM: nothing drives $6000-$7FFF.
        let mut none = load_image(&uxrom_image(mapper, 0, 4, 0)).unwrap();
        none.cpu_write(0x6000, 0x5a);
        assert_eq!(none.cpu_read_driven(0x6000), None, "mapper {mapper}");

        // Declared 8 KiB (Alwa's Awakening).
        let mut ram = load_image(&uxrom_image(mapper, 0, 4, 7)).unwrap();
        ram.cpu_write(0x7fff, 0x5a);
        assert_eq!(ram.cpu_read_driven(0x7fff), Some(0x5a));

        // Declared 2 KiB repeats through the window.
        let mut small = load_image(&uxrom_image(mapper, 0, 4, 5)).unwrap();
        small.cpu_write(0x6000, 0x33);
        assert_eq!(small.cpu_read(0x6800), 0x33);

        // iNES 1.0 cannot say "none": keep the usual 8 KiB.
        let mut ines = make_cart(mapper, 4, 0, false);
        ines.cpu_write(0x6000, 0x44);
        assert_eq!(ines.cpu_read_driven(0x6000), Some(0x44));
    }
}

// ---- CNROM (mapper 3) -----------------------------------------------

/// A NES 2.0 CNROM image. Every byte of 8 KiB CHR bank `n` is `n`. PRG is
/// `$FF` (no conflict) except a table of 0-255 at `$8100`. `ram_shift` is
/// header byte 10 (0: no PRG RAM, 5: 2 KiB).
fn cnrom_image(submapper: u8, prg_units: u8, chr_units: u8, ram_shift: u8) -> Vec<u8> {
    let mut data = raw_ines(prg_units, chr_units, 0x30, 0x08);
    data[8] = submapper << 4;
    data[10] = ram_shift;
    let prg_len = usize::from(prg_units) * 0x4000;
    let (prg, chr) = data[16..].split_at_mut(prg_len);
    prg.fill(0xff);
    for i in 0..=255u8 {
        prg[0x100 + usize::from(i)] = i;
    }
    for (bank, bytes) in chr.chunks_mut(0x2000).enumerate() {
        bytes.fill(bank as u8);
    }
    data
}

#[test]
fn cnrom_bank_select_wraps_by_the_chr_size_on_every_ppu_path() {
    // 32 KiB is the original board; 128 KiB and up are the oversize ones.
    for units in [1u8, 2, 4, 16, 128] {
        let mut cart = load_image(&cnrom_image(1, 2, units, 0)).unwrap();
        assert_eq!(cart.chr_read(0), 0, "powers up on bank 0");
        for value in 0..=255u8 {
            cart.cpu_write(0x8000, value);
            for addr in [0x0000u16, 0x1fff] {
                assert_eq!(cart.chr_read(addr), value % units);
                assert_eq!(cart.chr_io_read(addr), value % units);
                assert_eq!(cart.sprite_chr_read(addr), value % units);
            }
        }
    }
}

#[test]
fn cnrom_bus_conflicts_and_the_value_with_the_rom_byte() {
    // Submapper 2 declares them; submapper 0 (unknown) assumes the real board.
    for submapper in [0, 2] {
        let mut cart = load_image(&cnrom_image(submapper, 2, 128, 0)).unwrap();
        for rom_byte in 0..=255u8 {
            for value in [0x00, 0x03, 0x55, 0xaa, 0xff] {
                cart.cpu_write(0x8100 + u16::from(rom_byte), value);
                assert_eq!(cart.chr_read(0), (value & rom_byte) % 128, "{submapper}");
            }
        }
    }
}

#[test]
fn cnrom_submapper_1_has_no_bus_conflicts() {
    let mut cart = load_image(&cnrom_image(1, 2, 4, 0)).unwrap();
    cart.cpu_write(0x8100, 3); // the ROM byte there is 0
    assert_eq!(cart.chr_read(0), 3);
}

#[test]
fn cnrom_ines_1_images_have_bus_conflicts_like_the_real_board() {
    // Cybernoid relies on this: PRG bank 0 is all zeroes here.
    let mut cart = make_cart(3, 2, 4, false);
    cart.cpu_write(0x8000, 3);
    assert_eq!(cart.chr_read(0), 0);
    cart.cpu_write(0xc000, 3); // bank 1 is all ones: 3 & 1
    assert_eq!(cart.chr_read(0), 1);
}

#[test]
fn cnrom_security_diode_bits_select_nothing_extra() {
    let mut cart = load_image(&cnrom_image(0, 2, 4, 0)).unwrap();
    for value in [0x32u8, 0x22, 0x12, 0x02] {
        cart.cpu_write(0xffff, value);
        assert_eq!(cart.chr_read(0), 2, "${value:02x}");
    }
}

#[test]
fn cnrom_prg_is_fixed_and_16k_images_are_mirrored() {
    for (units, high) in [(1u8, 0u8), (2, 1)] {
        let mut cart = make_cart(3, units, 4, false);
        for value in [0, 1, 0xff] {
            cart.cpu_write(0xc000, value);
            assert_eq!((cart.cpu_read(0x8000), cart.cpu_read(0xffff)), (0, high));
        }
    }
}

#[test]
fn cnrom_register_decodes_all_of_8000_to_ffff_and_nothing_below() {
    let mut cart = load_image(&cnrom_image(1, 2, 4, 0)).unwrap();
    for addr in [0x8000u16, 0x9abc, 0xc000, 0xffff] {
        cart.cpu_write(addr, 2);
        assert_eq!(cart.chr_read(0), 2, "${addr:04x}");
        cart.cpu_write(addr, 0);
    }
    for addr in [0x4100u16, 0x5000, 0x6000, 0x7fff] {
        cart.cpu_write(addr, 3);
        assert_eq!(cart.chr_read(0), 0, "${addr:04x}");
    }
}

#[test]
fn cnrom_chr_rom_is_read_only_and_chr_ram_banks_are_writable() {
    let mut rom = load_image(&cnrom_image(1, 2, 4, 0)).unwrap();
    rom.chr_write(0, 0x77);
    rom.chr_io_write(1, 0x77);
    assert_eq!((rom.chr_read(0), rom.chr_read(1)), (0, 0));

    // Homebrew with 32 KiB of CHR RAM.
    let mut data = cnrom_image(1, 2, 0, 0);
    data[11] = 9;
    let mut ram = load_image(&data).unwrap();
    for bank in 0..4u8 {
        ram.cpu_write(0x8000, bank);
        ram.chr_io_write(0x1234, 0x40 + bank);
    }
    for bank in 0..4u8 {
        ram.cpu_write(0x8000, bank);
        assert_eq!(ram.chr_read(0x1234), 0x40 + bank);
    }
}

#[test]
fn cnrom_prg_ram_follows_the_header() {
    let mut none = load_image(&cnrom_image(0, 2, 4, 0)).unwrap();
    none.cpu_write(0x6000, 0x5a);
    assert_eq!(none.cpu_read_driven(0x6000), None);

    // Hayauchi Super Igo: 2 KiB, seen four times in the window.
    let mut small = load_image(&cnrom_image(0, 2, 4, 5)).unwrap();
    small.cpu_write(0x6001, 0x5a);
    for addr in [0x6001u16, 0x6801, 0x7001, 0x7801] {
        assert_eq!(small.cpu_read(addr), 0x5a, "${addr:04x}");
    }

    let mut ines = make_cart(3, 2, 4, false);
    ines.cpu_write(0x6000, 0x11);
    ines.cpu_write(0x6800, 0x22);
    assert_eq!((ines.cpu_read(0x6000), ines.cpu_read(0x6800)), (0x11, 0x22));
}

#[test]
fn cnrom_mirroring_is_fixed_by_the_header() {
    for vertical in [false, true] {
        let mut cart = make_cart(3, 2, 4, vertical);
        for value in [0, 0x10, 0xff] {
            cart.cpu_write(0xc000, value);
            assert_eq!(cart.mirroring_vertical, vertical);
        }
    }
}

/// A NES 2.0 mapper 7 image. Each 32 KiB bank is filled with its number.
fn axrom_image(submapper: u8, banks: u8, ram_shift: u8) -> Vec<u8> {
    let mut data = raw_ines(banks * 2, 0, 0x70, 0x08);
    data[8] = submapper << 4;
    data[10] = ram_shift;
    data[11] = 7; // 8 KiB CHR RAM
    for (bank, bytes) in data[16..].chunks_mut(0x8000).enumerate() {
        bytes.fill(bank as u8);
    }
    data
}

#[test]
fn axrom_register_picks_the_bank_and_the_nametable_page() {
    for banks in [1u8, 2, 4, 8, 16] {
        let mut cart = load_image(&axrom_image(0, banks, 0)).unwrap();
        for value in 0..=255u8 {
            cart.cpu_write(0x8000, value);
            let bank = (value & 0x0f) % banks;
            assert_eq!(cart.cpu_read(0x8000), bank, "{banks} banks, {value:#04x}");
            assert_eq!(cart.cpu_read(0xffff), bank, "{banks} banks, {value:#04x}");
            let page = if value & 0x10 == 0 {
                super::Mirroring::OneScreenLower
            } else {
                super::Mirroring::OneScreenUpper
            };
            assert_eq!(cart.mirroring, page, "{value:#04x}");
        }
    }
}

#[test]
fn axrom_powers_up_on_bank_0_and_the_lower_page_whatever_the_header_mirroring() {
    for vertical in [false, true] {
        let cart = make_cart(7, 8, 0, vertical);
        assert_eq!(cart.cpu_read(0x8000), 0);
        assert_eq!(cart.mirroring, super::Mirroring::OneScreenLower);
    }
}

#[test]
fn axrom_register_decodes_all_of_8000_to_ffff_and_nothing_below() {
    let mut cart = load_image(&axrom_image(0, 8, 0)).unwrap();
    for addr in [0x8000u16, 0x9abc, 0xc000, 0xffff] {
        cart.cpu_write(0x8000, 0);
        cart.cpu_write(addr, 3);
        assert_eq!(cart.cpu_read(0x8000), 3, "{addr:#06x}");
    }
    for addr in [0x4100u16, 0x5fff, 0x6000, 0x7fff] {
        cart.cpu_write(addr, 5);
        assert_eq!(cart.cpu_read(0x8000), 3, "{addr:#06x}");
    }
}

#[test]
fn axrom_submapper_2_ands_the_value_with_the_rom_byte() {
    let mut data = axrom_image(2, 8, 0);
    data[16] = 0xff; // bank 0, $8000
    data[17] = 0x02; // bank 0, $8001
    let mut cart = load_image(&data).unwrap();

    cart.cpu_write(0x8001, 0x17); // 0x17 & 0x02 = bank 2, lower page
    assert_eq!(cart.cpu_read(0x9000), 2);
    assert_eq!(cart.mirroring, super::Mirroring::OneScreenLower);

    // The ROM byte comes from the bank mapped now: bank 2 holds 2s.
    cart.cpu_write(0x9000, 0x1f);
    assert_eq!(cart.cpu_read(0x9000), 2);
}

#[test]
fn axrom_submappers_0_and_1_have_no_bus_conflicts() {
    for submapper in [0u8, 1] {
        let mut cart = load_image(&axrom_image(submapper, 8, 0)).unwrap();
        cart.cpu_write(0x8000, 0x15); // bank 0 reads as 0 everywhere
        assert_eq!(cart.cpu_read(0x8000), 5);
        assert_eq!(cart.mirroring, super::Mirroring::OneScreenUpper);
    }
}

#[test]
fn axrom_chr_ram_is_one_fixed_8k_bank() {
    let mut cart = load_image(&axrom_image(0, 8, 0)).unwrap();
    cart.chr_write(0x0000, 0x11);
    cart.chr_write(0x1fff, 0x22);
    for value in [0x00u8, 0x07, 0x10, 0xff] {
        cart.cpu_write(0x8000, value);
        assert_eq!((cart.chr_read(0x0000), cart.chr_read(0x1fff)), (0x11, 0x22));
    }
}

#[test]
fn axrom_prg_ram_follows_the_header() {
    let mut none = load_image(&axrom_image(0, 4, 0)).unwrap();
    none.cpu_write(0x6000, 0x5a);
    assert_eq!(none.cpu_read_driven(0x6000), None);

    let mut ram = load_image(&axrom_image(0, 4, 7)).unwrap(); // 8 KiB
    ram.cpu_write(0x7fff, 0x5a);
    assert_eq!(ram.cpu_read_driven(0x7fff), Some(0x5a));

    // iNES 1.0 cannot say, so it keeps 8 KiB.
    let mut ines = make_cart(7, 8, 0, false);
    ines.cpu_write(0x6000, 0xa5);
    assert_eq!(ines.cpu_read_driven(0x6000), Some(0xa5));
}

/// A NES 2.0 mapper 66 image. PRG bank `n` (32 KiB) is filled with `n`; CHR
/// bank `n` (8 KiB) is filled with `n`. `chr_ram_shift` is the NES 2.0 CHR RAM
/// size shift (0 for none); with no CHR banks it is the board's CHR RAM.
fn gxrom_image(
    submapper: u8,
    prg_banks: u8,
    chr_banks: u8,
    ram_shift: u8,
    chr_ram_shift: u8,
) -> Vec<u8> {
    let mut data = raw_ines(prg_banks * 2, chr_banks, 0x20, 0x48);
    data[8] = submapper << 4;
    data[10] = ram_shift;
    data[11] = chr_ram_shift;
    let (prg, chr) = data[16..].split_at_mut(usize::from(prg_banks) * 0x8000);
    for (bank, bytes) in prg.chunks_mut(0x8000).enumerate() {
        bytes.fill(bank as u8);
    }
    for (bank, bytes) in chr.chunks_mut(0x2000).enumerate() {
        bytes.fill(bank as u8);
    }
    data
}

/// The wiki's register layout, `xxPP xxCC`, as an oracle: (PRG bank, CHR bank).
fn gxrom_oracle(value: u8, prg_banks: u8, chr_banks: u8) -> (u8, u8) {
    (((value >> 4) & 3) % prg_banks, (value & 3) % chr_banks)
}

#[test]
fn gxrom_register_matches_the_wiki_layout_for_every_value_and_size() {
    for prg_banks in [1u8, 2, 3, 4] {
        for chr_banks in [1u8, 2, 4] {
            let mut cart = load_image(&gxrom_image(0, prg_banks, chr_banks, 0, 0)).unwrap();
            for value in 0..=255u8 {
                cart.cpu_write(0x8000, value);
                let (prg, chr) = gxrom_oracle(value, prg_banks, chr_banks);
                let what = format!("{prg_banks} PRG, {chr_banks} CHR, {value:#04x}");
                for addr in [0x8000u16, 0xbfff, 0xc000, 0xffff] {
                    assert_eq!(cart.cpu_read(addr), prg, "PRG {addr:#06x}: {what}");
                }
                for addr in [0x0000u16, 0x0fff, 0x1000, 0x1fff] {
                    assert_eq!(cart.chr_read(addr), chr, "CHR {addr:#06x}: {what}");
                }
            }
        }
    }
}

#[test]
fn gxrom_powers_up_on_prg_bank_0_and_chr_bank_0_whatever_the_header_mirroring() {
    for vertical in [false, true] {
        let cart = make_cart(66, 8, 4, vertical);
        assert_eq!((cart.cpu_read(0x8000), cart.chr_read(0)), (0, 0));
    }
}

#[test]
fn gxrom_register_decodes_all_of_8000_to_ffff_and_nothing_below() {
    let mut cart = load_image(&gxrom_image(0, 4, 4, 0, 0)).unwrap();
    for addr in [0x8000u16, 0x9abc, 0xc000, 0xffff] {
        cart.cpu_write(0x8000, 0);
        cart.cpu_write(addr, 0x21);
        assert_eq!(
            (cart.cpu_read(0x8000), cart.chr_read(0)),
            (2, 1),
            "{addr:#06x}"
        );
    }
    for addr in [0x4100u16, 0x5fff, 0x6000, 0x7fff] {
        cart.cpu_write(addr, 0x33);
        assert_eq!(
            (cart.cpu_read(0x8000), cart.chr_read(0)),
            (2, 1),
            "{addr:#06x}"
        );
    }
}

/// MHROM has 64 KiB of PRG: bit 5 is not connected and the image wraps.
#[test]
fn gxrom_mhrom_64k_prg_ignores_bit_5() {
    let mut cart = load_image(&gxrom_image(0, 2, 4, 0, 0)).unwrap();
    for (value, bank) in [(0x00u8, 0u8), (0x10, 1), (0x20, 0), (0x30, 1)] {
        cart.cpu_write(0x8000, value);
        assert_eq!(cart.cpu_read(0x8000), bank, "{value:#04x}");
    }
}

#[test]
fn gxrom_16k_prg_is_mirrored_through_the_window() {
    let mut cart = make_cart(66, 1, 4, false);
    for value in [0x00u8, 0x10, 0x20, 0x30] {
        cart.cpu_write(0x8000, value);
        assert_eq!(cart.cpu_read(0x8000), 0);
        assert_eq!(cart.cpu_read(0xc000), 0);
        assert_eq!(cart.cpu_read(0xffff), 0);
    }
}

#[test]
fn gxrom_submapper_2_ands_the_value_with_the_rom_byte() {
    let mut data = gxrom_image(2, 4, 4, 0, 0);
    data[16] = 0xff; // bank 0, $8000
    data[17] = 0x21; // bank 0, $8001
    let mut cart = load_image(&data).unwrap();

    cart.cpu_write(0x8001, 0x33); // 0x33 & 0x21 = PRG 2, CHR 1
    assert_eq!((cart.cpu_read(0x9000), cart.chr_read(0)), (2, 1));

    // The ROM byte comes from the bank mapped now: bank 2 holds 2s.
    cart.cpu_write(0x9000, 0x33); // 0x33 & 0x02 = PRG 0, CHR 2
    assert_eq!((cart.cpu_read(0x9000), cart.chr_read(0)), (0, 2));
}

#[test]
fn gxrom_submappers_0_and_1_and_ines_1_have_no_bus_conflicts() {
    for submapper in [0u8, 1] {
        let mut cart = load_image(&gxrom_image(submapper, 4, 4, 0, 0)).unwrap();
        cart.cpu_write(0x8000, 0x33); // bank 0 reads as 0 everywhere
        assert_eq!((cart.cpu_read(0x8000), cart.chr_read(0)), (3, 3));
    }
    let mut ines = make_cart(66, 8, 4, false);
    ines.cpu_write(0x8000, 0x13);
    assert_eq!((ines.cpu_read(0x8000), ines.chr_read(0)), (2, 3));
}

#[test]
fn gxrom_mirroring_is_fixed_by_the_header() {
    for vertical in [false, true] {
        let mut cart = make_cart(66, 4, 4, vertical);
        for value in [0x00u8, 0x13, 0xff] {
            cart.cpu_write(0xc000, value);
            assert_eq!(cart.mirroring_vertical, vertical);
        }
    }
}

#[test]
fn gxrom_chr_rom_is_read_only() {
    let mut cart = load_image(&gxrom_image(0, 4, 4, 0, 0)).unwrap();
    cart.cpu_write(0x8000, 0x02);
    cart.chr_write(0x0000, 0x55);
    cart.chr_io_write(0x1fff, 0x66);
    assert_eq!((cart.chr_read(0x0000), cart.chr_read(0x1fff)), (2, 2));
}

/// Homebrew with CHR RAM: one 8 KiB bank whatever the register says.
#[test]
fn gxrom_chr_ram_is_one_fixed_8k_bank() {
    let mut cart = load_image(&gxrom_image(0, 4, 0, 0, 7)).unwrap();
    cart.chr_write(0x0000, 0x11);
    cart.chr_write(0x1fff, 0x22);
    for value in [0x00u8, 0x03, 0x10, 0xff] {
        cart.cpu_write(0x8000, value);
        assert_eq!((cart.chr_read(0x0000), cart.chr_read(0x1fff)), (0x11, 0x22));
    }
}

/// A NES 2.0 header may declare less than 8 KiB of CHR RAM; the PPU must not
/// read past it.
#[test]
fn gxrom_small_chr_ram_never_indexes_past_its_end() {
    let mut cart = load_image(&gxrom_image(0, 4, 0, 0, 5)).unwrap(); // 2 KiB
    for value in [0x00u8, 0x03, 0xff] {
        cart.cpu_write(0x8000, value);
        for addr in [0x0000u16, 0x07ff, 0x0800, 0x1fff] {
            cart.chr_write(addr, 0x5a);
            let _ = cart.chr_read(addr);
            let _ = cart.chr_io_read(addr);
        }
    }
}

#[test]
fn gxrom_prg_ram_follows_the_header() {
    let mut none = load_image(&gxrom_image(0, 4, 4, 0, 0)).unwrap();
    none.cpu_write(0x6000, 0x5a);
    assert_eq!(none.cpu_read_driven(0x6000), None);

    let mut ram = load_image(&gxrom_image(0, 4, 4, 7, 0)).unwrap(); // 8 KiB
    ram.cpu_write(0x7fff, 0x5a);
    assert_eq!(ram.cpu_read_driven(0x7fff), Some(0x5a));

    // iNES 1.0 cannot say, so it keeps 8 KiB.
    let mut ines = make_cart(66, 8, 4, false);
    ines.cpu_write(0x6000, 0xa5);
    assert_eq!(ines.cpu_read_driven(0x6000), Some(0xa5));
}

/// The register has two bits for each bank, as on the stock boards. A larger
/// image (the wiki's 74HC377 "oversize" idea) has banks that cannot be
/// selected; no known cartridge or game uses it.
#[test]
fn gxrom_oversize_images_reach_only_four_banks_of_each() {
    let mut cart = load_image(&gxrom_image(0, 8, 8, 0, 0)).unwrap();
    let mut prg = std::collections::BTreeSet::new();
    let mut chr = std::collections::BTreeSet::new();
    for value in 0..=255u8 {
        cart.cpu_write(0x8000, value);
        prg.insert(cart.cpu_read(0x8000));
        chr.insert(cart.chr_read(0));
    }
    assert_eq!(prg.into_iter().collect::<Vec<_>>(), [0, 1, 2, 3]);
    assert_eq!(chr.into_iter().collect::<Vec<_>>(), [0, 1, 2, 3]);
}

/// A NES 2.0 mapper 11 image. PRG bank `n` (32 KiB) is filled with `n`; CHR
/// bank `n` (8 KiB) is filled with `n`. `ram_shift` is the NES 2.0 PRG RAM size
/// shift (0 for none) and `chr_ram_shift` the CHR RAM one (0 for none; with no
/// CHR banks it is the board's CHR RAM). Mirroring is horizontal unless
/// `vertical`.
fn color_dreams_image(
    submapper: u8,
    prg_banks: u8,
    chr_banks: u8,
    ram_shift: u8,
    chr_ram_shift: u8,
    vertical: bool,
) -> Vec<u8> {
    let mut data = raw_ines(prg_banks * 2, chr_banks, 0xb0 | vertical as u8, 0x08);
    data[8] = submapper << 4;
    data[10] = ram_shift;
    data[11] = chr_ram_shift;
    let (prg, chr) = data[16..].split_at_mut(usize::from(prg_banks) * 0x8000);
    for (bank, bytes) in prg.chunks_mut(0x8000).enumerate() {
        bytes.fill(bank as u8);
    }
    for (bank, bytes) in chr.chunks_mut(0x2000).enumerate() {
        bytes.fill(bank as u8);
    }
    data
}

/// The wiki's register layout, `CCCC LLPP`, as an oracle: (PRG bank, CHR bank).
/// Bits 3-2 (`LL`) only drive the lockout-defeat charge pump.
fn color_dreams_oracle(value: u8, prg_banks: u8, chr_banks: u8) -> (u8, u8) {
    ((value & 0b0000_0011) % prg_banks, (value >> 4) % chr_banks)
}

#[test]
fn color_dreams_register_matches_the_wiki_layout_for_every_value_and_size() {
    for prg_banks in [1u8, 2, 4] {
        for chr_banks in [1u8, 2, 4, 8, 16] {
            let mut cart =
                load_image(&color_dreams_image(0, prg_banks, chr_banks, 0, 0, false)).unwrap();
            for value in 0..=255u8 {
                cart.cpu_write(0x8000, value);
                let (prg, chr) = color_dreams_oracle(value, prg_banks, chr_banks);
                let what = format!("{prg_banks} PRG, {chr_banks} CHR, {value:#04x}");
                for addr in [0x8000u16, 0xbfff, 0xc000, 0xffff] {
                    assert_eq!(cart.cpu_read(addr), prg, "PRG {addr:#06x}: {what}");
                }
                for addr in [0x0000u16, 0x0fff, 0x1000, 0x1fff] {
                    assert_eq!(cart.chr_read(addr), chr, "CHR {addr:#06x}: {what}");
                }
            }
        }
    }
}

/// Bits 3-2 only feed the lockout-defeat circuit; they must never move a bank.
#[test]
fn color_dreams_lockout_defeat_bits_select_nothing() {
    let mut cart = load_image(&color_dreams_image(0, 4, 16, 0, 0, false)).unwrap();
    for value in 0..=255u8 {
        cart.cpu_write(0x8000, value & !0b1100);
        let without = (cart.cpu_read(0x8000), cart.chr_read(0));
        cart.cpu_write(0x8000, value | 0b1100);
        assert_eq!(
            (cart.cpu_read(0x8000), cart.chr_read(0)),
            without,
            "{value:#04x}"
        );
    }
}

#[test]
fn color_dreams_powers_up_on_prg_bank_0_and_chr_bank_0_whatever_the_header_mirroring() {
    for vertical in [false, true] {
        let cart = make_cart(11, 8, 16, vertical);
        assert_eq!((cart.cpu_read(0x8000), cart.chr_read(0)), (0, 0));
    }
}

#[test]
fn color_dreams_register_decodes_all_of_8000_to_ffff_and_nothing_below() {
    let mut cart = load_image(&color_dreams_image(0, 4, 16, 0, 0, false)).unwrap();
    for addr in [0x8000u16, 0x9abc, 0xc000, 0xffff] {
        cart.cpu_write(0x8000, 0);
        cart.cpu_write(addr, 0x52);
        assert_eq!(
            (cart.cpu_read(0x8000), cart.chr_read(0)),
            (2, 5),
            "{addr:#06x}"
        );
    }
    for addr in [0x4100u16, 0x5fff, 0x6000, 0x7fff] {
        cart.cpu_write(addr, 0x33);
        assert_eq!(
            (cart.cpu_read(0x8000), cart.chr_read(0)),
            (2, 5),
            "{addr:#06x}"
        );
    }
}

/// The *Holy Mapperel* size (64 KiB PRG): bit 1 selects nothing and the image
/// wraps.
#[test]
fn color_dreams_64k_prg_wraps_on_bit_1() {
    let mut cart = load_image(&color_dreams_image(0, 2, 8, 0, 0, false)).unwrap();
    for (value, bank) in [(0x00u8, 0u8), (0x01, 1), (0x02, 0), (0x03, 1)] {
        cart.cpu_write(0x8000, value);
        assert_eq!(cart.cpu_read(0x8000), bank, "{value:#04x}");
    }
}

#[test]
fn color_dreams_16k_prg_is_mirrored_through_the_window() {
    let mut cart = make_cart(11, 1, 16, false);
    for value in 0..4u8 {
        cart.cpu_write(0x8000, value);
        assert_eq!(cart.cpu_read(0x8000), 0);
        assert_eq!(cart.cpu_read(0xc000), 0);
        assert_eq!(cart.cpu_read(0xffff), 0);
    }
}

#[test]
fn color_dreams_submapper_2_ands_the_value_with_the_rom_byte() {
    let mut data = color_dreams_image(2, 4, 16, 0, 0, false);
    data[16] = 0xff; // bank 0, $8000
    data[17] = 0x52; // bank 0, $8001
    let mut cart = load_image(&data).unwrap();

    cart.cpu_write(0x8001, 0xf3); // 0xf3 & 0x52 = PRG 2, CHR 5
    assert_eq!((cart.cpu_read(0x9000), cart.chr_read(0)), (2, 5));

    // The ROM byte comes from the bank mapped now: bank 2 holds 2s.
    cart.cpu_write(0x9000, 0xf3); // 0xf3 & 0x02 = PRG 2, CHR 0
    assert_eq!((cart.cpu_read(0x9000), cart.chr_read(0)), (2, 0));
}

/// *Free Fall* has no bus conflicts and breaks if they are emulated, and an
/// iNES 1.0 header cannot say which board it is.
#[test]
fn color_dreams_submappers_0_and_1_and_ines_1_have_no_bus_conflicts() {
    for submapper in [0u8, 1] {
        let mut cart = load_image(&color_dreams_image(submapper, 4, 16, 0, 0, false)).unwrap();
        cart.cpu_write(0x8000, 0xf3); // bank 0 reads as 0 everywhere
        assert_eq!((cart.cpu_read(0x8000), cart.chr_read(0)), (3, 15));
    }
    let mut ines = make_cart(11, 8, 16, false);
    ines.cpu_write(0x8000, 0xe2); // `make_cart` fills PRG per 16 KiB: 32 KiB bank 2 is unit 4
    assert_eq!((ines.cpu_read(0x8000), ines.chr_read(0)), (4, 14));
}

#[test]
fn color_dreams_mirroring_is_fixed_by_the_header() {
    for vertical in [false, true] {
        let mut cart = make_cart(11, 4, 16, vertical);
        for value in [0x00u8, 0x13, 0xff] {
            cart.cpu_write(0xc000, value);
            assert_eq!(cart.mirroring_vertical, vertical);
        }
        let mut nes2 = load_image(&color_dreams_image(0, 4, 16, 0, 0, vertical)).unwrap();
        for value in [0x00u8, 0x13, 0xff] {
            nes2.cpu_write(0xc000, value);
            assert_eq!(nes2.mirroring_vertical, vertical);
        }
    }
}

#[test]
fn color_dreams_chr_rom_is_read_only() {
    let mut cart = load_image(&color_dreams_image(0, 4, 16, 0, 0, false)).unwrap();
    cart.cpu_write(0x8000, 0x20);
    cart.chr_write(0x0000, 0x55);
    cart.chr_io_write(0x1fff, 0x66);
    assert_eq!((cart.chr_read(0x0000), cart.chr_read(0x1fff)), (2, 2));
}

/// The *Holy Mapperel* CHR RAM image: 32 KiB, four 8 KiB banks selected by the
/// low two CHR bits; the upper two bits are not wired to anything.
#[test]
fn color_dreams_32k_chr_ram_has_four_banks_that_follow_the_register() {
    let mut cart = load_image(&color_dreams_image(0, 2, 0, 0, 9, false)).unwrap();
    for bank in 0..4u8 {
        cart.cpu_write(0x8000, bank << 4);
        cart.chr_write(0x0000, 0x10 + bank);
        cart.chr_write(0x1fff, 0x20 + bank);
    }
    for bank in 0..4u8 {
        cart.cpu_write(0x8000, bank << 4);
        assert_eq!(
            (cart.chr_read(0x0000), cart.chr_read(0x1fff)),
            (0x10 + bank, 0x20 + bank),
            "bank {bank}"
        );
        // Bank + 4 is the same RAM again.
        cart.cpu_write(0x8000, (bank + 4) << 4);
        assert_eq!(cart.chr_read(0x0000), 0x10 + bank, "alias of bank {bank}");
    }
}

/// A NES 2.0 header may declare less than 8 KiB of CHR RAM; the PPU must not
/// read past it.
#[test]
fn color_dreams_small_chr_ram_never_indexes_past_its_end() {
    let mut cart = load_image(&color_dreams_image(0, 2, 0, 0, 5, false)).unwrap(); // 2 KiB
    for value in [0x00u8, 0x30, 0xf0, 0xff] {
        cart.cpu_write(0x8000, value);
        for addr in [0x0000u16, 0x07ff, 0x0800, 0x1fff] {
            cart.chr_write(addr, 0x5a);
            let _ = cart.chr_read(addr);
            let _ = cart.chr_io_read(addr);
        }
    }
}

/// The board has no PRG RAM, so the window floats unless the header declares
/// some.
#[test]
fn color_dreams_prg_ram_follows_the_header() {
    let mut none = load_image(&color_dreams_image(0, 4, 16, 0, 0, false)).unwrap();
    none.cpu_write(0x6000, 0x5a);
    assert_eq!(none.cpu_read_driven(0x6000), None);
    assert_eq!(none.cpu_read_driven(0x7fff), None);

    let mut ram = load_image(&color_dreams_image(0, 4, 16, 7, 0, false)).unwrap(); // 8 KiB
    ram.cpu_write(0x7fff, 0x5a);
    assert_eq!(ram.cpu_read_driven(0x7fff), Some(0x5a));

    // iNES 1.0 cannot say, so it keeps 8 KiB.
    let mut ines = make_cart(11, 8, 16, false);
    ines.cpu_write(0x6000, 0xa5);
    assert_eq!(ines.cpu_read_driven(0x6000), Some(0xa5));
}

/// The register has two PRG and four CHR bits, as on the stock board. A larger
/// image has banks that cannot be selected; no known cartridge or game uses it.
#[test]
fn color_dreams_oversize_images_reach_only_four_prg_and_sixteen_chr_banks() {
    let mut cart = load_image(&color_dreams_image(0, 8, 32, 0, 0, false)).unwrap();
    let mut prg = std::collections::BTreeSet::new();
    let mut chr = std::collections::BTreeSet::new();
    for value in 0..=255u8 {
        cart.cpu_write(0x8000, value);
        prg.insert(cart.cpu_read(0x8000));
        chr.insert(cart.chr_read(0));
    }
    assert_eq!(prg.into_iter().collect::<Vec<_>>(), [0, 1, 2, 3]);
    assert_eq!(
        chr.into_iter().collect::<Vec<_>>(),
        (0..16).collect::<Vec<_>>()
    );
}

// ---- Camerica / Codemasters (mapper 71) -------------------------------------

/// A NES 2.0 mapper 71 image. PRG bank `n` (16 KiB) is filled with `n`; CHR
/// bank `n` (8 KiB) is filled with `n`. `ram_shift` is the NES 2.0 PRG RAM size
/// shift (0 for none). With no CHR banks the board's 8 KiB of CHR RAM is used.
/// Mirroring is horizontal unless `vertical`.
fn camerica_image(
    submapper: u8,
    prg_banks: u8,
    chr_banks: u8,
    ram_shift: u8,
    vertical: bool,
) -> Vec<u8> {
    let mut data = raw_ines(prg_banks, chr_banks, 0x70 | vertical as u8, 0x48);
    data[8] = submapper << 4;
    data[10] = ram_shift;
    let (prg, chr) = data[16..].split_at_mut(usize::from(prg_banks) * 0x4000);
    for (bank, bytes) in prg.chunks_mut(0x4000).enumerate() {
        bytes.fill(bank as u8);
    }
    for (bank, bytes) in chr.chunks_mut(0x2000).enumerate() {
        bytes.fill(bank as u8);
    }
    data
}

/// The wiki's bank register as an oracle: `$C000-$FFFF` selects the 16 KiB bank
/// at `$8000`. The BF9093 has 4 bits and the BF9097 (Fire Hawk, submapper 1)
/// has 3; unconnected high bits are the same as a wrap by the image size.
fn camerica_oracle(value: u8, submapper: u8, prg_banks: u8) -> u8 {
    let mask = if submapper == 1 { 0x07 } else { 0x0f };
    (value & mask) % prg_banks
}

#[test]
fn camerica_bank_register_matches_the_wiki_for_every_value_and_size() {
    for submapper in [0u8, 1] {
        for prg_banks in [2u8, 4, 8, 16] {
            let mut cart = load_image(&camerica_image(submapper, prg_banks, 0, 0, false)).unwrap();
            for value in 0..=255u8 {
                // $C000-$FFFF is the register; the address inside it is irrelevant.
                for write_at in [0xc000u16, 0xdfff, 0xe000, 0xffff] {
                    cart.cpu_write(write_at, value);
                    let what = format!("sub {submapper}, {prg_banks} banks, {value:#04x}");
                    let bank = camerica_oracle(value, submapper, prg_banks);
                    for addr in [0x8000u16, 0xa000, 0xbfff] {
                        assert_eq!(cart.cpu_read(addr), bank, "{addr:#06x}: {what}");
                    }
                    for addr in [0xc000u16, 0xdfff, 0xffff] {
                        assert_eq!(
                            cart.cpu_read(addr),
                            prg_banks - 1,
                            "fixed {addr:#06x}: {what}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn camerica_powers_up_on_bank_0_with_the_last_bank_fixed() {
    for submapper in [0u8, 1] {
        let cart = load_image(&camerica_image(submapper, 8, 0, 0, false)).unwrap();
        assert_eq!(cart.cpu_read(0x8000), 0);
        assert_eq!(cart.cpu_read(0xc000), 7);
        assert_eq!(cart.cpu_read(0xfffc), 7);
    }
}

/// Only `$C000-$FFFF` is the bank register. The mirroring register at
/// `$8000-$9FFF` must never touch the bank, and nothing below `$8000` decodes.
#[test]
fn camerica_bank_register_is_c000_to_ffff_only() {
    for submapper in [0u8, 1] {
        let mut cart = load_image(&camerica_image(submapper, 8, 0, 0, false)).unwrap();
        cart.cpu_write(0xc000, 5);
        for addr in [
            0x4100u16, 0x5fff, 0x6000, 0x7fff, 0x8000, 0x9000, 0xa000, 0xbfff,
        ] {
            cart.cpu_write(addr, 0x02);
            assert_eq!(
                cart.cpu_read(0x8000),
                5,
                "sub {submapper}: write at {addr:#06x}"
            );
        }
    }
}

/// The wiki says the boards have no bus conflicts: the ROM byte under the write
/// does not change the value the register takes.
#[test]
fn camerica_has_no_bus_conflicts() {
    for submapper in [0u8, 1] {
        let mut data = camerica_image(submapper, 16, 0, 0, false);
        // Byte at $D000 of the fixed bank (bank 15) is $05.
        data[16 + 15 * 0x4000 + 0x1000] = 0x05;
        let mut cart = load_image(&data).unwrap();
        // $0A & $05 would be 0; without a conflict the register takes $0A
        // (BF9097 keeps three bits: $0A -> 2).
        cart.cpu_write(0xd000, 0x0a);
        let expected = if submapper == 1 { 2 } else { 10 };
        assert_eq!(cart.cpu_read(0x8000), expected, "submapper {submapper}");
    }
}

/// Boards other than Fire Hawk have fixed solder-pad mirroring. FCEUX's rule
/// for headers that cannot say (iNES 1.0, submapper 0): fixed mirroring until
/// `$9000-$9FFF` is first written, and `$8000-$8FFF` is ignored (*Micro
/// Machines* and *Ultimate Stuntman* write `$00` to `$8000` at startup).
#[test]
fn camerica_submapper_0_keeps_header_mirroring_until_9000_is_written() {
    for vertical in [false, true] {
        let header = if vertical {
            super::Mirroring::Vertical
        } else {
            super::Mirroring::Horizontal
        };
        let mut cart = load_image(&camerica_image(0, 8, 0, 0, vertical)).unwrap();
        assert_eq!(cart.mirroring, header);

        cart.cpu_write(0x8000, 0x00);
        cart.cpu_write(0x8fff, 0x10);
        cart.cpu_write(0xa000, 0x10);
        assert_eq!(cart.mirroring, header, "only $9000-$9FFF is the register");

        cart.cpu_write(0x9000, 0x10);
        assert_eq!(cart.mirroring, super::Mirroring::OneScreenUpper);
        cart.cpu_write(0x9fff, 0x00);
        assert_eq!(cart.mirroring, super::Mirroring::OneScreenLower);
        // Bit 4 alone counts.
        cart.cpu_write(0x9000, 0xef);
        assert_eq!(cart.mirroring, super::Mirroring::OneScreenLower);
        cart.cpu_write(0x9000, 0x10);
        assert_eq!(cart.mirroring, super::Mirroring::OneScreenUpper);
    }
}

/// NES 2.0 submapper 1 is the BF9097 (*Fire Hawk*): the mirroring register is
/// there from power-up and decodes all of `$8000-$9FFF` (wiki).
#[test]
fn camerica_submapper_1_mirroring_register_decodes_8000_to_9fff() {
    let mut cart = load_image(&camerica_image(1, 8, 0, 0, true)).unwrap();
    assert_eq!(cart.mirroring, super::Mirroring::Vertical);
    for addr in [0x8000u16, 0x8fff, 0x9000, 0x9fff] {
        cart.cpu_write(addr, 0x10);
        assert_eq!(
            cart.mirroring,
            super::Mirroring::OneScreenUpper,
            "{addr:#06x}"
        );
        cart.cpu_write(addr, 0x00);
        assert_eq!(
            cart.mirroring,
            super::Mirroring::OneScreenLower,
            "{addr:#06x}"
        );
    }
    // $A000-$BFFF decodes nothing.
    cart.cpu_write(0xa000, 0x10);
    assert_eq!(cart.mirroring, super::Mirroring::OneScreenLower);
}

/// The board has 8 KiB of CHR RAM that is not banked, whatever the header says
/// about the bank register; a CHR ROM header (a hack) is read-only.
#[test]
fn camerica_chr_is_one_fixed_8k_bank() {
    let mut cart = load_image(&camerica_image(0, 8, 0, 0, false)).unwrap();
    cart.chr_write(0x0000, 0x11);
    cart.chr_write(0x1fff, 0x22);
    cart.cpu_write(0xc000, 3);
    cart.cpu_write(0x9000, 0x10);
    assert_eq!(cart.chr_read(0x0000), 0x11);
    assert_eq!(cart.chr_read(0x1fff), 0x22);

    let mut rom = load_image(&camerica_image(0, 8, 1, 0, false)).unwrap();
    rom.chr_write(0x0000, 0x55);
    assert_eq!(rom.chr_read(0x0000), 0);
}

/// The boards have no PRG RAM. `$6000-$7FFF` is RAM only as a NES 2.0 header
/// declares it, and open bus otherwise; iNES 1.0 images keep 8 KiB like the
/// other discrete boards.
#[test]
fn camerica_prg_ram_follows_the_header() {
    for submapper in [0u8, 1] {
        let mut none = load_image(&camerica_image(submapper, 8, 0, 0, false)).unwrap();
        none.cpu_write(0x6000, 0x5a);
        assert_eq!(none.cpu_read_driven(0x6000), None, "submapper {submapper}");
        assert_eq!(none.cpu_read_driven(0x7fff), None, "submapper {submapper}");

        let mut ram = load_image(&camerica_image(submapper, 8, 0, 7, false)).unwrap(); // 8 KiB
        ram.cpu_write(0x7fff, 0x5a);
        assert_eq!(ram.cpu_read_driven(0x7fff), Some(0x5a));
    }

    let mut ines = make_cart(71, 8, 0, false);
    ines.cpu_write(0x6000, 0xa5);
    assert_eq!(ines.cpu_read_driven(0x6000), Some(0xa5));
}

/// A trimmed or odd-sized dump never indexes out of bounds and still boots from
/// its real last bank.
#[test]
fn camerica_odd_sized_images_boot_from_the_last_bank() {
    // 3 banks: the fixed window is the real last one.
    let cart = load_image(&camerica_image(0, 3, 0, 0, false)).unwrap();
    assert_eq!(cart.cpu_read(0xc000), 2);
    // 1 bank: both windows show it.
    let cart = load_image(&camerica_image(0, 1, 0, 0, false)).unwrap();
    assert_eq!(cart.cpu_read(0x8000), 0);
    assert_eq!(cart.cpu_read(0xc000), 0);
}

// ---- Mappers 79 and 146: NINA-03 / NINA-06 and Sachen 3015 ------------------

/// A mapper 79 or 146 image with `prg_banks` 32 KiB banks and `chr_banks` 8 KiB
/// banks, each filled with its own index. `nes2` selects a NES 2.0 header (then
/// `ram_shift` is the PRG RAM size shift, `chr_ram_shift` the CHR RAM one).
fn nina03_image(
    mapper: u16,
    prg_banks: u8,
    chr_banks: u8,
    nes2: bool,
    ram_shift: u8,
    chr_ram_shift: u8,
    vertical: bool,
) -> Vec<u8> {
    let flags6 = ((mapper & 0x0f) as u8) << 4 | vertical as u8;
    let flags7 = (mapper & 0xf0) as u8 | if nes2 { 0x08 } else { 0 };
    let mut data = raw_ines(prg_banks * 2, chr_banks, flags6, flags7);
    if nes2 {
        data[10] = ram_shift;
        data[11] = chr_ram_shift;
    }
    let (prg, chr) = data[16..].split_at_mut(usize::from(prg_banks) * 0x8000);
    for (bank, bytes) in prg.chunks_mut(0x8000).enumerate() {
        bytes.fill(bank as u8);
    }
    for (bank, bytes) in chr.chunks_mut(0x2000).enumerate() {
        bytes.fill(bank as u8);
    }
    data
}

/// The wiki's register, `xxxx PCCC`, as an oracle: (PRG bank, CHR bank). Bits 7-4
/// are not connected and the image size wraps the numbers.
fn nina03_oracle(value: u8, prg_banks: u8, chr_banks: u8) -> (u8, u8) {
    (((value >> 3) & 1) % prg_banks, (value & 7) % chr_banks)
}

/// Every register value on every image size, on both mapper numbers, at several
/// addresses the decode covers: the wiki layout decides.
#[test]
fn nina03_register_matches_the_wiki_layout_for_every_value_and_size() {
    for mapper in [79u16, 146] {
        for prg_banks in [1u8, 2] {
            for chr_banks in [1u8, 2, 4, 8] {
                let mut cart = load_image(&nina03_image(
                    mapper, prg_banks, chr_banks, true, 0, 0, false,
                ))
                .unwrap();
                for value in 0..=255u8 {
                    for write_at in [0x4100u16, 0x41ff, 0x4300, 0x5d55, 0x5f00, 0x5fff] {
                        cart.cpu_write(write_at, value);
                        let (prg, chr) = nina03_oracle(value, prg_banks, chr_banks);
                        let what = format!(
                            "mapper {mapper}, {prg_banks}+{chr_banks} banks, {value:#04x} at {write_at:#06x}"
                        );
                        for addr in [0x8000u16, 0xbfff, 0xc000, 0xffff] {
                            assert_eq!(cart.cpu_read(addr), prg, "{addr:#06x}: {what}");
                        }
                        for addr in [0x0000u16, 0x0fff, 0x1000, 0x1fff] {
                            assert_eq!(cart.chr_read(addr), chr, "{addr:#06x}: {what}");
                        }
                    }
                }
            }
        }
    }
}

/// The register answers exactly where `addr & 0xE100 == 0x4100`; no other address
/// from `$4020` up changes the banks, including all of `$6000-$FFFF`.
#[test]
fn nina03_register_decodes_exactly_the_wiki_address_pattern() {
    for mapper in [79u16, 146] {
        let mut cart = load_image(&nina03_image(mapper, 2, 8, true, 7, 0, false)).unwrap();
        for addr in 0x4020..=0xffffu16 {
            cart.cpu_write(0x4100, 0x00); // PRG 0, CHR 0
            cart.cpu_write(addr, 0x0b); // PRG 1, CHR 3 if this is the register
            let hit = cart.cpu_read(0x8000) == 1 && cart.chr_read(0) == 3;
            let miss = cart.cpu_read(0x8000) == 0 && cart.chr_read(0) == 0;
            assert!(
                hit ^ miss,
                "mapper {mapper}: {addr:#06x} left a half-switched state"
            );
            assert_eq!(
                hit,
                addr & 0xe100 == 0x4100,
                "mapper {mapper}: {addr:#06x} {}",
                if hit {
                    "decoded but should not"
                } else {
                    "does not decode"
                }
            );
        }
    }
}

#[test]
fn nina03_powers_up_on_bank_0() {
    for mapper in [79u16, 146] {
        let cart = load_image(&nina03_image(mapper, 2, 8, true, 0, 0, false)).unwrap();
        assert_eq!(cart.cpu_read(0x8000), 0);
        assert_eq!(cart.cpu_read(0xffff), 0);
        assert_eq!(cart.chr_read(0), 0);
    }
}

/// The register is write-only: reading the window gives open bus (nothing drives it).
#[test]
fn nina03_register_window_reads_open_bus() {
    let mut cart = load_image(&nina03_image(79, 2, 8, true, 0, 0, false)).unwrap();
    cart.cpu_write(0x4100, 0x0f);
    for addr in [0x4100u16, 0x41ff, 0x5100, 0x5fff, 0x4200] {
        assert_eq!(cart.cpu_read_driven(addr), None, "{addr:#06x}");
    }
}

/// The wiki notes FCEUX's extra CNROM register at `$8000-$FFFF` for mapper 79 only;
/// the board has nothing there, so writes in ROM space change nothing.
#[test]
fn nina03_ignores_writes_in_rom_space() {
    for mapper in [79u16, 146] {
        let mut cart = load_image(&nina03_image(mapper, 2, 8, true, 0, 0, false)).unwrap();
        cart.cpu_write(0x4100, 0x0a); // PRG 1, CHR 2
        for addr in [0x8000u16, 0x8001, 0xc000, 0xffff] {
            cart.cpu_write(addr, 0x05);
        }
        assert_eq!(cart.cpu_read(0x8000), 1, "mapper {mapper}");
        assert_eq!(cart.chr_read(0), 2, "mapper {mapper}");
    }
}

/// There are no bus conflicts: the register is not on the ROM, so the value is
/// taken as written even where the ROM would drive other bits.
#[test]
fn nina03_has_no_bus_conflicts() {
    let mut data = nina03_image(79, 2, 8, true, 0, 0, false);
    data[16..16 + 0x8000].fill(0x00); // PRG bank 0 would AND every value to 0
    let mut cart = load_image(&data).unwrap();
    cart.cpu_write(0x4100, 0x0b);
    assert_eq!(cart.cpu_read(0x8000), 1);
    assert_eq!(cart.chr_read(0), 3);
}

/// A 16 KiB image is mirrored through `$8000-$FFFF` and bit 3 selects nothing.
#[test]
fn nina03_16k_prg_is_mirrored_through_the_window() {
    let mut data = raw_ines(1, 1, 0xf0, 0x40); // mapper 79, iNES 1.0
    data[16..16 + 0x4000].fill(0x5a);
    data[16 + 0x4000] = 0x11;
    let mut cart = load_image(&data).unwrap();
    for value in [0x00u8, 0x08] {
        cart.cpu_write(0x4100, value);
        assert_eq!(cart.cpu_read(0x8000), 0x5a);
        assert_eq!(cart.cpu_read(0xc000), 0x5a);
        assert_eq!(cart.cpu_read(0xffff), 0x5a);
    }
}

/// Mirroring is fixed by solder pads, so the header decides and no write moves it.
#[test]
fn nina03_mirroring_is_fixed_by_the_header() {
    for mapper in [79u16, 146] {
        for nes2 in [false, true] {
            for vertical in [false, true] {
                let mut cart =
                    load_image(&nina03_image(mapper, 2, 8, nes2, 0, 0, vertical)).unwrap();
                let expected = if vertical {
                    super::Mirroring::Vertical
                } else {
                    super::Mirroring::Horizontal
                };
                assert_eq!(cart.mirroring, expected);
                for value in [0x00u8, 0x10, 0xff] {
                    cart.cpu_write(0x4100, value);
                    assert_eq!(
                        cart.mirroring, expected,
                        "mapper {mapper}, write {value:#04x}"
                    );
                }
            }
        }
    }
}

/// CHR ROM is read-only; the CHR RAM of a homebrew is banked by the same bits and
/// wraps by its size (32 KiB: four banks, bank 4 aliases 0).
#[test]
fn nina03_chr_rom_is_read_only_and_chr_ram_is_banked() {
    let mut rom = load_image(&nina03_image(79, 2, 8, true, 0, 0, false)).unwrap();
    rom.cpu_write(0x4100, 0x02);
    rom.chr_write(0x0000, 0xee);
    rom.chr_io_write(0x0001, 0xee);
    assert_eq!((rom.chr_read(0), rom.chr_read(1)), (2, 2));

    // No CHR ROM, NES 2.0 CHR RAM of 32 KiB (64 << 9).
    let mut ram = load_image(&nina03_image(79, 2, 0, true, 0, 9, false)).unwrap();
    for bank in 0..4u8 {
        ram.cpu_write(0x4100, bank);
        ram.chr_write(0x0000, 0x10 + bank);
        ram.chr_write(0x1fff, 0x20 + bank);
    }
    for bank in 0..4u8 {
        ram.cpu_write(0x4100, bank);
        assert_eq!(
            (ram.chr_read(0x0000), ram.chr_read(0x1fff)),
            (0x10 + bank, 0x20 + bank)
        );
        ram.cpu_write(0x4100, bank + 4);
        assert_eq!(
            ram.chr_read(0x0000),
            0x10 + bank,
            "bank {} aliases {bank}",
            bank + 4
        );
    }
}

/// The boards have no PRG RAM: `$6000-$7FFF` is RAM only as the header declares it
/// (iNES 1.0 keeps 8 KiB), and a write there never reaches the register.
#[test]
fn nina03_prg_ram_follows_the_header() {
    for mapper in [79u16, 146] {
        let mut none = load_image(&nina03_image(mapper, 2, 8, true, 0, 0, false)).unwrap();
        none.cpu_write(0x6000, 0x5a);
        assert_eq!(none.cpu_read_driven(0x6000), None, "mapper {mapper}");
        assert_eq!(none.cpu_read_driven(0x7fff), None, "mapper {mapper}");

        let mut ram = load_image(&nina03_image(mapper, 2, 8, true, 7, 0, false)).unwrap(); // 8 KiB
        ram.cpu_write(0x7fff, 0x5a);
        assert_eq!(ram.cpu_read_driven(0x7fff), Some(0x5a), "mapper {mapper}");

        // A 2 KiB chip is mirrored through the window.
        let mut small = load_image(&nina03_image(mapper, 2, 8, true, 5, 0, false)).unwrap();
        small.cpu_write(0x6000, 0x3c);
        assert_eq!(small.cpu_read_driven(0x6800), Some(0x3c), "mapper {mapper}");
    }

    let mut ines = make_cart(79, 4, 8, false);
    ines.cpu_write(0x6000, 0xa5);
    assert_eq!(ines.cpu_read_driven(0x6000), Some(0xa5));

    // `$6100` has A13 set, so it is RAM and not the register, even with RAM present.
    ines.cpu_write(0x4100, 0x00);
    ines.cpu_write(0x6100, 0x0f);
    assert_eq!(ines.cpu_read(0x8000), 0);
    assert_eq!(ines.chr_read(0), 0);
}

/// Mapper 146 is a distinct number in the list of supported boards.
#[test]
fn mapper_146_is_supported() {
    assert!(
        super::SUPPORTED_MAPPERS
            .iter()
            .any(|&(number, _)| number == 146)
    );
}
