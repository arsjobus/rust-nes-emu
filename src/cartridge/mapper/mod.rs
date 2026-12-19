//! Cartridge mapper (memory management controller) implementations.
//!
//! Each board family lives in its own module and is named after the
//! board, with the iNES mapper numbers it serves noted in its header:
//!
//! | module            | iNES mapper(s)                          |
//! |-------------------|------------------------------------------|
//! | `nrom`            | 0                                        |
//! | `mmc1`            | 1, 155 (SxROM, MMC1A, 512 KiB SUROM)     |
//! | `uxrom`           | 2, 180                                   |
//! | `cnrom`           | 3                                        |
//! | `mmc3`            | 4 (MMC3, MMC6), 118 (TxSROM), 119 (TQROM), 206 (Namco 108) |
//! | `mmc5`            | 5                                        |
//! | `axrom`           | 7                                        |
//! | `mmc2`            | 9                                        |
//! | `color_dreams`    | 11                                       |
//! | `action53`        | 28                                       |
//! | `bnrom_nina001`   | 34 (BNROM and NINA-001)                  |
//! | `gxrom`           | 66                                       |
//! | `fme7`            | 69                                       |
//! | `camerica`        | 71                                       |
//! | `nina03`          | 79, 146                                  |
//! | `jaleco`          | 87, 140                                  |
//!
//! The rest of the emulator only ever talks to the [`Mapper`] trait
//! through `Cartridge`, so adding a board means adding a module here,
//! one `match` arm in [`create`] and a row in [`SUPPORTED`].

mod action53;
mod axrom;
mod banking;
mod bnrom_nina001;
mod camerica;
mod cnrom;
mod color_dreams;
mod fme7;
mod gxrom;
mod jaleco;
mod mmc1;
mod mmc2;
mod mmc3;
mod mmc5;
mod nina03;
mod nrom;
mod uxrom;

pub use action53::Action53Mapper;
pub use axrom::AxromMapper;
pub use camerica::CamericaMapper;
pub use cnrom::CnromMapper;
pub use color_dreams::ColorDreamsMapper;
pub use fme7::Fme7Mapper;
pub use gxrom::GxromMapper;
pub use jaleco::{Mapper87, Mapper140};
pub use mmc1::Mmc1Mapper;
pub use mmc2::Mmc2Mapper;
pub use mmc3::Mmc3Mapper;
pub use mmc5::Mmc5Mapper;
pub use nina03::Nina03Mapper;
pub use nrom::NromMapper;
pub use uxrom::UxromMapper;

use super::Mirroring;

/// What a read of PRG RAM returns on a board that can gate it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrgRamRead {
    /// The RAM byte.
    Ram,
    /// The chip answers, but with zero (a disabled MMC6 half).
    Zero,
    /// Nothing drives the bus: the CPU sees the last value on it.
    OpenBus,
}

/// The board a loaded cartridge uses.
#[derive(Clone, Copy, Debug)]
pub enum MapperKind {
    Nrom,
    Uxrom,
    Cnrom,
    Gxrom,
    Axrom,
    Mmc2,
    Mmc1,
    Mmc3,
    Mmc5,
    ColorDreams,
    Bnrom,
    Nina001,
    Camerica,
    Nina03,
    Jaleco87,
    Jaleco140,
    Uxrom180,
    Namco108,
    TxSrom,
    Tqrom,
    Fme7,
    Action53,
}

/// Every iNES mapper number the emulator can run, with the board name.
pub const SUPPORTED: &[(u16, &str)] = &[
    (0, "NROM"),
    (1, "MMC1"),
    (2, "UxROM"),
    (3, "CNROM"),
    (4, "MMC3"),
    (5, "MMC5"),
    (7, "AxROM"),
    (9, "MMC2"),
    (11, "Color Dreams"),
    (28, "Action 53"),
    (34, "BNROM / NINA-001"),
    (66, "GxROM"),
    (69, "Sunsoft FME-7"),
    (71, "Camerica"),
    (79, "NINA-03 / NINA-06"),
    (87, "Jaleco / Konami 87"),
    (118, "TxSROM"),
    (119, "TQROM"),
    (140, "Jaleco JF-11 / JF-14"),
    (146, "Sachen 3015 (NINA-03 clone)"),
    (155, "MMC1A"),
    (180, "UxROM (fixed first bank)"),
    (206, "Namco 108"),
];

