use crate::cartridge::Cartridge;

mod renderer;

pub(crate) const WIDTH: usize = 256;
pub(crate) const HEIGHT: usize = 240;

pub struct Ppu {
    pub(crate) cart: Cartridge,

    pub(crate) vram: [u8; 4096],
    pub(crate) palette: [u8; 32],
    /// The program has written the universal background colour
    /// (`$3F00`/`$3F10`). Until then the picture shows black instead of
    /// the power-up value in `palette[0]`, which is a dark green and would
    /// flash on screen while a game boots with rendering still disabled.
    pub(crate) backdrop_written: bool,
    pub(crate) oam: [u8; 256],

    pub(crate) ctrl: u8,
    pub(crate) mask: u8,
    pub(crate) status: u8,
    pub(crate) oam_addr: u8,

    pub(crate) v: u16,
    pub(crate) t: u16,
    pub(crate) x: u8,
    pub(crate) w: u8,

    pub(crate) read_buffer: u8,

    /// PPU I/O bus latch ("open bus") and the dot at which each of its
    /// bits was last driven. Undriven bits decay to 0 after a while.
    open_bus: u8,
    open_bus_refreshed: [u64; 8],

    pub(crate) scanline: i16,
    pub(crate) dot: i32,

    pub frame_ready: bool,
    /// An NMI has been raised and is waiting for the CPU to take
    /// it (the CPU services it after the current instruction).
    pub nmi_pending: bool,
    /// The pending NMI was raised by a $2000 write. Hardware takes
    /// it after the *next* instruction rather than immediately.
    pub(crate) nmi_delay: bool,
    /// Absolute dot (`cycle`) at which the pending NMI was raised. The
    /// CPU only sees an NMI that was raised before it polled for
    /// interrupts, one cycle before the end of an instruction.
    pub(crate) nmi_raised_at: u64,
    /// A $2002 read landed on the dot just before the vblank flag
    /// would have been set; the flag (and its NMI) is skipped.
    pub(crate) vbl_suppressed: bool,
    /// The frame in progress is an odd one. With background rendering
    /// enabled the pre-render line of an odd frame is one dot shorter.
    pub(crate) odd_frame: bool,
    /// Frames completed since power-on (diagnostics only).
    pub(crate) frame_number: u64,

    /// Absolute PPU dot counter (monotonic), used to time A12 edges.
    pub(crate) cycle: u64,
    /// Current level of PPU address line A12 as seen by the cartridge.
    pub(crate) a12: bool,
    /// `cycle` at which A12 last went low.
    pub(crate) a12_low_since: u64,
    /// Absolute dot at which the cartridge last raised its IRQ line by
    /// an A12 clock (MMC3). The CPU's interrupt poll compares it with the
    /// dot of its poll cycle; `0` for boards that raise IRQs another way.
    pub(crate) mapper_irq_raised_at: u64,

    /// Dot of the current scanline at which sprite evaluation (for the
    /// next line) sets the sprite overflow flag.
    pub(crate) overflow_dot: Option<i32>,

    pub(crate) sprite0_col: Option<usize>,
    pub(crate) sprite0_flagged: bool,

    pub(crate) bg_opaque: [u8; 256],

    pub framebuffer: Vec<u32>,
}

impl Ppu {
    /// Palette RAM contents at power-on, as measured on a real console
    /// (the values blargg's `power_up_palette` compares against). Real
    /// units vary, but a fixed non-zero table matches common emulators.
    pub(crate) const POWER_UP_PALETTE: [u8; 32] = [
        0x09, 0x01, 0x00, 0x01, 0x00, 0x02, 0x02, 0x0d, 0x08, 0x10, 0x08, 0x24, 0x00, 0x00, 0x04,
        0x2c, 0x09, 0x01, 0x34, 0x03, 0x00, 0x04, 0x00, 0x14, 0x08, 0x3a, 0x00, 0x02, 0x00, 0x20,
        0x2c, 0x08,
    ];

