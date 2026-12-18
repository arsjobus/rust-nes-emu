//! Mapper 66 - GxROM (NES-GNROM, NES-MHROM and compatibles).
//!
//! One register anywhere in `$8000-$FFFF` picks both banks:
//!
//! ```text
//! 7  bit  0
//! xxPP xxCC
//!   ||   ||
//!   ||   ++- 8 KiB CHR bank at PPU $0000-$1FFF
//!   ++------ 32 KiB PRG bank at CPU $8000-$FFFF
//! ```
//!
//! GNROM has 128 KiB of PRG and 32 KiB of CHR ROM. MHROM has 64 KiB of PRG, so
//! bit 5 selects nothing; the ROM size wraps the bank number, which also
//! mirrors a 16 KiB image. The other register bits are not connected. An
//! image larger than 128 KiB of PRG or 32 KiB of CHR has banks the register
//! cannot reach (the wiki's 74HC377 "oversize" idea has no known layout or
//! game).
//!
//! The boards have AND-type bus conflicts, but iNES 1.0 cannot tell a board
//! that has them from a game that tolerates their absence, and NES 2.0 defines
//! no submapper for mapper 66. Only submapper 2 (the convention of the other
//! discrete boards: UxROM, CNROM, AxROM) ANDs the value with the ROM byte;
//! submappers 0 and 1 do not. A game that works on hardware writes the byte it
//! reads, so conflict-free emulation can only help.
//!
//! Mirroring is fixed by solder pads, so it comes from the header. CHR is ROM
//! (homebrew may use one fixed 8 KiB of CHR RAM). The boards have no PRG RAM,
//! so `$6000-$7FFF` floats unless the header declares some (iNES 1.0 images
//! always get 8 KiB). No IRQ or audio. The 74HC161 that holds the register has
//! no defined power-up value; it starts at 0, and `Nes::reset` leaves it
//! alone.
//!
//! <https://www.nesdev.org/wiki/GxROM>, <https://www.nesdev.org/wiki/Bus_conflict>

use super::banking::{chr_8k_io, prg_read};
use super::{BoardInfo, Mapper};

const PRG_BANK: usize = 0x8000;

pub struct GxromMapper {
    register: u8,
    bus_conflicts: bool,
    /// Bytes of PRG RAM visible at `$6000-$7FFF`, 0 for none.
    ram_len: usize,
}

impl GxromMapper {
    pub fn new(info: &BoardInfo) -> Self {
        Self {
            register: 0,
            bus_conflicts: info.submapper == 2,
            ram_len: info.prg_ram_len.min(0x2000),
        }
    }

    fn prg_bank(&self) -> usize {
        usize::from((self.register >> 4) & 3)
    }

    fn chr_bank(&self) -> usize {
        usize::from(self.register & 3)
    }
}

impl Mapper for GxromMapper {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        prg_read(prg, PRG_BANK, self.prg_bank(), addr)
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

    fn prg_ram_enabled(&self) -> bool {
        self.ram_len > 0
    }

    fn cpu_ram_index(&self, addr: u16) -> usize {
        usize::from(addr - 0x6000) % self.ram_len.max(1)
    }

    chr_8k_io!(|mapper: &Self| mapper.chr_bank());
}
