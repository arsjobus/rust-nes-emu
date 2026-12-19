//! Mappers 79 and 146 - AVE NINA-03 / NINA-06 and the Sachen 3015.
//!
//! | CPU / PPU window | contents                                  |
//! |------------------|-------------------------------------------|
//! | `$8000-$FFFF`    | one switchable 32 KiB PRG bank            |
//! | `$0000-$1FFF`    | one switchable 8 KiB CHR bank             |
//!
//! * **One register, `$4100-$5FFF`.** It answers where the address matches
//!   `010x xxx1 xxxx xxxx` (`addr & 0xE100 == 0x4100`): `$4100-$41FF`,
//!   `$4300-$43FF`, `$45xx`, ... `$5Dxx` and `$5Fxx`. Nothing else is decoded,
//!   so `$6000-$FFFF` never touches it. The register is write-only; reading
//!   the window gives open bus.
//! * **Bits `xxxx PCCC`.** Bit 3 selects the 32 KiB PRG bank and bits 2-0 the
//!   8 KiB CHR bank; bits 7-4 are not connected. The image size wraps both
//!   numbers (a 16 KiB PRG image is mirrored).
//! * **No bus conflicts** (the register is not on the ROM), no IRQ, no audio,
//!   no PRG RAM on the boards: `$6000-$7FFF` is RAM only as the header declares
//!   it (iNES 1.0 images keep 8 KiB, like the other discrete boards).
//! * Mirroring is fixed by solder pads, so the header decides.
//! * Power-up bank is 0/0 (hardware: unspecified); `Nes::reset` leaves the
//!   register alone, because nothing on the board is wired to the CPU reset line.
//! * Mapper 146 (Sachen 3015, 60 pins) is functionally identical.
//!
//! Deliberate deviation: FCEUX also decodes a CNROM register at `$8000-$FFFF`
//! for mapper 79 (not 146), to run a few mapper 3 games that GoodNES 3.23b
//! tagged as 79. Real hardware has nothing there, so it is not modelled; such
//! dumps should be tagged as mapper 3.
//!
//! <https://www.nesdev.org/wiki/NINA-003-006>

use super::banking::{chr_8k_io, prg_read};
use super::{BoardInfo, Mapper};

pub struct Nina03Mapper {
    register: u8,
    /// Bytes of PRG RAM visible at `$6000-$7FFF`, 0 for none.
    ram_len: usize,
}

impl Nina03Mapper {
    pub fn new(info: &BoardInfo) -> Self {
        Self {
            register: 0,
            ram_len: info.prg_ram_len.min(0x2000),
        }
    }
}

impl Mapper for Nina03Mapper {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        prg_read(prg, 0x8000, ((self.register >> 3) & 1) as usize, addr)
    }

    fn cpu_write(&mut self, _prg: &[u8], addr: u16, value: u8) {
        if addr & 0xe100 == 0x4100 {
            self.register = value;
        }
    }

    fn prg_ram_enabled(&self) -> bool {
        self.ram_len > 0
    }

    fn cpu_ram_index(&self, addr: u16) -> usize {
        usize::from(addr - 0x6000) % self.ram_len.max(1)
    }

    chr_8k_io!(|s: &Self| (s.register & 7) as usize);
}
