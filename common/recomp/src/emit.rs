//! Turns a region into one native function with Cranelift.
//!
//! Inside the function, each 6502 register and flag is a 32-bit value. The flags N and Z are kept as the result that
//! sets them, so nothing computes them until a branch or the end of the function needs them. The time left and the
//! number of instructions share one value: cycles in the upper half, instructions counted down in the lower half. One
//! subtraction then counts both.
//!
//! | 6502 | Native value |
//! |---|---|
//! | A, X, Y, S | The byte, with zeros above |
//! | N | Any value whose bit 7 is N |
//! | Z | Any value that is 0 when Z is set |
//! | C | 0 or 1 |
//! | V | Any value whose bit 7 is V |
//! | I, D | Bits of `Context::p`, read only by the few instructions that need them |
//!
//! Native code reads the RAM and the read-only memory directly, and writes to the RAM directly. Everything else calls
//! the runtime, with the time at the start of the instruction: the screen and the sound are then brought up to that
//! moment.
//!
//! Wiki: *Native-Code*.

use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::offset_of;

use cartshard_cpu65::{Cpu, Mode, Op, flag};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{
    AbiParam, Block as Label, BlockArg, InstBuilder, JumpTableData, MemFlagsData, SigRef, Type,
    Value, types,
};
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Switch, Variable};
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{Module, default_libcall_names};

use crate::region::{Block, Condition, End, Region, Step};
use crate::{CHIP, Hardware, Memory, RAM, Ran, WINDOW, check_windows};

const INT: Type = types::I32;
const MASK: u32 = flag::I as u32;

/// Everything native code can reach.
#[repr(C)]
pub struct Context {
    a: u32,
    x: u32,
    y: u32,
    s: u32,
    /// Bit 7 is N.
    n: u32,
    /// Zero when Z is set.
    z: u32,
    c: u32,
    /// Bit 7 is V.
    v: u32,
    /// The bits of the status register that no variable holds: I and D.
    p: u32,
    /// Whether the last instruction holds an interrupt back: 0, 1, or `BY_MASK`.
    held: u32,
    pc: u32,
    left: u32,
    /// Cycles left at the start of the whole run.
    budget: u32,
    windows: [u32; 8],
    ram: *mut u8,
    rom: *const u8,
    rom_size: usize,
    hardware: *mut c_void,
    read: unsafe extern "C" fn(*mut Context, u32, u32, u32) -> u32,
    write: unsafe extern "C" fn(*mut Context, u32, u32, u32, u32) -> u32,
}

/// Added to the base of an access whose useless read happens even when the index stays in the page.
const ALWAYS: u32 = 0x10000;

/// The half of `Context::left` that counts the instructions. It starts full and goes down. The other half ends a run
/// long before it is empty, because no instruction takes less than two cycles.
const COUNT: u32 = 0xFFFF;
/// Added to the time left, which stays above zero when the last instruction goes past the end. No instruction takes as
/// long.
const MARGIN: u32 = 16;
/// For `Context::held`: the interrupt mask alone decides, as after most instructions.
const BY_MASK: u32 = 2;

impl Context {
    /// Copies the registers. `time` is the length of the whole run, and `used` what is already gone.
    pub fn new<H: Hardware>(
        cpu: &Cpu,
        memory: &mut Memory,
        hardware: &mut H,
        time: u32,
        used: u32,
    ) -> Self {
        let budget = time + MARGIN;
        Self {
            a: cpu.a.into(),
            x: cpu.x.into(),
            y: cpu.y.into(),
            s: cpu.s.into(),
            n: (cpu.p & flag::N).into(),
            z: (!cpu.p & flag::Z).into(),
            c: (cpu.p & flag::C).into(),
            v: u32::from(cpu.p & flag::V) << 1,
            p: (cpu.p & (flag::I | flag::D)).into(),
            held: BY_MASK,
            pc: cpu.pc.into(),
            left: (budget - used) << 16 | COUNT,
            budget,
            windows: memory.windows,
            ram: memory.ram.as_mut_ptr(),
            rom: memory.rom.as_ptr(),
            rom_size: memory.rom.len(),
            hardware: std::ptr::from_mut(hardware).cast(),
            read: read_bus::<H>,
            write: write_bus::<H>,
        }
    }

    /// Copies everything back. The flags take their usual form only here.
    pub fn store(&self, cpu: &mut Cpu, memory: &mut Memory) {
        memory.windows = self.windows;
        let set = |on: bool, mask: u8| if on { mask } else { 0 };
        *cpu = Cpu {
            a: self.a as u8,
            x: self.x as u8,
            y: self.y as u8,
            s: self.s as u8,
            p: self.p as u8
                | flag::U
                | set(self.n & 0x80 != 0, flag::N)
                | set(self.z == 0, flag::Z)
                | set(self.c != 0, flag::C)
                | set(self.v & 0x80 != 0, flag::V),
            pc: self.pc as u16,
        };
    }

    /// Whether the last instruction decided about interrupts by itself.
    pub fn irq_held(&self) -> Option<bool> {
        (self.held != BY_MASK).then_some(self.held != 0)
    }

    /// Cycles since the start of the run, from the value that native code keeps.
    fn elapsed(&self, left: u32) -> u32 {
        self.budget - (left >> 16)
    }
}

impl Context {
    /// # Safety
    /// The context must be the one given to the function that calls, made for the same `H`.
    unsafe fn read_byte<H: Hardware>(&mut self, addr: u32, left: u32) -> u8 {
        let elapsed = self.elapsed(left);
        // SAFETY: the hardware is a separate object that nothing else uses during the call.
        let hardware = unsafe { &mut *self.hardware.cast::<H>() };
        let addr = addr as u16;
        match addr {
            // SAFETY: the offset is inside the RAM.
            0..=0x1FFF => unsafe { *self.ram.add(usize::from(addr) % RAM) },
            0x2000..=0x5FFF => hardware.read(addr, elapsed),
            _ => {
                let start = self.windows[usize::from(addr) / WINDOW] as usize;
                // SAFETY: each window was checked: all of it is inside the read-only memory.
                let value = unsafe { *self.rom.add(start + usize::from(addr) % WINDOW) };
                if addr == CHIP {
                    hardware.read_chip(value)
                } else {
                    value
                }
            }
        }
    }

    /// The processor adds the index to the lower byte first, and reads there before the upper byte is right.
    ///
    /// # Safety
    /// Same as [`Context::read_byte`].
    unsafe fn useless_read<H: Hardware>(&mut self, base: u32, addr: u32, left: u32) {
        if base & ALWAYS != 0 || (base ^ addr) & 0xFF00 != 0 {
            // SAFETY: given by the caller.
            unsafe { self.read_byte::<H>(base & 0xFF00 | addr & 0xFF, left) };
        }
    }
}

