//! iNES 1.0 / NES 2.0 header parsing. Pure data in, plain struct out, so
//! it can be unit-tested without touching the filesystem or a mapper.

/// Everything the loader needs from the 16-byte header.
#[derive(Clone, Copy, Debug)]
pub(super) struct RomHeader {
    /// PRG ROM size in bytes.
    prg_bytes: usize,
    /// CHR ROM size in bytes; 0 means the board has CHR RAM.
    chr_bytes: usize,
    pub mapper: u16,
    pub submapper: u8,
    pub vertical: bool,
    pub four_screen: bool,
    pub trainer: bool,
    pub battery: bool,
    /// CHR RAM size in bytes stated by a NES 2.0 header, 0 if not stated.
    pub chr_ram_size: usize,
    /// Bytes of battery-backed PRG RAM the header asks for.
    pub save_size: usize,
    /// Total PRG RAM (volatile plus battery-backed) the header declares,
    /// 0 when a NES 2.0 header states none. iNES 1.0 counts byte 8 in 8 KiB
    /// units (0 means one unit).
    pub prg_ram_size: usize,
}

impl RomHeader {
    pub fn parse(data: &[u8]) -> Result<Self, String> {
        if data.len() < 16 || &data[0..4] != b"NES\x1a" {
            return Err("Not a valid iNES ROM".into());
        }

        let flags6 = data[6];
        let flags7 = data[7];

        // iNES mapper number: flags 7 bits 4-7 are the high nibble and
        // flags 6 bits 4-7 the low nibble.
        //
        // Old dumps tagged by tools such as "DiskDude!" leave text in
        // header bytes 7-15, which corrupts flags 7 and yields a bogus
        // mapper number. iNES 1.0 headers must have bytes 12-15 zero, so
        // when they aren't (and the header isn't NES 2.0) the high
        // nibble in flags 7 is ignored.
        let nes2 = flags7 & 0x0c == 0x08;
        let dirty = !nes2 && data[12..16].iter().any(|&b| b != 0);
        let submapper = if nes2 { data[8] >> 4 } else { 0 };
        let mut mapper: u16 = if dirty {
            (flags6 >> 4) as u16
        } else {
            ((flags7 & 0xf0) | (flags6 >> 4)) as u16
        };

        // NES 2.0 extends the mapper number to 12 bits and the ROM
        // sizes to 12 bits of units, or to exponent-multiplier form.
        let (mut prg_msb, mut chr_msb) = (0u8, 0u8);
        if nes2 {
            mapper |= ((data[8] & 0x0f) as u16) << 8;
            prg_msb = data[9] & 0x0f;
            chr_msb = data[9] >> 4;
        }
        let prg_bytes = rom_bytes(data[4], prg_msb, 0x4000)?;
        let chr_bytes = rom_bytes(data[5], chr_msb, 0x2000)?;

        if prg_bytes == 0 {
            return Err("ROM has no PRG data".into());
        }
        // Exponent notation can state any size. Only whole banks are
        // usable, plus the 8 KiB PRG of an NROM board (Galaxian).
        let prg_ok = prg_bytes % 0x4000 == 0 || (mapper == 0 && prg_bytes == 0x2000);
        if !prg_ok || chr_bytes % 0x2000 != 0 {
            return Err(format!(
                "Unsupported ROM size: {prg_bytes} bytes of PRG, {chr_bytes} of CHR"
            ));
        }

        // NES 2.0 states the CHR RAM size as 64 << n bytes.
        let chr_ram_size = match nes2.then(|| data[11] & 0x0f) {
            Some(shift) if shift > 0 => (64usize << shift).max(8192),
            _ => 0,
        };

        let save_size = if nes2 {
            match data[10] >> 4 {
                0 => 8192,
                shift => 64usize << shift,
            }
        } else if dirty {
            8192
        } else {
            (data[8] as usize).max(1) * 8192
        };

        // Total PRG RAM, which boards that bank it (MMC1 SOROM / SXROM /
        // SZROM) need to tell apart from the plain 8 KiB boards.
        let prg_ram_size = if nes2 {
            let size = |nibble: u8| if nibble == 0 { 0 } else { 64usize << nibble };
            size(data[10] & 0x0f) + size(data[10] >> 4)
        } else if dirty {
            8192
        } else {
            (data[8] as usize).max(1) * 8192
        };

        Ok(Self {
            prg_bytes,
            chr_bytes,
            mapper,
            submapper,
            vertical: flags6 & 1 != 0,
            four_screen: flags6 & 8 != 0,
            trainer: flags6 & 4 != 0,
            battery: flags6 & 2 != 0,
            chr_ram_size,
            save_size,
            prg_ram_size,
        })
    }

    pub fn prg_size(&self) -> usize {
        self.prg_bytes
    }

    pub fn chr_size(&self) -> usize {
        self.chr_bytes
    }

    /// Offset of the PRG data (after the header and optional trainer).
    pub fn prg_offset(&self) -> usize {
        16 + if self.trainer { 512 } else { 0 }
    }
}

/// Size of a ROM area from its header bytes. An `msb` nibble of `$F`
/// selects NES 2.0 exponent-multiplier form, `2^E * (M * 2 + 1)` bytes with
/// `lsb` = `EEEEEEMM`; otherwise the two form a count of `unit` bytes.
fn rom_bytes(lsb: u8, msb: u8, unit: usize) -> Result<usize, String> {
    if msb != 0x0f {
        return Ok(((usize::from(msb) << 8) | usize::from(lsb)) * unit);
    }
    1usize
        .checked_shl(u32::from(lsb >> 2))
        .and_then(|size| size.checked_mul(usize::from(lsb & 3) * 2 + 1))
        // Far beyond any cartridge, and safe to add offsets to.
        .filter(|&size| size <= 1 << 28)
        .ok_or_else(|| "ROM size in the header is too large".into())
}
