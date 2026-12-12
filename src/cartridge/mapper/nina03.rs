//! Mapper 79 - AVE NINA-03 / NINA-06.

use super::Mapper;
use super::banking::{chr_8k_io, prg_read};

/// Mapper 79 - AVE NINA-03/NINA-06. Writes to $4100-$5FFF (with
/// address bit 8 set): bit 3 selects PRG (32 KiB), bits 0-2 CHR (8 KiB).
pub struct Nina03Mapper {
    register: u8,
}

impl Nina03Mapper {
    pub fn new() -> Self {
        Self { register: 0 }
    }
}

impl Mapper for Nina03Mapper {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        prg_read(prg, 0x8000, ((self.register >> 3) & 1) as usize, addr)
    }
    fn cpu_write(&mut self, _prg: &[u8], addr: u16, value: u8) {
        if (0x4100..=0x5fff).contains(&addr) && addr & 0xe100 == 0x4100 {
            self.register = value;
        }
    }
    chr_8k_io!(|s: &Self| (s.register & 7) as usize);
}
