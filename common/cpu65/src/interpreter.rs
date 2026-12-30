//! The reference interpreter: one official instruction at a time, with its exact cycle count.
//!
//! Useless reads of the program, the stack and page zero are left out, because they have no effect. The useless
//! accesses that can reach hardware registers are made: the read at the uncorrected address of an indexed access, and
//! the first write of a read-modify-write instruction. Code that polls or pushes data through a register can depend on
//! them.
//!
//! The big `match` repeats each opcode instead of calling the decoder. The compiler then makes one jump per
//! instruction, which keeps the comparison of speed with native code fair.

use crate::Bus;

/// Bits of the status register.
pub mod flag {
    /// Carry. For a subtraction or a comparison, 1 means that nothing was borrowed.
    pub const C: u8 = 0x01;
    /// The last result is zero.
    pub const Z: u8 = 0x02;
    /// Interrupt requests are masked. It has no effect on an NMI.
    pub const I: u8 = 0x04;
    /// `ADC` and `SBC` count in decimal.
    pub const D: u8 = 0x08;
    /// Exists only in the byte pushed on the stack: 1 for `BRK` and `PHP`, 0 for an interrupt.
    pub const B: u8 = 0x10;
    /// Unused bit, always read as 1.
    pub const U: u8 = 0x20;
    /// The last sum does not fit in a signed byte.
    pub const V: u8 = 0x40;
    /// Bit 7 of the last result.
    pub const N: u8 = 0x80;
}
use flag::{B, C, D, I, N, U, V, Z};

/// The registers, which are the whole state of the processor between two instructions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cpu {
    /// Accumulator.
    pub a: u8,
    /// First index.
    pub x: u8,
    /// Second index.
    pub y: u8,
    /// Low byte of the stack pointer. The stack is always in page 1.
    pub s: u8,
    /// Status, made of the bits of [`flag`]. Between two instructions, `U` is 1 and `B` is 0.
    pub p: u8,
    /// Address of the next instruction.
    pub pc: u16,
}

impl Default for Cpu {
    fn default() -> Self {
        Self {
            a: 0,
            x: 0,
            y: 0,
            s: 0,
            p: U | I,
            pc: 0,
        }
    }
}

/// What the machine must know after an instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    /// Time used, page crossings and taken branches included.
    pub cycles: u32,
    /// An IRQ cannot be taken now. `CLI`, `SEI` and `PLP` change the mask too late to count for their own end.
    pub irq_held: bool,
}

/// The program reached an opcode whose effect on the console is unknown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnofficialOpcode {
    /// Its address.
    pub pc: u16,
    /// Its value.
    pub opcode: u8,
}

impl std::fmt::Display for UnofficialOpcode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "unofficial opcode {:02X} at {:04X}",
            self.opcode, self.pc
        )
    }
}

impl std::error::Error for UnofficialOpcode {}

const INTERRUPT_CYCLES: u32 = 7;

/// Cost of each opcode without page crossing. Zero marks an unofficial opcode.
const CYCLES: [u8; 256] = {
    let mut table = [0; 256];
    let mut opcode = 0;
    while opcode < 256 {
        if let Some(instruction) = crate::decode(opcode as u8) {
            table[opcode] = instruction.cycles;
        }
        opcode += 1;
    }
    table
};

fn same_page(a: u16, b: u16) -> bool {
    a & 0xFF00 == b & 0xFF00
}

/// Address read before the carry reaches the upper byte.
fn uncorrected(base: u16, target: u16) -> u16 {
    base & 0xFF00 | target & 0x00FF
}

impl Cpu {
    /// Whether an interrupt request must wait. An NMI never does.
    pub fn irq_masked(&self) -> bool {
        self.p & I != 0
    }

    /// Starts the program at the reset vector. Returns the number of cycles used, as do the other functions below.
    pub fn reset<M: Bus>(&mut self, bus: &mut M) -> u32 {
        // The reset sequence makes three pushes with writing disabled.
        self.s = 0xFD;
        self.p |= I | U;
        self.pc = read_vector(bus, 0xFFFC);
        INTERRUPT_CYCLES
    }

