//! Mapper 5 - MMC5 (ExROM): PRG/CHR modes, ExRAM, fill mode, vertical split
//! and scanline IRQ.

use super::Mapper;

// MMC5 register and PPU-side state. Audio wave generation lives in the APU.
pub struct Mmc5Mapper {
    prg_mode: u8,
    chr_mode: u8,
    protect: [u8; 2],
    ram_bank: u8,
    prg: [u8; 4],
    chr: [u16; 12],
    chr_upper: u8,
    chr_io_background: bool,
    nt_map: [u8; 4],
    exram_mode: u8,
    exram: [u8; 1024],
    fill_tile: u8,
    fill_palette: u8,
    split: u8,
    split_scroll: u8,
    split_bank: u8,
    scanline_target: u8,
    scanline: u8,
    in_frame: bool,
    irq_enabled: bool,
    irq_pending: bool,
    multiply: [u8; 2],
}

impl Mmc5Mapper {
    pub fn new(vertical: bool) -> Self {
        Self {
            prg_mode: 3,
            chr_mode: 3,
            protect: [0; 2],
            ram_bank: 0,
            prg: [0, 0, 0, 0xff],
            chr: [0; 12],
            chr_upper: 0,
            chr_io_background: false,
            nt_map: if vertical { [0, 1, 0, 1] } else { [0, 0, 1, 1] },
            exram_mode: 0,
            exram: [0; 1024],
            fill_tile: 0,
            fill_palette: 0,
            split: 0,
            split_scroll: 0,
            split_bank: 0,
            scanline_target: 0,
            scanline: 0,
            in_frame: false,
            irq_enabled: false,
            irq_pending: false,
            multiply: [0; 2],
        }
    }
    /// Which of $5114-$5117 (index 0-3) controls the 8 KiB slot.
    fn slot_source(&self, slot: usize) -> usize {
        match self.prg_mode {
            0 => 3,
            1 => {
                if slot < 2 {
                    1
                } else {
                    3
                }
            }
            2 => {
                if slot < 2 {
                    1
                } else {
                    slot
                }
            }
            _ => slot,
        }
    }
    fn slot_reg(&self, slot: usize) -> u8 {
        self.prg[self.slot_source(slot)]
    }
    /// Only $5114-$5116 can select PRG RAM (bit 7 clear). $5117 always
    /// selects ROM, so every window it controls is ROM regardless of
    /// bit 7 - including all of mode 0 and the upper half in modes 1/2.
    fn slot_is_ram(&self, slot: usize) -> bool {
        let source = self.slot_source(slot);
        source != 3 && self.prg[source] & 0x80 == 0
    }
    fn slot_bank(&self, slot: usize, count: usize) -> usize {
        let reg = self.slot_reg(slot) as usize & 0x7f;
        let bank = match self.prg_mode {
            // One 32 KiB bank.
            0 => (reg & !3) + slot,
            // Two 16 KiB banks.
            1 => (reg & !1) + (slot & 1),
            // 16 KiB at $8000, then two independent 8 KiB banks.
            2 => {
                if slot < 2 {
                    (reg & !1) + (slot & 1)
                } else {
                    reg
                }
            }
            // Four 8 KiB banks.
            _ => reg,
        };
        bank % count
    }
    fn prg_index(&self, prg: &[u8], addr: u16) -> usize {
        let count = (prg.len() / 0x2000).max(1);
        let slot = ((addr - 0x8000) / 0x2000) as usize;
        self.slot_bank(slot, count) * 0x2000 + (addr as usize & 0x1fff)
    }
    /// 1 KiB bank number for the 1 KiB slot (0-7) of the pattern table
    /// space. `background` selects register set B ($5128-$512B), which
    /// is used for background fetches while 8x16 sprites are on; set A
    /// ($5120-$5127) serves everything else.
    fn chr_bank(&self, slot: usize, background: bool) -> usize {
        let mode = self.chr_mode;
        let reg = if background {
            // Set B has only four registers and repeats across both
            // pattern tables.
            match mode {
                0 | 1 => self.chr[11],
                2 => {
                    if slot & 3 < 2 {
                        self.chr[9]
                    } else {
                        self.chr[11]
                    }
                }
                _ => self.chr[8 + (slot & 3)],
            }
        } else {
            match mode {
                0 => self.chr[7],
                1 => {
                    if slot < 4 {
                        self.chr[3]
                    } else {
                        self.chr[7]
                    }
                }
                2 => self.chr[(slot / 2) * 2 + 1],
                _ => self.chr[slot],
            }
        } as usize;
        let unit = match mode {
            0 => 8,
            1 => 4,
            2 => 2,
            _ => 1,
        };
        reg * unit + (slot % unit)
    }
    fn split_active(&self, x: usize) -> bool {
        if self.split & 0x80 == 0 {
            return false;
        }
        let threshold = (self.split & 0x1f) as usize;
        if self.split & 0x40 == 0 {
            x < threshold
        } else {
            x >= threshold
        }
    }
    fn nt_value(&self, addr: u16, attribute: bool) -> Option<u8> {
        let rel = addr.wrapping_sub(0x2000) & 0x0fff;
        let table = (rel >> 10) as usize;
        let offset = (rel & 0x3ff) as usize;
        match self.nt_map[table] {
            0 | 1 => None,
            2 => Some(if self.exram_mode < 2 {
                self.exram[offset]
            } else {
                0
            }),
            _ => Some(if attribute {
                self.fill_palette.wrapping_mul(0x55)
            } else {
                self.fill_tile
            }),
        }
    }
}

