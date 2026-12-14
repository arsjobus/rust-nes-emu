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
//! PRG mode: 0/1 = 32 KiB, 2 = bank fixed at `$8000` (UNROM #180 style),
//! 3 = bank fixed at `$C000` (UNROM #2 style). Game size: 32/64/128/256 KiB.
//! The fixed bank takes every bit of the outer bank register, so a
//! multicart builder points it at the game's own first or last bank.
//! At power-on the last 16 KiB of the ROM is mapped at `$C000`, and
//! reset leaves the mapper state alone. The board has no bus conflicts.
//!
//! A real cartridge's ROM is always a power of two in size, so bank
//! numbers wrap on the next power of two and anything past the end of an
//! odd-sized image reads `$FF` (an unprogrammed chip). Until the first
//! write to `$80` or `$81`, `$C000-$FFFF` is the image's real last bank, so
//! a trimmed dump still finds its reset vector at power-on.
//!
//! The register select lives at `$5000-$5FFF`; the bus must therefore
//! deliver writes there to the cartridge (the `$5000-$5015` MMC5 audio
//! registers are only claimed when the board is an MMC5).
//!
//! Reference: <https://www.nesdev.org/wiki/Action_53_mapper>

use super::banking::{chr_index, prg_read};
use super::{Mapper, Mirroring};

pub struct Action53Mapper {
    selected: u8,
    chr_bank: u8,
    inner_prg: u8,
    mode: u8,
    outer_prg: u8,
    /// False until a game writes the mode or outer bank register.
    configured: bool,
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
            configured: false,
        }
    }

    /// 16 KiB PRG bank number the board puts on PRG ROM A20-A14 (and
    /// above, for oversize images) for a CPU access with the given A14
    /// (0 for `$8000-$BFFF`, 1 for `$C000-$FFFF`).
    ///
    /// This is the formula from the NESdev wiki's "Action 53 mapper /
    /// Reference implementations" page. In the UNROM modes, the half
    /// that is fixed behaves like 32 KiB mode with the *whole* outer
    /// bank passed through, not masked to the game's size.
    fn prg_bank(&self, a14: usize) -> usize {
        let outer = (self.outer_prg as usize) << 1;
        let mut mode = (self.mode >> 2) as usize & 0x0f; // PP in bits 0-1, size in bits 2-3
        if (mode ^ a14) & 3 == 2 {
            mode = 0; // inside the fixed bank: NROM-style, size 32 KiB
        }
        let current = if mode & 2 == 0 {
            ((self.inner_prg as usize) << 1) | a14 // 32 KiB mode
        } else {
            self.inner_prg as usize
        };
        let mask = (2usize << ((mode >> 2) & 3)) - 1; // 1, 3, 7 or 15
        (current & mask) | (outer & !mask)
    }
}

impl Mapper for Action53Mapper {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        let banks = (prg.len() / 0x4000).max(1);
        let a14 = (addr as usize >> 14) & 1;
        let bank = if !self.configured && a14 == 1 {
            banks - 1
        } else {
            let bank = self.prg_bank(a14) & (banks.next_power_of_two() - 1);
            if bank >= banks {
                return 0xff;
            }
            bank
        };
        prg_read(prg, 0x4000, bank, addr)
    }

    fn cpu_write(&mut self, _prg: &[u8], addr: u16, value: u8) {
        match addr {
            0x5000..=0x5fff => self.selected = value & 0x81,
            0x8000..=0xffff => {
                match self.selected {
                    0x00 => self.chr_bank = value & 3,
                    0x01 => self.inner_prg = value & 0x0f,
                    0x80 => {
                        self.mode = value & 0x3f;
                        self.configured = true;
                    }
                    0x81 => {
                        self.outer_prg = value;
                        self.configured = true;
                    }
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