/// Called by native code for a read that may have an effect. `base` is the address before the index was added.
///
/// # Safety
/// Same as [`Context::read_byte`].
unsafe extern "C" fn read_bus<H: Hardware>(
    context: *mut Context,
    base: u32,
    addr: u32,
    left: u32,
) -> u32 {
    // SAFETY: the context is alive, and native code does not use it during the call.
    let context = unsafe { &mut *context };
    // SAFETY: given by the caller.
    unsafe {
        context.useless_read::<H>(base, addr, left);
        context.read_byte::<H>(addr, left).into()
    }
}

/// Called by native code for a write outside the RAM. Returns 1 when other banks are visible after it.
///
/// # Safety
/// Same as [`Context::read_byte`].
unsafe extern "C" fn write_bus<H: Hardware>(
    context: *mut Context,
    base: u32,
    addr: u32,
    value: u32,
    left: u32,
) -> u32 {
    // SAFETY: the context is alive, and native code does not use it during the call.
    let context = unsafe { &mut *context };
    // SAFETY: given by the caller.
    unsafe { context.useless_read::<H>(base, addr, left) };
    let elapsed = context.elapsed(left);
    // SAFETY: the hardware is a separate object that nothing else uses during the call.
    let hardware = unsafe { &mut *context.hardware.cast::<H>() };
    let (addr, value) = (addr as u16, value as u8);
    match addr {
        ..CHIP => hardware.write(addr, value, elapsed),
        _ => {
            let windows = hardware.write_cartridge(addr, value);
            check_windows(&windows, context.rom_size);
            let moved = windows != context.windows;
            context.windows = windows;
            return moved.into();
        }
    }
    0
}

/// What native code needs from a decimal operation: the result in bits 0 to 7, C in bit 8, N in bit 15, V in bit 31,
/// and zero in bits 16 to 23 when Z is set.
fn decimal_result(result: u32, carry: bool, n: u32, z: u32, v: u32) -> u32 {
    result & 0xFF | u32::from(carry) << 8 | (n & 0x80) << 8 | (z & 0xFF) << 16 | (v & 0x80) << 24
}

/// `ADC` in decimal mode. Z comes from the binary sum, N and V from the sum before the upper digit is corrected.
extern "C" fn add_decimal(a: u32, value: u32, carry: u32) -> u32 {
    let digits = (a & 0x0F) + (value & 0x0F) + carry;
    let low = if digits > 9 {
        0x10 | (digits + 6) & 0x0F
    } else {
        digits
    };
    let sum = (a & 0xF0) + (value & 0xF0) + low;
    let result = if sum > 0x9F { sum + 0x60 } else { sum };
    let v = (a ^ sum) & (value ^ sum);
    decimal_result(result, result > 0xFF, sum, a + value + carry, v)
}

/// `SBC` in decimal mode. All flags come from the binary subtraction.
extern "C" fn subtract_decimal(a: u32, value: u32, carry: u32) -> u32 {
    let borrow = 1 - carry;
    let binary = a.wrapping_sub(value).wrapping_sub(borrow);
    let is_borrowed = |a: u32, value: u32| a < value + borrow;
    let mut low = (a & 0x0F).wrapping_sub(value & 0x0F).wrapping_sub(borrow);
    if is_borrowed(a & 0x0F, value & 0x0F) {
        low = (low.wrapping_sub(6) & 0x0F).wrapping_sub(0x10);
    }
    let mut result = (a & 0xF0).wrapping_sub(value & 0xF0).wrapping_add(low);
    if is_borrowed(a, value) {
        result = result.wrapping_sub(0x60);
    }
    let v = (a ^ value) & (a ^ binary);
    decimal_result(result, !is_borrowed(a, value), binary, binary, v)
}

/// A region in native code. The number chooses the block where it starts.
type Function = unsafe extern "C" fn(*mut Context, u32);

/// A place where native code can start.
#[derive(Clone, Copy)]
pub struct Start {
    function: Function,
    index: u32,
}

impl Start {
    /// # Safety
    /// The emitter that made it must still exist. The context must describe live memory whose windows all fit in
    /// the read-only memory, with the windows of group 0 where they were during the compilation.
    pub unsafe fn call(self, context: &mut Context) -> Ran {
        let before = context.left;
        // SAFETY: given by the caller.
        unsafe { (self.function)(context, self.index) };
        Ran {
            cycles: (before >> 16) - (context.left >> 16),
            instructions: (before & COUNT) - (context.left & COUNT),
            irq_held: context.irq_held().unwrap_or(context.p & MASK != 0),
            wait: None,
        }
    }
}

/// The place in RAM of the code itself, as offsets. The end can be past the end of the RAM: the rest is then at its
/// start.
#[derive(Clone, Copy)]
pub struct Own {
    pub start: u16,
    pub size: u16,
}

/// Owns the memory of native code. Cranelift writes it first and makes it executable after, so it is never both.
pub struct Emitter {
    /// Always present until the emitter is dropped.
    module: Option<JITModule>,
    builder: FunctionBuilderContext,
}

impl Drop for Emitter {
    fn drop(&mut self) {
        if let Some(module) = self.module.take() {
            // SAFETY: the emitter belongs to a recompiler, or to a thread that ends after its recompiler. Only that
            // recompiler calls the entries, so no native function is running and none can start.
            unsafe { module.free_memory() };
        }
    }
}

impl Emitter {
    pub fn new() -> Self {
        let mut flags = settings::builder();
        for (name, value) in [
            ("opt_level", "speed"),
            ("use_colocated_libcalls", "false"),
            ("is_pic", "false"),
        ] {
            flags.set(name, value).expect("the setting exists");
        }
        let isa = cranelift_native::builder()
            .and_then(|builder| {
                builder
                    .finish(settings::Flags::new(flags))
                    .map_err(|_| "unknown processor")
            })
            .expect("Cranelift supports x86-64");
        let module = JITModule::new(JITBuilder::with_isa(isa, default_libcall_names()));
        Self {
            module: Some(module),
            builder: FunctionBuilderContext::new(),
        }
    }