    /// Takes an interrupt request. The caller checks the mask before: see [`Step::irq_held`].
    pub fn irq<M: Bus>(&mut self, bus: &mut M) -> u32 {
        self.interrupt(bus, 0xFFFE, 0)
    }

    /// Takes an interrupt that nothing can mask.
    pub fn nmi<M: Bus>(&mut self, bus: &mut M) -> u32 {
        self.interrupt(bus, 0xFFFA, 0)
    }

    fn interrupt<M: Bus>(&mut self, bus: &mut M, vector: u16, break_flag: u8) -> u32 {
        self.push_word(bus, self.pc);
        self.push(bus, self.p | U | break_flag);
        self.p |= I;
        self.pc = read_vector(bus, vector);
        INTERRUPT_CYCLES
    }

    /// Runs one instruction. On error, nothing has changed.
    // Measured with `cartshard bench`: the interpreter is 1.5 times faster when its caller contains this function.
    #[inline(always)]
    pub fn step<M: Bus>(&mut self, bus: &mut M) -> Result<Step, UnofficialOpcode> {
        let start = self.pc;
        let masked_before = self.irq_masked();
        let opcode = self.fetch(bus);
        let mut cycles = u32::from(CYCLES[usize::from(opcode)]);

        macro_rules! read {
            ($op:ident, $mode:ident) => {{
                let addr = self.$mode(bus);
                let value = bus.read(addr);
                self.$op(value);
            }};
            ($op:ident, $mode:ident, penalty) => {{
                let (addr, crossed) = self.$mode(bus);
                cycles += u32::from(crossed);
                let value = bus.read(addr);
                self.$op(value);
            }};
        }
        macro_rules! immediate {
            ($op:ident) => {{
                let value = self.fetch(bus);
                self.$op(value);
            }};
        }
        macro_rules! write {
            ($register:ident, $mode:ident) => {{
                let addr = self.$mode(bus);
                bus.write(addr, self.$register);
            }};
        }
        macro_rules! modify {
            ($op:ident, $mode:ident) => {{
                let addr = self.$mode(bus);
                let value = bus.read(addr);
                bus.write(addr, value);
                let value = self.$op(value);
                bus.write(addr, value);
            }};
        }
        macro_rules! branch {
            ($condition:expr) => {{
                let offset = self.fetch(bus) as i8;
                if $condition {
                    let target = self.pc.wrapping_add_signed(i16::from(offset));
                    cycles += 1 + u32::from(!same_page(self.pc, target));
                    self.pc = target;
                }
            }};
        }
        macro_rules! set {
            ($register:ident, $value:expr) => {{
                self.$register = $value;
                self.set_nz(self.$register);
            }};
        }

        match opcode {
            0x69 => immediate!(adc),
            0x65 => read!(adc, zero_page),
            0x75 => read!(adc, zero_page_x),
            0x6D => read!(adc, absolute),
            0x7D => read!(adc, absolute_x, penalty),
            0x79 => read!(adc, absolute_y, penalty),
            0x61 => read!(adc, indirect_x),
            0x71 => read!(adc, indirect_y, penalty),

            0xE9 => immediate!(sbc),
            0xE5 => read!(sbc, zero_page),
            0xF5 => read!(sbc, zero_page_x),
            0xED => read!(sbc, absolute),
            0xFD => read!(sbc, absolute_x, penalty),
            0xF9 => read!(sbc, absolute_y, penalty),
            0xE1 => read!(sbc, indirect_x),
            0xF1 => read!(sbc, indirect_y, penalty),

            0x29 => immediate!(and),
            0x25 => read!(and, zero_page),
            0x35 => read!(and, zero_page_x),
            0x2D => read!(and, absolute),
            0x3D => read!(and, absolute_x, penalty),
            0x39 => read!(and, absolute_y, penalty),
            0x21 => read!(and, indirect_x),
            0x31 => read!(and, indirect_y, penalty),

            0x09 => immediate!(ora),
            0x05 => read!(ora, zero_page),
            0x15 => read!(ora, zero_page_x),
            0x0D => read!(ora, absolute),
            0x1D => read!(ora, absolute_x, penalty),
            0x19 => read!(ora, absolute_y, penalty),
            0x01 => read!(ora, indirect_x),
            0x11 => read!(ora, indirect_y, penalty),

            0x49 => immediate!(eor),
            0x45 => read!(eor, zero_page),
            0x55 => read!(eor, zero_page_x),
            0x4D => read!(eor, absolute),
            0x5D => read!(eor, absolute_x, penalty),
            0x59 => read!(eor, absolute_y, penalty),
            0x41 => read!(eor, indirect_x),
            0x51 => read!(eor, indirect_y, penalty),

            0xC9 => immediate!(cmp),
            0xC5 => read!(cmp, zero_page),
            0xD5 => read!(cmp, zero_page_x),
            0xCD => read!(cmp, absolute),
            0xDD => read!(cmp, absolute_x, penalty),
            0xD9 => read!(cmp, absolute_y, penalty),
            0xC1 => read!(cmp, indirect_x),
            0xD1 => read!(cmp, indirect_y, penalty),

            0xE0 => immediate!(cpx),
            0xE4 => read!(cpx, zero_page),
            0xEC => read!(cpx, absolute),
            0xC0 => immediate!(cpy),
            0xC4 => read!(cpy, zero_page),
            0xCC => read!(cpy, absolute),
            0x24 => read!(bit, zero_page),
            0x2C => read!(bit, absolute),

            0xA9 => immediate!(lda),
            0xA5 => read!(lda, zero_page),
            0xB5 => read!(lda, zero_page_x),
            0xAD => read!(lda, absolute),
            0xBD => read!(lda, absolute_x, penalty),
            0xB9 => read!(lda, absolute_y, penalty),
            0xA1 => read!(lda, indirect_x),
            0xB1 => read!(lda, indirect_y, penalty),

            0xA2 => immediate!(ldx),
            0xA6 => read!(ldx, zero_page),
            0xB6 => read!(ldx, zero_page_y),
            0xAE => read!(ldx, absolute),
            0xBE => read!(ldx, absolute_y, penalty),

            0xA0 => immediate!(ldy),
            0xA4 => read!(ldy, zero_page),
            0xB4 => read!(ldy, zero_page_x),
            0xAC => read!(ldy, absolute),
            0xBC => read!(ldy, absolute_x, penalty),

            0x85 => write!(a, zero_page),
            0x95 => write!(a, zero_page_x),
            0x8D => write!(a, absolute),
            0x9D => write!(a, absolute_x_always),
            0x99 => write!(a, absolute_y_always),
            0x81 => write!(a, indirect_x),
            0x91 => write!(a, indirect_y_always),
            0x86 => write!(x, zero_page),
            0x96 => write!(x, zero_page_y),
            0x8E => write!(x, absolute),
            0x84 => write!(y, zero_page),
            0x94 => write!(y, zero_page_x),
            0x8C => write!(y, absolute),

            0x0A => self.a = self.asl(self.a),
            0x06 => modify!(asl, zero_page),
            0x16 => modify!(asl, zero_page_x),
            0x0E => modify!(asl, absolute),
            0x1E => modify!(asl, absolute_x_always),
            0x4A => self.a = self.lsr(self.a),
            0x46 => modify!(lsr, zero_page),
            0x56 => modify!(lsr, zero_page_x),
            0x4E => modify!(lsr, absolute),
            0x5E => modify!(lsr, absolute_x_always),
            0x2A => self.a = self.rol(self.a),
            0x26 => modify!(rol, zero_page),
            0x36 => modify!(rol, zero_page_x),
            0x2E => modify!(rol, absolute),
            0x3E => modify!(rol, absolute_x_always),
            0x6A => self.a = self.ror(self.a),
            0x66 => modify!(ror, zero_page),
            0x76 => modify!(ror, zero_page_x),
            0x6E => modify!(ror, absolute),
            0x7E => modify!(ror, absolute_x_always),
            0xE6 => modify!(inc, zero_page),
            0xF6 => modify!(inc, zero_page_x),
            0xEE => modify!(inc, absolute),
            0xFE => modify!(inc, absolute_x_always),
            0xC6 => modify!(dec, zero_page),
            0xD6 => modify!(dec, zero_page_x),
            0xCE => modify!(dec, absolute),
            0xDE => modify!(dec, absolute_x_always),

            0xE8 => set!(x, self.x.wrapping_add(1)),
            0xCA => set!(x, self.x.wrapping_sub(1)),
            0xC8 => set!(y, self.y.wrapping_add(1)),
            0x88 => set!(y, self.y.wrapping_sub(1)),
            0xAA => set!(x, self.a),
            0xA8 => set!(y, self.a),
            0x8A => set!(a, self.x),
            0x98 => set!(a, self.y),
            0xBA => set!(x, self.s),
            0x9A => self.s = self.x,

            0x18 => self.p &= !C,
            0x38 => self.p |= C,
            0x58 => {
                self.p &= !I;
                return Ok(Step {
                    cycles,
                    irq_held: masked_before,
                });
            }
            0x78 => {
                self.p |= I;
                return Ok(Step {
                    cycles,
                    irq_held: masked_before,
                });
            }
            0xD8 => self.p &= !D,
            0xF8 => self.p |= D,
            0xB8 => self.p &= !V,
            0xEA => {}

            0x90 => branch!(self.p & C == 0),
            0xB0 => branch!(self.p & C != 0),
            0xD0 => branch!(self.p & Z == 0),
            0xF0 => branch!(self.p & Z != 0),
            0x10 => branch!(self.p & N == 0),
            0x30 => branch!(self.p & N != 0),
            0x50 => branch!(self.p & V == 0),
            0x70 => branch!(self.p & V != 0),

            0x48 => self.push(bus, self.a),
            0x08 => self.push(bus, self.p | B | U),
            0x68 => set!(a, self.pull(bus)),
            0x28 => {
                self.p = self.pull(bus) & !B | U;
                return Ok(Step {
                    cycles,
                    irq_held: masked_before,
                });
            }

            0x4C => self.pc = self.fetch_word(bus),
            0x6C => {
                let pointer = self.fetch_word(bus);
                let low = bus.read(pointer);
                // The upper byte is read from the same page: this is the known NMOS bug.
                let high = bus.read(uncorrected(pointer, pointer.wrapping_add(1)));
                self.pc = u16::from_le_bytes([low, high]);
            }
            0x20 => {
                let low = self.fetch(bus);
                self.push_word(bus, self.pc);
                let high = self.fetch(bus);
                self.pc = u16::from_le_bytes([low, high]);
            }
            0x60 => self.pc = self.pull_word(bus).wrapping_add(1),
            0x40 => {
                self.p = self.pull(bus) & !B | U;
                self.pc = self.pull_word(bus);
            }
            0x00 => {
                self.pc = self.pc.wrapping_add(1);
                self.interrupt(bus, 0xFFFE, B);
            }
            _ => {
                self.pc = start;
                return Err(UnofficialOpcode { pc: start, opcode });
            }
        }
        Ok(Step {
            cycles,
            irq_held: self.irq_masked(),
        })
    }

