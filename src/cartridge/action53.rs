//! Mapper 28 - Action 53 multicart mapper.
//!
//! A register is selected by writing its index to `$5000-$5FFF` and its
//! value is then written anywhere in `$8000-$FFFF`:
//!
//! | reg  | meaning                                                      |
//! |------|--------------------------------------------------------------|
//! | `$00`| CHR bank (8 KiB of CHR RAM); bit 4 = one-screen page         |
//! | `$01`| inner PRG bank; bit 4 = one-screen page                      |
//! | `$80`| mode: bits 0-1 mirroring, bits 2-3 PRG mode, bits 4-5 size   |
//! | `$81`| outer PRG bank (32 KiB units)                                |
//!
//! Mirroring: 0/1 one-screen lower/upper, 2 vertical, 3 horizontal.
//! PRG mode: 0/1 = 32 KiB, 2 = first bank of the game fixed at `$8000`,
//! 3 = last bank of the game fixed at `$C000`. Game size: 32/64/128/256 KiB.
//! At power-on the last 16 KiB of the ROM is mapped at `$C000`.

use super::discrete::{chr_index, prg_read};
use super::mapper::{Mapper, Mirroring};

pub struct Action53Mapper {
    selected: u8,
    chr_bank: u8,
    inner_prg: u8,
    mode: u8,
    outer_prg: u8,
}

impl Action53Mapper {
    pub fn new() -> Self {
        Self {
            selected: 0,
            chr_bank: 0,
            inner_prg: 0,
            // 256 KiB game size, "$C000 fixed" mode, outer bank = last.
            mode: 0x3c,
            outer_prg: 0xff,
        }
    }

    /// 16 KiB PRG bank numbers for `$8000` and `$C000`.
    fn prg_banks(&self) -> (usize, usize) {
        let mask = (2usize << ((self.mode >> 4) & 3)) - 1; // 1, 3, 7 or 15
        let outer = ((self.outer_prg as usize) << 1) & !mask;
        let inner = self.inner_prg as usize;
        match (self.mode >> 2) & 3 {
            2 => (outer, outer | (inner & mask)),
            3 => (outer | (inner & mask), outer | mask),
            _ => {
                let bank = outer | ((inner << 1) & mask);
                (bank, bank | 1)
            }
        }
    }
}

impl Mapper for Action53Mapper {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        let (low, high) = self.prg_banks();
        let bank = if addr < 0xc000 { low } else { high };
        prg_read(prg, 0x4000, bank, addr)
    }

    fn cpu_write(&mut self, _prg: &[u8], addr: u16, value: u8) {
        match addr {
            0x5000..=0x5fff => self.selected = value & 0x81,
            0x8000..=0xffff => {
                match self.selected {
                    0x00 => self.chr_bank = value & 3,
                    0x01 => self.inner_prg = value & 0x0f,
                    0x80 => self.mode = value & 0x3f,
                    0x81 => self.outer_prg = value,
                    _ => {}
                }
                // In one-screen mode, bit 4 of CHR/inner PRG writes
                // chooses the nametable page.
                if self.selected < 2 && self.mode & 2 == 0 {
                    self.mode = (self.mode & !1) | ((value >> 4) & 1);
                }
            }
            _ => {}
        }
    }

    fn chr_read(&self, chr: &[u8], addr: u16) -> u8 {
        chr[chr_index(chr, 0x2000, self.chr_bank as usize, addr)]
    }

    fn chr_write(&mut self, chr: &mut [u8], addr: u16, value: u8, chr_ram: bool) {
        if chr_ram {
            let index = chr_index(chr, 0x2000, self.chr_bank as usize, addr);
            chr[index] = value;
        }
    }

    fn mirroring_override(&self) -> Option<Mirroring> {
        Some(match self.mode & 3 {
            0 => Mirroring::OneScreenLower,
            1 => Mirroring::OneScreenUpper,
            2 => Mirroring::Vertical,
            _ => Mirroring::Horizontal,
        })
    }
}