    /// Returns one start per block. `fixed` gives the start of a window that never changes. Exact code looks at the
    /// time after each instruction instead of once per block, and each of its blocks holds one instruction.
    pub fn compile(
        &mut self,
        region: &Region,
        exact: bool,
        can_move: bool,
        own: Option<Own>,
        fixed: &dyn Fn(usize) -> Option<u32>,
    ) -> Vec<Start> {
        let module = self.module.as_mut().expect("the emitter was not dropped");
        let pointer = module.target_config().pointer_type();
        let mut context = module.make_context();
        context
            .func
            .signature
            .params
            .extend([AbiParam::new(pointer), AbiParam::new(INT)]);
        let signature = |parameters: usize| {
            let mut signature = module.make_signature();
            signature.params.push(AbiParam::new(pointer));
            signature
                .params
                .extend(vec![AbiParam::new(INT); parameters]);
            signature.returns.push(AbiParam::new(INT));
            signature
        };
        let (read, write) = (signature(3), signature(4));
        let mut decimal = signature(3);
        decimal.params.remove(0);

        let mut b = FunctionBuilder::new(&mut context.func, &mut self.builder);
        let (read, write) = (b.import_signature(read), b.import_signature(write));
        let decimal = b.import_signature(decimal);
        let mut translator = Translator::new(
            &mut b,
            region,
            exact,
            fixed,
            pointer,
            [read, write, decimal],
        );
        translator.can_move = can_move;
        translator.own = own;
        translator.translate(region);
        b.seal_all_blocks();
        b.finalize(module.target_config());

        let id = module
            .declare_anonymous_function(&context.func.signature)
            .expect("a valid signature");
        module
            .define_function(id, &mut context)
            .expect("the translator makes valid code");
        module
            .finalize_definitions()
            .expect("the system gives memory for native code");
        let code = module.get_finalized_function(id);
        // SAFETY: Cranelift made this code with the signature of `Function` and the calling convention of the system.
        let function = unsafe { std::mem::transmute::<*const u8, Function>(code) };
        (0..region.blocks.len() as u32)
            .map(|index| Start { function, index })
            .collect()
    }
}

/// The 6502 state inside a native function. Exact code reads it from the context before each instruction and writes
/// back what changed, so its many starts cost little to compile.
#[derive(Clone, Copy)]
struct State {
    a: Variable,
    x: Variable,
    y: Variable,
    s: Variable,
    n: Variable,
    z: Variable,
    c: Variable,
    v: Variable,
    left: Variable,
}

/// An access that the runtime may have to make.
#[derive(Clone, Copy)]
struct Access {
    addr: Value,
    /// The address before the index was added.
    base: Value,
    /// The useless read of an indexed access happens even when the index stays in the page.
    always: bool,
}

/// Where a memory access goes.
#[derive(Clone, Copy)]
enum Place {
    /// Offset in RAM.
    Ram(Value),
    /// Offset in read-only memory.
    Rom(Value),
    /// Something that the runtime must do.
    Bus(Access),
    /// Known only while the program runs.
    Any(Access),
}

/// The page after the chip. A read from a base below may have an effect.
const PLAIN: u16 = CHIP + 0x100;

/// Writes one region, block after block.
struct Translator<'a, 'f> {
    b: &'a mut FunctionBuilder<'f>,
    exact: bool,
    /// Whether a bank change can replace this code.
    can_move: bool,
    own: Option<Own>,
    /// Not zero when the present instruction changed the banks or the code itself.
    moved: Option<Value>,
    fixed: &'a dyn Fn(usize) -> Option<u32>,
    pointer: Type,
    read: SigRef,
    write: SigRef,
    decimal: SigRef,
    context: Value,
    ram: Value,
    rom: Value,
    state: State,
    labels: HashMap<u16, Label>,
    /// Leaves the function. Its parameters are the address and the time left.
    exit: Label,
    /// Time and instructions of this block not yet taken from `left`.
    pending: u32,
    /// Registers that this block changed.
    changed: Vec<Variable>,
}

impl State {
    fn places(self) -> [(Variable, usize); 9] {
        [
            (self.a, offset_of!(Context, a)),
            (self.x, offset_of!(Context, x)),
            (self.y, offset_of!(Context, y)),
            (self.s, offset_of!(Context, s)),
            (self.n, offset_of!(Context, n)),
            (self.z, offset_of!(Context, z)),
            (self.c, offset_of!(Context, c)),
            (self.v, offset_of!(Context, v)),
            (self.left, offset_of!(Context, left)),
        ]
    }
}

impl<'a, 'f> Translator<'a, 'f> {
    fn new(
        b: &'a mut FunctionBuilder<'f>,
        region: &Region,
        exact: bool,
        fixed: &'a dyn Fn(usize) -> Option<u32>,
        pointer: Type,
        [read, write, decimal]: [SigRef; 3],
    ) -> Self {
        let start = b.create_block();
        b.append_block_params_for_function_params(start);
        b.switch_to_block(start);
        let (context, index) = (b.block_params(start)[0], b.block_params(start)[1]);
        let mut state = |offset: usize| {
            let variable = b.declare_var(INT);
            let value = b
                .ins()
                .load(INT, MemFlagsData::trusted(), context, offset as i32);
            b.def_var(variable, value);
            variable
        };
        let state = State {
            a: state(offset_of!(Context, a)),
            x: state(offset_of!(Context, x)),
            y: state(offset_of!(Context, y)),
            s: state(offset_of!(Context, s)),
            n: state(offset_of!(Context, n)),
            z: state(offset_of!(Context, z)),
            c: state(offset_of!(Context, c)),
            v: state(offset_of!(Context, v)),
            left: state(offset_of!(Context, left)),
        };
        let ram = b.ins().load(
            pointer,
            MemFlagsData::trusted(),
            context,
            offset_of!(Context, ram) as i32,
        );
        let rom = b.ins().load(
            pointer,
            MemFlagsData::trusted(),
            context,
            offset_of!(Context, rom) as i32,
        );

        let blocks: Vec<Label> = region.blocks.iter().map(|_| b.create_block()).collect();
        let exit = b.create_block();
        b.append_block_param(exit, INT);
        b.append_block_param(exit, INT);
        b.set_cold_block(exit);
        let mut call = |label: Label| b.func.dfg.block_call(label, &[]);
        // The index is always valid. The default still needs a call of its own, because Cranelift completes each one.
        let default = call(blocks[0]);
        let table: Vec<_> = blocks.iter().map(|&label| call(label)).collect();
        let table = b.create_jump_table(JumpTableData::new(default, &table));
        b.ins().br_table(index, table);

        let labels = region
            .blocks
            .iter()
            .map(|block| block.pc)
            .zip(blocks)
            .collect();
        Self {
            b,
            exact,
            can_move: false,
            own: None,
            moved: None,
            fixed,
            pointer,
            read,
            write,
            decimal,
            context,
            ram,
            rom,
            state,
            labels,
            exit,
            pending: 0,
            changed: Vec::new(),
        }
    }

