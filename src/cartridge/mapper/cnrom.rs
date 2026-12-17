//! Mapper 3 - CNROM and compatible boards: NROM-style fixed PRG and one
//! switchable 8 KiB CHR bank.
//!
//! | window          | contents                                        |
//! |-----------------|--------------------------------------------------|
//! | PPU `$0000-$1FFF` | switchable 8 KiB CHR bank                      |
//! | CPU `$8000-$FFFF` | 32 KiB PRG ROM (16 KiB images are mirrored)    |
//!
//! Any write to `$8000-$FFFF` loads the bank register. All eight bits are
//! kept: the original board wires two (32 KiB of CHR), oversize boards more.
//! The CHR size wraps the number, so the security diode bits that some games
//! set (D4, D5) select nothing extra.
//!
//! The board has AND-type bus conflicts: it sees the written value ANDed with
//! the ROM byte at the written address. NES 2.0 submapper 1 states there are
//! none; submapper 2 and submapper 0 (every iNES 1.0 image) get them, because
//! *Cybernoid* depends on them. This differs from `uxrom` on purpose.
//!
//! The stock board has no PRG RAM. *Hayauchi Super Igo* adds 2 KiB, so RAM at
//! `$6000-$7FFF` is present, and mirrored, only as the header declares it
//! (iNES 1.0 images always get 8 KiB).
//!
//! Not implemented: submapper 3's speech chip (the game runs without voice)
//! and the copy-protected mapper 185.
//!
//! <https://www.nesdev.org/wiki/CNROM>,
//! <https://www.nesdev.org/wiki/Bus_conflict>

use super::banking::{chr_8k_io, prg_read};
use super::{BoardInfo, Mapper};

const PRG_BANK: usize = 0x8000;

pub struct CnromMapper {
    chr_bank: u8,
    bus_conflicts: bool,
    /// Bytes of PRG RAM visible at `$6000-$7FFF`, 0 for none.
    ram_len: usize,
}

impl CnromMapper {
    pub fn new(info: &BoardInfo) -> Self {
        Self {
            chr_bank: 0,
            bus_conflicts: info.submapper != 1,
            ram_len: info.prg_ram_len.min(0x2000),
        }
    }
}

impl Mapper for CnromMapper {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        // `prg_read` wraps by the image size, which mirrors 16 KiB images.
        prg_read(prg, PRG_BANK, 0, addr)
    }

    fn cpu_write(&mut self, prg: &[u8], addr: u16, value: u8) {
        if addr >= 0x8000 {
            self.chr_bank = if self.bus_conflicts {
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

    chr_8k_io!(|mapper: &Self| usize::from(mapper.chr_bank));
}
