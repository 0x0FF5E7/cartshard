//! The Bit Corporation Gamate.
//!
//! | Module | Content |
//! |---|---|
//! | `cartridge` | Read-only memory: which files are accepted, and how banks appear to the processor |
//! | `board` | Memory map, registers, start-up chip, timer, and the machine state |
//! | `screen` | Two bitplanes, eight registers, and a picture drawn line by line |
//! | this file | The loop that runs a frame, natively or not, and takes the interrupts |
//!
//! All times are whole numbers of CPU cycles. Two events exist, the end of the frame and the timer. Everything between
//! them runs without any check, natively when it can. The sound chip is not here: a game cannot hear it, so this crate
//! only gives the list of its writes, and `cartshard-sound` plays them.
//!
//! Facts about the hardware come from the notes of Kevtris, crossed with MAME and cc65. Where they are silent, a
//! comment says *unknown*, and the choice made here is not a fact.
//!
//! Wiki: *Gamate* and the pages that it lists, above all *Gamate-Compatibility* for what is not certain.

mod board;
mod cartridge;
mod screen;
#[cfg(test)]
mod tests;

use cartshard_core::recomp::{Compile, Recompiler, Wait};
use cartshard_core::{
    Buttons, Console, ConsoleInfo, ConsoleKind, DebugTarget, Fault, FrameOutput, LoadError, Media,
    StateError, StateReader, StateWriter,
};
use cartshard_cpu65::{Cpu, UnofficialOpcode, flag};

use board::Board;
use cartridge::Image;
pub use screen::{HEIGHT, WIDTH};

/// CPU cycles in a frame: 150 lines of 243, without any pause between two pictures.
pub const FRAME_CYCLES: u32 = 36_450;

/// The crystal is twice as fast as the CPU.
const CLOCKS_PER_CYCLE: u32 = 2;

/// Original BIOS, built from `asm/bios.s`.
pub const OPEN_BIOS: &[u8] = include_bytes!("../asm/built/bios.bin");

/// Original test game, built from `asm/lantern_run.s`.
pub const LANTERN_RUN: &[u8] = include_bytes!("../asm/built/lantern_run.bin");

/// Goes up when the order or the content of a state changes. Older states are then refused.
const STATE_VERSION: u8 = 2;

static INFO: ConsoleInfo = ConsoleInfo {
    name: "Gamate",
    width: WIDTH,
    height: HEIGHT,
    shades: 4,
    buttons: &["Up", "Down", "Left", "Right", "A", "B", "Start", "Select"],
    clock_hz: 4_433_000,
    clocks_per_frame: FRAME_CYCLES * CLOCKS_PER_CYCLE,
    clocks_per_sound_step: 32,
};

/// The Gamate, for a program that plays several consoles.
pub const CONSOLE: ConsoleKind = ConsoleKind {
    info: &INFO,
    new: || {
        let mut gamate = Gamate::new();
        gamate.set_background(true);
        Box::new(gamate)
    },
    open_bios: OPEN_BIOS,
    largest_cartridge: cartridge::LARGEST,
    recognises: cartridge::recognises,
};

/// Instructions executed since the cartridge was loaded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Instructions {
    /// All of them.
    pub total: u64,
    /// Those that ran in native code.
    pub native: u64,
    /// Interpreted because code was reached for the first time, and its native code was not ready yet.
    pub first: u64,
    /// Interpreted because code in RAM was just written, and its native code was not ready yet.
    pub rewritten: u64,
}

impl Instructions {
    /// Between 0 and 1.
    pub fn native_share(self) -> f64 {
        self.native as f64 / self.total.max(1) as f64
    }

    /// Interpreted for any other reason.
    pub fn interpreted_otherwise(self) -> u64 {
        self.total - self.native - self.first - self.rewritten
    }
}

/// The console, with or without a cartridge.
pub struct Gamate {
    cpu: Cpu,
    board: Board,
    native: bool,
    compile: Compile,
    /// Exists while native code is on. It belongs to the cartridge.
    recompiler: Option<Recompiler>,
    instructions: Instructions,
}

impl Default for Gamate {
    fn default() -> Self {
        Self::new()
    }
}

impl Gamate {
    /// A console without a cartridge. It stops at once until [`Console::load`] succeeds.
    pub fn new() -> Self {
        Self {
            cpu: Cpu::default(),
            board: Board::new(Image::empty()),
            native: true,
            compile: Compile::Now,
            recompiler: None,
            instructions: Instructions::default(),
        }
    }

    /// Chooses between native code and the interpreter, from the next cartridge. The result is the same.
    pub fn set_native(&mut self, native: bool) {
        self.native = native;
    }

    /// Makes the native code on another thread, from the next cartridge, so that no frame waits for it. The game is the
    /// same, but the share of native code changes from run to run.
    pub fn set_background(&mut self, background: bool) {
        self.compile = if background {
            Compile::Behind
        } else {
            Compile::Now
        };
    }

    /// Turns drawing off to measure the speed of the rest, until the next reset.
    pub fn set_drawing(&mut self, drawing: bool) {
        self.board.registers.screen.drawing = drawing;
    }

    /// How the instructions ran, for the tests and the measures.
    pub fn instructions(&self) -> Instructions {
        self.instructions
    }

    /// A byte arrives on the link cable.
    pub fn link_receive(&mut self, byte: u8) {
        self.board.registers.link_in = byte;
        self.board.nmi = true;
    }

    /// The last write to the cartridge that was not at a known bank address. Known games use `C000` and `8000` only,
    /// but the chip may answer to more: this helps to notice a game that needs it.
    pub fn unknown_bank_write(&self) -> Option<u16> {
        self.board.unknown_bank_write()
    }

