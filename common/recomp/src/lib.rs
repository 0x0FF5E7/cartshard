//! Turns 6502 code into native code, region by region, while the program runs.
//!
//! Native code never handles an event. Each region exists twice. Fast code looks at the time once per block, and stops
//! before a block that might reach the next event. Exact code can start at any instruction and looks at the time after
//! each one. Interrupts therefore arrive at the same instruction as in the interpreter. Native code of RAM remembers
//! the bytes it was made from, and starts only while they are still there.
//!
//! The way of an instruction through this crate:
//!
//! 1. `region` follows the program from an address and describes what it finds in blocks.
//! 2. `emit` turns these blocks into one native function with Cranelift.
//! 3. `compiler` does this at once, or on another thread while the interpreter goes on.
//! 4. [`Recompiler`] remembers where each piece of code is, and runs it. `versions` does the same for code that can
//!    change.
//!
//! The crate knows the 6502 and the shape of a memory with 1 KB of RAM and windows of 8 KB. It knows no hardware
//! register: those are behind [`Hardware`]. The interpreter of `cartshard-cpu65` is the reference: any difference is an
//! error here.
//!
//! Wiki: *Recompiler*, *Native-Code*.

// Native code can only be called through `unsafe`. The rest of the program stays without it.
#![allow(unsafe_code)]

mod compiler;
mod emit;
mod region;
mod versions;

use cartshard_cpu65::{Cpu, flag};

use compiler::{Compiler, Entry, Job};
use emit::Context;
use region::{Block, Code, Region};
use versions::Versions;

/// Size of the RAM. A power of two, so that a mask finds the right byte in its copies.
pub const RAM: usize = 0x400;
/// The address space is cut into eight windows of this size, the smallest piece that a cartridge can exchange.
const WINDOW: usize = 0x2000;
/// Where a chip in the cartridge can answer.
const CHIP: u16 = 0x6000;

/// What the machine does when native code reaches a hardware register. `elapsed` counts the cycles between the start of
/// [`Recompiler::run`] and the start of the instruction.
pub trait Hardware {
    /// Reads a register between `2000` and `5FFF`, with its effect.
    fn read(&mut self, addr: u16, elapsed: u32) -> u8;
    /// Writes to a register between `2000` and `5FFF`.
    fn write(&mut self, addr: u16, value: u8, elapsed: u32);
    /// Reads `6000`, where a chip in the cartridge can answer instead of the memory.
    fn read_chip(&mut self, memory: u8) -> u8;
    /// A write to read-only memory, which can choose other banks. Returns the start of each window from now on.
    fn write_cartridge(&mut self, addr: u16, value: u8) -> [u32; 8];
}

/// The memory that native code reaches directly.
pub struct Memory<'a> {
    /// Visible at `0000-1FFF`, repeated.
    pub ram: &'a mut [u8; RAM],
    /// All read-only memory, which must stay the same during the life of a [`Recompiler`].
    pub rom: &'a [u8],
    /// Start in `rom` of each 8 KB of the address space, from the fourth.
    pub windows: [u32; 8],
}

impl Memory<'_> {
    /// `None` for the hardware registers, and for the chip when there is one.
    fn byte(&self, addr: u16, chip: bool) -> Option<u8> {
        let at = usize::from(addr);
        match addr {
            0..=0x1FFF => Some(self.ram[at % RAM]),
            CHIP if chip => None,
            CHIP.. => {
                let start = self.windows[at / WINDOW] as usize;
                self.rom.get(start + at % WINDOW).copied()
            }
            _ => None,
        }
    }
}

/// Native code relies on this: it adds an offset below [`WINDOW`] to these starts, and reads there without any check.
/// This is why it panics instead of returning an error: a wrong window is a bug of the console crate, never of a file.
fn check_windows(windows: &[u32; 8], rom_size: usize) {
    let in_range = |&start: &u32| start as usize + WINDOW <= rom_size;
    assert!(
        windows[3..].iter().all(in_range),
        "a window is outside the read-only memory"
    );
}