/// What the loader knows about the cartridge, which decides how a
/// mapper number turns into a concrete board.
#[derive(Clone, Copy, Debug)]
pub struct BoardInfo {
    /// iNES / NES 2.0 mapper number.
    pub mapper: u16,
    /// NES 2.0 submapper (0 for iNES 1.0 images).
    pub submapper: u8,
    /// Header mirroring bit: vertical when set.
    pub vertical: bool,
    /// The cartridge has CHR RAM instead of CHR ROM.
    pub chr_ram: bool,
    /// Size in bytes of the CHR memory (ROM or RAM).
    pub chr_len: usize,
    /// Size in bytes of the PRG ROM.
    pub prg_len: usize,
    /// PRG RAM the header declares (volatile plus battery), in bytes; 0 when
    /// a NES 2.0 header says there is none.
    pub prg_ram_len: usize,
}

/// Size in bytes of the CHR RAM given to a cartridge without CHR ROM
/// when the header does not state one.
pub fn default_chr_ram_size(mapper: u16) -> usize {
    match mapper {
        // Action 53 always has four 8 KiB CHR RAM banks.
        28 => 32 * 1024,
        _ => 8 * 1024,
    }
}

/// Builds the mapper for a cartridge, or explains why it cannot.
pub fn create(info: &BoardInfo) -> Result<(MapperKind, Box<dyn Mapper>), String> {
    let vertical = info.vertical;
    let built: (MapperKind, Box<dyn Mapper>) = match info.mapper {
        0 => (MapperKind::Nrom, Box::new(NromMapper::new(info))),
        1 => (MapperKind::Mmc1, Box::new(Mmc1Mapper::new(info, false))),
        155 => (MapperKind::Mmc1, Box::new(Mmc1Mapper::new(info, true))),
        2 => (MapperKind::Uxrom, Box::new(UxromMapper::new(info, false))),
        3 => (MapperKind::Cnrom, Box::new(CnromMapper::new(info))),
        4 => (MapperKind::Mmc3, Box::new(Mmc3Mapper::for_board(info))),
        5 => (MapperKind::Mmc5, Box::new(Mmc5Mapper::new(vertical))),
        7 => (MapperKind::Axrom, Box::new(AxromMapper::new(info))),
        9 => (MapperKind::Mmc2, Box::new(Mmc2Mapper::new(vertical))),
        11 => (
            MapperKind::ColorDreams,
            Box::new(ColorDreamsMapper::new(info)),
        ),
        28 => (MapperKind::Action53, Box::new(Action53Mapper::new())),
        34 => bnrom_nina001::create(info),
        66 => (MapperKind::Gxrom, Box::new(GxromMapper::new(info))),
        69 => (MapperKind::Fme7, Box::new(Fme7Mapper::new())),
        71 => (MapperKind::Camerica, Box::new(CamericaMapper::new(info))),
        79 | 146 => (MapperKind::Nina03, Box::new(Nina03Mapper::new(info))),
        87 => (MapperKind::Jaleco87, Box::new(Mapper87::new())),
        118 => (
            MapperKind::TxSrom,
            Box::new(Mmc3Mapper::txsrom(vertical).with_prg_ram(info.prg_ram_len > 0)),
        ),
        119 => (
            MapperKind::Tqrom,
            Box::new(Mmc3Mapper::tqrom(vertical).with_prg_ram(info.prg_ram_len > 0)),
        ),
        140 => (MapperKind::Jaleco140, Box::new(Mapper140::new())),
        180 => (MapperKind::Uxrom180, Box::new(UxromMapper::new(info, true))),
        206 => (
            MapperKind::Namco108,
            Box::new(Mmc3Mapper::namco108(vertical).with_prg_ram(info.prg_ram_len > 0)),
        ),
        n => {
            let list: Vec<String> = SUPPORTED.iter().map(|(n, _)| n.to_string()).collect();
            return Err(format!(
                "Unsupported mapper {} (supported mappers: {})",
                n,
                list.join(", ")
            ));
        }
    };
    Ok(built)
}

