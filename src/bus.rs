use crate::{apu::Apu, input::Controller, ppu::Ppu};

pub struct Bus {
    pub ram: [u8; 2048],
    pub ppu: Ppu,
    pub apu: Apu,
    pub controller: Controller,

    /// CPU cycles still owed for an OAM DMA transfer.
    dma_stall: u32,

    /// CPU cycles of the running instruction that elapse before its
    /// next memory access. Set by the CPU so a PPU register read or
    /// write sees the PPU as it is at that cycle rather than at the
    /// start of the instruction.
    pub(crate) pre_read_cycles: u32,
    /// True when `pre_read_cycles` is the instruction's final cycle,
    /// i.e. the one just after the CPU polled for interrupts.
    poll_cycle: bool,
    /// PPU dots already run ahead inside the current instruction.
    ppu_advanced_dots: i32,
    /// APU cycles already run ahead inside the current instruction.
    apu_advanced_cycles: u32,
    /// Last value driven on the CPU data bus. Reads of unmapped or
    /// write-only locations return it ("open bus").
    open_bus: u8,
    /// Whether an NMI was due when the CPU polled during the current
    /// instruction. Only recorded when the instruction touched the PPU,
    /// since a register write may change the answer afterwards.
    nmi_poll: Option<bool>,
    /// Print every write that reaches the cartridge (`RUNES_MAPPER_TRACE`).
    mapper_trace: bool,
}

/// One line of the mapper-write trace: `frame`, PPU `scanline`, the
/// CPU `addr` and the `value` written. A bug report that includes these
/// lines shows the exact register sequence a game used.
pub(crate) fn format_mapper_trace(
    frame: u64,
    scanline: i16,
    addr: u16,
    value: u8,
    rmw: bool,
) -> String {
    format!(
        "[mapper] frame={frame} line={scanline} ${addr:04X} <- ${value:02X}{}",
        if rmw { " (rmw)" } else { "" }
    )
}

impl Bus {
    /// CPU cycles stolen by one DMC sample fetch.
    const DMC_DMA_STALL: u32 = 4;

    pub fn new(ppu: Ppu, controller: Controller) -> Self {
        Self {
            ram: [0; 2048],
            ppu,
            apu: Apu::new(),
            controller,
            dma_stall: 0,
            pre_read_cycles: 0,
            poll_cycle: false,
            ppu_advanced_dots: 0,
            apu_advanced_cycles: 0,
            open_bus: 0,
            nmi_poll: None,
            mapper_trace: std::env::var_os("RUNES_MAPPER_TRACE").is_some_and(|v| v != "0"),
        }
    }

    fn trace_mapper_write(&self, addr: u16, value: u8, rmw: bool) {
        if self.mapper_trace {
            eprintln!(
                "{}",
                format_mapper_trace(self.ppu.frame_number, self.ppu.scanline, addr, value, rmw)
            );
        }
    }

    /// Sets the cycle (counted from the start of the running
    /// instruction) at which the next memory access happens. `poll`
    /// marks the instruction's final cycle.
    pub(crate) fn set_access_cycle(&mut self, cycles: u32, poll: bool) {
        self.pre_read_cycles = cycles;
        self.poll_cycle = poll;
    }

    /// Forgets any in-flight instruction timing (used by warm reset).
    #[cfg(test)]
    pub(crate) fn reset_timing(&mut self) {
        self.dma_stall = 0;
        self.pre_read_cycles = 0;
        self.poll_cycle = false;
        self.ppu_advanced_dots = 0;
        self.apu_advanced_cycles = 0;
        self.nmi_poll = None;
    }

    /// Takes (and clears) the NMI poll result recorded mid-instruction.
    pub fn take_nmi_poll(&mut self) -> Option<bool> {
        self.nmi_poll.take()
    }

    /// Brings the PPU up to the cycle of the current access, so that
    /// register reads and writes land on the right dot.
    fn sync_ppu_to_access(&mut self) {
        let target = (self.pre_read_cycles * 3) as i32;
        if target > self.ppu_advanced_dots {
            self.ppu.catch_up(target - self.ppu_advanced_dots);
            self.ppu_advanced_dots = target;
        }
        if self.poll_cycle && self.nmi_poll.is_none() {
            self.nmi_poll = Some(self.ppu.nmi_due());
        }
    }

    /// Takes (and clears) the PPU dots already executed mid-instruction.
    pub fn take_ppu_advanced(&mut self) -> i32 {
        std::mem::take(&mut self.ppu_advanced_dots)
    }

    /// Brings the APU up to the cycle of the current access so that
    /// register reads and writes (length counters, frame IRQ, $4017
    /// restarts) land on the right cycle rather than at the start of
    /// the instruction.
    fn sync_apu_to_access(&mut self) {
        let target = self.pre_read_cycles;
        if target > self.apu_advanced_cycles {
            let cycles = target - self.apu_advanced_cycles;
            self.apu_advanced_cycles = target;
            self.clock_apu(cycles);
        }
    }