/// What native code did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ran {
    /// Time used, which can be a little more than what was asked: an instruction is never cut.
    pub cycles: u32,
    /// Number of instructions executed.
    pub instructions: u32,
    /// An interrupt request cannot be taken after the last instruction. `CLI`, `SEI` and `PLP` change the mask too late
    /// to count for their own end.
    pub irq_held: bool,
    /// Why the next instruction has no native code yet.
    pub wait: Option<Wait>,
}

/// The only two reasons to interpret an instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    /// It was reached for the first time, and its native code is being made.
    First,
    /// It is in RAM, was just written, and its native code is being made.
    Rewritten,
}

/// What is known about each byte of read-only memory, as the start of an instruction.
#[derive(Clone, Copy)]
enum Slot {
    /// Never reached.
    Unknown,
    /// Its native code is being made.
    Compiling,
    /// An unofficial opcode, or an instruction cut by the end of its bank.
    Never,
    /// Position in `entries`. Its fast or exact code can still be missing.
    Native(u32),
}

/// When the native code of a region is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compile {
    /// At once: the machine waits. The same run always uses the same native code.
    Now,
    /// On another thread, while the interpreter goes on. No frame is late.
    Behind,
}

/// What is known about the native code of an address.
enum Found {
    Ready(Entry),
    Making,
    /// There is no instruction that can be compiled.
    Nothing,
}

/// The native code of one cartridge.
///
/// It lives as long as its read-only memory stays the same: another cartridge needs another one. Nothing is kept on the
/// disk, because a file of native code would run whatever someone else put in it.
pub struct Recompiler {
    /// Read-only windows with the same number always change together. Those with number 0 never change.
    groups: [u8; 5],
    chip: bool,
    /// One for each byte, twice: the same bank can be visible in the lower and in the upper half.
    slots: Vec<Slot>,
    entries: Vec<Entry>,
    compiler: Compiler,
    versions: Versions,
}

/// The code of one group of windows, as it is now.
struct GroupCode<'a, 'm> {
    memory: &'a Memory<'m>,
    groups: &'a [u8; 5],
    group: u8,
    chip: bool,
}

impl Code for GroupCode<'_, '_> {
    fn byte(&self, addr: u16) -> Option<u8> {
        let group = *self
            .groups
            .get((usize::from(addr) / WINDOW).checked_sub(3)?)?;
        (group == self.group)
            .then(|| self.memory.byte(addr, self.chip))
            .flatten()
    }
}

impl Recompiler {
    /// `chip` tells that something can answer at `6000`. An instruction there has no fixed bytes, so the interpreter
    /// executes it.
    pub fn new(rom_size: usize, groups: [u8; 5], chip: bool, when: Compile) -> Self {
        Self {
            groups,
            chip,
            slots: vec![Slot::Unknown; 2 * rom_size],
            entries: Vec::new(),
            compiler: Compiler::new(when),
            versions: Versions::new(chip, when),
        }
    }

    /// Runs native code from the present address. It stops after the first instruction that ends `time` cycles from now
    /// or later, or before. With a time of 1, it runs one instruction. It may do nothing: the caller must then
    /// interpret one instruction before it tries again. Otherwise a waiting interrupt request is taken now, unless
    /// `irq_held` is set.
    pub fn run<H: Hardware>(
        &mut self,
        cpu: &mut Cpu,
        mut memory: Memory,
        hardware: &mut H,
        time: u32,
    ) -> Ran {
        assert!(
            2 * memory.rom.len() == self.slots.len(),
            "the read-only memory has changed"
        );
        check_windows(&memory.windows, memory.rom.len());
        self.receive();
        // The time and the number of instructions share 32 bits.
        let time = time.min(0x7FFF);
        let mut ran = Ran {
            irq_held: cpu.p & flag::I != 0,
            ..Ran::default()
        };
        loop {
            let found = self.find(cpu.pc, &memory);
            let start = match &found {
                Found::Ready(entry) => entry.start(time - ran.cycles),
                Found::Making | Found::Nothing => None,
            };
            let Some(start) = start else {
                let is_making = !matches!(found, Found::Nothing)
                    && self.compiler.waiting() + self.versions.waiting() > 0;
                ran.wait = is_making.then_some(if cpu.pc < 0x2000 {
                    Wait::Rewritten
                } else {
                    Wait::First
                });
                break;
            };
            let mut context = Context::new(cpu, &mut memory, hardware, time, ran.cycles);
            // SAFETY: the context was just made from live references and the windows were checked above. The start
            // comes from the emitter of `self.compiler`, which exists as long as `self`, and was compiled for the group
            // of windows that holds this code. Or it comes from `self.versions`, which forgets it before its emitter,
            // and its bytes are in memory now.
            let part = unsafe { start.call(&mut context) };
            context.store(cpu, &mut memory);
            ran.cycles += part.cycles;
            ran.instructions += part.instructions;
            ran.irq_held = part.irq_held;
            if context.irq_held().is_some() || ran.cycles >= time {
                break;
            }
        }
        ran
    }