/// Behaviour of a cartridge board.
///
/// Only [`cpu_read`](Mapper::cpu_read), [`cpu_write`](Mapper::cpu_write),
/// [`chr_read`](Mapper::chr_read) and [`chr_write`](Mapper::chr_write)
/// are required. Every other method is an optional hook with a neutral
/// default, so a simple board implements nothing it does not have and
/// the rest of the emulator never needs to know which board it is
/// driving. `Cartridge` is the only caller: it decides which address
/// ranges reach which hook (see `Cartridge::cpu_read` / `cpu_write`).
pub trait Mapper {
    // ---- required: CPU and PPU data paths ----------------------------

    /// Reads PRG at `addr` in `$8000-$FFFF`.
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8;

    /// Register write at `addr` (`$8000-$FFFF`, plus `$4100-$5FFF` for
    /// boards with expansion registers).
    fn cpu_write(&mut self, prg: &[u8], addr: u16, value: u8);

    /// Reads CHR at PPU address `addr` (`$0000-$1FFF`).
    fn chr_read(&self, chr: &[u8], addr: u16) -> u8;

    /// Writes CHR; only takes effect when the cartridge has CHR RAM.
    fn chr_write(&mut self, chr: &mut [u8], addr: u16, value: u8, chr_ram: bool);

    // ---- optional: CHR access from the CPU side ----------------------

    /// CHR read made through `$2007` (as opposed to rendering).
    fn chr_io_read(&self, chr: &[u8], addr: u16) -> u8 {
        self.chr_read(chr, addr)
    }
    /// CHR write made through `$2007`.
    fn chr_io_write(&mut self, chr: &mut [u8], addr: u16, value: u8, chr_ram: bool) {
        self.chr_write(chr, addr, value, chr_ram);
    }

    // ---- optional: mirroring -----------------------------------------

    /// Mappers that can switch mirroring at runtime (e.g. MMC2)
    /// return their current setting here; the cartridge checks
    /// this after every register write and syncs it into
    /// `Cartridge::mirroring_vertical`. Mappers with fixed,
    /// header-defined mirroring just use the default.
    fn mirroring_override(&self) -> Option<Mirroring> {
        None
    }

    /// Per-nametable CIRAM page selection (TxSROM, MMC5).
    fn nametable_ciram_page(&self, _table: usize) -> Option<usize> {
        None
    }

    // ---- optional: `$6000-$7FFF` window and PRG RAM ------------------

    fn prg_ram_enabled(&self) -> bool {
        true
    }

    fn prg_ram_writable(&self) -> bool {
        self.prg_ram_enabled()
    }

    /// What a CPU read in `$6000-$7FFF` gets from PRG RAM. The default is
    /// "RAM while [`prg_ram_enabled`](Mapper::prg_ram_enabled), otherwise the
    /// bus floats"; the MMC6 gates each 512-byte half on its own.
    fn prg_ram_read(&self, _addr: u16) -> PrgRamRead {
        if self.prg_ram_enabled() {
            PrgRamRead::Ram
        } else {
            PrgRamRead::OpenBus
        }
    }

    /// Whether a CPU write at `addr` in `$6000-$7FFF` reaches PRG RAM.
    fn prg_ram_write(&self, _addr: u16) -> bool {
        self.prg_ram_writable()
    }

    /// Offset into PRG RAM for a CPU address in `$6000-$7FFF`.
    fn cpu_ram_index(&self, addr: u16) -> usize {
        (addr - 0x6000) as usize
    }

