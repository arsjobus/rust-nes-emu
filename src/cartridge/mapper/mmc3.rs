//! Mapper 4 - MMC3 (TxROM) and the boards built around it.
//!
//! | iNES / NES 2.0              | board                                   |
//! |-----------------------------|------------------------------------------|
//! | 4, submapper 0              | MMC3B/C (TxROM), "normal" IRQ            |
//! | 4, submapper 1              | MMC6 (HKROM: StarTropics), 1 KiB PRG RAM |
//! | 4, submapper 4              | MMC3A / NEC MMC3, "alternate" IRQ        |
//! | 118                         | TxSROM / TLSROM: CIRAM page from CHR bit 7 |
//! | 119                         | TQROM: CHR ROM and CHR RAM mixed         |
//! | 206                         | Namco 108 / MIMIC-1 (DxROM): no IRQ      |
//!
//! Spec: <https://www.nesdev.org/wiki/MMC3>, <https://www.nesdev.org/wiki/MMC6>,
//! <https://www.nesdev.org/wiki/INES_Mapper_118>, <https://www.nesdev.org/wiki/INES_Mapper_119>,
//! <https://www.nesdev.org/wiki/INES_Mapper_206>.
//!
//! Deliberate choices (each is listed in `roadmap-mappers.md`, phase 5):
//!
//! * `$A001` bit 6 (write protect) is not honoured on the plain MMC3. The wiki
//!   recommends this: the MMC6 uses the same bit for something else, and
//!   *StarTropics* (iNES 1.0, mapper 4, no submapper) writes the MMC6 value, so
//!   honouring it would write-protect that game's save RAM. Bit 7 (chip
//!   enable, reads become open bus) is honoured, which *Low G Man* needs.
//! * R6 and R7 keep all eight bits and wrap by the ROM size. On a real MMC3 the
//!   top two bits are not connected; for every ROM up to 512 KiB the two are
//!   the same thing, and over-sized ROM hacks rely on the extra bits.
//! * The `$C001` "reload glitch" (writing it twice with no clock in between,
//!   `readme.txt` of `mmc3_test_2`) is not modelled: no game triggers it.

use super::{BoardInfo, Mapper, Mirroring, PrgRamRead};

/// Which MMC3 chip's IRQ counter behaviour is modelled
/// (<https://www.nesdev.org/wiki/MMC3#IRQ_Specifics>).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IrqRevision {
    /// Sharp MMC3B/C ("new"): an IRQ whenever the counter is zero after a
    /// clock, so a latch of 0 interrupts on every clock.
    Normal,
    /// Sharp MMC3A and NEC chips ("old"): an IRQ only when the counter
    /// *changes* to zero, or when a `$C001` reload brings it to zero.
    Alternate,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mmc3Variant {
    Standard,
    /// Mapper 206 (Namco 108 / DxROM): MMC3 bank registers only, no
    /// IRQ, mirroring register, PRG RAM control or mode bits.
    Namco108,
    /// Mapper 118 (TxSROM): MMC3 where bit 7 of the CHR bank registers
    /// picks the CIRAM nametable page instead of the mirroring register.
    TxSrom,
    /// Mapper 119 (TQROM): bit 6 of a CHR bank selects the board's 8 KiB
    /// CHR RAM instead of the CHR ROM.
    Tqrom,
    /// NES 2.0 mapper 4 submapper 1 (MMC6): 1 KiB PRG RAM at `$7000-$7FFF`
    /// with its own enable and per-half read/write protect bits.
    Mmc6,
}

pub struct Mmc3Mapper {
    variant: Mmc3Variant,
    irq_revision: IrqRevision,
    /// A board without PRG RAM leaves `$6000-$7FFF` floating (NES 2.0
    /// headers can say so; an iNES 1.0 header always implies RAM).
    has_prg_ram: bool,
    bank_select: u8,
    banks: [u8; 8],
    prg_mode: bool,
    chr_inversion: bool,
    mirroring: Mirroring,
    ram_enable: bool,
    /// MMC6: `$8000` bit 5. While clear, `mmc6_protect` is held at zero.
    mmc6_ram_enable: bool,
    /// MMC6: `$A001` bits 7-4 (`HhLl`).
    mmc6_protect: u8,
    /// TQROM's 8 KiB CHR RAM (empty on the other boards).
    chr_ram: Vec<u8>,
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

