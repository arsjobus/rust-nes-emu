use std::{
    fs,
    path::{Path, PathBuf},
};

mod header;
mod mapper;
mod mirroring;

use header::RomHeader;

#[allow(unused_imports)]
pub use mapper::{Mapper, MapperKind, PrgRamRead, SUPPORTED as SUPPORTED_MAPPERS};
pub use mirroring::Mirroring;

const PRG_RAM_SIZE: usize = 64 * 1024;

pub struct Cartridge {
    pub(crate) prg: Vec<u8>,
    pub(crate) chr: Vec<u8>,

    pub(crate) chr_ram: bool,

    // Storage for up to 64 KiB of PRG RAM. Non-MMC5 boards use the
    // first 8 KiB; MMC5 selects 8 KiB banks from the larger region.
    // Battery-backed boards persist the first `save_size` bytes.
    pub(crate) prg_ram: Vec<u8>,
    battery_backed: bool,
    /// Number of bytes of `prg_ram` written to / read from the `.sav` file.
    save_size: usize,
    save_path: Option<PathBuf>,
    four_screen: bool,

    #[allow(dead_code)] // Exposed cartridge metadata for callers that inspect loaded ROMs.
    pub mapper_kind: MapperKind,
    /// iNES / NES 2.0 mapper number from the header.
    #[allow(dead_code)]
    pub mapper_number: u16,
    /// Mirroring bit of the header (before any mapper control).
    header_vertical: bool,

    pub mirroring_vertical: bool,
    pub(crate) mirroring: Mirroring,

    mapper: Box<dyn Mapper>,
}

impl Cartridge {
    /// Loads an iNES / NES 2.0 image from disk. Battery-backed boards
    /// also load (and later save) a `.sav` file beside the ROM.
    pub fn load(path: &str) -> Result<Self, String> {
        let data = fs::read(path).map_err(|e| e.to_string())?;
        let mut save_path = Path::new(path).to_path_buf();
        save_path.set_extension("sav");
        let cartridge = Self::from_bytes(&data, Some(save_path))?;

        println!("Loaded ROM: {}", path);
        println!(
            "  Mapper: {}  PRG: {}KB  CHR: {}KB  RAM={}  Mirroring={}",
            cartridge.mapper_number,
            cartridge.prg.len() / 1024,
            if cartridge.chr_ram {
                0
            } else {
                cartridge.chr.len() / 1024
            },
            cartridge.chr_ram,
            if cartridge.four_screen {
                "four-screen"
            } else if cartridge.header_vertical {
                "vertical"
            } else {
                "horizontal"
            }
        );
        Ok(cartridge)
    }

