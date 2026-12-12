//! Jaleco / Konami discrete boards that put their register in the
//! `$6000-$7FFF` window: mapper 87 and mapper 140 (JF-11 / JF-14).

use super::Mapper;
use super::banking::{chr_8k_io, prg_read};

/// Mapper 87 - Jaleco/Konami discrete board. Writes to $6000-$7FFF:
/// bits 0-1 select an 8 KiB CHR bank with the two bits swapped.
pub struct Mapper87 {
    chr_bank: u8,
}

impl Mapper87 {
    pub fn new() -> Self {
        Self { chr_bank: 0 }
    }
}

impl Mapper for Mapper87 {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        prg[(addr as usize - 0x8000) % prg.len()]
    }
    fn cpu_write(&mut self, _prg: &[u8], _addr: u16, _value: u8) {}
    fn cpu_write_prg_ram_area(&mut self, _addr: u16, value: u8) {
        self.chr_bank = ((value & 1) << 1) | ((value >> 1) & 1);
    }
    chr_8k_io!(|s: &Self| s.chr_bank as usize);
}

/// Mapper 140 - Jaleco JF-11/JF-14. Writes to $6000-$7FFF: bits 4-5
/// PRG (32 KiB), bits 0-3 CHR (8 KiB).
pub struct Mapper140 {
    register: u8,
}

impl Mapper140 {
    pub fn new() -> Self {
        Self { register: 0 }
    }
}

impl Mapper for Mapper140 {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        prg_read(prg, 0x8000, ((self.register >> 4) & 3) as usize, addr)
    }
    fn cpu_write(&mut self, _prg: &[u8], _addr: u16, _value: u8) {}
    fn cpu_write_prg_ram_area(&mut self, _addr: u16, value: u8) {
        self.register = value;
    }
    chr_8k_io!(|s: &Self| (s.register & 0x0f) as usize);
}