    /// Takes (and clears) the APU cycles already executed mid-instruction.
    pub fn take_apu_advanced(&mut self) -> u32 {
        std::mem::take(&mut self.apu_advanced_cycles)
    }

    /// Takes (and clears) the CPU stall cycles accumulated by OAM DMA.
    pub fn take_dma_stall(&mut self) -> u32 {
        std::mem::take(&mut self.dma_stall)
    }

    pub fn clock_apu(&mut self, cycles: u32) {
        for _ in 0..cycles {
            self.apu.step_cycle();

            if let Some(addr) = self.apu.take_pending_dmc_fetch() {
                // The DMC steals the bus from the CPU for this read.
                // The common case costs the CPU four cycles (the
                // halt/dummy/alignment cycles are not modelled
                // individually).
                let byte = self.read(addr);
                self.apu.feed_dmc_byte(byte);
                self.dma_stall += Self::DMC_DMA_STALL;
            }
        }
        self.ppu.cart.clock_cpu(cycles);
    }

    pub fn read(&mut self, addr: u16) -> u8 {
        let value = self.read_unlatched(addr);
        // Reading $4015 is internal to the CPU and leaves the external
        // data bus untouched.
        if addr != 0x4015 {
            self.open_bus = value;
        }
        value
    }

    fn read_unlatched(&mut self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x1fff => self.ram[(addr & 0x07ff) as usize],

            0x2000..=0x3fff => {
                // Bring the PPU up to the cycle of this read first, so
                // e.g. a vblank-wait loop sees the flag at the right
                // moment instead of a whole instruction late.
                self.sync_ppu_to_access();
                self.ppu.cpu_read(addr & 7)
            }

            // Write-only APU registers are not driven on reads.
            0x4000..=0x4014 => self.open_bus,

            0x4015 => {
                self.sync_apu_to_access();
                // Bit 5 is not driven by the APU.
                self.apu.cpu_read(addr) | (self.open_bus & 0x20)
            }

            // Only the low bits come from the controller port; the
            // rest float at whatever was last on the bus.
            0x4016 => (self.open_bus & 0xe0) | (self.controller.read() & 0x1f),

            0x4017 => (self.open_bus & 0xe0) | 0x00,

            0x4018..=0x401f => self.open_bus,

            0x5000..=0x5015 if self.ppu.cart.has_mmc5_audio() => self.apu.cpu_read(addr),

            0x4020..=0xffff => {
                // Nothing on the board drives the bus for unmapped
                // addresses or disabled PRG RAM: the last value stays.
                let value = self.ppu.cart.cpu_read_mut(addr).unwrap_or(self.open_bus);
                if addr >= 0x8000 {
                    self.apu.mmc5_pcm_read(value);
                }
                value
            }
        }
    }

    /// Final write of a read-modify-write instruction to cartridge
    /// space. The real CPU writes the old value back first and then
    /// the new one on the next cycle; mappers such as MMC1 only see
    /// (and act on) the first.
    pub fn write_rmw(&mut self, addr: u16, value: u8) {
        let old = self.ppu.cart.cpu_read(addr);
        self.write(addr, old);
        if addr >= 0x4020 {
            self.trace_mapper_write(addr, value, true);
        }
        self.ppu.cart.cpu_write_consecutive(addr, value);
    }

    pub fn write(&mut self, addr: u16, value: u8) {
        self.open_bus = value;

        match addr {
            0x0000..=0x1fff => {
                self.ram[(addr & 0x07ff) as usize] = value;
            }

            0x2000..=0x3fff => {
                self.sync_ppu_to_access();
                self.ppu.cpu_write(addr & 7, value);
            }

            0x4014 => {
                let base = (value as u16) << 8;
                let mut temp = [0u8; 256];

                for i in 0..256 {
                    temp[i] = self.read(base + i as u16);
                }

                for i in 0..256 {
                    self.ppu.oam[(self.ppu.oam_addr as usize + i) & 255] = temp[i];
                }

                // 513 cycles, plus one alignment cycle when the transfer
                // starts on an odd CPU cycle.
                self.sync_apu_to_access();
                self.dma_stall += 513 + (self.apu.cycle_count() & 1) as u32;
            }

            0x4000..=0x4015 => {
                self.sync_apu_to_access();
                self.apu.cpu_write(addr, value);
            }

            0x5000..=0x5015 if self.ppu.cart.has_mmc5_audio() => self.apu.cpu_write(addr, value),

            0x4016 => {
                self.controller.write(value);
            }

            0x4017 => {
                self.sync_apu_to_access();
                self.apu.cpu_write(addr, value);
            }

            0x4018..=0x401f => {}

            0x4020..=0xffff => {
                self.trace_mapper_write(addr, value, false);
                if self.ppu.cart.needs_cycle_sync() {
                    // Count the cycles that came before this write first,
                    // so a counter write lands on the right cycle.
                    self.sync_apu_to_access();
                }
                self.ppu.cart.cpu_write(addr, value);
            }
        }
    }
}
