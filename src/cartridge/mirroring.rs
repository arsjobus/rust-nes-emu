//! Nametable mirroring modes shared by the cartridge, mappers and PPU.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mirroring {
    Horizontal,
    Vertical,
    OneScreenLower,
    OneScreenUpper,
    /// Cartridge supplies 4 KiB of nametable RAM (iNES flags 6 bit 3).
    FourScreen,
}