    pub fn new(cart: Cartridge) -> Self {
        Self {
            cart,

            vram: [0; 4096],
            palette: Self::POWER_UP_PALETTE,
            backdrop_written: false,
            oam: [0; 256],

            ctrl: 0,
            mask: 0,
            status: 0,
            oam_addr: 0,

            v: 0,
            t: 0,
            x: 0,
            w: 0,

            read_buffer: 0,

            open_bus: 0,
            open_bus_refreshed: [0; 8],

            scanline: 261,
            dot: 0,

            frame_ready: false,
            nmi_pending: false,
            nmi_delay: false,
            nmi_raised_at: 0,
            vbl_suppressed: false,
            odd_frame: false,
            frame_number: 0,

            cycle: 0,
            a12: false,
            a12_low_since: 0,
            mapper_irq_raised_at: 0,

            overflow_dot: None,

            sprite0_col: None,
            sprite0_flagged: true,

            bg_opaque: [0; 256],

            framebuffer: vec![0; WIDTH * HEIGHT],
        }
    }

    /// Warm reset: control registers, the address latch and the read
    /// buffer are cleared; VRAM, OAM, palette and the vblank flag stay.
    #[cfg(test)]
    pub fn reset(&mut self) {
        self.ctrl = 0;
        self.mask = 0;
        self.w = 0;
        self.t = 0;
        self.x = 0;
        self.read_buffer = 0;
        self.nmi_pending = false;
        self.nmi_delay = false;
        self.odd_frame = false;
    }

    /// Roughly 0.6 s of PPU dots: how long an undriven bit of the I/O
    /// latch keeps its value.
    const OPEN_BUS_DECAY_DOTS: u64 = 3_220_000;

    /// Current value of the I/O latch with decayed bits cleared.
    fn open_bus_value(&self) -> u8 {
        let mut value = self.open_bus;
        for bit in 0..8 {
            if self.cycle.saturating_sub(self.open_bus_refreshed[bit]) > Self::OPEN_BUS_DECAY_DOTS {
                value &= !(1 << bit);
            }
        }
        value
    }

    /// Drives the bits selected by `mask` of the latch to `value`.
    fn drive_open_bus(&mut self, value: u8, mask: u8) {
        let decayed = self.open_bus_value();
        self.open_bus = (decayed & !mask) | (value & mask);
        for bit in 0..8 {
            if mask & (1 << bit) != 0 {
                self.open_bus_refreshed[bit] = self.cycle;
            }
        }
    }

    pub(crate) fn nt_index(&self, addr: u16) -> usize {
        let relative = addr & 0x0fff;

        let table = (relative >> 10) as usize;

        let offset = (relative & 0x03ff) as usize;

        let physical = if let Some(page) = self.cart.nametable_ciram_page(table) {
            page
        } else {
            match self.cart.mirroring {
                crate::cartridge::Mirroring::Vertical => table & 1,
                crate::cartridge::Mirroring::Horizontal => (table >> 1) & 1,
                crate::cartridge::Mirroring::OneScreenLower => 0,
                crate::cartridge::Mirroring::OneScreenUpper => 1,
                crate::cartridge::Mirroring::FourScreen => table,
            }
        };

        physical * 0x400 + offset
    }

    pub(crate) fn palette_index(addr: u16) -> usize {
        let mut index = (addr & 0x1f) as usize;

        if index >= 0x10 && index % 4 == 0 {
            index -= 0x10;
        }

        index
    }

    pub(crate) fn internal_read(&self, addr: u16) -> u8 {
        let addr = addr & 0x3fff;

        if addr < 0x2000 {
            self.cart.chr_io_read(addr)
        } else if addr < 0x3f00 {
            let rel = (addr - 0x2000) & 0x0fff;
            let attribute = rel & 0x3c0 == 0x3c0;
            let rendering = self.mask & 0x18 != 0 && (0..=239).contains(&self.scanline);
            self.cart
                .ppu_nametable_read(addr, attribute, rendering)
                .unwrap_or_else(|| self.vram[self.nt_index(addr)])
        } else {
            self.palette[Self::palette_index(addr)]
        }
    }