    fn translate(mut self, region: &Region) {
        for (block, returns) in region.blocks.iter().zip(&region.returns) {
            self.block(block, returns);
        }
        self.b.switch_to_block(self.exit);
        let (pc, left) = (
            self.b.block_params(self.exit)[0],
            self.b.block_params(self.exit)[1],
        );
        if !self.exact {
            for (variable, offset) in self.state.places() {
                let value = self.b.use_var(variable);
                self.store_context(value, offset);
            }
        }
        self.store_context(pc, offset_of!(Context, pc));
        self.store_context(left, offset_of!(Context, left));
        self.b.ins().return_(&[]);
    }

    fn store_context(&mut self, value: Value, offset: usize) {
        self.b
            .ins()
            .store(MemFlagsData::trusted(), value, self.context, offset as i32);
    }

    fn block(&mut self, block: &Block, returns: &[u16]) {
        self.b.switch_to_block(self.labels[&block.pc]);
        self.pending = 0;
        self.moved = None;
        self.changed.clear();
        if self.exact {
            for (variable, offset) in self.state.places() {
                let value = self.load_context(offset);
                self.b.def_var(variable, value);
            }
        } else {
            // Leave when the block might reach the end of the time.
            let left = self.b.use_var(self.state.left);
            let late = self.is_below(left, block.max_cycles + 1);
            self.exit_if(late, block.pc);
        }
        for step in &block.steps {
            self.step(step);
            self.pending += (step.cycles << 16) + 1;
            if !self.exact
                && let Some(moved) = self.moved.take()
            {
                self.exit_if(moved, step.pc.wrapping_add(step.mode.size()));
            }
        }
        // A pointer in the hardware area is read at the start of the instruction.
        let target = if let End::Indirect { pointer } = block.end {
            self.pointed(pointer)
        } else {
            self.int(0)
        };
        if block.end_cycles > 0 {
            self.pending += (block.end_cycles << 16) + 1;
        }
        self.end(block, returns, target);
    }

    /// Whether less than this many cycles are left.
    fn is_below(&mut self, left: Value, cycles: u32) -> Value {
        let least = i64::from((cycles + MARGIN) << 16);
        self.b
            .ins()
            .icmp_imm_u(IntCC::UnsignedLessThan, left, least)
    }

    fn define(&mut self, register: Variable, value: Value) {
        self.b.def_var(register, value);
        if !self.changed.contains(&register) {
            self.changed.push(register);
        }
    }

    /// Exact code keeps nothing in variables between two instructions.
    fn store_changes(&mut self) {
        for (variable, offset) in self.state.places() {
            if self.exact && self.changed.contains(&variable) {
                let value = self.b.use_var(variable);
                self.store_context(value, offset);
            }
        }
    }

    fn pointed(&mut self, pointer: u16) -> Value {
        // The upper byte is read from the same page: this is the known NMOS bug.
        let second = pointer & 0xFF00 | pointer.wrapping_add(1) & 0x00FF;
        let [low, high] = [pointer, second].map(|addr| {
            let place = self.known(addr);
            self.load(place)
        });
        let high = self.b.ins().ishl_imm_u(high, 8);
        self.b.ins().bor(low, high)
    }

    /// `target` is where an indirect jump goes.
    fn end(&mut self, block: &Block, returns: &[u16], target: Value) {
        let left = self.left();
        self.define(self.state.left, left);
        self.pending = 0;
        match block.end {
            End::Continue(pc) if self.exact => {
                self.store_changes();
                let mut over = self.is_below(left, 1);
                if let Some(moved) = self.moved.take() {
                    over = self.b.ins().uextend(INT, over);
                    over = self.b.ins().bor(over, moved);
                }
                self.exit_if(over, pc);
                if let Some(&label) = self.labels.get(&pc) {
                    self.b.ins().jump(label, &[]);
                } else {
                    let pc = self.int(pc);
                    self.leave(pc);
                }
            }
            End::Continue(pc) | End::Jump(pc) => self.go(pc),
            End::Interpret(pc) => {
                let pc = self.int(pc);
                self.leave(pc);
            }
            End::Mask { op, next } => self.mask(op, next),
            End::Branch {
                condition,
                wanted,
                taken,
                next,
                extra,
            } => {
                let on = match condition {
                    Condition::Negative => self.bit_7(self.state.n),
                    Condition::Overflow => self.bit_7(self.state.v),
                    Condition::Carry => self.b.use_var(self.state.c),
                    Condition::Zero => {
                        let z = self.b.use_var(self.state.z);
                        self.b.ins().icmp_imm_u(IntCC::Equal, z, 0)
                    }
                };
                let (yes, no) = (self.b.create_block(), self.b.create_block());
                let (when_on, when_off) = if wanted { (yes, no) } else { (no, yes) };
                self.b.ins().brif(on, when_on, &[], when_off, &[]);
                self.b.switch_to_block(yes);
                let after = self.b.ins().iadd_imm_s(left, -i64::from(extra << 16));
                self.define(self.state.left, after);
                self.go(taken);
                self.b.switch_to_block(no);
                self.define(self.state.left, left);
                self.go(next);
            }
            End::Call { target, back } => {
                self.push_word(back.wrapping_sub(1));
                if self.own.is_some() {
                    // The processor reads the upper byte of the target after its two pushes, which can write over it.
                    let place = self.known(back.wrapping_sub(1));
                    let high = self.load(place);
                    let high = self.b.ins().ishl_imm_u(high, 8);
                    let target = self.b.ins().bor_imm_u(high, i64::from(target & 0xFF));
                    self.leave(target);
                } else {
                    self.go(target);
                }
            }
            End::Return => {
                let pc = self.pull_word();
                let pc = self.b.ins().iadd_imm_s(pc, 1);
                let pc = self.b.ins().band_imm_u(pc, 0xFFFF);
                let elsewhere = self.b.create_block();
                let mut switch = Switch::new();
                for back in returns {
                    switch.set_entry(u128::from(*back), self.labels[back]);
                }
                switch.emit(self.b, pc, elsewhere);
                self.b.switch_to_block(elsewhere);
                self.leave(pc);
            }
            End::Indirect { .. } => {
                self.leave(target);
            }
        }
    }

