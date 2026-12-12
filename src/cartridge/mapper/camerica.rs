//! Mapper 71 - Camerica BF9093 / BF9097.

use super::banking::{chr_fixed_io, prg_read};
use super::{Mapper, Mirroring};

/// Mapper 71 - Camerica BF9093/BF9097. $C000-$FFFF selects the 16 KiB
/// bank at $8000 (last bank fixed at $C000); $9000-$9FFF bit 4 picks
/// the one-screen page on the BF9097 (Fire Hawk).
pub struct CamericaMapper {
    bank: u8,
    mirroring: Option<Mirroring>,
}

impl CamericaMapper {
    pub fn new() -> Self {
        Self {
            bank: 0,
            mirroring: None,
        }
    }
}

impl Mapper for CamericaMapper {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        let count = (prg.len() / 0x4000).max(1);
        let bank = if addr < 0xc000 {
            (self.bank & 0x0f) as usize
        } else {
            count - 1
        };
        prg_read(prg, 0x4000, bank, addr)
    }
    fn cpu_write(&mut self, _prg: &[u8], addr: u16, value: u8) {
        match addr {
            0x9000..=0x9fff => {
                self.mirroring = Some(if value & 0x10 == 0 {
                    Mirroring::OneScreenLower
                } else {
                    Mirroring::OneScreenUpper
                });
            }
            0xc000..=0xffff => self.bank = value,
            _ => {}
        }
    }
    chr_fixed_io!();
    fn mirroring_override(&self) -> Option<Mirroring> {
        self.mirroring
    }
}