    pub(crate) fn internal_write(&mut self, addr: u16, value: u8) {
        let addr = addr & 0x3fff;

        if addr < 0x2000 {
            self.cart.chr_io_write(addr, value);
        } else if addr < 0x3f00 {
            let rendering = self.mask & 0x18 != 0 && (0..=239).contains(&self.scanline);
            if !self.cart.ppu_nametable_write(addr, value, rendering) {
                let index = self.nt_index(addr);
                self.vram[index] = value;
            }
        } else {
            let index = Self::palette_index(addr);
            self.palette[index] = value & 0x3f;
            if index == 0 {
                self.backdrop_written = true;
            }
        }
    }

    /// A rising edge on A12 only clocks the MMC3 counter if the line
    /// stayed low for a few CPU cycles first (the chip filters the
    /// rapid toggling that happens during sprite pattern fetches).
    const A12_FILTER_DOTS: u64 = 10;

    /// Drives the cartridge-visible A12 level. `at` is the absolute
    /// dot at which the change happens.
    pub(crate) fn a12_set(&mut self, level: bool, at: u64) {
        if level == self.a12 {
            return;
        }

        if level {
            if at.saturating_sub(self.a12_low_since) >= Self::A12_FILTER_DOTS {
                let was_pending = self.cart.irq_pending();
                self.cart.clock_scanline();
                if !was_pending && self.cart.irq_pending() {
                    self.mapper_irq_raised_at = at;
                }
            }
        } else {
            self.a12_low_since = at;
        }

        self.a12 = level;
    }

    /// Dots by which the mapper's IRQ line leads the CPU's poll cycle
    /// (one dot: the edge is visible to a poll strictly after it; verified
    /// by both `4-scanline_timing` ROMs, which fail at 0 and at 2).
    pub(crate) const MAPPER_IRQ_POLL_LEAD: i64 = 1;

    /// Whether the cartridge's IRQ line is seen asserted by an interrupt
    /// poll made at absolute dot `poll_dot`: an edge raised after that
    /// dot is only seen by the next instruction's poll.
    pub(crate) fn mapper_irq_polled(&self, poll_dot: u64) -> bool {
        self.cart.irq_pending()
            && (self.mapper_irq_raised_at as i64 + Self::MAPPER_IRQ_POLL_LEAD) <= poll_dot as i64
    }

    /// Pattern table (A12) each of the eight sprite slots fetches while
    /// `line` is being drawn, for the sprites of the next line, with 8x16
    /// sprites: a sprite's table is bit 0 of its tile, and a slot with no
    /// sprite fetches tile $FF, which is in the upper table
    /// (<https://www.nesdev.org/wiki/MMC3#IRQ_Specifics>). The pre-render
    /// line evaluates no sprites, so all of its slots are unused.
    pub(crate) fn sprite_slot_a12_8x16(&self, line: i16) -> [bool; 8] {
        let mut slots = [true; 8];
        if line == 261 {
            return slots;
        }
        let mut used = 0;
        for sprite in 0..64 {
            // The same range test `render_sprites` makes for the next line.
            let row = line as i32 - self.oam[sprite * 4] as i32;
            if (0..16).contains(&row) {
                slots[used] = self.oam[sprite * 4 + 1] & 1 != 0;
                used += 1;
                if used == 8 {
                    break;
                }
            }
        }
        slots
    }