    pub fn tqrom(vertical: bool) -> Self {
        Self {
            variant: Mmc3Variant::Tqrom,
            chr_ram: vec![0; 0x2000],
            ..Self::new(vertical)
        }
    }

    pub fn mmc6(vertical: bool) -> Self {
        Self {
            variant: Mmc3Variant::Mmc6,
            // MMC6 shows the NEC single-IRQ behaviour (wiki, "IRQ Specifics").
            irq_revision: IrqRevision::Alternate,
            ..Self::new(vertical)
        }
    }

    /// Mapper 4 as the header describes it: the NES 2.0 submapper picks the
    /// chip (0 and anything unknown: MMC3B/C).
    pub fn for_board(info: &BoardInfo) -> Self {
        let board = match info.submapper {
            1 => Self::mmc6(info.vertical),
            4 => Self {
                irq_revision: IrqRevision::Alternate,
                ..Self::new(info.vertical)
            },
            _ => Self::new(info.vertical),
        };
        board.with_prg_ram(info.prg_ram_len > 0)
    }

    /// Whether the board has a PRG RAM chip at all.
    pub fn with_prg_ram(mut self, present: bool) -> Self {
        self.has_prg_ram = present;
        self
    }

    pub fn new(vertical: bool) -> Self {
        Self {
            variant: Mmc3Variant::Standard,
            irq_revision: IrqRevision::Normal,
            has_prg_ram: true,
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
            mmc6_ram_enable: false,
            mmc6_protect: 0,
            chr_ram: Vec::new(),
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

    /// The 1 KiB bank number the registers give `addr` (`$0000-$1FFF`), with
    /// every bit the register holds. Bit 7 and (TQROM) bit 6 are not part of
    /// the ROM address and are removed by the caller.
    fn chr_bank(&self, addr: u16) -> usize {
        // With inversion the 2 KiB registers move to $1000-$1FFF.
        let slot = (addr as usize >> 10) & 7;
        let slot = if self.chr_inversion { slot ^ 4 } else { slot };
        match slot {
            0 => (self.banks[0] & 0xfe) as usize,
            1 => (self.banks[0] & 0xfe) as usize + 1,
            2 => (self.banks[1] & 0xfe) as usize,
            3 => (self.banks[1] & 0xfe) as usize + 1,
            n => self.banks[n - 2] as usize,
        }
    }

    fn chr_index(&self, chr: &[u8], addr: u16) -> usize {
        let count = (chr.len() / 0x400).max(1);
        let bank = self.chr_bank(addr);
        let bank = match self.variant {
            // TxSROM repurposes bit 7 of every CHR register.
            Mmc3Variant::TxSrom => bank & 0x7f,
            // TQROM: bit 6 picks RAM, so only bits 5-0 address the ROM.
            Mmc3Variant::Tqrom => bank & 0x3f,
            _ => bank,
        };
        (bank % count) * 0x400 + (addr as usize & 0x3ff)
    }

    /// TQROM: the CHR RAM offset for `addr`, when its bank selects RAM.
    fn tqrom_ram_index(&self, addr: u16) -> Option<usize> {
        if self.variant != Mmc3Variant::Tqrom {
            return None;
        }
        let bank = self.chr_bank(addr);
        (bank & 0x40 != 0).then(|| (bank & 7) * 0x400 + (addr as usize & 0x3ff))
    }

    /// MMC6: is the 512-byte half holding `addr` enabled for reading?
    fn mmc6_half_readable(&self, addr: u16) -> bool {
        self.mmc6_protect & if addr & 0x200 != 0 { 0x80 } else { 0x20 } != 0
    }

    fn mmc6_half_writable(&self, addr: u16) -> bool {
        // The write bit only counts while the half can be read.
        self.mmc6_half_readable(addr)
            && self.mmc6_protect & if addr & 0x200 != 0 { 0x40 } else { 0x10 } != 0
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
                if self.variant == Mmc3Variant::Mmc6 {
                    self.mmc6_ram_enable = value & 0x20 != 0;
                    if !self.mmc6_ram_enable {
                        // The chip holds $A001 at zero while RAM is off.
                        self.mmc6_protect = 0;
                    }
                }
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
                if self.variant == Mmc3Variant::Mmc6 {
                    if self.mmc6_ram_enable {
                        self.mmc6_protect = value & 0xf0;
                    }
                } else {
                    // Bit 6 (write protect) is left out on purpose, see the
                    // module comment.
                    self.ram_enable = value & 0x80 != 0;
                }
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
        if let Some(i) = self.tqrom_ram_index(addr) {
            return self.chr_ram[i];
        }
        chr[self.chr_index(chr, addr) % chr.len()]
    }
    fn chr_write(&mut self, chr: &mut [u8], addr: u16, value: u8, chr_ram: bool) {
        if let Some(i) = self.tqrom_ram_index(addr) {
            self.chr_ram[i] = value;
        } else if chr_ram && self.variant != Mmc3Variant::Tqrom {
            let i = self.chr_index(chr, addr) % chr.len();
            chr[i] = value;
        }
    }
    fn mirroring_override(&self) -> Option<Mirroring> {
        match self.variant {
            Mmc3Variant::Standard | Mmc3Variant::Tqrom | Mmc3Variant::Mmc6 => Some(self.mirroring),
            // Header mirroring is fixed on DxROM; TxSROM overrides
            // every nametable individually via `nametable_ciram_page`.
            Mmc3Variant::Namco108 | Mmc3Variant::TxSrom => None,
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
        self.has_prg_ram && self.ram_enable
    }
    fn prg_ram_read(&self, addr: u16) -> PrgRamRead {
        if !self.has_prg_ram {
            return PrgRamRead::OpenBus;
        }
        if self.variant != Mmc3Variant::Mmc6 {
            return if self.ram_enable {
                PrgRamRead::Ram
            } else {
                PrgRamRead::OpenBus
            };
        }
        // MMC6: only $7000-$7FFF, and only while one of the halves can be
        // read. A half that cannot be read answers zero while the other can.
        if addr < 0x7000 || self.mmc6_protect & 0xa0 == 0 {
            PrgRamRead::OpenBus
        } else if self.mmc6_half_readable(addr) {
            PrgRamRead::Ram
        } else {
            PrgRamRead::Zero
        }
    }
    fn prg_ram_write(&self, addr: u16) -> bool {
        if !self.has_prg_ram {
            return false;
        }
        if self.variant == Mmc3Variant::Mmc6 {
            addr >= 0x7000 && self.mmc6_half_writable(addr)
        } else {
            self.ram_enable
        }
    }
    fn cpu_ram_index(&self, addr: u16) -> usize {
        if self.variant == Mmc3Variant::Mmc6 {
            // 1 KiB, mirrored through $7000-$7FFF.
            (addr & 0x3ff) as usize
        } else {
            (addr - 0x6000) as usize
        }
    }
    fn clock_scanline(&mut self) {
        if self.variant == Mmc3Variant::Namco108 {
            return;
        }
        let before = self.irq_counter;
        let reload_requested = self.irq_reload;
        if before == 0 || reload_requested {
            self.irq_counter = self.irq_latch;
        } else {
            self.irq_counter = before - 1;
        }
        self.irq_reload = false;
        let reached_zero = self.irq_counter == 0;
        let fires = match self.irq_revision {
            IrqRevision::Normal => reached_zero,
            // A natural reload of an already-zero counter to zero is not a
            // change to zero; a `$C001` reload always counts as one.
            IrqRevision::Alternate => reached_zero && (reload_requested || before != 0),
        };
        if fires && self.irq_enabled {
            self.irq_pending = true;
        }
    }
    fn irq_pending(&self) -> bool {
        self.irq_pending
    }
}
