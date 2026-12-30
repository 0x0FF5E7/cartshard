//! Everything outside the processor: memory map, registers and timer.
//!
//! The registers are apart from the rest, because native code borrows the RAM and the read-only memory while it runs,
//! and calls the registers at the same time.
//!
//! Three known details of the console are not reproduced: a read of `5400-57FF` usually gives `FF` there, a write to
//! `5800-58FF` with bit 5 set locks it, and bit 0 of `5001` stops the screen. Whether a game depends on them is
//! unknown.
//!
//! Wiki: *Gamate-Memory-Map*, *Gamate-Cartridges*, *Gamate-Timing-and-Interrupts*.

use cartshard_core::recomp::{Hardware, Memory};
use cartshard_core::{FrameOutput, SoundWrite, StateError, StateReader, StateWriter};
use cartshard_cpu65::Bus;

use crate::cartridge::{Image, Layout, WINDOW};
use crate::screen::Screen;
use crate::{CLOCKS_PER_CYCLE, FRAME_CYCLES};

const RAM: usize = 0x400;
/// The timer counts 32,768 clocks of the crystal. It is not linked to the frame, so its interrupts move through the
/// picture.
const TIMER_CYCLES: u32 = 16_384;

/// What the BIOS sends to the chip of the cartridge, nine bits per letter: the letter, highest bit first, then a zero.
const MESSAGE: &[u8] = b"BIT CORPORATION";
const MESSAGE_BITS: u8 = 9 * MESSAGE.len() as u8;
const ANSWER: u8 = 0x47;

/// The hardware registers, which native code reaches without the rest of the board.
pub struct Registers {
    pub screen: Screen,
    pub sound: [u8; 16],
    /// Writes to `sound` in this frame.
    pub sound_writes: Vec<SoundWrite>,
    pub buttons: u8,
    /// Last byte received by the link cable.
    pub link_in: u8,
    /// Byte prepared for the link cable.
    link_out: u8,
    pub link_bits_sent: u8,
    /// Time since the start of the frame. During an instruction, this is the time of its start.
    pub frame_cycle: u32,
}

/// What a write to the cartridge changes.
struct Selection {
    layout: Layout,
    windows: [u32; 8],
    /// Chosen at `8000`, for a cartridge with several games.
    lower_bank: u8,
    bank: u8,
    /// Progress of the start-up check: bits of the message received, then bits of the answer given. On a real console,
    /// the chip hides the rest of the cartridge until then. Here it does not, so the open BIOS needs no check.
    chip: u8,
    unknown_write: Option<u16>,
}

/// The console without its processor.
pub struct Board {
    pub ram: [u8; RAM],
    pub image: Image,
    selection: Selection,
    pub registers: Registers,
    pub irq: bool,
    pub nmi: bool,
    /// Next timer interrupt, counted from the start of the frame. Always after `frame_cycle`.
    next_timer: u32,
}

impl Registers {
    /// What a read returns, without its effect.
    fn peek(&self, addr: u16) -> u8 {
        match addr {
            0x4400..=0x47FF => !self.buttons,
            0x4800..=0x4BFF => self.link_in,
            0x5000..=0x53FF if addr % 8 == 6 => self.screen.peek_data(),
            0x5A00..=0x5AFF => 0x5B,
            // Unused addresses, and registers that can only be written, those of the sound chip included.
            _ => (addr >> 8) as u8,
        }
    }
}

impl Selection {
    fn new(layout: Layout) -> Self {
        Self {
            layout,
            windows: layout.windows(0, 0),
            lower_bank: 0,
            bank: 0,
            chip: 0,
            unknown_write: None,
        }
    }

    /// What a read of `6000` returns, without its effect.
    fn peek_chip(&self, memory: u8) -> u8 {
        if self.chip < MESSAGE_BITS {
            return memory;
        }
        // The other bits are unknown. They are treated as unused.
        let bit = ANSWER >> (7 - (self.chip - MESSAGE_BITS)) & 1;
        0x60 | bit << 1
    }

    fn read_chip(&mut self, memory: u8) -> u8 {
        let value = self.peek_chip(memory);
        if self.chip >= MESSAGE_BITS {
            self.chip = (self.chip + 1) % (MESSAGE_BITS + 8);
        }
        value
    }