    /// The A12 events of one rendering line with 8x16 sprites, in order:
    /// background tiles from dot 5, a low period once they end, eight
    /// two-fetch sprite slots every eight dots from dot 261 (high only for
    /// slots whose table is `$1000`), then the background again from dot 325.
    /// The filter in [`a12_set`](Self::a12_set) decides which rises count:
    /// two consecutive high slots are only four dots apart and are filtered,
    /// a high slot two or more slots after the previous one clocks.
    fn a12_events_8x16(&mut self, old_dot: i32, base: u64, bg_high: bool) {
        let fire = |ppu: &mut Self, event_dot: i32, level: bool| {
            if old_dot < event_dot && event_dot <= ppu.dot {
                let at = base + (event_dot - old_dot) as u64;
                ppu.a12_set(level, at);
            }
        };
        fire(self, 5, bg_high);
        fire(self, 257, false);
        if old_dot < 321 && self.dot >= 261 {
            let slots = self.sprite_slot_a12_8x16(self.scanline);
            for (slot, high) in slots.into_iter().enumerate() {
                if high {
                    fire(self, 261 + 8 * slot as i32, true);
                    fire(self, 265 + 8 * slot as i32, false);
                }
            }
        }
        fire(self, 325, bg_high);
    }

    /// True while the PPU is running its background/sprite fetch
    /// pipeline (and so owns the address bus).
    fn fetching(&self) -> bool {
        self.mask & 0x18 != 0 && ((0..=239).contains(&self.scanline) || self.scanline == 261)
    }

    /// The CPU put `addr` on the PPU address bus through $2006 or
    /// $2007. Only visible to the cartridge when the PPU is not
    /// fetching itself.
    fn a12_from_cpu(&mut self, addr: u16) {
        if !self.fetching() {
            let at = self.cycle;
            self.a12_set(addr & 0x1000 != 0, at);
        }
    }

    pub fn cpu_read(&mut self, register: u16) -> u8 {
        match register {
            2 => {
                match (self.scanline, self.dot) {
                    // Read on the dot just before the flag would be set:
                    // it reads clear and the flag never gets set, so
                    // no NMI is raised for this frame either.
                    (240, 340) => self.vbl_suppressed = true,
                    // Read on the dot the flag is set or the one after:
                    // it reads set but suppresses the NMI.
                    (241, 0..=1) => {
                        self.nmi_pending = false;
                        self.nmi_delay = false;
                    }
                    _ => {}
                }

                // Only the top three bits are driven; the rest is the
                // I/O latch.
                let status = self.status & 0xe0;
                let result = status | (self.open_bus_value() & 0x1f);

                self.status &= 0x7f;
                self.w = 0;
                self.drive_open_bus(status, 0xe0);

                result
            }

            4 => {
                let mut value = self.oam[self.oam_addr as usize];

                // Bits 2-4 of a sprite's attribute byte do not exist.
                if self.oam_addr & 3 == 2 {
                    value &= 0xe3;
                }

                self.drive_open_bus(value, 0xff);

                value
            }

            7 => {
                let addr = self.v & 0x3fff;

                self.a12_from_cpu(addr);

                let result;

                if addr < 0x3f00 {
                    result = self.read_buffer;

                    self.read_buffer = self.internal_read(addr);

                    self.drive_open_bus(result, 0xff);
                } else {
                    // Palette reads drive only the low six bits; the
                    // buffer is filled from the nametable underneath.
                    let palette = self.internal_read(addr) & 0x3f;
                    result = palette | (self.open_bus_value() & 0xc0);

                    self.read_buffer = self.internal_read(addr.wrapping_sub(0x1000));

                    self.drive_open_bus(palette, 0x3f);
                }

                self.v = self.v.wrapping_add(if self.ctrl & 4 != 0 { 32 } else { 1 }) & 0x7fff;
                self.a12_from_cpu(self.v);

                result
            }

            // Write-only registers read back the I/O latch.
            _ => self.open_bus_value(),
        }
    }

