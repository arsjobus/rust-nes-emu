//! Mapper 69 - Sunsoft FME-7 (also the banking/IRQ core of the Sunsoft 5B).
//!
//! `$8000-$9FFF` selects a command, `$A000-$BFFF` supplies its parameter:
//!
//! | cmd   | effect                                                     |
//! |-------|------------------------------------------------------------|
//! | 0-7   | 1 KiB CHR bank at `$0000`, `$0400` ... `$1C00`             |
//! | 8     | `$6000-$7FFF`: bits 0-5 bank, bit 6 RAM select, bit 7 RAM on |
//! | 9-B   | 8 KiB PRG bank at `$8000`, `$A000`, `$C000` (`$E000` fixed) |
//! | C     | mirroring: vertical, horizontal, one-screen lower/upper    |
//! | D     | IRQ control: bit 0 IRQ enable, bit 7 counter enable        |
//! | E / F | IRQ counter low / high byte                                |
//!
//! The IRQ counter is a 16-bit down counter clocked every CPU cycle; the
//! IRQ line is raised when it wraps from `$0000` to `$FFFF` and is
//! acknowledged by any write to command D. Sunsoft 5B expansion audio
//! (`$C000`/`$E000`) is not emulated; those writes are ignored.

use super::banking::{chr_index, prg_read};
use super::{Mapper, Mirroring};

pub struct Fme7Mapper {
    command: u8,
    chr_banks: [u8; 8],
    /// Command 8 parameter for the `$6000-$7FFF` window.
    ram_window: u8,
    /// Commands 9-B: `$8000`, `$A000`, `$C000`.
    prg_banks: [u8; 3],
    mirroring: Option<Mirroring>,
    irq_enabled: bool,
    counter_enabled: bool,
    irq_counter: u16,
    irq_pending: bool,
}

impl Fme7Mapper {
    pub fn new() -> Self {
        Self {
            command: 0,
            chr_banks: [0; 8],
            ram_window: 0,
            prg_banks: [0; 3],
            mirroring: None,
            irq_enabled: false,
            counter_enabled: false,
            irq_counter: 0,
            irq_pending: false,
        }
    }

    fn window_is_ram(&self) -> bool {
        self.ram_window & 0x40 != 0
    }
}

impl Mapper for Fme7Mapper {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        let bank = match addr {
            0x8000..=0x9fff => (self.prg_banks[0] & 0x3f) as usize,
            0xa000..=0xbfff => (self.prg_banks[1] & 0x3f) as usize,
            0xc000..=0xdfff => (self.prg_banks[2] & 0x3f) as usize,
            // $E000-$FFFF is fixed to the last 8 KiB bank.
            _ => (prg.len() / 0x2000).max(1) - 1,
        };
        prg_read(prg, 0x2000, bank, addr)
    }

    fn cpu_write(&mut self, _prg: &[u8], addr: u16, value: u8) {
        match addr {
            0x8000..=0x9fff => self.command = value & 0x0f,
            0xa000..=0xbfff => match self.command {
                0..=7 => self.chr_banks[self.command as usize] = value,
                8 => self.ram_window = value,
                9..=11 => self.prg_banks[self.command as usize - 9] = value,
                12 => {
                    self.mirroring = Some(match value & 3 {
                        0 => Mirroring::Vertical,
                        1 => Mirroring::Horizontal,
                        2 => Mirroring::OneScreenLower,
                        _ => Mirroring::OneScreenUpper,
                    });
                }
                13 => {
                    self.irq_enabled = value & 1 != 0;
                    self.counter_enabled = value & 0x80 != 0;
                    // Any write to the control register acknowledges the IRQ.
                    self.irq_pending = false;
                }
                14 => self.irq_counter = (self.irq_counter & 0xff00) | value as u16,
                15 => self.irq_counter = (self.irq_counter & 0x00ff) | ((value as u16) << 8),
                _ => {}
            },
            // $C000-$FFFF: Sunsoft 5B audio registers (not emulated).
            _ => {}
        }
    }

    fn chr_read(&self, chr: &[u8], addr: u16) -> u8 {
        let bank = self.chr_banks[(addr as usize >> 10) & 7] as usize;
        chr[chr_index(chr, 0x400, bank, addr)]
    }

    fn chr_write(&mut self, chr: &mut [u8], addr: u16, value: u8, chr_ram: bool) {
        if chr_ram {
            let bank = self.chr_banks[(addr as usize >> 10) & 7] as usize;
            let index = chr_index(chr, 0x400, bank, addr);
            chr[index] = value;
        }
    }

    fn mirroring_override(&self) -> Option<Mirroring> {
        self.mirroring
    }

    // $6000-$7FFF is either an 8 KiB PRG ROM bank or PRG RAM.
    fn prg_ram_enabled(&self) -> bool {
        self.window_is_ram() && self.ram_window & 0x80 != 0
    }

    fn cpu_read_ram_window(&self, prg: &[u8], addr: u16) -> Option<u8> {
        if self.window_is_ram() {
            None
        } else {
            Some(prg_read(
                prg,
                0x2000,
                (self.ram_window & 0x3f) as usize,
                addr,
            ))
        }
    }

    fn clock_cpu(&mut self, cycles: u32) {
        if !self.counter_enabled {
            return;
        }
        // The IRQ fires on the decrement that wraps $0000 -> $FFFF.
        if cycles > self.irq_counter as u32 && self.irq_enabled {
            self.irq_pending = true;
        }
        self.irq_counter = self.irq_counter.wrapping_sub(cycles as u16);
    }

    fn irq_pending(&self) -> bool {
        self.irq_pending
    }

    fn needs_cycle_sync(&self) -> bool {
        true
    }
}
