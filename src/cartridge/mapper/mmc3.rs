//! Mapper 4 - MMC3 (TxROM), plus its relatives: mapper 118 (TxSROM) and
//! mapper 206 (Namco 108 / DxROM).

use super::{Mapper, Mirroring};

// ============================================================
// Mapper 4 - MMC3 (TxROM)
//
// Supports the six 1 KiB / two 2 KiB CHR registers, four 8 KiB PRG
// slots, mirroring, PRG RAM enable/protect, and scanline IRQ registers.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mmc3Variant {
    Standard,
    /// Mapper 206 (Namco 108 / DxROM): MMC3 bank registers only, no
    /// IRQ, mirroring register, PRG RAM control or mode bits.
    Namco108,
    /// Mapper 118 (TxSROM): MMC3 where bit 7 of the CHR bank registers
    /// picks the CIRAM nametable page instead of the mirroring register.
    TxSrom,
}

pub struct Mmc3Mapper {
    variant: Mmc3Variant,
    bank_select: u8,
    banks: [u8; 8],
    prg_mode: bool,
    chr_inversion: bool,
    mirroring: Mirroring,
    ram_enable: bool,
    ram_write_protect: bool,
    irq_latch: u8,
    irq_counter: u8,
    irq_reload: bool,
    irq_enabled: bool,
    irq_pending: bool,
}

impl Mmc3Mapper {
    pub fn namco108(vertical: bool) -> Self {
        Self {
            variant: Mmc3Variant::Namco108,
            ..Self::new(vertical)
        }
    }

    pub fn txsrom(vertical: bool) -> Self {
        Self {
            variant: Mmc3Variant::TxSrom,
            ..Self::new(vertical)
        }
    }

    pub fn new(vertical: bool) -> Self {
        Self {
            variant: Mmc3Variant::Standard,
            bank_select: 0,
            banks: [0; 8],
            prg_mode: false,
            chr_inversion: false,
            mirroring: if vertical {
                Mirroring::Vertical
            } else {
                Mirroring::Horizontal
            },
            // Real boards power on with PRG RAM accessible, and many
            // games use $6000-$7FFF without ever touching $A001.
            ram_enable: true,
            ram_write_protect: false,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: false,
            irq_enabled: false,
            irq_pending: false,
        }
    }

    fn prg_index(&self, prg: &[u8], addr: u16) -> usize {
        let count = (prg.len() / 0x2000).max(1);
        let slot = ((addr - 0x8000) / 0x2000) as usize;
        // Only resolve the one slot being read; this runs on every
        // instruction fetch.
        let bank = match (slot, self.prg_mode) {
            (0, false) | (2, true) => self.banks[6] as usize % count,
            (1, _) => self.banks[7] as usize % count,
            (2, false) | (0, true) => count.saturating_sub(2),
            _ => count - 1,
        };
        bank * 0x2000 + (addr as usize & 0x1fff)
    }

    fn chr_index(&self, chr: &[u8], addr: u16) -> usize {
        let count = (chr.len() / 0x400).max(1);
        // TxSROM repurposes bit 7 of every CHR register.
        let mask = if self.variant == Mmc3Variant::TxSrom {
            0x7f
        } else {
            0xff
        };
        // With inversion the 2 KiB registers move to $1000-$1FFF.
        let slot = (addr as usize >> 10) & 7;
        let slot = if self.chr_inversion { slot ^ 4 } else { slot };
        let bank = match slot {
            0 => (self.banks[0] & 0xfe) as usize,
            1 => (self.banks[0] & 0xfe) as usize + 1,
            2 => (self.banks[1] & 0xfe) as usize,
            3 => (self.banks[1] & 0xfe) as usize + 1,
            n => self.banks[n - 2] as usize,
        } & mask;
        (bank % count) * 0x400 + (addr as usize & 0x3ff)
    }
}

impl Mapper for Mmc3Mapper {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        prg[self.prg_index(prg, addr) % prg.len()]
    }
    fn cpu_write(&mut self, _prg: &[u8], addr: u16, value: u8) {
        if self.variant == Mmc3Variant::Namco108 {
            match addr & 0xe001 {
                0x8000 => self.bank_select = value & 7,
                0x8001 => {
                    self.banks[self.bank_select as usize] = match self.bank_select {
                        0 | 1 => value & 0x3e,
                        2..=5 => value & 0x3f,
                        _ => value & 0x0f,
                    }
                }
                _ => {}
            }
            return;
        }
        match (addr & 0xe001, addr & 1) {
            (0x8000, 0) => {
                self.bank_select = value & 7;
                self.prg_mode = value & 0x40 != 0;
                self.chr_inversion = value & 0x80 != 0;
            }
            (0x8001, 1) => {
                self.banks[self.bank_select as usize] = if self.bank_select < 2 {
                    value & 0xfe
                } else {
                    value
                }
            }
            (0xa000, 0) => {
                self.mirroring = if value & 1 == 0 {
                    Mirroring::Vertical
                } else {
                    Mirroring::Horizontal
                }
            }
            (0xa001, 1) => {
                self.ram_enable = value & 0x80 != 0;
                self.ram_write_protect = value & 0x40 != 0;
            }
            (0xc000, 0) => self.irq_latch = value,
            (0xc001, 1) => self.irq_reload = true,
            (0xe000, 0) => {
                self.irq_enabled = false;
                self.irq_pending = false;
            }
            (0xe001, 1) => self.irq_enabled = true,
            _ => {}
        }
    }
    fn chr_read(&self, chr: &[u8], addr: u16) -> u8 {
        chr[self.chr_index(chr, addr) % chr.len()]
    }
    fn chr_write(&mut self, chr: &mut [u8], addr: u16, value: u8, chr_ram: bool) {
        if chr_ram {
            let i = self.chr_index(chr, addr) % chr.len();
            chr[i] = value;
        }
    }
    fn mirroring_override(&self) -> Option<Mirroring> {
        match self.variant {
            Mmc3Variant::Standard => Some(self.mirroring),
            // Header mirroring is fixed on DxROM; TxSROM overrides
            // every nametable individually via `nametable_ciram_page`.
            _ => None,
        }
    }
    fn nametable_ciram_page(&self, table: usize) -> Option<usize> {
        if self.variant != Mmc3Variant::TxSrom {
            return None;
        }
        let register = if self.chr_inversion {
            [2, 3, 4, 5][table & 3]
        } else {
            [0, 0, 1, 1][table & 3]
        };
        Some((self.banks[register] >> 7) as usize & 1)
    }
    fn prg_ram_enabled(&self) -> bool {
        self.ram_enable
    }
    fn prg_ram_writable(&self) -> bool {
        self.ram_enable && !self.ram_write_protect
    }
    fn clock_scanline(&mut self) {
        if self.variant == Mmc3Variant::Namco108 {
            return;
        }
        if self.irq_counter == 0 || self.irq_reload {
            self.irq_counter = self.irq_latch;
            self.irq_reload = false;
        } else {
            self.irq_counter = self.irq_counter.wrapping_sub(1);
        }
        if self.irq_counter == 0 && self.irq_enabled {
            self.irq_pending = true;
        }
    }
    fn irq_pending(&self) -> bool {
        self.irq_pending
    }
}
