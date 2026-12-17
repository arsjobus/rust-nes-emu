//! Mapper 7 - AxROM (AMROM, ANROM, AN1ROM, AOROM and compatibles).
//!
//! One register anywhere in `$8000-$FFFF`:
//!
//! ```text
//! 7  bit  0
//! xxxM PPPP
//!    | ++++- 32 KiB PRG bank at $8000-$FFFF
//!    +------ nametable page used by all four nametables
//! ```
//!
//! Real boards reach 256 KiB and ignore bit 3. It is kept for 512 KiB hacks
//! and homebrew, and the ROM size wraps it on smaller images.
//!
//! Only AMROM and some AOROM boards have bus conflicts, and iNES 1.0 cannot
//! tell them apart, so only NES 2.0 submapper 2 ANDs the value with the ROM
//! byte. Submappers 0 and 1 must not: some games depend on it.
//!
//! CHR is one fixed 8 KiB bank. The boards have no PRG RAM, so
//! `$6000-$7FFF` floats unless the header declares some (iNES 1.0 images
//! always get 8 KiB).
//!
//! <https://www.nesdev.org/wiki/AxROM>

use super::banking::{chr_fixed_io, prg_read};
use super::{BoardInfo, Mapper, Mirroring};

const PRG_BANK: usize = 0x8000;

pub struct AxromMapper {
    register: u8,
    bus_conflicts: bool,
    /// Bytes of PRG RAM visible at `$6000-$7FFF`, 0 for none.
    ram_len: usize,
}

impl AxromMapper {
    pub fn new(info: &BoardInfo) -> Self {
        Self {
            register: 0,
            bus_conflicts: info.submapper == 2,
            ram_len: info.prg_ram_len.min(0x2000),
        }
    }
}

impl Mapper for AxromMapper {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        prg_read(prg, PRG_BANK, usize::from(self.register & 0x0f), addr)
    }

    fn cpu_write(&mut self, prg: &[u8], addr: u16, value: u8) {
        if addr >= 0x8000 {
            self.register = if self.bus_conflicts {
                value & self.cpu_read(prg, addr)
            } else {
                value
            };
        }
    }

    fn mirroring_override(&self) -> Option<Mirroring> {
        Some(if self.register & 0x10 == 0 {
            Mirroring::OneScreenLower
        } else {
            Mirroring::OneScreenUpper
        })
    }

    fn prg_ram_enabled(&self) -> bool {
        self.ram_len > 0
    }

    fn cpu_ram_index(&self, addr: u16) -> usize {
        usize::from(addr - 0x6000) % self.ram_len.max(1)
    }

    chr_fixed_io!();
}