    /// Builds a cartridge from the bytes of an iNES / NES 2.0 image.
    /// `save_path` is where battery-backed RAM lives, if the board has it.
    pub fn from_bytes(data: &[u8], save_path: Option<PathBuf>) -> Result<Self, String> {
        let header = RomHeader::parse(data)?;

        let mut offset = header.prg_offset();
        let prg_size = header.prg_size();
        let chr_size = header.chr_size();

        if offset + prg_size > data.len() {
            return Err("ROM is truncated".into());
        }
        let prg = data[offset..offset + prg_size].to_vec();
        offset += prg_size;

        let (chr, chr_ram) = if chr_size == 0 {
            // No CHR ROM means the cartridge uses CHR RAM. NES 2.0
            // headers state its size; otherwise the board decides.
            let ram_size = match header.chr_ram_size {
                0 => mapper::default_chr_ram_size(header.mapper),
                // A header may understate what the board has (Action 53
                // always carries 32 KiB), which would alias CHR banks.
                stated => stated.max(mapper::default_chr_ram_size(header.mapper)),
            };
            (vec![0u8; ram_size], true)
        } else {
            if offset + chr_size > data.len() {
                return Err("ROM CHR data is truncated".into());
            }
            (data[offset..offset + chr_size].to_vec(), false)
        };

        let (mapper_kind, mapper) = mapper::create(&mapper::BoardInfo {
            mapper: header.mapper,
            submapper: header.submapper,
            vertical: header.vertical,
            chr_ram,
            chr_len: chr.len(),
            prg_len: prg.len(),
            // A battery or a trainer implies RAM even if the size says none.
            prg_ram_len: match header.prg_ram_size {
                0 if header.battery || header.trainer => 8 * 1024,
                size => size,
            },
        })?;

        let four_screen = header.four_screen;
        let mirroring = if four_screen {
            Mirroring::FourScreen
        } else {
            mapper.mirroring_override().unwrap_or(if header.vertical {
                Mirroring::Vertical
            } else {
                Mirroring::Horizontal
            })
        };

        // Size of the battery file. Some boards (MMC5) vary and the
        // header is often wrong for them, so they name their own size.
        let save_size = mapper
            .battery_ram_size()
            .unwrap_or(header.save_size)
            .clamp(8192, PRG_RAM_SIZE);

        let save_path = if header.battery { save_path } else { None };
        let mut cartridge = Self {
            prg,
            chr,
            chr_ram,
            prg_ram: vec![0; PRG_RAM_SIZE],
            battery_backed: header.battery,
            save_size,
            save_path,
            four_screen,
            mapper_kind,
            mapper_number: header.mapper,
            header_vertical: header.vertical,
            mirroring_vertical: mirroring == Mirroring::Vertical,
            mirroring,
            mapper,
        };
        if header.trainer {
            // The 512-byte trainer is mapped at $7000-$71FF.
            cartridge.prg_ram[0x1000..0x1200].copy_from_slice(&data[16..16 + 512]);
        }
        if let Some(path) = &cartridge.save_path {
            match fs::read(path) {
                Ok(saved) => {
                    let count = saved.len().min(cartridge.save_size);
                    cartridge.prg_ram[..count].copy_from_slice(&saved[..count]);
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => eprintln!("Could not load save {}: {}", path.display(), error),
            }
        }
        Ok(cartridge)
    }

    /// Atomically persist battery-backed PRG RAM beside the ROM.
    pub fn save_battery_ram(&self) -> Result<(), String> {
        if !self.battery_backed {
            return Ok(());
        }
        let path = self.save_path.as_ref().ok_or("Missing save path")?;
        let mut temporary = path.as_os_str().to_os_string();
        temporary.push(format!(".{}.tmp", std::process::id()));
        let temporary = PathBuf::from(temporary);
        let result = (|| {
            use std::io::Write;
            let mut file = fs::File::create(&temporary).map_err(|e| e.to_string())?;
            file.write_all(&self.prg_ram[..self.save_size])
                .map_err(|e| e.to_string())?;
            file.sync_all().map_err(|e| e.to_string())?;
            fs::rename(&temporary, path).map_err(|e| e.to_string())?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }

    /// CPU-side cartridge read. The bus forwards all of
    /// $4020-$FFFF here, so this is the one place that decides
    /// which part of that range is PRG RAM, mapper-controlled ROM,
    /// or nothing at all. The individual mappers only ever see
    /// addresses in $8000-$FFFF.
    ///
    /// Locations the board does not drive read as `0` here; the bus uses
    /// [`cpu_read_driven`](Self::cpu_read_driven) instead and returns the
    /// open-bus value for them.
    pub fn cpu_read(&self, addr: u16) -> u8 {
        self.cpu_read_driven(addr).unwrap_or(0)
    }

    /// Like [`cpu_read`](Self::cpu_read), but `None` when nothing on the
    /// board drives the data bus for `addr` (unmapped `$4020-$5FFF`, PRG
    /// RAM that is disabled or absent behind a mapper register), so the
    /// caller can supply the open-bus value.
    pub fn cpu_read_driven(&self, addr: u16) -> Option<u8> {
        match addr {
            // $4020-$5FFF: only boards with readable expansion registers
            // (MMC5) or ROM down here (NROM-368) drive the bus.
            0x0000..=0x5fff => self
                .mapper
                .cpu_peek_ext(addr)
                .or_else(|| self.mapper.cpu_read_low_rom(&self.prg, addr)),

            // $6000-$7FFF: PRG RAM, or ROM on boards with a ROM window.
            0x6000..=0x7fff => {
                if let Some(value) = self.mapper.cpu_read_ram_window(&self.prg, addr) {
                    Some(value)
                } else {
                    match self.mapper.prg_ram_read(addr) {
                        PrgRamRead::Ram => {
                            Some(self.prg_ram[self.mapper.cpu_ram_index(addr) % self.prg_ram.len()])
                        }
                        PrgRamRead::Zero => Some(0),
                        PrgRamRead::OpenBus => None,
                    }
                }
            }

            // $8000-$FFFF: PRG ROM, banked by the mapper.
            0x8000..=0xffff => Some(
                self.mapper
                    .read_slot_ram_index(addr)
                    .map(|i| self.prg_ram[i % self.prg_ram.len()])
                    .unwrap_or_else(|| self.mapper.cpu_read(&self.prg, addr)),
            ),
        }
    }

    /// MMC5 is the only supported board with expansion audio, whose
    /// registers sit at `$5000-$5015`. Every other board must see CPU
    /// accesses there (Action 53 decodes its register select at `$5000`).
    pub(crate) fn has_mmc5_audio(&self) -> bool {
        matches!(self.mapper_kind, MapperKind::Mmc5)
    }

    /// Bus-side read: expansion registers with read side effects are
    /// handled first. `None` means the board leaves the bus floating.
    pub(crate) fn cpu_read_mut(&mut self, addr: u16) -> Option<u8> {
        if addr <= 0x5fff {
            self.mapper
                .cpu_read_ext(addr)
                .or_else(|| self.mapper.cpu_read_low_rom(&self.prg, addr))
        } else {
            self.cpu_read_driven(addr)
        }
    }

    /// The mapper counts CPU cycles (FME-7 IRQ), so the bus must bring it
    /// up to the cycle of a register write before applying the write.
    pub(crate) fn needs_cycle_sync(&self) -> bool {
        self.mapper.needs_cycle_sync()
    }

    pub fn cpu_write(&mut self, addr: u16, value: u8) {
        match addr {
            // $4020-$5FFF: only expansion-register mappers (MMC5 at
            // $5000+, NINA-03 at $4100+) decode this range. Everything
            // below $4100 is unmapped and must never reach a mapper,
            // or a stray write would clock e.g. the MMC1 shift
            // register. Mappers ignore addresses they don't decode.
            0x0000..=0x40ff => {}
            0x4100..=0x5fff => {
                self.mapper.cpu_write(&self.prg, addr, value);
            }

            // $6000-$7FFF: PRG RAM. Mapper registers on the
            // boards we support live at $8000 and above, so a
            // write here must never reach the mapper (previously
            // a stray write to this range switched GxROM banks).
            0x6000..=0x7fff => {
                self.mapper.cpu_write_prg_ram_area(addr, value);
                if self.mapper.prg_ram_write(addr) {
                    let index = self.mapper.cpu_ram_index(addr) % self.prg_ram.len();
                    self.prg_ram[index] = value;
                }
            }

            // $8000-$FFFF: mapper registers.
            0x8000..=0xffff => {
                if self.mapper.prg_slot_is_ram(addr) {
                    self.cpu_write_prg_slot(addr, value);
                } else {
                    self.mapper.cpu_write(&self.prg, addr, value);
                }
            }
        }

        // Any register write may have changed the mapper's mirroring.
        if addr >= 0x4100 {
            self.sync_mirroring();
        }
    }

    /// Some mappers (e.g. MMC1, MMC2, AxROM, FME-7, Action 53) switch
    /// mirroring at runtime through a CPU-mapped register rather than
    /// leaving it to the iNES header, so it is re-read after every
    /// write that can reach a mapper, whichever address range the
    /// board decodes its registers in. Four-screen boards have fixed
    /// mirroring.
    fn sync_mirroring(&mut self) {
        if self.four_screen {
            return;
        }
        if let Some(mirroring) = self.mapper.mirroring_override() {
            self.mirroring_vertical = mirroring == Mirroring::Vertical;
            self.mirroring = mirroring;
        }
    }

    /// Second write of a read-modify-write instruction (the CPU has
    /// already sent the unmodified value as the first write).
    pub(crate) fn cpu_write_consecutive(&mut self, addr: u16, value: u8) {
        if addr >= 0x8000 && self.mapper.ignores_consecutive_write(value) {
            return;
        }
        self.cpu_write(addr, value);
    }

    pub(crate) fn cpu_write_prg_slot(&mut self, addr: u16, value: u8) -> bool {
        if let Some(index) = self.mapper.write_slot_ram_index(addr) {
            let index = index % self.prg_ram.len();
            self.prg_ram[index] = value;
            true
        } else {
            false
        }
    }
    pub(crate) fn ppu_nametable_read(
        &self,
        addr: u16,
        attribute: bool,
        rendering: bool,
    ) -> Option<u8> {
        self.mapper.ppu_nametable_read(addr, attribute, rendering)
    }
    pub(crate) fn ppu_nametable_write(&mut self, addr: u16, value: u8, rendering: bool) -> bool {
        self.mapper.ppu_nametable_write(addr, value, rendering)
    }
    pub(crate) fn nametable_ciram_page(&self, table: usize) -> Option<usize> {
        self.mapper.nametable_ciram_page(table)
    }
    pub(crate) fn clock_mmc5_scanline(&mut self, scanline: u16, rendering: bool) {
        self.mapper.clock_mmc5_scanline(scanline, rendering);
    }
    pub(crate) fn ppu_frame_start(&mut self) {
        self.mapper.ppu_frame_start();
    }
    pub(crate) fn bg_tile(&self, x: usize, y: usize) -> Option<(u8, u8, u16)> {
        self.mapper.background_tile(x, y)
    }
    pub(crate) fn bg_chr_read(
        &self,
        addr: u16,
        x: usize,
        y: usize,
        separate_bg_regs: bool,
        nt: (usize, usize),
    ) -> u8 {
        self.mapper
            .background_chr_read(&self.chr, addr, x, y, separate_bg_regs, nt)
            .unwrap_or_else(|| self.mapper.chr_read(&self.chr, addr & 0x1fff))
    }
    pub(crate) fn bg_palette(&self, x: usize, y: usize, nt: (usize, usize)) -> Option<u8> {
        self.mapper.ppu_palette_for_split(x, y, nt)
    }

    #[allow(dead_code)] // Direct cartridge access is used by mapper-level tests.
    pub fn chr_read(&self, addr: u16) -> u8 {
        self.mapper.chr_read(&self.chr, addr & 0x1fff)
    }

    pub(crate) fn chr_io_read(&self, addr: u16) -> u8 {
        self.mapper.chr_io_read(&self.chr, addr & 0x1fff)
    }
    pub(crate) fn sprite_chr_read(&self, addr: u16) -> u8 {
        self.mapper.chr_read(&self.chr, addr & 0x1fff)
    }

    #[allow(dead_code)] // Direct cartridge access is used by mapper-level tests.
    pub fn chr_write(&mut self, addr: u16, value: u8) {
        self.mapper
            .chr_write(&mut self.chr, addr & 0x1fff, value, self.chr_ram);
    }

    pub(crate) fn chr_io_write(&mut self, addr: u16, value: u8) {
        self.mapper
            .chr_io_write(&mut self.chr, addr & 0x1fff, value, self.chr_ram);
    }

    pub(crate) fn clock_scanline(&mut self) {
        self.mapper.clock_scanline();
    }
    pub(crate) fn clock_cpu(&mut self, cycles: u32) {
        self.mapper.clock_cpu(cycles);
    }
    pub(crate) fn irq_pending(&self) -> bool {
        self.mapper.irq_pending()
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::Cartridge;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    /// Builds a 16 KiB NROM cartridge (CHR RAM) whose PRG is the
    /// given program at $8000/$C000 plus the three vectors.
    pub(crate) fn make_nrom_program(code: &[u8], nmi: u16, reset: u16, irq: u16) -> Cartridge {
        let mut prg = vec![0xeau8; 0x4000]; // NOP-filled
        prg[..code.len()].copy_from_slice(code);
        prg[0x3ffa..0x3ffc].copy_from_slice(&nmi.to_le_bytes());
        prg[0x3ffc..0x3ffe].copy_from_slice(&reset.to_le_bytes());
        prg[0x3ffe..0x4000].copy_from_slice(&irq.to_le_bytes());

        let mut data = vec![0u8; 16];
        data[0..4].copy_from_slice(b"NES\x1a");
        data[4] = 1; // one 16 KiB PRG bank, no CHR -> CHR RAM
        data.extend_from_slice(&prg);

        let path = std::env::temp_dir().join(format!(
            "runes_prog_{}_{}.nes",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst),
        ));

        std::fs::write(&path, &data).unwrap();
        let cart = Cartridge::load(path.to_str().unwrap()).unwrap();
        let _ = std::fs::remove_file(&path);
        cart
    }

    pub(crate) fn unique_path() -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "runes_img_{}_{}.nes",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst),
        ))
    }

    /// Loads raw iNES bytes through the real `Cartridge::load` path.
    pub(crate) fn load_image(data: &[u8]) -> Result<Cartridge, String> {
        let path = unique_path();
        std::fs::write(&path, data).unwrap();
        let cart = Cartridge::load(path.to_str().unwrap());
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("sav"));
        cart
    }

    /// A 16-byte iNES header followed by `prg_units` x 16 KiB of zeroes and
    /// `chr_units` x 8 KiB of zeroes (plus a trainer when flags 6 bit 2 is set).
    pub(crate) fn raw_ines(prg_units: u8, chr_units: u8, flags6: u8, flags7: u8) -> Vec<u8> {
        let mut data = vec![0u8; 16];
        data[0..4].copy_from_slice(b"NES\x1a");
        data[4] = prg_units;
        data[5] = chr_units;
        data[6] = flags6;
        data[7] = flags7;
        if flags6 & 4 != 0 {
            data.extend((0..512).map(|i| (i % 251) as u8 + 1));
        }
        data.extend(std::iter::repeat(0).take(prg_units as usize * 0x4000));
        data.extend(std::iter::repeat(0).take(chr_units as usize * 0x2000));
        data
    }

    /// Builds a throwaway iNES image and loads it through the real
    /// `Cartridge::load` path. Every 16 KiB PRG bank is filled with
    /// its own bank number and every 8 KiB CHR unit with its unit
    /// number, so a read tells you which bank is mapped.
    pub(crate) fn make_cart(
        mapper: u8,
        prg_16k_units: u8,
        chr_8k_units: u8,
        vertical: bool,
    ) -> Cartridge {
        let mut data = vec![0u8; 16];
        data[0..4].copy_from_slice(b"NES\x1a");
        data[4] = prg_16k_units;
        data[5] = chr_8k_units;
        data[6] = (mapper << 4) | (vertical as u8);
        data[7] = mapper & 0xf0;

        for bank in 0..prg_16k_units {
            data.extend(std::iter::repeat(bank).take(0x4000));
        }
        for unit in 0..chr_8k_units {
            data.extend(std::iter::repeat(unit).take(0x2000));
        }

        let path = std::env::temp_dir().join(format!(
            "runes_test_{}_{}.nes",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst),
        ));

        std::fs::write(&path, &data).unwrap();
        let cart = Cartridge::load(path.to_str().unwrap()).unwrap();
        let _ = std::fs::remove_file(&path);
        cart
    }
}

#[cfg(test)]
#[path = "../../tests/cartridge/mod.rs"]
mod tests;