    /// Executes an instruction that touches the interrupt mask, then leaves.
    fn mask(&mut self, op: Op, next: u16) {
        let p = self.load_context(offset_of!(Context, p));
        let masked = self.b.ins().band_imm_u(p, i64::from(MASK));
        let before = self
            .b
            .ins()
            .ushr_imm_u(masked, i64::from(MASK.trailing_zeros()));
        let (p, held, pc) = match op {
            Op::Cli => {
                let p = self.b.ins().band_imm_u(p, i64::from(flag::D));
                (p, before, self.int(next))
            }
            Op::Sei => {
                let p = self.b.ins().bor_imm_u(p, i64::from(MASK));
                (p, before, self.int(next))
            }
            Op::Plp => (self.pull_flags(), before, self.int(next)),
            Op::Rti => {
                let p = self.pull_flags();
                let masked = self.b.ins().band_imm_u(p, i64::from(MASK));
                let held = self
                    .b
                    .ins()
                    .ushr_imm_u(masked, i64::from(MASK.trailing_zeros()));
                let pc = self.pull_word();
                (p, held, pc)
            }
            _ => {
                // The byte after `BRK` is skipped.
                self.push_word(next.wrapping_add(1));
                self.push_flags();
                let [low, high] = [0xFFFE, 0xFFFF].map(|addr| {
                    let place = self.known(addr);
                    self.load(place)
                });
                let high = self.b.ins().ishl_imm_u(high, 8);
                let pc = self.b.ins().bor(low, high);
                let p = self.b.ins().bor_imm_u(p, i64::from(MASK));
                (p, self.int(1), pc)
            }
        };
        self.store_context(p, offset_of!(Context, p));
        self.store_context(held, offset_of!(Context, held));
        self.leave(pc);
    }

    fn push_flags(&mut self) {
        let n = self.bit_7(self.state.n);
        let v = self.bit_7(self.state.v);
        let v = self.b.ins().ushr_imm_u(v, 1);
        let z = self.b.use_var(self.state.z);
        let z = self.b.ins().icmp_imm_u(IntCC::Equal, z, 0);
        let z = self.b.ins().uextend(INT, z);
        let z = self
            .b
            .ins()
            .ishl_imm_u(z, i64::from(flag::Z.trailing_zeros()));
        let c = self.b.use_var(self.state.c);
        let mut p = self.load_context(offset_of!(Context, p));
        for bits in [n, v, z, c] {
            p = self.b.ins().bor(p, bits);
        }
        let p = self.b.ins().bor_imm_u(p, i64::from(flag::B | flag::U));
        self.push(p);
    }

    /// Pulls the status register. Returns the bits that no variable holds.
    fn pull_flags(&mut self) -> Value {
        let state = self.state;
        let p = self.pull();
        self.define(state.n, p);
        let z = self.b.ins().band_imm_u(p, i64::from(flag::Z));
        let z = self.b.ins().bxor_imm_u(z, i64::from(flag::Z));
        self.define(state.z, z);
        let c = self.b.ins().band_imm_u(p, i64::from(flag::C));
        self.define(state.c, c);
        let v = self.b.ins().ishl_imm_u(p, 1);
        self.define(state.v, v);
        self.b.ins().band_imm_u(p, i64::from(flag::I | flag::D))
    }

    // ---- Leaving and moving

    fn int(&mut self, value: u16) -> Value {
        self.b.ins().iconst(INT, i64::from(value))
    }

    /// The time left before the present instruction.
    fn left(&mut self) -> Value {
        let left = self.b.use_var(self.state.left);
        self.b.ins().iadd_imm_s(left, -i64::from(self.pending))
    }

    /// Goes on at a known address: inside the function when a block starts there, otherwise through the exit.
    fn go(&mut self, pc: u16) {
        if let Some(&label) = self.labels.get(&pc)
            && !self.exact
        {
            self.b.ins().jump(label, &[]);
        } else {
            let pc = self.int(pc);
            self.leave(pc);
        }
    }

    /// Ends the function. The caller looks for the code at this address.
    fn leave(&mut self, pc: Value) {
        self.store_changes();
        let left = self.left();
        self.b
            .ins()
            .jump(self.exit, &[BlockArg::Value(pc), BlockArg::Value(left)]);
    }

    /// Leaves before the instruction at `pc`, which has changed nothing yet.
    fn exit_if(&mut self, condition: Value, pc: u16) {
        let (pc, left) = (self.int(pc), self.left());
        let next = self.b.create_block();
        self.b.ins().brif(
            condition,
            self.exit,
            &[BlockArg::Value(pc), BlockArg::Value(left)],
            next,
            &[],
        );
        self.b.switch_to_block(next);
    }

    fn bit_7(&mut self, variable: Variable) -> Value {
        let value = self.b.use_var(variable);
        self.b.ins().band_imm_u(value, 0x80)
    }

    // ---- Memory

    fn at(&mut self, base: Value, offset: Value) -> Value {
        let offset = self.b.ins().uextend(self.pointer, offset);
        self.b.ins().iadd(base, offset)
    }

    fn load_byte(&mut self, base: Value, offset: Value) -> Value {
        let at = self.at(base, offset);
        self.b.ins().uload8(INT, MemFlagsData::trusted(), at, 0)
    }

    fn store_ram(&mut self, offset: Value, value: Value) {
        let at = self.at(self.ram, offset);
        self.b.ins().istore8(MemFlagsData::trusted(), value, at, 0);
        if let Some(own) = self.own {
            let inside = self.b.ins().iadd_imm_s(offset, -i64::from(own.start));
            let inside = self.b.ins().band_imm_u(inside, RAM as i64 - 1);
            let is_own =
                self.b
                    .ins()
                    .icmp_imm_u(IntCC::UnsignedLessThan, inside, i64::from(own.size));
            let is_own = self.b.ins().uextend(INT, is_own);
            self.has_moved(is_own);
        }
    }

    /// Offset in read-only memory of an address that is only known while the program runs.
    fn rom_offset(&mut self, addr: Value) -> Value {
        let window = self
            .b
            .ins()
            .ushr_imm_u(addr, i64::from(WINDOW.trailing_zeros()));
        let window = self.b.ins().uextend(self.pointer, window);
        let window = self.b.ins().ishl_imm_u(window, 2);
        let at = self.b.ins().iadd(self.context, window);
        let start = self.b.ins().load(
            INT,
            MemFlagsData::trusted(),
            at,
            offset_of!(Context, windows) as i32,
        );
        let inside = self.b.ins().band_imm_u(addr, WINDOW as i64 - 1);
        self.b.ins().iadd(start, inside)
    }

    /// The place of an address written in the instruction.
    fn known(&mut self, addr: u16) -> Place {
        let zero = self.int(0);
        self.indexed(addr, zero, 0)
    }