    /// Mappers that can map PRG ROM into the `$6000-$7FFF` window
    /// (FME-7) return the byte here; `None` falls back to PRG RAM.
    fn cpu_read_ram_window(&self, _prg: &[u8], _addr: u16) -> Option<u8> {
        None
    }

    /// Boards with registers in the `$6000-$7FFF` window (NINA-001,
    /// Jaleco JF-11, ...). Called for every CPU write there, in
    /// addition to the normal PRG RAM write.
    fn cpu_write_prg_ram_area(&mut self, _addr: u16, _value: u8) {}

    /// Bytes of PRG RAM kept in the `.sav` file, when the header cannot
    /// be trusted for this board (MMC5). `None` uses the header's size.
    fn battery_ram_size(&self) -> Option<usize> {
        None
    }

    /// Boards that can map PRG RAM into `$8000-$FFFF` (MMC5): the PRG
    /// RAM index to read for `addr`, or `None` for ROM.
    fn read_slot_ram_index(&self, _addr: u16) -> Option<usize> {
        None
    }
    fn write_slot_ram_index(&self, _addr: u16) -> Option<usize> {
        None
    }
    fn prg_slot_is_ram(&self, _addr: u16) -> bool {
        false
    }

    // ---- optional: bus-level behaviour -------------------------------

    /// PRG ROM mapped below `$6000` (NROM-368); `None` leaves the address
    /// to whatever else decodes it.
    fn cpu_read_low_rom(&self, _prg: &[u8], _addr: u16) -> Option<u8> {
        None
    }

    /// MMC1 ignores a write that follows another write on the very
    /// next CPU cycle, which is what the second write of a
    /// read-modify-write instruction is. Only the data bit is ignored:
    /// the bit 7 reset is never dropped, so the board sees `value`.
    fn ignores_consecutive_write(&self, _value: u8) -> bool {
        false
    }

    /// Expansion registers readable below `$6000` (MMC5), with side effects.
    fn cpu_read_ext(&mut self, _addr: u16) -> Option<u8> {
        None
    }
    /// Same registers without side effects (debugger / `&self` reads).
    fn cpu_peek_ext(&self, _addr: u16) -> Option<u8> {
        None
    }

    // ---- optional: timing and interrupts -----------------------------

    /// Called once per scanline while rendering (MMC3 style A12 clock).
    fn clock_scanline(&mut self) {}

    /// Called with the number of CPU cycles that just elapsed, for
    /// mappers with cycle-driven counters (e.g. the FME-7 IRQ).
    fn clock_cpu(&mut self, _cycles: u32) {}

    fn irq_pending(&self) -> bool {
        false
    }

    /// True for boards whose cycle counter is observable through their
    /// registers (FME-7): the bus then runs the counter up to the cycle
    /// of each register write instead of the start of the instruction.
    fn needs_cycle_sync(&self) -> bool {
        false
    }

    // ---- optional: PPU-side expansion (MMC5) -------------------------

    fn ppu_nametable_read(&self, _addr: u16, _attribute: bool, _rendering: bool) -> Option<u8> {
        None
    }
    fn ppu_nametable_write(&mut self, _addr: u16, _value: u8, _rendering: bool) -> bool {
        false
    }
    fn background_tile(&self, _x_tile: usize, _scanline: usize) -> Option<(u8, u8, u16)> {
        None
    }
    fn background_chr_read(
        &self,
        _chr: &[u8],
        _addr: u16,
        _x_tile: usize,
        _scanline: usize,
        _separate_bg_regs: bool,
        _nametable_tile: (usize, usize),
    ) -> Option<u8> {
        None
    }
    fn clock_mmc5_scanline(&mut self, _scanline: u16, _rendering: bool) {}
    fn ppu_frame_start(&mut self) {}
    fn ppu_palette_for_split(
        &self,
        _x: usize,
        _y: usize,
        _nametable_tile: (usize, usize),
    ) -> Option<u8> {
        None
    }
}