    fn fetch<M: Bus>(&mut self, bus: &mut M) -> u8 {
        let value = bus.read(self.pc);
        self.pc = self.pc.wrapping_add(1);
        value
    }

    fn fetch_word<M: Bus>(&mut self, bus: &mut M) -> u16 {
        let low = self.fetch(bus);
        u16::from_le_bytes([low, self.fetch(bus)])
    }

    fn push<M: Bus>(&mut self, bus: &mut M, value: u8) {
        bus.write(0x100 | u16::from(self.s), value);
        self.s = self.s.wrapping_sub(1);
    }

    fn push_word<M: Bus>(&mut self, bus: &mut M, value: u16) {
        let [low, high] = value.to_le_bytes();
        self.push(bus, high);
        self.push(bus, low);
    }

    fn pull<M: Bus>(&mut self, bus: &mut M) -> u8 {
        self.s = self.s.wrapping_add(1);
        bus.read(0x100 | u16::from(self.s))
    }

    fn pull_word<M: Bus>(&mut self, bus: &mut M) -> u16 {
        let low = self.pull(bus);
        u16::from_le_bytes([low, self.pull(bus)])
    }

    fn zero_page<M: Bus>(&mut self, bus: &mut M) -> u16 {
        u16::from(self.fetch(bus))
    }