    /// The place of `base + index`, where the index is at most `most`.
    fn indexed(&mut self, base: u16, index: Value, most: u16) -> Place {
        let window = usize::from(base) / WINDOW;
        let last = usize::from(base) + usize::from(most);
        if last < 0x2000 {
            let start = usize::from(base) % RAM;
            let offset = self.b.ins().iadd_imm_s(index, start as i64);
            let wraps = start + usize::from(most) >= RAM;
            return Place::Ram(if wraps {
                self.b.ins().band_imm_u(offset, RAM as i64 - 1)
            } else {
                offset
            });
        }
        if last / WINDOW == window
            && (base >= PLAIN || most == 0 && base > CHIP)
            && let Some(start) = (self.fixed)(window)
        {
            let start = i64::from(start) + (usize::from(base) % WINDOW) as i64;
            return Place::Rom(self.b.ins().iadd_imm_s(index, start));
        }
        let addr = self.b.ins().iadd_imm_s(index, i64::from(base));
        let addr = self.b.ins().band_imm_u(addr, 0xFFFF);
        let is_plain = if most == 0 {
            base > CHIP
        } else {
            base >= PLAIN
        };
        if is_plain && last < 0x10000 {
            return Place::Rom(self.rom_offset(addr));
        }
        let is_bus = !is_plain && base >= 0x2000;
        let access = Access {
            addr,
            base: self.int(base),
            always: false,
        };
        if is_bus {
            Place::Bus(access)
        } else {
            Place::Any(access)
        }
    }

    fn load(&mut self, place: Place) -> Value {
        match place {
            Place::Ram(offset) => self.load_byte(self.ram, offset),
            Place::Rom(offset) => self.load_byte(self.rom, offset),
            Place::Bus(access) => {
                let base = self.base(access);
                let left = self.left();
                let function = self.callback(offset_of!(Context, read));
                let arguments = [self.context, base, access.addr, left];
                let call = self.b.ins().call_indirect(self.read, function, &arguments);
                self.b.inst_results(call)[0]
            }
            Place::Any(access) => {
                let Access { addr, base, .. } = access;
                let [in_ram, not_ram, plain, bus, done] = [(); 5].map(|()| self.b.create_block());
                self.b.append_block_param(done, INT);
                let is_ram = self
                    .b
                    .ins()
                    .icmp_imm_u(IntCC::UnsignedLessThan, addr, 0x2000);
                self.b.ins().brif(is_ram, in_ram, &[], not_ram, &[]);
                self.b.switch_to_block(in_ram);
                let offset = self.b.ins().band_imm_u(addr, RAM as i64 - 1);
                let value = self.load_byte(self.ram, offset);
                self.b.ins().jump(done, &[BlockArg::Value(value)]);
                // An index that leaves the page also causes a useless read in the page of the base, so the base
                // decides. It is never above the address here.
                self.b.switch_to_block(not_ram);
                let is_bus =
                    self.b
                        .ins()
                        .icmp_imm_u(IntCC::UnsignedLessThan, base, i64::from(PLAIN));
                self.b.ins().brif(is_bus, bus, &[], plain, &[]);
                self.b.switch_to_block(plain);
                let offset = self.rom_offset(addr);
                let value = self.load_byte(self.rom, offset);
                self.b.ins().jump(done, &[BlockArg::Value(value)]);
                self.b.set_cold_block(bus);
                self.b.switch_to_block(bus);
                let value = self.load(Place::Bus(access));
                self.b.ins().jump(done, &[BlockArg::Value(value)]);
                self.b.switch_to_block(done);
                self.b.block_params(done)[0]
            }
        }
    }

    fn store(&mut self, place: Place, value: Value) {
        match place {
            Place::Ram(offset) => self.store_ram(offset, value),
            Place::Rom(_) => unreachable!("such a write goes to the bus"),
            Place::Bus(access) => {
                let moved = self.write_bus(access, value);
                self.has_moved(moved);
            }
            Place::Any(access) => {
                let addr = access.addr;
                let [in_ram, bus, done] = [(); 3].map(|()| self.b.create_block());
                self.b.append_block_param(done, INT);
                let is_ram = self
                    .b
                    .ins()
                    .icmp_imm_u(IntCC::UnsignedLessThan, addr, 0x2000);
                self.b.ins().brif(is_ram, in_ram, &[], bus, &[]);
                self.b.switch_to_block(in_ram);
                let offset = self.b.ins().band_imm_u(addr, RAM as i64 - 1);
                let before = self.moved.take();
                self.store_ram(offset, value);
                let moved = match self.moved.take() {
                    Some(moved) => moved,
                    None => self.int(0),
                };
                self.moved = before;
                self.b.ins().jump(done, &[BlockArg::Value(moved)]);
                self.b.switch_to_block(bus);
                let moved = self.write_bus(access, value);
                self.b.ins().jump(done, &[BlockArg::Value(moved)]);
                self.b.switch_to_block(done);
                let moved = self.b.block_params(done)[0];
                self.has_moved(moved);
            }
        }
    }

    fn base(&mut self, access: Access) -> Value {
        if access.always {
            self.b.ins().bor_imm_u(access.base, i64::from(ALWAYS))
        } else {
            access.base
        }
    }

    fn write_bus(&mut self, access: Access, value: Value) -> Value {
        let base = self.base(access);
        let left = self.left();
        let function = self.callback(offset_of!(Context, write));
        let arguments = [self.context, base, access.addr, value, left];
        let call = self.b.ins().call_indirect(self.write, function, &arguments);
        self.b.inst_results(call)[0]
    }

    /// Remembers that this instruction may have replaced the code that follows. The block then leaves right after it.
    fn has_moved(&mut self, moved: Value) {
        if self.can_move || self.own.is_some() {
            self.moved = Some(match self.moved {
                Some(before) => self.b.ins().bor(before, moved),
                None => moved,
            });
        }
    }

    fn load_context(&mut self, offset: usize) -> Value {
        self.b
            .ins()
            .load(INT, MemFlagsData::trusted(), self.context, offset as i32)
    }

    fn callback(&mut self, offset: usize) -> Value {
        self.b.ins().load(
            self.pointer,
            MemFlagsData::trusted(),
            self.context,
            offset as i32,
        )
    }

    fn push(&mut self, value: Value) {
        let s = self.b.use_var(self.state.s);
        let offset = self.b.ins().iadd_imm_s(s, 0x100);
        self.store_ram(offset, value);
        let s = self.b.ins().iadd_imm_s(s, -1);
        self.set_byte(self.state.s, s);
    }

    fn push_word(&mut self, value: u16) {
        let [low, high] = value.to_le_bytes();
        for byte in [high, low] {
            let byte = self.int(byte.into());
            self.push(byte);
        }
    }

    fn pull_word(&mut self) -> Value {
        let low = self.pull();
        let high = self.pull();
        let high = self.b.ins().ishl_imm_u(high, 8);
        self.b.ins().bor(low, high)
    }

    fn pull(&mut self) -> Value {
        let s = self.b.use_var(self.state.s);
        let s = self.b.ins().iadd_imm_s(s, 1);
        let s = self.set_byte(self.state.s, s);
        let offset = self.b.ins().iadd_imm_s(s, 0x100);
        self.load_byte(self.ram, offset)
    }

