//! Mapper 34 - two unrelated boards share this iNES number:
//!
//! * **BNROM** (Deadly Towers and most homebrew): any write to
//!   `$8000-$FFFF` selects a 32 KiB PRG bank; CHR is a fixed 8 KiB.
//! * **NINA-001** (Impossible Mission II): registers live in the PRG RAM
//!   window (`$7FFD` 32 KiB PRG, `$7FFE` / `$7FFF` two 4 KiB CHR banks) and
//!   the cart has banked CHR ROM.
//!
//! Which board an image is comes from, in order of preference:
//!
//! 1. the NES 2.0 submapper (1 = NINA-001, 2 = BNROM with bus conflicts),
//! 2. the CHR layout: NINA-001 is the only one with more than 8 KiB of
//!    CHR ROM, so CHR RAM or a single 8 KiB CHR ROM bank means BNROM.
//!
//! iNES 1.0 images (submapper 0) that are detected as NINA-001 also honour
//! the BNROM register at `$8000-$FFFF`. The wiki notes that many emulators
//! decode both register sets at once and that this is safe for the two
//! commercial games; it keeps homebrew that pairs BNROM banking with a
//! banked CHR ROM working. An explicit submapper 1 stays strictly NINA-001.
//!
//! The CHR ROM size matters because homebrew BNROM games are often built
//! with an 8 KiB CHR ROM instead of CHR RAM; treating those as NINA-001
//! would leave the game writing bank numbers to a register nothing reads.

use super::banking::{chr_fixed_io, chr_index, prg_read};
use super::{BoardInfo, Mapper, MapperKind};

/// Chooses and builds the board for a mapper-34 image.
pub(super) fn create(info: &BoardInfo) -> (MapperKind, Box<dyn Mapper>) {
    if is_nina001(info) {
        (
            MapperKind::Nina001,
            Box::new(Nina001Mapper::new(info.submapper == 0)),
        )
    } else {
        (
            MapperKind::Bnrom,
            Box::new(BnromMapper::new(info.submapper == 2)),
        )
    }
}

fn is_nina001(info: &BoardInfo) -> bool {
    match info.submapper {
        1 => true,
        2 => false,
        _ => !info.chr_ram && info.chr_len > 8 * 1024,
    }
}

/// Mapper 34 (BNROM) - `$8000-$FFFF` selects a 32 KiB PRG bank, CHR is
/// fixed. With `bus_conflicts` (NES 2.0 submapper 2) the written value is
/// ANDed with the ROM byte at the written address, as on the real board.
pub struct BnromMapper {
    register: u8,
    bus_conflicts: bool,
}

impl BnromMapper {
    pub fn new(bus_conflicts: bool) -> Self {
        Self {
            register: 0,
            bus_conflicts,
        }
    }
}

impl Mapper for BnromMapper {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        prg_read(prg, 0x8000, self.register as usize, addr)
    }
    fn cpu_write(&mut self, prg: &[u8], addr: u16, value: u8) {
        if addr >= 0x8000 {
            self.register = if self.bus_conflicts {
                value & prg_read(prg, 0x8000, self.register as usize, addr)
            } else {
                value
            };
        }
    }
    chr_fixed_io!();
}

/// Mapper 34 (NINA-001). Registers sit in the PRG RAM window: `$7FFD`
/// 32 KiB PRG, `$7FFE` / `$7FFF` two 4 KiB CHR banks.
pub struct Nina001Mapper {
    /// Also decode the BNROM register at `$8000-$FFFF` (iNES 1.0 only).
    hybrid_bnrom: bool,
    prg_bank: u8,
    chr_bank: [u8; 2],
}

impl Nina001Mapper {
    pub fn new(hybrid_bnrom: bool) -> Self {
        Self {
            hybrid_bnrom,
            prg_bank: 0,
            chr_bank: [0, 1],
        }
    }
    fn chr_bank_for(&self, addr: u16) -> usize {
        self.chr_bank[(addr as usize >> 12) & 1] as usize
    }
}

impl Mapper for Nina001Mapper {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        prg_read(prg, 0x8000, self.prg_bank as usize, addr)
    }
    fn cpu_write(&mut self, _prg: &[u8], addr: u16, value: u8) {
        if self.hybrid_bnrom && addr >= 0x8000 {
            self.prg_bank = value;
        }
    }
    fn cpu_write_prg_ram_area(&mut self, addr: u16, value: u8) {
        match addr {
            0x7ffd => self.prg_bank = value,
            0x7ffe => self.chr_bank[0] = value,
            0x7fff => self.chr_bank[1] = value,
            _ => {}
        }
    }
    fn chr_read(&self, chr: &[u8], addr: u16) -> u8 {
        chr[chr_index(chr, 0x1000, self.chr_bank_for(addr), addr)]
    }
    fn chr_write(&mut self, chr: &mut [u8], addr: u16, value: u8, chr_ram: bool) {
        if chr_ram {
            let index = chr_index(chr, 0x1000, self.chr_bank_for(addr), addr);
            chr[index] = value;
        }
    }
}
