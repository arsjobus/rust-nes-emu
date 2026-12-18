//! Mapper 11 - Color Dreams (and Wisdom Tree / American Game Cartridges ports
//! on the same board).
//!
//! One register anywhere in `$8000-$FFFF` picks both banks:
//!
//! ```text
//! 7  bit  0
//! CCCC LLPP
//! |||| ||++- 32 KiB PRG bank at CPU $8000-$FFFF
//! |||| ++--- lockout defeat (charge pump); selects no bank
//! ++++------ 8 KiB CHR bank at PPU $0000-$1FFF
//! ```
//!
//! The board holds up to 128 KiB of PRG and 128 KiB of CHR ROM in a 74LS377
//! latch. Bits 3-2 only drive the CIC lockout-defeat circuit, which an
//! emulator does not need, so they are ignored. A smaller image wraps the
//! bank number (which also mirrors a 16 KiB PRG image); an image larger than
//! four PRG or sixteen CHR banks has banks the register cannot reach.
//!
//! The boards have AND-type bus conflicts, but the wiki also notes that some
//! variants (the *Free Fall* prototype) have none and break if conflicts are
//! emulated, and iNES 1.0 cannot tell them apart. NES 2.0 defines no submapper
//! for mapper 11, so this follows the convention of the other discrete boards
//! (UxROM, AxROM, BNROM, GxROM): only submapper 2 ANDs the value with the ROM
//! byte; submappers 0 and 1 and iNES 1.0 images do not. A game that works on
//! hardware writes the byte it reads, so conflict-free emulation can only
//! help. (*Death Race*, mapper 144, is a Color Dreams board whose ROM bit 0
//! always wins a conflict; it needs its own mapper and is not modelled here.)
//!
//! Mirroring is fixed by solder pads, so it comes from the header. CHR is ROM
//! (homebrew may use CHR RAM, banked the same way). The board has no PRG RAM,
//! so `$6000-$7FFF` floats unless the header declares some (iNES 1.0 images
//! always get 8 KiB). No IRQ or audio. The 74LS377 has no defined power-up
//! value; it starts at 0, and `Nes::reset` leaves it alone.
//!
//! <https://www.nesdev.org/wiki/Color_Dreams>,
//! <https://www.nesdev.org/wiki/Bus_conflict>

use super::banking::{chr_8k_io, prg_read};
use super::{BoardInfo, Mapper};

const PRG_BANK: usize = 0x8000;

pub struct ColorDreamsMapper {
    register: u8,
    bus_conflicts: bool,
    /// Bytes of PRG RAM visible at `$6000-$7FFF`, 0 for none.
    ram_len: usize,
}

impl ColorDreamsMapper {
    pub fn new(info: &BoardInfo) -> Self {
        Self {
            register: 0,
            bus_conflicts: info.submapper == 2,
            ram_len: info.prg_ram_len.min(0x2000),
        }
    }

    fn prg_bank(&self) -> usize {
        usize::from(self.register & 0b11)
    }

    fn chr_bank(&self) -> usize {
        usize::from(self.register >> 4)
    }
}

impl Mapper for ColorDreamsMapper {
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