    pub fn cpu_write(&mut self, register: u16, value: u8) {
        // Every write to a PPU register drives the whole I/O latch.
        self.drive_open_bus(value, 0xff);

        match register {
            0 => {
                let nmi_was_enabled = self.ctrl & 0x80 != 0;

                self.ctrl = value;

                let nmi_enabled = value & 0x80 != 0;

                if !nmi_enabled {
                    // Disabling NMI drops the request line, so an
                    // NMI that has been raised but not yet taken
                    // by the CPU is cancelled.
                    self.nmi_pending = false;
                    self.nmi_delay = false;
                } else if !nmi_was_enabled
                    && self.status & 0x80 != 0
                    // The flag is cleared one dot earlier as far as the NMI
                    // enable is concerned: enabling on the last dot of
                    // vblank is already too late to raise an NMI.
                    && (self.scanline, self.dot) != (260, 340)
                {
                    self.nmi_delay = true;
                    self.nmi_raised_at = self.cycle;
                    // Enabling NMI (0 -> 1) while the vblank flag
                    // is already set raises an NMI immediately,
                    // even mid-vblank. Games that don't read
                    // $2002 before enabling NMI depend on this.
                    self.nmi_pending = true;
                }

                self.t = (self.t & 0xf3ff) | (((value & 3) as u16) << 10);
            }

            1 => {
                self.mask = value;
            }

            3 => {
                self.oam_addr = value;
            }

            4 => {
                self.oam[self.oam_addr as usize] = value;

                self.oam_addr = self.oam_addr.wrapping_add(1);
            }

            5 => {
                if self.w == 0 {
                    self.x = value & 7;

                    self.t = (self.t & 0xffe0) | ((value >> 3) as u16);

                    self.w = 1;
                } else {
                    self.t = (self.t & 0x8fff) | (((value & 7) as u16) << 12);

                    self.t = (self.t & 0xfc1f) | (((value & 0xf8) as u16) << 2);

                    self.w = 0;
                }
            }

            6 => {
                if self.w == 0 {
                    self.t = (self.t & 0x80ff) | (((value & 0x3f) as u16) << 8);

                    self.w = 1;
                } else {
                    self.t = (self.t & 0xff00) | value as u16;

                    self.v = self.t;
                    self.w = 0;
                    self.a12_from_cpu(self.v);
                }
            }

            7 => {
                let addr = self.v & 0x3fff;

                self.a12_from_cpu(addr);

                self.internal_write(addr, value);

                self.v = self.v.wrapping_add(if self.ctrl & 4 != 0 { 32 } else { 1 }) & 0x7fff;
                self.a12_from_cpu(self.v);
            }

            _ => {}
        }
    }

    pub(crate) fn inc_vertical(mut v: u16) -> u16 {
        if v & 0x7000 != 0x7000 {
            v += 0x1000;
        } else {
            v &= !0x7000;

            let mut y = (v & 0x03e0) >> 5;

            if y == 29 {
                y = 0;
                v ^= 0x0800;
            } else if y == 31 {
                y = 0;
            } else {
                y += 1;
            }

            v = (v & !0x03e0) | (y << 5);
        }

        v
    }

    /// How many dots before the start of an instruction's last cycle
    /// an NMI must have been raised for the CPU's interrupt poll
    /// (taken just before the bus access of that cycle) to see it.
    pub(crate) const NMI_POLL_LEAD: u64 = 2;

    /// Whether an NMI is pending and was raised in time for a CPU
    /// interrupt poll that happens at the current dot.
    pub(crate) fn nmi_due(&self) -> bool {
        self.nmi_pending && self.nmi_raised_at + Self::NMI_POLL_LEAD <= self.cycle
    }

    /// Dot count on the pre-render line at which an odd frame decides
    /// whether to drop its last dot. Hardware decides around dot 339;
    /// this is expressed in this emulator's convention (`dot` counts
    /// completed dots, CPU accesses land on cycle boundaries), and is
    /// pinned down to exactly one value by `ppu_even_odd_timing`.
    const ODD_FRAME_SKIP_DOT: i32 = 336;

