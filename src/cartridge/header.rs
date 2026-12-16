//! iNES 1.0 / NES 2.0 header parsing. Pure data in, plain struct out, so
//! it can be unit-tested without touching the filesystem or a mapper.

/// Everything the loader needs from the 16-byte header.
#[derive(Clone, Copy, Debug)]
pub(super) struct RomHeader {
    pub prg_units: usize,
    pub chr_units: usize,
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

        let mut prg_units = data[4] as usize;
        let mut chr_units = data[5] as usize;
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
        // sizes (non-exponent form) to 12 bits each.
        if nes2 {
            mapper |= ((data[8] & 0x0f) as u16) << 8;
            // 0xF in a size nibble selects exponent-multiplier notation,
            // which this loader does not implement; reading it as a
            // plain unit count would silently map the wrong data.
            if data[9] & 0x0f == 0x0f || data[9] >> 4 == 0x0f {
                return Err("NES 2.0 exponent-notation ROM sizes are not supported".into());
            }
            prg_units |= ((data[9] & 0x0f) as usize) << 8;
            chr_units |= ((data[9] >> 4) as usize) << 8;
        }

        if prg_units == 0 {
            return Err("ROM has no PRG data".into());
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
            prg_units,
            chr_units,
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
        self.prg_units * 16_384
    }

    pub fn chr_size(&self) -> usize {
        self.chr_units * 8_192
    }

    /// Offset of the PRG data (after the header and optional trainer).
    pub fn prg_offset(&self) -> usize {
        16 + if self.trainer { 512 } else { 0 }
    }
}
