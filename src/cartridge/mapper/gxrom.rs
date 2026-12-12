//! Mapper 66 - GxROM: one register picks the 32 KiB PRG and 8 KiB CHR bank.

use super::Mapper;

// ============================================================
// Mapper 66 - GxROM
// ============================================================

pub struct GxromMapper {
    register: u8,
}

impl GxromMapper {
    pub fn new() -> Self {
        Self { register: 0 }
    }
}

impl Mapper for GxromMapper {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        let banks = (prg.len() / 0x8000).max(1);

        let bank = ((self.register >> 4) & 3) as usize % banks;

        let index = bank * 0x8000 + (addr as usize - 0x8000);

        // GxROM boards ship with >= 32 KiB of PRG, but a malformed
        // or trimmed dump must not turn into an out-of-bounds panic.
        prg[index % prg.len()]
    }

    fn cpu_write(&mut self, _prg: &[u8], addr: u16, value: u8) {
        if addr >= 0x8000 {
            self.register = value;
        }
    }

    fn chr_read(&self, chr: &[u8], addr: u16) -> u8 {
        let banks = (chr.len() / 0x2000).max(1);

        let bank = (self.register & 3) as usize % banks;

        chr[bank * 0x2000 + addr as usize]
    }

    fn chr_write(&mut self, chr: &mut [u8], addr: u16, value: u8, chr_ram: bool) {
        if !chr_ram {
            return;
        }

        let banks = (chr.len() / 0x2000).max(1);

        let bank = (self.register & 3) as usize % banks;

        chr[bank * 0x2000 + addr as usize] = value;
    }
}
