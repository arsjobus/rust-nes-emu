//! Mapper 2 (UxROM: UNROM, UOROM and compatibles) and mapper 180 (the same
//! board with a 74HC08 AND gate in place of the 74HC32 OR gate).
//!
//! | CPU window    | mapper 2       | mapper 180 (*Crazy Climber*) |
//! |---------------|----------------|------------------------------|
//! | `$8000-$BFFF` | switchable     | fixed to the first bank      |
//! | `$C000-$FFFF` | fixed to last  | switchable                   |
//!
//! Any write to `$8000-$FFFF` loads the bank register. All eight bits are
//! kept (oversize boards reach 4 MiB); the ROM size wraps the number, which
//! matches unconnected address lines on power-of-two images. NES 2.0
//! submapper 2 has AND-type bus conflicts; submappers 0 and 1 have none here
//! (the wiki notes that emulators usually leave them out for iNES mapper 2,
//! so that compatible boards and old homebrew keep working).
//!
//! CHR is one fixed 8 KiB bank and mirroring is set by the header. The stock
//! boards have no PRG RAM, but a few carts add some at `$6000-$7FFF`: it is
//! present when the header declares it (iNES 1.0 images always get 8 KiB).
//!
//! <https://www.nesdev.org/wiki/UxROM>,
//! <https://www.nesdev.org/wiki/INES_Mapper_180>

use super::banking::{chr_fixed_io, prg_read};
use super::{BoardInfo, Mapper};

const PRG_BANK: usize = 0x4000;

pub struct UxromMapper {
    bank: u8,
    /// Mapper 180: `$C000` switches and `$8000` is fixed.
    inverted: bool,
    bus_conflicts: bool,
    /// Bytes of PRG RAM visible at `$6000-$7FFF`, 0 for none.
    ram_len: usize,
}

impl UxromMapper {
    pub fn new(info: &BoardInfo, inverted: bool) -> Self {
        Self {
            bank: 0,
            inverted,
            bus_conflicts: info.submapper == 2,
            ram_len: info.prg_ram_len.min(0x2000),
        }
    }

    /// The 16 KiB bank mapped at `addr` (`$8000-$FFFF`).
    fn bank_at(&self, prg: &[u8], addr: u16) -> usize {
        let high = addr >= 0xc000;
        if high == self.inverted {
            usize::from(self.bank)
        } else if self.inverted {
            0
        } else {
            (prg.len() / PRG_BANK).saturating_sub(1)
        }
    }
}

impl Mapper for UxromMapper {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        prg_read(prg, PRG_BANK, self.bank_at(prg, addr), addr)
    }

    fn cpu_write(&mut self, prg: &[u8], addr: u16, value: u8) {
        if addr >= 0x8000 {
            self.bank = if self.bus_conflicts {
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

    chr_fixed_io!();
}