    /// The native code of an address. The first visit asks for it.
    fn find(&mut self, pc: u16, memory: &Memory) -> Found {
        let Some(at) = self.slot(pc, memory) else {
            return self.versions.find(pc, memory, self.fixed(memory));
        };
        if matches!(self.slots[at], Slot::Unknown) {
            self.compile(pc, at, memory);
        }
        match self.slots[at] {
            Slot::Native(index) => Found::Ready(self.entries[index as usize]),
            Slot::Compiling => Found::Making,
            Slot::Unknown | Slot::Never => self.versions.find(pc, memory, self.fixed(memory)),
        }
    }

    /// Position in `slots` of an address in read-only memory. The same bank can be visible in the lower and in the
    /// upper half, and its code is not the same there.
    fn slot(&self, pc: u16, memory: &Memory) -> Option<usize> {
        let window = usize::from(pc) / WINDOW;
        let at = *memory.windows.get(window)? as usize + usize::from(pc) % WINDOW;
        let half = if matches!(window, 5 | 6) {
            memory.rom.len()
        } else {
            0
        };
        (window > 2).then_some(half + at)
    }

    /// Start of the windows that never change.
    fn fixed(&self, memory: &Memory) -> [Option<u32>; 8] {
        std::array::from_fn(|window| {
            let group = window.checked_sub(3).and_then(|i| self.groups.get(i));
            (group == Some(&0)).then(|| memory.windows[window])
        })
    }

    /// Asks for the region that starts here. Fast code is made for each of its blocks again, but exact code only for
    /// the instructions that have none: regions often share routines.
    fn compile(&mut self, pc: u16, at: usize, memory: &Memory) {
        let group = self.groups[usize::from(pc) / WINDOW - 3];
        let code = GroupCode {
            memory,
            groups: &self.groups,
            group,
            chip: self.chip,
        };
        let Some(region) = region::discover(&code, pc) else {
            self.slots[at] = Slot::Never;
            return;
        };
        // Every block is in the windows of the group.
        let place = |block: &Block| self.slot(block.pc, memory).unwrap_or(at);
        let places = region.blocks.iter().map(place).collect();
        let mut singles: Vec<_> = region
            .blocks
            .iter()
            .flat_map(Block::instructions)
            .map(|block| (place(&block), block))
            .collect();
        singles.retain(|&(at, _)| {
            let is_new = matches!(self.slots[at], Slot::Unknown);
            if is_new {
                self.slots[at] = Slot::Compiling;
            }
            is_new
        });
        let (exact_places, exact) = singles.into_iter().unzip();
        self.compiler.add(Job {
            region,
            can_move: group != 0,
            own: None,
            fixed: self.fixed(memory),
            places,
            exact: Region::of(exact),
            exact_places,
        });
        self.receive();
    }

    /// Takes the regions that are ready.
    fn receive(&mut self) {
        while let Some(done) = self.compiler.receive() {
            for (at, new) in done {
                let slot = &mut self.slots[at];
                if let Slot::Native(index) = *slot {
                    self.entries[index as usize].add(new);
                } else {
                    *slot = Slot::Native(self.entries.len() as u32);
                    self.entries.push(new);
                }
            }
        }
    }
}