    /// Place of an operand that the instruction writes.
    fn written(&mut self, step: &Step) -> Place {
        let indexed = matches!(
            step.mode,
            Mode::AbsoluteX | Mode::AbsoluteY | Mode::IndirectY
        );
        let place = match step.mode {
            Mode::Absolute if step.operand >= 0x2000 => {
                let addr = self.int(step.operand);
                Place::Bus(Access {
                    addr,
                    base: addr,
                    always: false,
                })
            }
            Mode::AbsoluteX | Mode::AbsoluteY if step.operand >= 0x2000 => {
                let index = match step.mode {
                    Mode::AbsoluteX => self.state.x,
                    _ => self.state.y,
                };
                let index = self.b.use_var(index);
                let addr = self.b.ins().iadd_imm_s(index, i64::from(step.operand));
                let addr = self.b.ins().band_imm_u(addr, 0xFFFF);
                Place::Any(Access {
                    addr,
                    base: self.int(step.operand),
                    always: true,
                })
            }
            _ => self.operand(step).0,
        };
        match place {
            Place::Any(access) => Place::Any(Access {
                always: indexed,
                ..access
            }),
            place => place,
        }
    }

    /// Place of the operand of an instruction, and one more cycle when the index leaves the page.
    fn operand(&mut self, step: &Step) -> (Place, Option<Value>) {
        let operand = step.operand;
        let index = match step.mode {
            Mode::ZeroPageX | Mode::AbsoluteX | Mode::IndirectX => self.b.use_var(self.state.x),
            Mode::ZeroPageY | Mode::AbsoluteY | Mode::IndirectY => self.b.use_var(self.state.y),
            _ => return (self.known(operand), None),
        };
        match step.mode {
            Mode::AbsoluteX | Mode::AbsoluteY => {
                let place = self.indexed(operand, index, 0xFF);
                let low = i64::from(operand & 0xFF);
                let crossed = (low > 0).then(|| {
                    let sum = self.b.ins().iadd_imm_s(index, low);
                    self.b.ins().ushr_imm_u(sum, 8)
                });
                (place, crossed)
            }
            Mode::IndirectY => {
                let base = self.zero_page_word(operand);
                let addr = self.b.ins().iadd(base, index);
                let addr = self.b.ins().band_imm_u(addr, 0xFFFF);
                let low = self.b.ins().band_imm_u(base, 0xFF);
                let sum = self.b.ins().iadd(low, index);
                let crossed = self.b.ins().ushr_imm_u(sum, 8);
                (
                    Place::Any(Access {
                        addr,
                        base,
                        always: false,
                    }),
                    Some(crossed),
                )
            }
            _ => {
                let at = self.b.ins().iadd_imm_s(index, i64::from(operand));
                let at = self.b.ins().band_imm_u(at, 0xFF);
                if step.mode != Mode::IndirectX {
                    return (Place::Ram(at), None);
                }
                let low = self.load_byte(self.ram, at);
                let second = self.b.ins().iadd_imm_s(at, 1);
                let second = self.b.ins().band_imm_u(second, 0xFF);
                let high = self.load_byte(self.ram, second);
                let high = self.b.ins().ishl_imm_u(high, 8);
                let addr = self.b.ins().bor(low, high);
                (
                    Place::Any(Access {
                        addr,
                        base: addr,
                        always: false,
                    }),
                    None,
                )
            }
        }
    }

    fn zero_page_word(&mut self, at: u16) -> Value {
        let [low, high] = [at, (at + 1) & 0xFF].map(|at| {
            let at = self.int(at);
            self.load_byte(self.ram, at)
        });
        let high = self.b.ins().ishl_imm_u(high, 8);
        self.b.ins().bor(low, high)
    }

    // ---- Instructions

    /// Keeps the lower eight bits in a register.
    fn set_byte(&mut self, register: Variable, value: Value) -> Value {
        let value = self.b.ins().band_imm_u(value, 0xFF);
        self.define(register, value);
        value
    }

    fn set_nz(&mut self, value: Value) {
        self.define(self.state.n, value);
        self.define(self.state.z, value);
    }

    fn set(&mut self, register: Variable, value: Value) {
        self.define(register, value);
        self.set_nz(value);
    }

    fn step(&mut self, step: &Step) {
        let state = self.state;
        match step.op {
            Op::Sta => self.write(step, state.a),
            Op::Stx => self.write(step, state.x),
            Op::Sty => self.write(step, state.y),
            Op::Asl | Op::Lsr | Op::Rol | Op::Ror | Op::Inc | Op::Dec
                if step.mode == Mode::Accumulator =>
            {
                let value = self.b.use_var(state.a);
                let value = self.modify(step.op, value);
                self.set(state.a, value);
            }
            Op::Asl | Op::Lsr | Op::Rol | Op::Ror | Op::Inc | Op::Dec => {
                let mut place = self.written(step);
                let old = self.load(place);
                // The useless read was made with the first access.
                if let Place::Any(access) = &mut place {
                    access.base = access.addr;
                    access.always = false;
                }
                if !matches!(place, Place::Ram(_)) {
                    self.store(place, old);
                }
                let value = self.modify(step.op, old);
                self.store(place, value);
                self.set_nz(value);
            }
            Op::Inx => self.count(state.x, 1),
            Op::Iny => self.count(state.y, 1),
            Op::Dex => self.count(state.x, -1),
            Op::Dey => self.count(state.y, -1),
            Op::Tax => self.transfer(state.a, state.x),
            Op::Tay => self.transfer(state.a, state.y),
            Op::Txa => self.transfer(state.x, state.a),
            Op::Tya => self.transfer(state.y, state.a),
            Op::Tsx => self.transfer(state.s, state.x),
            Op::Txs => {
                let x = self.b.use_var(state.x);
                self.define(state.s, x);
            }
            Op::Clc | Op::Sec => {
                let carry = self.int(u16::from(step.op == Op::Sec));
                self.define(state.c, carry);
            }
            Op::Clv => {
                let zero = self.int(0);
                self.define(state.v, zero);
            }
            Op::Cld | Op::Sed => {
                let p = self.load_context(offset_of!(Context, p));
                let p = if step.op == Op::Sed {
                    self.b.ins().bor_imm_u(p, i64::from(flag::D))
                } else {
                    self.b.ins().band_imm_u(p, i64::from(flag::I))
                };
                self.store_context(p, offset_of!(Context, p));
            }
            Op::Nop => {}
            Op::Pha => {
                let a = self.b.use_var(state.a);
                self.push(a);
            }
            Op::Php => self.push_flags(),
            Op::Pla => {
                let value = self.pull();
                self.set(state.a, value);
            }
            _ => {
                let value = self.fetch(step);
                self.compute(step.op, value);
            }
        }
    }