    pub fn catch_up(&mut self, mut dots: i32) {
        while dots > 0 {
            if self.scanline == 261
                && self.odd_frame
                && self.dot == Self::ODD_FRAME_SKIP_DOT
                && self.mask & 0x08 != 0
            {
                // Background rendering is on: the line ends one dot early.
                self.dot += 1;
            }

            let mut space = 341 - self.dot;

            if self.scanline == 261 && self.odd_frame && self.dot < Self::ODD_FRAME_SKIP_DOT {
                // Stop at the decision point so a later $2001 write
                // can still change the outcome.
                space = space.min(Self::ODD_FRAME_SKIP_DOT - self.dot);
            }

            let step = space.min(dots);

            let old_dot = self.dot;
            let base = self.cycle;

            self.dot += step;
            dots -= step;
            self.cycle += step as u64;

            // MMC3 IRQs are clocked by rising edges of PPU address line
            // A12. The scanline renderer does not model individual
            // fetches, so synthesize the A12 level the fetch pipeline
            // would drive at three points of every rendering line:
            //
            //   dot   5: background pattern fetches start (BG table)
            //   dot 261: sprite pattern fetches start (sprite table)
            //   dot 325: next-line background prefetch (BG table)
            //
            // With BG at $0000 / sprites at $1000 this gives the
            // classic clock at dot ~260; with BG at $1000 / sprites at
            // $0000 it gives one at ~324; with both on the same table
            // A12 never rises after the first fetch, exactly like
            // hardware. 8x16 sprites choose their table per sprite, so
            // they get the eight slot fetches of the sprite phase
            // instead (`a12_events_8x16`).
            if self.fetching() {
                let bg_high = self.ctrl & 0x10 != 0;
                if self.ctrl & 0x20 != 0 {
                    self.a12_events_8x16(old_dot, base, bg_high);
                } else {
                    let sprite_high = self.ctrl & 0x08 != 0;
                    for (event_dot, level) in [(5, bg_high), (261, sprite_high), (325, bg_high)] {
                        if old_dot < event_dot && event_dot <= self.dot {
                            let at = base + (event_dot - old_dot) as u64;
                            self.a12_set(level, at);
                        }
                    }
                }
            }

            if let Some(threshold) = self.overflow_dot {
                if old_dot <= threshold && threshold < self.dot {
                    self.overflow_dot = None;
                    if self.mask & 0x18 != 0 {
                        self.status |= 0x20;
                    }
                }
            }

            if self.scanline >= 0 && self.scanline < 240 && !self.sprite0_flagged {
                if let Some(column) = self.sprite0_col {
                    let threshold = column as i32 + 2;

                    if old_dot <= threshold && threshold < self.dot {
                        self.status |= 0x40;
                        self.sprite0_flagged = true;
                    }
                }
            }

            if self.dot >= 341 {
                self.dot -= 341;
                self.next_scanline();
            }
        }
    }

    fn next_scanline(&mut self) {
        self.scanline += 1;

        if self.scanline > 261 {
            self.scanline = 0;
            self.odd_frame = !self.odd_frame;
            self.frame_number += 1;
            self.cart.ppu_frame_start();
        }

        self.cart
            .clock_mmc5_scanline(self.scanline.max(0) as u16, self.mask & 0x18 != 0);

        match self.scanline {
            0..=239 => {
                self.sprite0_col = None;
                self.sprite0_flagged = true;

                self.render_scanline(self.scanline as usize);

                // Evaluation for the next line happens during this one.
                self.overflow_dot = self.overflow_set_dot(self.scanline as i32 + 1);
            }

            // The picture is complete once line 239 has been drawn. Signal
            // the frontend here, not at line 0 of the next frame, so the
            // presented frame never contains a line from the following one.
            240 => {
                self.frame_ready = true;
            }

            241 => {
                if self.vbl_suppressed {
                    self.vbl_suppressed = false;
                } else {
                    self.status |= 0x80;

                    if self.ctrl & 0x80 != 0 {
                        self.nmi_pending = true;
                        self.nmi_delay = false;
                        self.nmi_raised_at = self.cycle;
                    }
                }
            }

            261 => {
                self.overflow_dot = None;
                self.status &= !0x80;
                self.status &= !0x40;
                self.status &= !0x20;

                if self.mask & 0x18 != 0 {
                    self.v = self.t;
                }
            }

            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "../../tests/ppu/mod.rs"]
mod tests;
