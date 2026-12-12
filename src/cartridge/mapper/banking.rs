//! Bank-addressing helpers shared by the mapper implementations.
//!
//! Every helper wraps the bank number (and the final index) around the
//! real size of the ROM image, so a trimmed, oversized or oddly sized dump
//! can never index out of bounds, whatever value a game writes to a
//! bank register.

/// Reads one byte of PRG ROM from `bank` of `bank_size` bytes. The
/// offset inside the bank is taken from the low bits of `addr`.
pub(super) fn prg_read(prg: &[u8], bank_size: usize, bank: usize, addr: u16) -> u8 {
    let count = (prg.len() / bank_size).max(1);
    let offset = addr as usize & (bank_size - 1);
    prg[((bank % count) * bank_size + offset) % prg.len()]
}

/// Index into the CHR array for a PPU address inside `bank` of `bank_size`
/// bytes.
pub(super) fn chr_index(chr: &[u8], bank_size: usize, bank: usize, addr: u16) -> usize {
    let count = (chr.len() / bank_size).max(1);
    ((bank % count) * bank_size + (addr as usize & (bank_size - 1))) % chr.len()
}

/// Implements `chr_read` / `chr_write` for boards that switch a single
/// 8 KiB CHR bank. `$bank` is a closure from `&Self` to the bank number.
macro_rules! chr_8k_io {
    ($bank:expr) => {
        fn chr_read(&self, chr: &[u8], addr: u16) -> u8 {
            chr[$crate::cartridge::mapper::banking::chr_index(chr, 0x2000, $bank(self), addr)]
        }
        fn chr_write(&mut self, chr: &mut [u8], addr: u16, value: u8, chr_ram: bool) {
            if chr_ram {
                let index =
                    $crate::cartridge::mapper::banking::chr_index(chr, 0x2000, $bank(self), addr);
                chr[index] = value;
            }
        }
    };
}
pub(super) use chr_8k_io;

/// Implements `chr_read` / `chr_write` for boards whose CHR is a single
/// fixed 8 KiB window (ROM or RAM, no bank switching).
macro_rules! chr_fixed_io {
    () => {
        fn chr_read(&self, chr: &[u8], addr: u16) -> u8 {
            chr[addr as usize % chr.len()]
        }
        fn chr_write(&mut self, chr: &mut [u8], addr: u16, value: u8, chr_ram: bool) {
            if chr_ram {
                let index = addr as usize % chr.len();
                chr[index] = value;
            }
        }
    };
}
pub(super) use chr_fixed_io;