    fn write(&mut self, addr: u16, value: u8) {
        match addr {
            0x6000 => {
                let letter = MESSAGE.get(usize::from(self.chip / 9));
                let expected =
                    letter.map(|letter| (u16::from(*letter) << 1) >> (8 - self.chip % 9) & 1);
                // What the chip does after a wrong bit is unknown. It waits for the whole message again.
                self.chip = if expected == Some(u16::from(value >> 2 & 1)) {
                    self.chip + 1
                } else {
                    0
                };
            }
            0x8000 if self.layout.several_games => self.lower_bank = value,
            0xC000 if self.layout.banks > 0 => self.bank = value,
            _ => self.unknown_write = Some(addr),
        }
        self.windows = self.layout.windows(self.lower_bank, self.bank);
    }
}

/// What native code reaches through the runtime.
pub struct Parts<'a> {
    registers: &'a mut Registers,
    selection: &'a mut Selection,
}

impl Hardware for Parts<'_> {
    fn read(&mut self, addr: u16, _elapsed: u32) -> u8 {
        self.registers.read(addr)
    }

    fn write(&mut self, addr: u16, value: u8, elapsed: u32) {
        self.registers.write(addr, value, elapsed);
    }

    fn read_chip(&mut self, memory: u8) -> u8 {
        self.selection.read_chip(memory)
    }

    fn write_cartridge(&mut self, addr: u16, value: u8) -> [u32; 8] {
        self.selection.write(addr, value);
        self.selection.windows
    }
}

impl Registers {
    fn read(&mut self, addr: u16) -> u8 {
        match addr {
            0x4C00..=0x4FFF => self.link_bits_sent = self.link_bits_sent.wrapping_add(1),
            0x5000..=0x53FF if addr % 8 == 6 => return self.screen.read_data(),
            _ => {}
        }
        self.peek(addr)
    }

    fn write(&mut self, addr: u16, value: u8, elapsed: u32) {
        match addr {
            0x4000..=0x43FF => {
                self.sound[usize::from(addr % 16)] = value;
                self.sound_writes.push(SoundWrite {
                    clock: (self.frame_cycle + elapsed) * CLOCKS_PER_CYCLE,
                    register: (addr % 16) as u8,
                    value,
                });
            }
            0x4400..=0x47FF => self.link_out = value,
            0x4C00..=0x4FFF => self.link_bits_sent = self.link_bits_sent.wrapping_add(1),
            0x5000..=0x53FF => self
                .screen
                .write(addr % 8, value, self.frame_cycle + elapsed),
            _ => {}
        }
    }
}

impl Board {
    pub fn new(image: Image) -> Self {
        Self {
            ram: [0; RAM],
            selection: Selection::new(image.layout),
            image,
            registers: Registers {
                screen: Screen::new(),
                sound: [0; 16],
                sound_writes: Vec::new(),
                buttons: 0,
                link_in: 0,
                link_out: 0,
                link_bits_sent: 0,
                frame_cycle: 0,
            },
            irq: false,
            nmi: false,
            next_timer: TIMER_CYCLES,
        }
    }

    /// Cycles until the end of the frame or the next timer interrupt.
    pub fn time_to_event(&self) -> u32 {
        self.next_timer.min(FRAME_CYCLES) - self.registers.frame_cycle
    }

    /// What native code reaches directly, and what it reaches through the runtime.
    pub fn native_parts(&mut self) -> (Memory<'_>, Parts<'_>) {
        let memory = Memory {
            ram: &mut self.ram,
            rom: &self.image.bytes,
            windows: self.selection.windows,
        };
        let parts = Parts {
            registers: &mut self.registers,
            selection: &mut self.selection,
        };
        (memory, parts)
    }

    pub fn unknown_bank_write(&self) -> Option<u16> {
        self.selection.unknown_write
    }

    /// Bank 0 is visible at `A000` after a reset, according to Kevtris. The contents of the memory and the phase of the
    /// timer are unknown: they start at zero.
    pub fn reset(&mut self) {
        let image = std::mem::replace(&mut self.image, Image::empty());
        *self = Self::new(image);
    }

    /// Lets time pass after an instruction.
    pub fn advance(&mut self, cycles: u32) {
        self.registers.frame_cycle += cycles;
        if self.registers.frame_cycle >= self.next_timer {
            self.next_timer += TIMER_CYCLES;
            // One request at most: it waits until the processor takes it.
            self.irq = true;
        }
    }

