//! Mapper 0 - NROM: fixed 16/32 KiB PRG, fixed 8 KiB CHR, no registers.

use super::Mapper;

/// Mapper 0 - NROM.
pub struct NromMapper;

impl NromMapper {
    pub fn new() -> Self {
        Self
    }
}

impl Mapper for NromMapper {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        let index = if prg.len() == 16 * 1024 {
            ((addr - 0x8000) & 0x3fff) as usize
        } else {
            (addr - 0x8000) as usize
        };

        prg[index]
    }

    fn cpu_write(&mut self, _prg: &[u8], _addr: u16, _value: u8) {
        // NROM has no mapper registers.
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