    fn zero_page_x<M: Bus>(&mut self, bus: &mut M) -> u16 {
        u16::from(self.fetch(bus).wrapping_add(self.x))
    }

    fn zero_page_y<M: Bus>(&mut self, bus: &mut M) -> u16 {
        u16::from(self.fetch(bus).wrapping_add(self.y))
    }

    fn absolute<M: Bus>(&mut self, bus: &mut M) -> u16 {
        self.fetch_word(bus)
    }

    fn absolute_x<M: Bus>(&mut self, bus: &mut M) -> (u16, bool) {
        let base = self.fetch_word(bus);
        indexed(bus, base, self.x)
    }

    fn absolute_y<M: Bus>(&mut self, bus: &mut M) -> (u16, bool) {
        let base = self.fetch_word(bus);
        indexed(bus, base, self.y)
    }

    fn indirect_y<M: Bus>(&mut self, bus: &mut M) -> (u16, bool) {
        let base = self.pointer(bus);
        indexed(bus, base, self.y)
    }

    fn absolute_x_always<M: Bus>(&mut self, bus: &mut M) -> u16 {
        let base = self.fetch_word(bus);
        indexed_always(bus, base, self.x)
    }

    fn absolute_y_always<M: Bus>(&mut self, bus: &mut M) -> u16 {
        let base = self.fetch_word(bus);
        indexed_always(bus, base, self.y)
    }