    /// Gives the frame to the caller. The time past its end belongs to the next one.
    pub fn end_frame(&mut self, out: &mut FrameOutput) {
        out.bar = self.registers.screen.end_frame(&mut out.pixels);
        out.sound.clear();
        std::mem::swap(&mut out.sound, &mut self.registers.sound_writes);
        if self.registers.frame_cycle >= FRAME_CYCLES {
            self.registers.frame_cycle -= FRAME_CYCLES;
            self.next_timer -= FRAME_CYCLES;
        }
    }

    fn rom(&self, addr: u16) -> u8 {
        let addr = usize::from(addr);
        self.image.bytes[self.selection.windows[addr / WINDOW] as usize + addr % WINDOW]
    }

    /// What a read returns, without its effect.
    pub fn peek(&self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x1FFF => self.ram[usize::from(addr) % RAM],
            0x2000..=0x5FFF => self.registers.peek(addr),
            0x6000 => self.selection.peek_chip(self.rom(addr)),
            0x6001..=0xFFFF => self.rom(addr),
        }
    }

    /// Writes the state in a fixed order, that `restore` follows. A change of this order needs a new `STATE_VERSION`.
    pub fn save(&self, w: &mut StateWriter) {
        w.bytes(&[
            self.selection.lower_bank,
            self.selection.bank,
            self.selection.chip,
            self.registers.link_in,
            self.registers.link_out,
            self.registers.link_bits_sent,
        ]);
        w.bytes(&[u8::from(self.irq), u8::from(self.nmi)]);
        w.u32(self.registers.frame_cycle);
        w.u32(self.next_timer);
        w.bytes(&self.registers.sound);
        w.bytes(&[
            self.registers.screen.mode,
            self.registers.screen.scroll_x,
            self.registers.screen.scroll_y,
            self.registers.screen.plane,
        ]);
        w.u16(self.registers.screen.address);
        w.bytes(&self.ram);
        for plane in &self.registers.screen.planes {
            w.bytes(plane);
        }
    }

    /// Reads the rest of a state. Nothing changes unless all of it is good.
    pub fn restore(&mut self, r: &mut StateReader<'_>) -> Result<(), StateError> {
        let [lower_bank, bank, chip, link_in, link_out, link_bits_sent] = r.array()?;
        let [irq, nmi] = r.array()?;
        let (frame_cycle, next_timer) = (r.u32()?, r.u32()?);
        let sound = r.array()?;
        let [mode, scroll_x, scroll_y, plane] = r.array()?;
        let address = r.u16()?;
        let ram = r.array()?;
        let planes = [r.array()?, r.array()?];
        r.finish()?;
        let timer_is_next = frame_cycle < next_timer && next_timer <= FRAME_CYCLES + TIMER_CYCLES;
        if chip >= MESSAGE_BITS + 8
            || irq > 1
            || nmi > 1
            || plane > 1
            || address >= 0x2000
            || frame_cycle >= FRAME_CYCLES
            || !timer_is_next
        {
            return Err(StateError::Impossible);
        }
        let selection = &mut self.selection;
        (selection.lower_bank, selection.bank, selection.chip) = (lower_bank, bank, chip);
        selection.windows = selection.layout.windows(lower_bank, bank);
        let registers = &mut self.registers;
        (
            registers.link_in,
            registers.link_out,
            registers.link_bits_sent,
        ) = (link_in, link_out, link_bits_sent);
        (self.irq, self.nmi) = (irq == 1, nmi == 1);
        (self.registers.frame_cycle, self.next_timer) = (frame_cycle, next_timer);
        self.registers.sound = sound;
        self.registers.sound_writes.clear();
        self.ram = ram;
        let screen = &mut self.registers.screen;
        (screen.mode, screen.scroll_x, screen.scroll_y) = (mode, scroll_x, scroll_y);
        (screen.plane, screen.address, screen.planes) = (plane, address, planes);
        Ok(())
    }
}

impl Bus for Board {
    #[inline]
    fn read(&mut self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x1FFF => self.ram[usize::from(addr) % RAM],
            0x2000..=0x5FFF => self.registers.read(addr),
            0x6000 => self.selection.read_chip(self.rom(addr)),
            0x6001..=0xFFFF => self.rom(addr),
        }
    }

    #[inline]
    fn write(&mut self, addr: u16, value: u8) {
        match addr {
            0x0000..=0x1FFF => self.ram[usize::from(addr) % RAM] = value,
            0x2000..=0x5FFF => self.registers.write(addr, value, 0),
            0x6000..=0xFFFF => self.selection.write(addr, value),
        }
    }
}