    /// Runs native code, then the interrupt that follows its last instruction. When it did nothing, the interpreter
    /// must execute the next instruction.
    fn run_native(&mut self) -> bool {
        let Some(recompiler) = &mut self.recompiler else {
            return false;
        };
        // One instruction when an interrupt waits for its end.
        let time = if self.board.nmi || self.board.irq && !self.cpu.irq_masked() {
            1
        } else {
            self.board.time_to_event()
        };
        let (memory, mut parts) = self.board.native_parts();
        let ran = recompiler.run(&mut self.cpu, memory, &mut parts, time);
        self.instructions.native += u64::from(ran.instructions);
        self.instructions.total += u64::from(ran.instructions);
        if ran.instructions == 0 {
            match ran.wait {
                Some(Wait::First) => self.instructions.first += 1,
                Some(Wait::Rewritten) => self.instructions.rewritten += 1,
                None => {}
            }
            return false;
        }
        self.board.advance(ran.cycles);
        finish(&mut self.cpu, &mut self.board, ran.irq_held);
        true
    }

    /// Interprets one instruction, then more until the frame reaches `end`. Each one is followed by its interrupt.
    fn interpret(&mut self, end: u32) -> Result<(), UnofficialOpcode> {
        // On a local copy, the compiler keeps the 6502 registers in real registers.
        let mut cpu = self.cpu;
        let board = &mut self.board;
        let result = loop {
            let step = match cpu.step(board) {
                Ok(step) => step,
                Err(stop) => break Err(stop),
            };
            self.instructions.total += 1;
            board.advance(step.cycles);
            finish(&mut cpu, board, step.irq_held);
            if board.registers.frame_cycle >= end {
                break Ok(());
            }
        };
        self.cpu = cpu;
        result
    }
}

/// Takes the interrupt that follows an instruction. An NMI goes first, and an IRQ that waits stays for the next time.
#[inline(always)]
fn finish(cpu: &mut Cpu, board: &mut Board, irq_held: bool) {
    if board.nmi {
        board.nmi = false;
        let cycles = cpu.nmi(board);
        board.advance(cycles);
    } else if board.irq && !irq_held {
        board.irq = false;
        let cycles = cpu.irq(board);
        board.advance(cycles);
    }
}

impl Console for Gamate {
    fn info(&self) -> &'static ConsoleInfo {
        &INFO
    }

    fn load(&mut self, media: &Media) -> Result<(), LoadError> {
        let image = Image::new(media)?;
        let groups = image.layout.groups();
        self.recompiler = self
            .native
            .then(|| Recompiler::new(image.bytes.len(), groups, true, self.compile));
        self.instructions = Instructions::default();
        self.board = Board::new(image);
        self.reset();
        Ok(())
    }

    fn reset(&mut self) {
        self.board.reset();
        self.cpu = Cpu::default();
        let cycles = self.cpu.reset(&mut self.board);
        self.board.advance(cycles);
    }

    fn run_frame(&mut self, input: Buttons, out: &mut FrameOutput) {
        self.board.registers.buttons = input.0;
        out.fault = None;
        while self.board.registers.frame_cycle < FRAME_CYCLES {
            if self.run_native() {
                continue;
            }
            // Native code needs only one instruction from the interpreter before it can try again.
            let end = if self.recompiler.is_some() {
                0
            } else {
                FRAME_CYCLES
            };
            if let Err(stop) = self.interpret(end) {
                out.fault = Some(Fault {
                    pc: stop.pc,
                    opcode: stop.opcode,
                });
                break;
            }
        }
        self.board.end_frame(out);
    }

    fn skip_start_up(&mut self) {
        let mut out = FrameOutput::default();
        // An original BIOS takes 415 frames. One that refuses the cartridge never ends.
        for _ in 0..600 {
            if (0x6000..0xE000).contains(&self.cpu.pc) || out.fault.is_some() {
                break;
            }
            self.run_frame(Buttons(0), &mut out);
        }
    }

    fn ram(&mut self) -> &mut [u8] {
        &mut self.board.ram
    }

    fn save(&self, w: &mut StateWriter) {
        w.u8(STATE_VERSION);
        w.u64(self.board.image.hash);
        w.bytes(&[self.cpu.a, self.cpu.x, self.cpu.y, self.cpu.s, self.cpu.p]);
        w.u16(self.cpu.pc);
        self.board.save(w);
    }

    fn restore(&mut self, r: &mut StateReader<'_>) -> Result<(), StateError> {
        if r.u8()? != STATE_VERSION || r.u64()? != self.board.image.hash {
            return Err(StateError::OtherMachine);
        }
        let [a, x, y, s, p] = r.array()?;
        let pc = r.u16()?;
        self.board.restore(r)?;
        self.cpu = Cpu {
            a,
            x,
            y,
            s,
            p: p & !flag::B | flag::U,
            pc,
        };
        Ok(())
    }

    fn native_share(&self) -> f64 {
        self.instructions().native_share()
    }

    fn sound_registers(&self) -> [u8; 16] {
        self.board.registers.sound
    }

    fn debug(&mut self) -> &mut dyn DebugTarget {
        self
    }
}

impl DebugTarget for Gamate {
    fn peek(&self, addr: u16) -> u8 {
        self.board.peek(addr)
    }

    fn registers(&self) -> Vec<(&'static str, u16)> {
        let Cpu { a, x, y, s, p, pc } = self.cpu;
        vec![
            ("PC", pc),
            ("A", a.into()),
            ("X", x.into()),
            ("Y", y.into()),
            ("S", s.into()),
            ("P", p.into()),
        ]
    }
}
