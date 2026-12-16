//! Mappers 1 and 155 - Nintendo MMC1 (SxROM), audited against
//! <https://www.nesdev.org/wiki/MMC1>.
//!
//! # Serial port
//!
//! `$8000-$FFFF` feeds one shift register. A write with bit 7 set clears it
//! and ORs `$0C` into Control (PRG mode 3); CHR mode and mirroring are not
//! touched. Otherwise bit 0 is shifted in, and the **fifth** write copies
//! `D0:SR` into the register chosen by address bits 14-13 and clears the
//! register. When two writes arrive on consecutive CPU cycles (the two
//! writes of a read-modify-write instruction) the data bit of the second is
//! ignored, but its bit 7 reset is **not** (*Shinsenden* resets with
//! `RRA abs,X`; *Bill & Ted* resets with `INC` on a `$FF` byte and relies on
//! the `$00` that follows being dropped).
//!
//! # Board variants handled here
//!
//! * **Revision.** Mapper 1 is the MMC1B: bit 4 of the PRG register disables
//!   PRG RAM, and the fixed bank always forces PRG A17-A14. Mapper 155 is the
//!   MMC1A: PRG RAM is always enabled, and when bit 4 is set the fixed bank
//!   forces only A16-A14, so bit 3 of the register drives A17 for the whole
//!   window.
//! * **SEROM / SHROM / SH1ROM** (32 KiB PRG): PRG A14 comes straight from the
//!   CPU, so `$E000` does nothing and the ROM is unbanked.
//! * **SUROM / SXROM** (512 KiB PRG): CHR bank 0 bit 4 is PRG A18 for the
//!   *whole* window, fixed bank included.
//! * **SOROM / SXROM / SZROM** (16 or 32 KiB PRG RAM): extra CHR bank 0 bits
//!   pick the 8 KiB RAM bank. Whether a board has banked RAM is decided by
//!   the PRG RAM size in the header (NES 2.0 sizes, or iNES 1.0 byte 8); an
//!   image that declares 8 KiB keeps one bank, so the bits stay free for
//!   CHR.
//! * **SNROM**: CHR bank 0 bit 4 also disables PRG RAM (MMC1B only).
//! * **NES 2.0 submapper 7** (Kaiser KS-7058): nametable arrangement is
//!   hard-wired by the header, so the Control bits do not change it.
//!
//! In 4 KiB CHR mode a real board sees whichever of CHR register 0/1 the PPU
//! address selects at that moment for the outer-bank, RAM-bank and RAM-disable
//! bits. Software is told to write the same value to both; this
//! implementation reads those bits from CHR register 0.

use super::{BoardInfo, Mapper, Mirroring};

const PRG_256K: usize = 0x40000;
const PRG_32K: usize = 0x8000;
const RAM_8K: usize = 0x2000;

pub struct Mmc1Mapper {
    shift: u8,
    writes: u8,
    control: u8,
    chr_bank0: u8,
    chr_bank1: u8,
    prg_bank: u8,
    /// MMC1A (mapper 155) instead of the MMC1B.
    mmc1a: bool,
    /// Declared PRG RAM size, which decides whether CHR bank 0 bits pick a RAM bank.
    prg_ram_len: usize,
    chr_len: usize,
    /// CHR register bit 4 is also a PRG RAM disable (SNROM).
    snrom_ram_disable: bool,
    /// Control cannot change mirroring (KS-7058).
    fixed_mirroring: bool,
}

impl Mmc1Mapper {
    pub fn new(info: &BoardInfo, mmc1a: bool) -> Self {
        Self {
            shift: 0,
            writes: 0,
            control: 0x0c | if info.vertical { 2 } else { 3 },
            chr_bank0: 0,
            chr_bank1: 0,
            prg_bank: 0,
            mmc1a,
            prg_ram_len: info.prg_ram_len,
            chr_len: info.chr_len,
            snrom_ram_disable: info.prg_len <= PRG_256K
                && info.chr_len <= RAM_8K
                && info.prg_ram_len <= RAM_8K,
            fixed_mirroring: info.submapper == 7,
        }
    }

    fn mirroring(&self) -> Mirroring {
        match self.control & 3 {
            0 => Mirroring::OneScreenLower,
            1 => Mirroring::OneScreenUpper,
            2 => Mirroring::Vertical,
            _ => Mirroring::Horizontal,
        }
    }