    fn indirect_y_always<M: Bus>(&mut self, bus: &mut M) -> u16 {
        let base = self.pointer(bus);
        indexed_always(bus, base, self.y)
    }

    fn indirect_x<M: Bus>(&mut self, bus: &mut M) -> u16 {
        let at = self.fetch(bus).wrapping_add(self.x);
        zero_page_word(bus, at)
    }

    fn pointer<M: Bus>(&mut self, bus: &mut M) -> u16 {
        let at = self.fetch(bus);
        zero_page_word(bus, at)
    }

    fn set_flag(&mut self, mask: u8, on: bool) {
        self.p = if on { self.p | mask } else { self.p & !mask };
    }

    fn set_nz(&mut self, value: u8) {
        self.p = self.p & !(N | Z) | value & N | if value == 0 { Z } else { 0 };
    }

    fn lda(&mut self, value: u8) {
        self.a = value;
        self.set_nz(value);
    }

    fn ldx(&mut self, value: u8) {
        self.x = value;
        self.set_nz(value);
    }

    fn ldy(&mut self, value: u8) {
        self.y = value;
        self.set_nz(value);
    }

    fn and(&mut self, value: u8) {
        self.lda(self.a & value);
    }

    fn ora(&mut self, value: u8) {
        self.lda(self.a | value);
    }

    fn eor(&mut self, value: u8) {
        self.lda(self.a ^ value);
    }

    fn bit(&mut self, value: u8) {
        self.set_nz(self.a & value);
        self.p = self.p & !(N | V) | value & (N | V);
    }

    fn compare(&mut self, register: u8, value: u8) {
        self.set_flag(C, register >= value);
        self.set_nz(register.wrapping_sub(value));
    }

    fn cmp(&mut self, value: u8) {
        self.compare(self.a, value);
    }

    fn cpx(&mut self, value: u8) {
        self.compare(self.x, value);
    }

    fn cpy(&mut self, value: u8) {
        self.compare(self.y, value);
    }

    fn adc(&mut self, value: u8) {
        if self.p & D != 0 {
            return self.adc_decimal(value);
        }
        let sum = u16::from(self.a) + u16::from(value) + u16::from(self.p & C);
        let result = sum as u8;
        self.set_flag(C, sum > 0xFF);
        self.set_flag(V, (self.a ^ result) & (value ^ result) & 0x80 != 0);
        self.lda(result);
    }