    fn fetch(&mut self, step: &Step) -> Value {
        if step.mode == Mode::Immediate {
            return self.int(step.operand);
        }
        let (place, crossed) = self.operand(step);
        let value = self.load(place);
        if let Some(crossed) = crossed {
            let cycle = self.b.ins().ishl_imm_u(crossed, 16);
            let left = self.b.use_var(self.state.left);
            let left = self.b.ins().isub(left, cycle);
            self.define(self.state.left, left);
        }
        value
    }

    fn write(&mut self, step: &Step, register: Variable) {
        let value = self.b.use_var(register);
        let place = self.written(step);
        self.store(place, value);
    }

    fn count(&mut self, register: Variable, by: i64) {
        let value = self.b.use_var(register);
        let value = self.b.ins().iadd_imm_s(value, by);
        let value = self.set_byte(register, value);
        self.set_nz(value);
    }

    fn transfer(&mut self, from: Variable, to: Variable) {
        let value = self.b.use_var(from);
        self.set(to, value);
    }

    /// Changes the carry and returns the new value.
    fn modify(&mut self, op: Op, value: Value) -> Value {
        let carry = self.b.use_var(self.state.c);
        let result = match op {
            Op::Asl => self.b.ins().ishl_imm_u(value, 1),
            Op::Rol => {
                let shifted = self.b.ins().ishl_imm_u(value, 1);
                self.b.ins().bor(shifted, carry)
            }
            Op::Lsr => self.b.ins().ushr_imm_u(value, 1),
            Op::Ror => {
                let shifted = self.b.ins().ushr_imm_u(value, 1);
                let carry = self.b.ins().ishl_imm_u(carry, 7);
                self.b.ins().bor(shifted, carry)
            }
            Op::Inc => self.b.ins().iadd_imm_s(value, 1),
            _ => self.b.ins().iadd_imm_s(value, -1),
        };
        match op {
            Op::Asl | Op::Rol => {
                let out = self.b.ins().ushr_imm_u(value, 7);
                self.define(self.state.c, out);
            }
            Op::Lsr | Op::Ror => {
                let out = self.b.ins().band_imm_u(value, 1);
                self.define(self.state.c, out);
            }
            _ => {}
        }
        self.b.ins().band_imm_u(result, 0xFF)
    }

    /// The instructions that read an operand and change registers only.
    fn compute(&mut self, op: Op, value: Value) {
        let state = self.state;
        let a = self.b.use_var(state.a);
        match op {
            Op::Lda => self.set(state.a, value),
            Op::Ldx => self.set(state.x, value),
            Op::Ldy => self.set(state.y, value),
            Op::And => {
                let value = self.b.ins().band(a, value);
                self.set(state.a, value);
            }
            Op::Ora => {
                let value = self.b.ins().bor(a, value);
                self.set(state.a, value);
            }
            Op::Eor => {
                let value = self.b.ins().bxor(a, value);
                self.set(state.a, value);
            }
            Op::Bit => {
                let zero = self.b.ins().band(a, value);
                let overflow = self.b.ins().ishl_imm_u(value, 1);
                self.define(state.z, zero);
                self.define(state.n, value);
                self.define(state.v, overflow);
            }
            Op::Cmp => self.compare(state.a, value),
            Op::Cpx => self.compare(state.x, value),
            Op::Cpy => self.compare(state.y, value),
            Op::Adc | Op::Sbc => {
                let [decimal, binary, done] = [(); 3].map(|()| self.b.create_block());
                let p = self.load_context(offset_of!(Context, p));
                let is_decimal = self.b.ins().band_imm_u(p, i64::from(flag::D));
                self.b.ins().brif(is_decimal, decimal, &[], binary, &[]);
                self.b.set_cold_block(decimal);
                self.b.switch_to_block(decimal);
                self.add_decimal(op, a, value);
                self.b.ins().jump(done, &[]);
                self.b.switch_to_block(binary);
                let value = if op == Op::Sbc {
                    self.b.ins().bxor_imm_u(value, 0xFF)
                } else {
                    value
                };
                self.add(a, value);
                self.b.ins().jump(done, &[]);
                self.b.switch_to_block(done);
            }
            other => unreachable!("{other:?} does not read memory"),
        }
    }

    fn compare(&mut self, register: Variable, value: Value) {
        let register = self.b.use_var(register);
        let carry = self
            .b
            .ins()
            .icmp(IntCC::UnsignedGreaterThanOrEqual, register, value);
        let carry = self.b.ins().uextend(INT, carry);
        self.define(self.state.c, carry);
        let result = self.b.ins().isub(register, value);
        let result = self.b.ins().band_imm_u(result, 0xFF);
        self.set_nz(result);
    }

    fn add_decimal(&mut self, op: Op, a: Value, value: Value) {
        let state = self.state;
        let function = if op == Op::Adc {
            add_decimal
        } else {
            subtract_decimal
        } as extern "C" fn(u32, u32, u32) -> u32;
        let function = self.b.ins().iconst(self.pointer, function as usize as i64);
        let carry = self.b.use_var(state.c);
        let call = self
            .b
            .ins()
            .call_indirect(self.decimal, function, &[a, value, carry]);
        let all = self.b.inst_results(call)[0];
        let carry = self.b.ins().ushr_imm_u(all, 8);
        let carry = self.b.ins().band_imm_u(carry, 1);
        self.define(state.c, carry);
        let n = self.b.ins().ushr_imm_u(all, 8);
        self.define(state.n, n);
        let z = self.b.ins().ushr_imm_u(all, 16);
        let z = self.b.ins().band_imm_u(z, 0xFF);
        self.define(state.z, z);
        let v = self.b.ins().ushr_imm_u(all, 24);
        self.define(state.v, v);
        self.set_byte(state.a, all);
    }

    /// `ADC` in binary mode. `SBC` is the same sum with the bits of its operand inverted.
    fn add(&mut self, a: Value, value: Value) {
        let carry = self.b.use_var(self.state.c);
        let sum = self.b.ins().iadd(a, value);
        let sum = self.b.ins().iadd(sum, carry);
        let carry = self.b.ins().ushr_imm_u(sum, 8);
        self.define(self.state.c, carry);
        let (one, two) = (self.b.ins().bxor(a, sum), self.b.ins().bxor(value, sum));
        let overflow = self.b.ins().band(one, two);
        self.define(self.state.v, overflow);
        let result = self.b.ins().band_imm_u(sum, 0xFF);
        self.set(self.state.a, result);
    }
}