    /// The 16 KiB bank (before wrapping on the image size) mapped at `addr`.
    fn prg_bank_for(&self, prg_len: usize, addr: u16) -> usize {
        let banks = (prg_len / 0x4000).max(1);
        let big = prg_len > PRG_256K;
        // PRG A18 on 512 KiB boards: applies to every slot, fixed one included.
        let outer = if big {
            self.chr_bank0 as usize & 0x10
        } else {
            0
        };
        let reg = self.prg_bank as usize & 0x0f;
        let upper = addr >= 0xc000;
        // MMC1A with bit 4 set: the fixed bank no longer forces A17.
        let a17_from_register = self.mmc1a && self.prg_bank & 0x10 != 0;
        let fixed_last = if a17_from_register {
            (reg & 8) | 7
        } else if big {
            0x0f
        } else {
            banks - 1
        };
        let fixed_first = if a17_from_register { reg & 8 } else { 0 };
        let bank = match (self.control >> 2) & 3 {
            0 | 1 => (reg & !1) | upper as usize,
            2 => {
                if upper {
                    reg
                } else {
                    fixed_first
                }
            }
            _ => {
                if upper {
                    fixed_last
                } else {
                    reg
                }
            }
        };
        (bank | outer) % banks
    }

    /// CHR bank register as seen by PPU `addr` in the current CHR mode.
    fn chr_bank_for(&self, addr: u16) -> usize {
        if self.control & 0x10 == 0 {
            (self.chr_bank0 as usize & !1) + (addr as usize / 0x1000)
        } else if addr < 0x1000 {
            self.chr_bank0 as usize
        } else {
            self.chr_bank1 as usize
        }
    }

    fn chr_index(&self, chr_len: usize, addr: u16) -> usize {
        let banks = (chr_len / 0x1000).max(1);
        let bank = self.chr_bank_for(addr & 0x1fff) % banks;
        (bank * 0x1000 + (addr as usize & 0x0fff)) % chr_len
    }

    /// 8 KiB PRG RAM bank selected by CHR bank 0 (see the wiki summary).
    fn ram_bank(&self) -> usize {
        let chr = self.chr_bank0 as usize;
        if self.prg_ram_len > 2 * RAM_8K {
            (chr >> 2) & 3 // SXROM: bit 2 = A13, bit 3 = A14
        } else if self.prg_ram_len > RAM_8K {
            if self.chr_len <= RAM_8K {
                (chr >> 3) & 1 // SOROM
            } else {
                (chr >> 4) & 1 // SZROM: CHR uses bits 0-3
            }
        } else {
            0
        }
    }
}

impl Mapper for Mmc1Mapper {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        if prg.len() <= PRG_32K {
            // SEROM / SHROM / SH1ROM: A14 is wired to the CPU.
            return prg[(addr as usize - 0x8000) % prg.len()];
        }
        let bank = self.prg_bank_for(prg.len(), addr);
        let offset = (addr as usize - 0x8000) & 0x3fff;
        prg[(bank * 0x4000 + offset) % prg.len()]
    }

    fn cpu_write(&mut self, _prg: &[u8], addr: u16, value: u8) {
        if addr < 0x8000 {
            return;
        }
        if value & 0x80 != 0 {
            self.shift = 0;
            self.writes = 0;
            self.control |= 0x0c;
            return;
        }
        self.shift |= (value & 1) << self.writes;
        self.writes += 1;
        if self.writes == 5 {
            match (addr >> 13) & 3 {
                0 => self.control = self.shift,
                1 => self.chr_bank0 = self.shift,
                2 => self.chr_bank1 = self.shift,
                _ => self.prg_bank = self.shift,
            }
            self.shift = 0;
            self.writes = 0;
        }
    }

    fn chr_read(&self, chr: &[u8], addr: u16) -> u8 {
        chr[self.chr_index(chr.len(), addr)]
    }

    fn chr_write(&mut self, chr: &mut [u8], addr: u16, value: u8, chr_ram: bool) {
        if !chr_ram {
            return;
        }
        let index = self.chr_index(chr.len(), addr);
        chr[index] = value;
    }

    fn mirroring_override(&self) -> Option<Mirroring> {
        if self.fixed_mirroring {
            None
        } else {
            Some(self.mirroring())
        }
    }

    fn prg_ram_enabled(&self) -> bool {
        if self.mmc1a {
            return true;
        }
        if self.prg_bank & 0x10 != 0 {
            return false;
        }
        !(self.snrom_ram_disable && self.chr_bank0 & 0x10 != 0)
    }

    fn cpu_ram_index(&self, addr: u16) -> usize {
        self.ram_bank() * RAM_8K + (addr as usize - 0x6000)
    }

    /// Only the data bit of the second write is dropped; a bit 7 reset
    /// still takes effect.
    fn ignores_consecutive_write(&self, value: u8) -> bool {
        value & 0x80 == 0
    }
}