    fn sbc(&mut self, value: u8) {
        if self.p & D != 0 {
            return self.sbc_decimal(value);
        }
        self.adc(!value);
    }

    /// Z comes from the binary sum. N and V come from the sum before the upper digit is corrected. Programs should not
    /// use these flags, but the NMOS processor gives them, and the external tests check them.
    fn adc_decimal(&mut self, value: u8) {
        let carry = u16::from(self.p & C);
        let (a, b) = (u16::from(self.a), u16::from(value));
        let mut low = (a & 0x0F) + (b & 0x0F) + carry;
        if low >= 0x0A {
            low = ((low + 0x06) & 0x0F) + 0x10;
        }
        let mut sum = (a & 0xF0) + (b & 0xF0) + low;
        self.set_flag(Z, (a + b + carry) & 0xFF == 0);
        self.set_flag(N, sum & 0x80 != 0);
        self.set_flag(V, (a ^ sum) & (b ^ sum) & 0x80 != 0);
        if sum >= 0xA0 {
            sum += 0x60;
        }
        self.set_flag(C, sum > 0xFF);
        self.a = sum as u8;
    }

    /// All flags come from the binary subtraction.
    fn sbc_decimal(&mut self, value: u8) {
        let borrow = i16::from(self.p & C) - 1;
        let (a, b) = (i16::from(self.a), i16::from(value));
        let mut low = (a & 0x0F) - (b & 0x0F) + borrow;
        if low < 0 {
            low = ((low - 0x06) & 0x0F) - 0x10;
        }
        let mut result = (a & 0xF0) - (b & 0xF0) + low;
        if result < 0 {
            result -= 0x60;
        }
        let binary = a - b + borrow;
        self.set_flag(C, binary >= 0);
        self.set_flag(V, (a ^ b) & (a ^ binary) & 0x80 != 0);
        self.set_nz(binary as u8);
        self.a = result as u8;
    }

    fn asl(&mut self, value: u8) -> u8 {
        self.shifted(value << 1, value & 0x80 != 0)
    }

    fn lsr(&mut self, value: u8) -> u8 {
        self.shifted(value >> 1, value & 0x01 != 0)
    }

    fn rol(&mut self, value: u8) -> u8 {
        self.shifted(value << 1 | self.p & C, value & 0x80 != 0)
    }

    fn ror(&mut self, value: u8) -> u8 {
        self.shifted(value >> 1 | (self.p & C) << 7, value & 0x01 != 0)
    }

    fn shifted(&mut self, result: u8, carry: bool) -> u8 {
        self.set_flag(C, carry);
        self.set_nz(result);
        result
    }

    fn inc(&mut self, value: u8) -> u8 {
        let result = value.wrapping_add(1);
        self.set_nz(result);
        result
    }

    fn dec(&mut self, value: u8) -> u8 {
        let result = value.wrapping_sub(1);
        self.set_nz(result);
        result
    }
}

fn read_vector<M: Bus>(bus: &mut M, addr: u16) -> u16 {
    let low = bus.read(addr);
    u16::from_le_bytes([low, bus.read(addr + 1)])
}

fn zero_page_word<M: Bus>(bus: &mut M, at: u8) -> u16 {
    let low = bus.read(u16::from(at));
    u16::from_le_bytes([low, bus.read(u16::from(at.wrapping_add(1)))])
}

/// Address of a read, and whether it left the page of its base.
fn indexed<M: Bus>(bus: &mut M, base: u16, index: u8) -> (u16, bool) {
    let target = base.wrapping_add(u16::from(index));
    let crossed = !same_page(base, target);
    if crossed {
        bus.read(uncorrected(base, target));
    }
    (target, crossed)
}

/// Address of a write, which always makes the read at the uncorrected address.
fn indexed_always<M: Bus>(bus: &mut M, base: u16, index: u8) -> u16 {
    let target = base.wrapping_add(u16::from(index));
    bus.read(uncorrected(base, target));
    target
}
