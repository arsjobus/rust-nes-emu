//! Mapper 71 - Camerica / Codemasters BF9093, BF9096 and BF9097.
//!
//! | CPU window    | contents                                             |
//! |---------------|------------------------------------------------------|
//! | `$8000-$BFFF` | switchable 16 KiB PRG bank                           |
//! | `$C000-$FFFF` | fixed to the last 16 KiB bank                        |
//!
//! * **Bank register, `$C000-$FFFF`.** Every write there loads it, whatever
//!   the address (A0 of `$E000-$FFFF` also feeds the CIC stun latch, which an
//!   emulator does not need). The BF9093 keeps four bits and the BF9097 three;
//!   the high bits are not connected, which on a power-of-two image is the same
//!   as wrapping by the image size. Power-up bank is 0 (hardware: unspecified);
//!   `Nes::reset` leaves the register alone.
//! * **Mirroring register, bit 4 (0 = lower one-screen page, 1 = upper).**
//!   Only *Fire Hawk* (BF9097, NES 2.0 submapper 1) has it, and it decodes all of
//!   `$8000-$9FFF`. Every other board has solder-pad mirroring from the header.
//!   For headers that cannot say (iNES 1.0, submapper 0) the board is treated
//!   as FCEUX does: header mirroring until `$9000-$9FFF` is first written, and
//!   `$8000-$8FFF` is ignored, because *Micro Machines* and *Ultimate Stuntman*
//!   write `$00` to `$8000` at startup.
//! * **No bus conflicts** (wiki), no IRQ, no PRG RAM on the boards: `$6000-$7FFF`
//!   is RAM only as the header declares it (iNES 1.0 images keep 8 KiB).
//! * CHR is one unbanked 8 KiB of RAM.
//!
//! The Quattro multicarts (outer 64 KiB register) are mapper 232, not this
//! mapper. *MiG 29* needs accurate DMC IRQ timing and *Bee 52* the sprite
//! overflow flag; both are timing items outside the mapper.
//!
//! <https://www.nesdev.org/wiki/INES_Mapper_071>

use super::banking::{chr_fixed_io, prg_read};
use super::{BoardInfo, Mapper, Mirroring};

const PRG_BANK: usize = 0x4000;

pub struct CamericaMapper {
    bank: u8,
    /// Bits of the bank register that are wired: 4 on the BF9093, 3 on the BF9097.
    bank_mask: u8,
    /// BF9097 (*Fire Hawk*, submapper 1): the mirroring register is live from
    /// power-up and decodes `$8000-$9FFF`.
    bf9097: bool,
    mirroring: Option<Mirroring>,
    /// Bytes of PRG RAM visible at `$6000-$7FFF`, 0 for none.
    ram_len: usize,
}

impl CamericaMapper {
    pub fn new(info: &BoardInfo) -> Self {
        let bf9097 = info.submapper == 1;
        Self {
            bank: 0,
            bank_mask: if bf9097 { 0x07 } else { 0x0f },
            bf9097,
            mirroring: None,
            ram_len: info.prg_ram_len.min(0x2000),
        }
    }

    fn mirroring_register(&self, addr: u16) -> bool {
        if self.bf9097 {
            (0x8000..=0x9fff).contains(&addr)
        } else {
            (0x9000..=0x9fff).contains(&addr)
        }
    }
}

impl Mapper for CamericaMapper {
    fn cpu_read(&self, prg: &[u8], addr: u16) -> u8 {
        let bank = if addr < 0xc000 {
            usize::from(self.bank & self.bank_mask)
        } else {
            (prg.len() / PRG_BANK).saturating_sub(1)
        };
        prg_read(prg, PRG_BANK, bank, addr)
    }

    fn cpu_write(&mut self, _prg: &[u8], addr: u16, value: u8) {
        if addr >= 0xc000 {
            self.bank = value;
        } else if self.mirroring_register(addr) {
            self.mirroring = Some(if value & 0x10 == 0 {
                Mirroring::OneScreenLower
            } else {
                Mirroring::OneScreenUpper
            });
        }
    }

    fn prg_ram_enabled(&self) -> bool {
        self.ram_len > 0
    }

    fn cpu_ram_index(&self, addr: u16) -> usize {
        usize::from(addr - 0x6000) % self.ram_len.max(1)
    }

    chr_fixed_io!();

    fn mirroring_override(&self) -> Option<Mirroring> {
        self.mirroring
    }
}
