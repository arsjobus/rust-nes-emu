//! Mapper 11 - Color Dreams.

use super::Mapper;
use super::banking::{chr_8k_io, prg_read};

/// Mapper 11 - Color Dreams. $8000-$FFFF: bits 0-1 PRG (32 KiB),
/// bits 4-7 CHR (8 KiB).
pub struct ColorDreamsMapper {
    register: u8,
}

impl ColorDreamsMapper {
    pub fn new() -> Self {
        Self { register: 0 }
    }
}

impl Mapper for ColorDreamsMapper {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        prg_read(prg, 0x8000, (self.register & 3) as usize, addr)
    }
    fn cpu_write(&mut self, _prg: &[u8], addr: u16, value: u8) {
        if addr >= 0x8000 {
            self.register = value;
        }
    }
    chr_8k_io!(|s: &Self| (s.register >> 4) as usize);
}
