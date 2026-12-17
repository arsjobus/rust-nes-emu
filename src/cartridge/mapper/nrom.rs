//! Mapper 0 - NROM: no registers, fixed PRG and CHR.
//!
//! Spec: <https://www.nesdev.org/wiki/NROM>,
//! <https://www.nesdev.org/wiki/INES_Mapper_000> and
//! <https://www.nesdev.org/wiki/NROM-368>.
//!
//! - PRG: 8 (Galaxian), 16 or 32 KiB at `$8000`, mirrored to fill 32 KiB.
//! - NROM-368: a 48 KiB image, the first 2 KiB padding, the rest at
//!   `$4800-$FFFF`.
//! - PRG RAM (Family BASIC): 2 or 4 KiB mirrored through `$6000-$7FFF`.
//!   iNES 1.0 images get 8 KiB, which test ROMs and homebrew expect.
//! - CHR: 8 KiB ROM, or RAM for homebrew. Mirroring comes from the header.
//! - Not modelled: the Family BASIC RAM write-protect switch.

use super::banking::chr_fixed_io;
use super::{BoardInfo, Mapper, PrgRamRead};

/// Image size that marks an NROM-368 board.
const NROM_368_LEN: usize = 48 * 1024;

/// Mapper 0 - NROM.
pub struct NromMapper {
    /// PRG RAM on the board in bytes (0 for none).
    ram_len: usize,
    nrom_368: bool,
}

impl NromMapper {
    pub fn new(info: &BoardInfo) -> Self {
        Self {
            ram_len: info.prg_ram_len.min(8 * 1024),
            nrom_368: info.prg_len == NROM_368_LEN,
        }
    }
}

impl Mapper for NromMapper {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        if self.nrom_368 {
            prg[addr as usize - 0x4000]
        } else {
            prg[(addr as usize - 0x8000) % prg.len()]
        }
    }

    fn cpu_write(&mut self, _prg: &[u8], _addr: u16, _value: u8) {
        // NROM has no mapper registers.
    }

    chr_fixed_io!();

    fn cpu_read_low_rom(&self, prg: &[u8], addr: u16) -> Option<u8> {
        (self.nrom_368 && addr >= 0x4800).then(|| prg[addr as usize - 0x4000])
    }

    fn cpu_read_ram_window(&self, prg: &[u8], addr: u16) -> Option<u8> {
        self.nrom_368.then(|| prg[addr as usize - 0x4000])
    }

    fn prg_ram_read(&self, _addr: u16) -> PrgRamRead {
        if self.ram_len > 0 {
            PrgRamRead::Ram
        } else {
            PrgRamRead::OpenBus
        }
    }

    fn prg_ram_write(&self, _addr: u16) -> bool {
        self.ram_len > 0 && !self.nrom_368
    }

    fn cpu_ram_index(&self, addr: u16) -> usize {
        (addr - 0x6000) as usize % self.ram_len.max(1)
    }
}
