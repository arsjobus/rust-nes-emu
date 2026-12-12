//! Mapper 2 (UxROM) and mapper 180 (UxROM with the banks swapped).

use super::Mapper;
use super::banking::{chr_fixed_io, prg_read};

// ============================================================
// Mapper 2 - UxROM
// ============================================================
//
// CPU address space:
//
//   $8000-$BFFF -> switchable 16 KiB PRG bank
//   $C000-$FFFF -> fixed to the final 16 KiB PRG bank
//
// Writing to $8000-$FFFF selects the bank mapped at $8000.
//
// CHR is normally 8 KiB and is not bank-switched by UxROM.
// If the cartridge has CHR RAM, writes are allowed.
//

pub struct UxromMapper {
    bank_select: u8,
}

impl UxromMapper {
    pub fn new() -> Self {
        Self { bank_select: 0 }
    }
}

impl Mapper for UxromMapper {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        // Real UxROM boards have at least two 16 KiB banks; a trimmed
        // dump with a single bank must not panic the emulator.
        let bank_count = (prg.len() / 0x4000).max(1);

        let index = if addr < 0xc000 {
            // $8000-$BFFF:
            // switchable PRG bank
            let bank = (self.bank_select as usize) % bank_count;

            bank * 0x4000 + (addr as usize - 0x8000)
        } else {
            // $C000-$FFFF:
            // fixed to the final PRG bank
            let bank = bank_count - 1;

            bank * 0x4000 + (addr as usize - 0xc000)
        };

        prg[index]
    }

    fn cpu_write(&mut self, _prg: &[u8], addr: u16, value: u8) {
        if addr >= 0x8000 {
            // UxROM uses the written value to select
            // the PRG bank mapped at $8000-$BFFF.
            //
            // The actual number of bank-select bits depends
            // on the cartridge, so the read path masks the
            // value against the available bank count.
            self.bank_select = value;
        }
    }

    fn chr_read(&self, chr: &[u8], addr: u16) -> u8 {
        chr[(addr as usize) % chr.len()]
    }

    fn chr_write(&mut self, chr: &mut [u8], addr: u16, value: u8, chr_ram: bool) {
        if !chr_ram {
            return;
        }

        let index = (addr as usize) % chr.len();

        chr[index] = value;
    }
}

/// Mapper 180 - UxROM with the banks swapped: first bank fixed at
/// $8000, $C000 switchable (Crazy Climber).
pub struct Uxrom180Mapper {
    bank: u8,
}

impl Uxrom180Mapper {
    pub fn new() -> Self {
        Self { bank: 0 }
    }
}

impl Mapper for Uxrom180Mapper {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        let bank = if addr < 0xc000 { 0 } else { self.bank as usize };
        prg_read(prg, 0x4000, bank, addr)
    }
    fn cpu_write(&mut self, _prg: &[u8], addr: u16, value: u8) {
        if addr >= 0x8000 {
            self.bank = value;
        }
    }
    chr_fixed_io!();
}