impl Mapper for Mmc5Mapper {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        prg[self.prg_index(prg, addr) % prg.len()]
    }
    fn cpu_write(&mut self, _prg: &[u8], addr: u16, value: u8) {
        match addr {
            0x5100 => self.prg_mode = value & 3,
            0x5101 => self.chr_mode = value & 3,
            0x5102 => self.protect[0] = value & 3,
            0x5103 => self.protect[1] = value & 3,
            0x5104 => self.exram_mode = value & 3,
            0x5105 => {
                for i in 0..4 {
                    self.nt_map[i] = (value >> (i * 2)) & 3;
                }
            }
            0x5106 => self.fill_tile = value,
            0x5107 => self.fill_palette = value & 3,
            0x5113 => self.ram_bank = value & 7,
            0x5114..=0x5117 => self.prg[(addr - 0x5114) as usize] = value,
            0x5130 => self.chr_upper = value & 3,
            0x5200 => self.split = value,
            0x5201 => self.split_scroll = value,
            0x5202 => self.split_bank = value,
            0x5203 => self.scanline_target = value,
            0x5204 => self.irq_enabled = value & 0x80 != 0,
            0x5205 => self.multiply[0] = value,
            0x5206 => self.multiply[1] = value,
            0x5c00..=0x5fff => {
                if self.exram_mode >= 2 || !self.in_frame && self.exram_mode == 0 {
                    self.exram[(addr & 0x3ff) as usize] = value;
                }
            }
            0x5120..=0x512b => {
                self.chr_io_background = addr >= 0x5128;
                self.chr[(addr - 0x5120) as usize] = ((self.chr_upper as u16) << 8) | value as u16
            }
            _ => {}
        }
    }
    fn chr_read(&self, chr: &[u8], addr: u16) -> u8 {
        let count = (chr.len() / 0x400).max(1);
        let slot = (addr as usize >> 10) & 7;
        chr[(self.chr_bank(slot, false) * 0x400 + (addr as usize & 0x3ff)) % (count * 0x400)]
    }
    fn chr_write(&mut self, chr: &mut [u8], addr: u16, value: u8, chr_ram: bool) {
        if chr_ram {
            let count = (chr.len() / 0x400).max(1);
            let slot = (addr as usize >> 10) & 7;
            let i =
                (self.chr_bank(slot, false) * 0x400 + (addr as usize & 0x3ff)) % (count * 0x400);
            chr[i] = value;
        }
    }
    fn chr_io_read(&self, chr: &[u8], addr: u16) -> u8 {
        let count = (chr.len() / 0x400).max(1);
        let slot = (addr as usize >> 10) & 7;
        chr[(self.chr_bank(slot, self.chr_io_background) * 0x400 + (addr as usize & 0x3ff))
            % (count * 0x400)]
    }
    fn chr_io_write(&mut self, chr: &mut [u8], addr: u16, value: u8, chr_ram: bool) {
        if chr_ram {
            let count = (chr.len() / 0x400).max(1);
            let slot = (addr as usize >> 10) & 7;
            let index = (self.chr_bank(slot, self.chr_io_background) * 0x400
                + (addr as usize & 0x3ff))
                % (count * 0x400);
            chr[index] = value;
        }
    }
    fn prg_ram_enabled(&self) -> bool {
        true
    }
    fn prg_ram_writable(&self) -> bool {
        self.protect == [2, 1]
    }
    fn cpu_read_ext(&mut self, addr: u16) -> Option<u8> {
        match addr {
            0x5204 => {
                let value = ((self.irq_pending as u8) << 7) | ((self.in_frame as u8) << 6);
                self.irq_pending = false;
                Some(value)
            }
            0x5205 => Some((self.multiply[0] as u16 * self.multiply[1] as u16) as u8),
            0x5206 => Some(((self.multiply[0] as u16 * self.multiply[1] as u16) >> 8) as u8),
            0x5c00..=0x5fff => {
                if self.exram_mode >= 2 || !self.in_frame && self.exram_mode <= 1 {
                    Some(self.exram[(addr & 0x3ff) as usize])
                } else {
                    Some(0)
                }
            }
            _ => None,
        }
    }
    fn cpu_peek_ext(&self, addr: u16) -> Option<u8> {
        match addr {
            0x5204 => Some(((self.irq_pending as u8) << 7) | ((self.in_frame as u8) << 6)),
            0x5205 => Some((self.multiply[0] as u16 * self.multiply[1] as u16) as u8),
            0x5206 => Some(((self.multiply[0] as u16 * self.multiply[1] as u16) >> 8) as u8),
            0x5c00..=0x5fff if self.exram_mode >= 2 || !self.in_frame && self.exram_mode <= 1 => {
                Some(self.exram[(addr & 0x3ff) as usize])
            }
            0x5c00..=0x5fff => Some(0),
            _ => None,
        }
    }
    fn cpu_ram_index(&self, addr: u16) -> usize {
        self.ram_bank as usize * 0x2000 + ((addr - 0x6000) as usize)
    }
    fn ppu_nametable_write(&mut self, addr: u16, value: u8, _rendering: bool) -> bool {
        let rel = addr.wrapping_sub(0x2000) & 0x0fff;
        let table = (rel >> 10) as usize;
        let offset = (rel & 0x3ff) as usize;
        if self.nt_map[table] == 2 && self.exram_mode < 2 {
            self.exram[offset] = value;
            return true;
        }
        self.nt_map[table] >= 2
    }
    fn background_chr_read(
        &self,
        chr: &[u8],
        addr: u16,
        x: usize,
        _y: usize,
        separate_bg_regs: bool,
        nt: (usize, usize),
    ) -> Option<u8> {
        let split = self.split_active(x) && self.exram_mode < 2;
        if split || self.exram_mode == 1 {
            let bank = if split {
                self.split_bank as usize
            } else {
                let ex = self.exram[(nt.1 * 32 + nt.0) & 0x3ff];
                ((self.chr_upper as usize) << 6) | (ex as usize & 0x3f)
            };
            let index = (bank * 0x1000 + (addr as usize & 0x0fff)) % chr.len();
            Some(chr[index])
        } else {
            let slot = (addr as usize >> 10) & 7;
            let count = (chr.len() / 0x400).max(1);
            Some(
                chr[(self.chr_bank(slot, separate_bg_regs) * 0x400 + (addr as usize & 0x3ff))
                    % (count * 0x400)],
            )
        }
    }
    fn clock_mmc5_scanline(&mut self, scanline: u16, rendering: bool) {
        if rendering && scanline < 240 {
            self.in_frame = true;
            self.scanline = scanline as u8;
            if self.scanline_target != 0 && self.scanline == self.scanline_target {
                self.irq_pending = true;
            }
        } else {
            self.in_frame = false;
        }
    }
    fn ppu_frame_start(&mut self) {
        self.in_frame = false;
        self.scanline = 0;
    }
    fn irq_pending(&self) -> bool {
        self.irq_pending && self.irq_enabled
    }
    fn nametable_ciram_page(&self, table: usize) -> Option<usize> {
        match self.nt_map[table] & 3 {
            0 => Some(0),
            1 => Some(1),
            _ => None,
        }
    }
    fn read_slot_ram_index(&self, addr: u16) -> Option<usize> {
        let slot = ((addr - 0x8000) / 0x2000) as usize;
        if self.slot_is_ram(slot) {
            let reg = self.slot_reg(slot) as usize & 7;
            // A RAM window that is 16 KiB wide uses the register's
            // bank number with its low bit replaced by the slot half.
            let bank = if self.prg_mode != 3 && slot < 2 {
                (reg & !1) + (slot & 1)
            } else {
                reg
            };
            Some(bank * 0x2000 + (addr as usize & 0x1fff))
        } else {
            None
        }
    }
    fn prg_slot_is_ram(&self, addr: u16) -> bool {
        self.slot_is_ram(((addr - 0x8000) / 0x2000) as usize)
    }
    fn write_slot_ram_index(&self, addr: u16) -> Option<usize> {
        if self.prg_ram_writable() {
            self.read_slot_ram_index(addr)
        } else {
            None
        }
    }
    fn ppu_palette_for_split(&self, x: usize, _y: usize, nt: (usize, usize)) -> Option<u8> {
        if self.split_active(x) && self.exram_mode < 2 {
            Some(0)
        } else if self.exram_mode == 1 {
            Some((self.exram[(nt.1 * 32 + nt.0) & 0x3ff] >> 6) & 3)
        } else {
            None
        }
    }
    fn background_tile(&self, x: usize, y: usize) -> Option<(u8, u8, u16)> {
        if self.split_active(x) && self.exram_mode < 2 {
            let sy = (y + self.split_scroll as usize) % 240;
            let tile = self.exram[((sy / 8) * 32 + x.min(31)) & 0x3ff];
            let coarse_x = x.min(31);
            let coarse_y = sy / 8;
            let attr_index = 0x3c0 + (coarse_y / 4) * 8 + (coarse_x / 4);
            let attr = self.exram[attr_index];
            let shift = ((coarse_y % 4) / 2) * 4 + ((coarse_x % 4) / 2) * 2;
            Some((tile, (attr >> shift) & 3, self.split_bank as u16))
        } else {
            None
        }
    }
    fn ppu_nametable_read(&self, addr: u16, attribute: bool, rendering: bool) -> Option<u8> {
        if rendering && self.exram_mode == 1 {
            let rel = addr.wrapping_sub(0x2000) & 0x0fff;
            let table = (rel >> 10) as usize;
            if rel & 0x3c0 == 0x3c0 && self.nt_map[table] != 3 {
                Some(0)
            } else {
                self.nt_value(addr, attribute)
            }
        } else {
            self.nt_value(addr, attribute)
        }
    }
}
