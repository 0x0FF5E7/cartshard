//! Every program runs twice, interpreted and native. Registers, memory, cycles and hardware accesses must be the same.

use cartshard_cpu65::{Bus, Cpu, flag};
use cartshard_recomp::{Compile, Hardware, Memory, Recompiler};

/// Windows 3, 4 and 7 never change. Windows 5 and 6 show one of four banks.
const GROUPS: [u8; 5] = [0, 0, 1, 1, 0];
const ROM: usize = 0x4000 * 4 + 0x2000;

/// Records every access with its time. A read gives a value that depends on all accesses before it.
struct Log {
    list: Vec<(u32, u16, Option<u8>)>,
    start: u32,
    state: u8,
    windows: [u32; 8],
    /// Whether something answers at `6000` instead of the memory.
    chip: bool,
}

impl Hardware for Log {
    fn read(&mut self, addr: u16, elapsed: u32) -> u8 {
        self.list.push((self.start + elapsed, addr, None));
        self.state = self.state.wrapping_mul(5).wrapping_add(addr as u8 | 1);
        self.state
    }

    fn write(&mut self, addr: u16, value: u8, elapsed: u32) {
        self.list.push((self.start + elapsed, addr, Some(value)));
        self.state ^= value;
    }

    fn read_chip(&mut self, memory: u8) -> u8 {
        if !self.chip {
            return memory;
        }
        // The chip has no clock, so it is not told the time.
        self.list.push((0, 0x6000, None));
        self.state = self.state.wrapping_mul(5).wrapping_add(1);
        self.state
    }

    fn write_cartridge(&mut self, addr: u16, value: u8) -> [u32; 8] {
        if addr == 0xC000 {
            self.windows = windows(value);
        }
        self.windows
    }
}

struct Machine {
    cpu: Cpu,
    ram: [u8; 0x400],
    rom: Vec<u8>,
    log: Log,
    now: u32,
    /// Time between two interrupt requests, the next one, and whether one waits.
    period: u32,
    next_irq: u32,
    irq: bool,
    native: Option<Recompiler>,
    native_instructions: u64,
    instructions: u64,
}

fn windows(bank: u8) -> [u32; 8] {
    let bank = u32::from(bank % 4) * 0x4000;
    [0, 0, 0, 0, 0x2000, bank, bank + 0x2000, 0x10000]
}

struct Board<'a>(&'a mut Machine);

impl Bus for Board<'_> {
    fn read(&mut self, addr: u16) -> u8 {
        let at = usize::from(addr);
        match addr {
            0..=0x1FFF => self.0.ram[at % 0x400],
            0x2000..=0x5FFF => self.0.log.read(addr, 0),
            _ => {
                let value = self.0.rom[self.0.log.windows[at / 0x2000] as usize + at % 0x2000];
                if addr == 0x6000 {
                    self.0.log.read_chip(value)
                } else {
                    value
                }
            }
        }
    }

    fn write(&mut self, addr: u16, value: u8) {
        match addr {
            0..=0x1FFF => self.0.ram[usize::from(addr) % 0x400] = value,
            0x2000..=0x5FFF => self.0.log.write(addr, value, 0),
            _ => {
                self.0.log.write_cartridge(addr, value);
            }
        }
    }
}

impl Machine {
    fn new(rom: &[u8], cpu: Cpu, period: u32, chip: bool, native: bool) -> Self {
        Self {
            cpu,
            ram: std::array::from_fn(|i| (i * 37) as u8),
            rom: rom.to_vec(),
            log: Log {
                list: Vec::new(),
                start: 0,
                state: 0,
                windows: windows(0),
                chip,
            },
            now: 0,
            period,
            next_irq: period,
            irq: false,
            native: native.then(|| Recompiler::new(ROM, GROUPS, chip, Compile::Now)),
            native_instructions: 0,
            instructions: 0,
        }
    }

    fn advance(&mut self, cycles: u32) {
        self.now += cycles;
        if self.now >= self.next_irq {
            self.next_irq += self.period;
            self.irq = true;
        }
    }

    /// What follows each instruction in both modes.
    fn finish(&mut self, cycles: u32, irq_held: bool) {
        self.advance(cycles);
        if self.irq && !irq_held {
            self.irq = false;
            let mut cpu = self.cpu;
            let cycles = cpu.irq(&mut Board(self));
            self.cpu = cpu;
            self.advance(cycles);
        }
    }

    /// Runs up to the first instruction end at or after `deadline`. False when the program cannot go on.
    fn run(&mut self, deadline: u32) -> bool {
        while self.now < deadline {
            self.log.start = self.now;
            let irq_waits = self.irq && !self.cpu.irq_masked();
            if let Some(native) = &mut self.native {
                let memory = Memory {
                    ram: &mut self.ram,
                    rom: &self.rom,
                    windows: self.log.windows,
                };
                let time = if irq_waits {
                    1
                } else {
                    deadline.min(self.next_irq) - self.now
                };
                let ran = native.run(&mut self.cpu, memory, &mut self.log, time);
                self.native_instructions += u64::from(ran.instructions);
                self.instructions += u64::from(ran.instructions);
                if ran.instructions > 0 {
                    self.finish(ran.cycles, ran.irq_held);
                    continue;
                }
            }
            let mut cpu = self.cpu;
            let Ok(step) = cpu.step(&mut Board(self)) else {
                return false;
            };
            self.cpu = cpu;
            self.finish(step.cycles, step.irq_held);
            self.instructions += 1;
        }
        true
    }
}

/// Runs both modes with stops at irregular times. Returns the share of native instructions.
fn compare(rom: &[u8], start: u16, stops: impl Iterator<Item = u32>) -> f64 {
    // No interrupt before the end.
    compare_all(rom, start, u32::MAX / 2, false, stops)
}

/// The same, with an interrupt request every `period` cycles.
fn compare_with_irq(rom: &[u8], start: u16, period: u32, stops: impl Iterator<Item = u32>) -> f64 {
    compare_all(rom, start, period, false, stops)
}

fn compare_all(
    rom: &[u8],
    start: u16,
    period: u32,
    chip: bool,
    stops: impl Iterator<Item = u32>,
) -> f64 {
    let cpu = Cpu {
        a: 0x12,
        x: 0x34,
        y: 0x56,
        s: 0xF0,
        p: flag::U,
        pc: start,
    };
    let mut reference = Machine::new(rom, cpu, period, chip, false);
    let mut native = Machine::new(rom, cpu, period, chip, true);
    for stop in stops {
        let alive = reference.run(stop);
        assert_eq!(native.run(stop), alive, "at {stop}");
        let of = |machine: &Machine| {
            (
                machine.cpu,
                machine.now,
                machine.log.windows,
                machine.instructions,
            )
        };
        assert_eq!(of(&native), of(&reference), "before {stop}");
        assert_eq!(native.log.list, reference.log.list, "before {stop}");
        assert!(native.ram == reference.ram, "memory before {stop}");
        native.log.list.clear();
        reference.log.list.clear();
        if !alive {
            break;
        }
    }
    native.native_instructions as f64 / native.instructions.max(1) as f64
}

fn rom(parts: &[(usize, &[u8])]) -> Vec<u8> {
    let mut rom = vec![0xEA; ROM];
    for (at, bytes) in parts {
        rom[*at..at + bytes.len()].copy_from_slice(bytes);
    }
    rom
}

fn stops(step: u32, count: u32) -> impl Iterator<Item = u32> {
    (1..=count).map(move |i| i * step + i % 7)
}

#[test]
fn a_loop_with_a_call_runs_almost_only_in_native_code() {
    // LDX #0 / loop: JSR 6100 / INX / BNE loop / JMP start. 6100: TXA / ADC 10 / STA 10 / EOR 0200,X / STA 0200,X / RTS
    let rom = rom(&[
        (
            0x0000,
            &[
                0xA2, 0x00, 0x20, 0x00, 0x61, 0xE8, 0xD0, 0xFA, 0x4C, 0x00, 0x60,
            ],
        ),
        (
            0x0100,
            &[
                0x8A, 0x65, 0x10, 0x85, 0x10, 0x5D, 0x00, 0x02, 0x9D, 0x00, 0x02, 0x60,
            ],
        ),
    ]);
    let share = compare(&rom, 0x6000, stops(997, 200));
    assert_eq!(share, 1.0);
}

#[test]
fn every_deadline_stops_both_modes_at_the_same_instruction() {
    let rom = rom(&[(
        0x0000,
        &[
            0xE6, 0x10, 0xD0, 0xFC, 0xE6, 0x11, 0xBD, 0xF0, 0x60, 0xE8, 0x4C, 0x00, 0x60,
        ],
    )]);
    let share = compare(&rom, 0x6000, 1..5000);
    assert_eq!(share, 1.0);
}

#[test]
fn hardware_is_reached_at_the_same_time_and_in_the_same_order() {
    // LDA 5006 / STA 5007 / STA 5000,X (reads first) / BIT 4C00 / INC 5002 (writes twice) / INX / LDA (20),Y / JMP
    let rom = rom(&[(
        0x0000,
        &[
            0xAD, 0x06, 0x50, 0x8D, 0x07, 0x50, 0x9D, 0x00, 0x50, 0x2C, 0x00, 0x4C, 0xEE, 0x02,
            0x50, 0xE8, 0xE6, 0x21, 0xB1, 0x20, 0x91, 0x20, 0x4C, 0x00, 0x60,
        ],
    )]);
    let share = compare(&rom, 0x6000, stops(333, 3000));
    assert_eq!(share, 1.0);
}

#[test]
fn an_index_that_leaves_the_hardware_area_still_makes_its_useless_read() {
    // INX / LDA 5FF0,X / LDA (30),Y with 30 = 5FF0 / STA 1FF0,X / INY / JMP
    let mut code = vec![0xA9, 0xF0, 0x85, 0x30, 0xA9, 0x5F, 0x85, 0x31];
    code.extend([
        0xE8, 0xBD, 0xF0, 0x5F, 0xB1, 0x30, 0x9D, 0xF0, 0x1F, 0xC8, 0x4C, 0x08, 0x60,
    ]);
    let share = compare(&rom(&[(0x0000, &code)]), 0x6000, stops(333, 2000));
    assert_eq!(share, 1.0);
}

#[test]
fn a_jump_through_a_hardware_register_is_native() {
    // JMP (5010): the log answers 11, then 66. 6611: LDA #66 / STA 5000, so that the log starts again / JMP 6000
    let rom = rom(&[
        (0x0000, &[0x6C, 0x10, 0x50]),
        (0x0611, &[0xA9, 0x66, 0x8D, 0x00, 0x50, 0x4C, 0x00, 0x60]),
    ]);
    let share = compare(&rom, 0x6000, stops(333, 300));
    assert_eq!(share, 1.0);
}

#[test]
fn a_jump_into_the_middle_of_an_instruction_decodes_both() {
    // LDX 10 / BNE +1 / BIT 07E6 hides INC 07 / INC 10 / JMP. The branch enters the BIT at its second byte.
    let rom = rom(&[(
        0x0000,
        &[
            0xA6, 0x10, 0xD0, 0x01, 0x2C, 0xE6, 0x07, 0xE6, 0x10, 0x4C, 0x00, 0x60,
        ],
    )]);
    let share = compare(&rom, 0x6000, stops(501, 500));
    assert_eq!(share, 1.0);
}

#[test]
fn a_bank_change_takes_effect_on_the_next_instruction() {
    // The same address in each bank: INC of a different counter, then select the next bank from inside the bank.
    let mut parts = Vec::new();
    for bank in 0..4u8 {
        let code = [0xE6, 0x40 + bank, 0xA9, (bank + 1) % 4, 0x8D, 0x00, 0xC0];
        parts.push((
            usize::from(bank) * 0x4000 + 0x100,
            [&code[..], &[0xE6, 0x50 + bank, 0x4C, 0x00, 0xA1]].concat(),
        ));
    }
    let parts: Vec<_> = parts.iter().map(|(at, code)| (*at, &code[..])).collect();
    let rom = rom(&parts);
    let share = compare(&rom, 0xA100, stops(777, 1000));
    assert_eq!(share, 1.0);
}

#[test]
fn every_kind_of_write_can_change_the_bank() {
    // A routine in fixed memory selects a bank in seven ways, and calls the code of that bank after each.
    let mut code = vec![
        0xA9, 0x00, 0x85, 0x20, 0xA9, 0xC0, 0x85, 0x21, 0xA2, 0x00, 0xA0, 0x00,
    ];
    let writes: [&[u8]; 7] = [
        &[0xA9, 0x01, 0x8D, 0x00, 0xC0],
        // LDY #2 / STY C000 / LDY #0
        &[0xA0, 0x02, 0x8C, 0x00, 0xC0, 0xA0, 0x00],
        // LDX #3 / STX C000 / LDX #0
        &[0xA2, 0x03, 0x8E, 0x00, 0xC0, 0xA2, 0x00],
        &[0xA9, 0x00, 0x91, 0x20],
        &[0xA9, 0x01, 0x81, 0x20],
        // LDX #10 / STA BFF0,X / LDX #0
        &[0xA9, 0x02, 0xA2, 0x10, 0x9D, 0xF0, 0xBF, 0xA2, 0x00],
        // INC C000 writes the old value, then the new one
        &[0xEE, 0x00, 0xC0],
    ];
    for write in writes {
        code.extend(write);
        code.extend([0x20, 0x00, 0xA1]);
    }
    code.extend([0x4C, 0x00, 0x60]);
    let banks: Vec<[u8; 3]> = (0..4).map(|bank| [0xE6, 0x40 + bank, 0x60]).collect();
    let mut parts: Vec<(usize, &[u8])> = vec![(0x0000, &code)];
    parts.extend((0..4).map(|bank| (bank * 0x4000 + 0x100, &banks[bank][..])));
    // INC reads C000 in the bank that is there.
    parts.push((2 * 0x4000 + 0x2000, &[2]));
    let share = compare(&rom(&parts), 0x6000, stops(777, 500));
    assert_eq!(share, 1.0);
}

#[test]
fn a_chip_can_answer_instead_of_the_memory() {
    // LDA 6000 / EOR 6000 / LDA (20),Y with 20 = 6000 / LDA 60F8,X, whose useless read is at 6000 / STA 10 / INX / INY /
    // STX 6000
    let mut code = vec![0xA9, 0x00, 0x85, 0x20, 0xA9, 0x60, 0x85, 0x21];
    code.extend([
        0xAD, 0x00, 0x60, 0x4D, 0x00, 0x60, 0xB1, 0x20, 0xBD, 0xF8, 0x60, 0x85, 0x10, 0xE8, 0xC8,
        0x8E, 0x00, 0x60, 0x4C, 0x08, 0x70,
    ]);
    let rom = rom(&[(0x1000, &code)]);
    let share = compare_all(&rom, 0x7000, u32::MAX / 2, true, stops(777, 500));
    assert_eq!(share, 1.0);
}

#[test]
fn every_decimal_sum_and_difference_is_native_and_exact() {
    // SED / loop: LDA 10 / carry / operation 11 / STA 4000 / PHP / PLA / STA 4001 / INC 10 / BNE loop / INC 11 / JMP loop
    for (carry, operation) in [(0x18, 0x65), (0x38, 0x65), (0x18, 0xE5), (0x38, 0xE5)] {
        let code = [
            0xF8, 0xA5, 0x10, carry, operation, 0x11, 0x8D, 0x00, 0x40, 0x08, 0x68, 0x8D, 0x01,
            0x40, 0xE6, 0x10, 0xD0, 0xEF, 0xE6, 0x11, 0x4C, 0x01, 0x60,
        ];
        let share = compare(&rom(&[(0x0000, &code)]), 0x6000, stops(20_011, 110));
        assert_eq!(share, 1.0, "{carry:02X} {operation:02X}");
    }
}

#[test]
fn the_decimal_mode_follows_the_program_through_interrupts_and_calls() {
    // SED / LDA 10 / ADC #19 / STA 10 / PHP / CLD / LDA 11 / ADC #19 / STA 11 / PLP / JSR 6080 / CLD / JMP 6000.
    // 6080: SBC 10 / RTS. 6100, on an interrupt, in the mode of the program: LDA 12 / ADC #08 / STA 12 / RTI
    let mut rom = rom(&[
        (
            0x0000,
            &[
                0xF8, 0xA5, 0x10, 0x69, 0x19, 0x85, 0x10, 0x08, 0xD8, 0xA5, 0x11, 0x69, 0x19, 0x85,
                0x11, 0x28, 0x20, 0x80, 0x60, 0xD8, 0x4C, 0x00, 0x60,
            ],
        ),
        (0x0080, &[0xE5, 0x10, 0x60]),
        (0x0100, &[0xA5, 0x12, 0x69, 0x08, 0x85, 0x12, 0x40]),
    ]);
    rom[ROM - 2..].copy_from_slice(&[0x00, 0x61]);
    for period in 60..120 {
        let share = compare_with_irq(&rom, 0x6000, period, stops(2_003, 20));
        assert_eq!(share, 1.0, "interrupts every {period} cycles");
    }
}

/// A program that copies `code` to `target` in RAM, then jumps there. Up to 200 bytes.
fn copied(code: &[u8], target: u16) -> Vec<u8> {
    let [low, high] = target.to_le_bytes();
    let size = code.len() as u8;
    // LDX #0 / LDA 6100,X / STA target,X / INX / CPX #size / BNE / JMP target
    let copy = [
        0xA2, 0x00, 0xBD, 0x00, 0x61, 0x9D, low, high, 0xE8, 0xE0, size, 0xD0, 0xF5, 0x4C, low,
        high,
    ];
    rom(&[(0x0000, &copy), (0x0100, code)])
}

#[test]
fn stable_code_in_ram_is_native() {
    // At 0300: INC 10 / BNE 0300 / JSR 6200 / LDA 11 / ADC #19 / STA 11 / JMP 0300. 6200: INC 12 / RTS
    let code = [
        0xE6, 0x10, 0xD0, 0xFC, 0x20, 0x00, 0x62, 0xA5, 0x11, 0x69, 0x19, 0x85, 0x11, 0x4C, 0x00,
        0x03,
    ];
    let mut rom = copied(&code, 0x0300);
    rom[0x0200..0x0203].copy_from_slice(&[0xE6, 0x12, 0x60]);
    rom[0x0300..0x0303].copy_from_slice(&[0xE6, 0x13, 0x40]);
    rom[ROM - 2..].copy_from_slice(&[0x00, 0x63]);
    let share = compare_with_irq(&rom, 0x6000, 211, stops(997, 200));
    assert_eq!(share, 1.0);
}

#[test]
fn code_in_ram_that_changes_is_exact() {
    // Before each call, the program writes a new operand into its routine, and another operation after each 256.
    // loop: INC 0301 / BNE +2 / INC 10 / LDA 10 / AND #1 / TAX / LDA 6080,X / STA 0302 / JSR 0300 / JMP loop.
    // 0300: LDA #n / (INX or INY) / STA 4000 / RTS
    let mut code = Vec::new();
    for (at, byte) in [0xA9, 0, 0, 0x8D, 0x00, 0x40, 0x60].into_iter().enumerate() {
        code.extend([0xA9, byte, 0x8D, at as u8, 0x03]);
    }
    let start = code.len() as u8;
    code.extend([
        0xEE, 0x01, 0x03, 0xD0, 0x02, 0xE6, 0x10, 0xA5, 0x10, 0x29, 0x01, 0xAA, 0xBD, 0x80, 0x60,
        0x8D, 0x02, 0x03, 0x20, 0x00, 0x03, 0x4C, start, 0x60,
    ]);
    let rom = rom(&[(0x0000, &code), (0x0080, &[0xE8, 0xC8])]);
    let share = compare(&rom, 0x6000, stops(997, 80));
    assert_eq!(share, 1.0);
}

#[test]
fn code_in_ram_can_write_over_itself() {
    // 0300: INC 0304, the operand of the next instruction / LDA #0 / STA 4000 / LDX #9 / AND #2 / ORA #A8 / STA 0308,X,
    // which makes the next instruction TAY or TAX / NOP / JMP 0300
    let code = [
        0xEE, 0x04, 0x03, 0xA9, 0x00, 0x8D, 0x00, 0x40, 0xA2, 0x09, 0x29, 0x02, 0x09, 0xA8, 0x9D,
        0x08, 0x03, 0xEA, 0x4C, 0x00, 0x03,
    ];
    let share = compare(&copied(&code, 0x0300), 0x6000, stops(503, 60));
    assert_eq!(share, 1.0);
}

#[test]
fn a_call_can_push_over_its_own_operand() {
    // At 01F0 with the stack pointer at F3: JSR reads its lower byte, pushes over its upper byte, then reads that.
    // LDX #F2 / TXS / JSR 0300, whose upper byte becomes the upper byte of the return address: the target is 0100.
    let code = [0xA2, 0xF6, 0x9A, 0xEA, 0x20, 0x00, 0x03];
    let mut rom = copied(&code, 0x01F0);
    // 0100 holds what the copy left there. A jump back to the start comes first.
    let first = [
        0xA9, 0x4C, 0x8D, 0x00, 0x01, 0xA9, 0x00, 0x8D, 0x01, 0x01, 0xA9, 0x60, 0x8D, 0x02, 0x01,
        0x4C, 0x00, 0x60,
    ];
    rom[0x0400..0x0400 + first.len()].copy_from_slice(&first);
    let share = compare(&rom, 0x6400, stops(503, 60));
    assert_eq!(share, 1.0);
}

#[test]
fn an_instruction_cut_by_a_bank_boundary_is_native() {
    // 9FFE: LDA #bank / 9FFF: the operand of LDX lies in the bank. The bank then selects the next one.
    let mut rom = rom(&[(0x3FFD, &[0xE6, 0x10, 0xAE])]);
    for bank in 0..4u8 {
        // LDX 0040 + bank, cut after its first byte / INC 0040,X / LDA #next / JMP 6000
        let at = usize::from(bank) * 0x4000;
        let code = [
            0x40 + bank,
            0x00,
            0xF6,
            0x40,
            0xA9,
            bank + 1,
            0x4C,
            0x00,
            0x60,
        ];
        rom[at..at + code.len()].copy_from_slice(&code);
    }
    // Bank 0 is also the fixed memory at 6000, so the start is at 7000: STA C000 / JMP 9FFD
    rom[0x1000..0x1006].copy_from_slice(&[0x8D, 0x00, 0xC0, 0x4C, 0xFD, 0x9F]);
    for bank in 0..4 {
        rom[bank * 0x4000 + 7..bank * 0x4000 + 9].copy_from_slice(&[0x00, 0x70]);
    }
    let share = compare(&rom, 0x7000, stops(503, 60));
    assert_eq!(share, 1.0);
}

#[test]
fn the_same_bank_at_two_addresses_is_native_at_both() {
    // Bank 0 is at 6000 and at A000. 6100: INC 10 / BIT 6000 / JMP (20). 6200 and A200 swap the pointer.
    let rom = rom(&[
        (
            0x0000,
            &[
                0xA9, 0x00, 0x85, 0x20, 0xA9, 0x61, 0x85, 0x21, 0x4C, 0x00, 0x61,
            ],
        ),
        // INC 10 / LDA 21 / EOR #C0 / STA 21 / JMP (0020)
        (
            0x0100,
            &[
                0xE6, 0x10, 0xA5, 0x21, 0x49, 0xC0, 0x85, 0x21, 0x6C, 0x20, 0x00,
            ],
        ),
    ]);
    let share = compare(&rom, 0x6000, stops(503, 200));
    assert_eq!(share, 1.0);
}

#[test]
fn instructions_that_touch_the_interrupt_mask_are_native() {
    // CLI / loop: INC 10 / PHP / SEI / INC 11 / PLP / BRK / 00 / SEI / CLI / INC 12 / JMP loop.
    // 6100, on an interrupt: PHA / INC 13 / LDA 13 / ADC #41 / PLA / RTI
    let mut rom = rom(&[
        (
            0x0000,
            &[
                0x58, 0xE6, 0x10, 0x08, 0x78, 0xE6, 0x11, 0x28, 0x00, 0x00, 0x78, 0x58, 0xE6, 0x12,
                0x4C, 0x01, 0x60,
            ],
        ),
        (
            0x0100,
            &[0x48, 0xE6, 0x13, 0xA5, 0x13, 0x69, 0x41, 0x68, 0x40],
        ),
    ]);
    rom[ROM - 2..].copy_from_slice(&[0x00, 0x61]);
    let share = compare_with_irq(&rom, 0x6000, 1_009, stops(5_003, 400));
    assert_eq!(share, 1.0);
    // Short periods meet every instruction, and interrupts that wait for the end of the handler.
    for period in 13..90 {
        let share = compare_with_irq(&rom, 0x6000, period, stops(997, 20));
        assert_eq!(share, 1.0, "interrupts every {period} cycles");
    }
}

#[test]
fn an_interrupt_returns_into_native_code_wherever_it_came() {
    // A long block, so that nearly every return is in its middle. The handler counts in 13.
    let mut code: Vec<u8> = (0..30).flat_map(|at| [0xE6, 0x20 + at]).collect();
    code.extend([0x4C, 0x00, 0x60]);
    let mut rom = rom(&[(0x0000, &code), (0x0100, &[0xE6, 0x13, 0x40])]);
    rom[ROM - 2..].copy_from_slice(&[0x00, 0x61]);
    for period in 60..100 {
        let share = compare_with_irq(&rom, 0x6000, period, stops(2_003, 20));
        assert_eq!(share, 1.0, "interrupts every {period} cycles");
    }
}

struct Random(u64);

impl Random {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % below
    }
}

/// Operands are official opcodes too, so a jump into the middle of an instruction still finds valid code.
fn random_rom(random: &mut Random, official: &[(u8, u16)]) -> Vec<u8> {
    let mut rom = Vec::with_capacity(ROM + 3);
    while rom.len() < ROM {
        let (opcode, size) = official[random.next(official.len())];
        rom.push(opcode);
        let mut operand = |allowed: std::ops::Range<u8>| {
            loop {
                let (byte, _) = official[random.next(official.len())];
                if allowed.contains(&byte) {
                    break byte;
                }
            }
        };
        if size > 1 {
            rom.push(operand(0..0xFF));
        }
        if size > 2 {
            // Jumps stay in read-only memory. Other accesses go to RAM half of the time.
            let jumps = matches!(opcode, 0x20 | 0x4C | 0x6C);
            let to_ram = !jumps && operand(0..0xFF) & 1 == 0;
            rom.push(operand(if jumps {
                0x60..0xFF
            } else if to_ram {
                0..0x20
            } else {
                0x20..0xFF
            }));
        }
    }
    rom.truncate(ROM);
    rom
}

#[test]
fn random_programs_in_ram_give_the_same_result() {
    let official: Vec<(u8, u16)> = (0..=255)
        .filter_map(|opcode| cartshard_cpu65::decode(opcode).map(|i| (opcode, i.mode.size())))
        .collect();
    let mut random = Random(0x2545_F491_4F6C_DD1D);
    let (programs, mut shares) = (50, 0.0);
    for _ in 0..programs {
        let code: Vec<u8> = random_rom(&mut random, &official)[..200].to_vec();
        let rom = copied(&code, 0x0300);
        let period = 40 + random.next(500) as u32;
        shares += compare_with_irq(&rom, 0x6000, period, stops(701, 5));
    }
    // Some programs jump into the hardware registers, where nothing can be compiled.
    let share = shares / f64::from(programs);
    assert!(share > 0.95, "{share}");
}

#[test]
fn random_programs_give_the_same_result() {
    let official: Vec<(u8, u16)> = (0..=255)
        .filter_map(|opcode| cartshard_cpu65::decode(opcode).map(|i| (opcode, i.mode.size())))
        .collect();
    // Without what soon ends a random program or keeps it out of native code: a return to a random address, decimal mode.
    let calm: Vec<(u8, u16)> = official
        .iter()
        .copied()
        .filter(|(opcode, _)| !matches!(opcode, 0x00 | 0x28 | 0x40 | 0x60 | 0x6C | 0xF8))
        .collect();
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let mut shares = 0.0;
    let programs = 60;
    for program in 0..programs {
        let is_calm = program % 3 > 0;
        let rom = random_rom(&mut random, if is_calm { &calm } else { &official });
        let start = 0x6000 + random.next(0x9000) as u16;
        let step = 50 + random.next(3000) as u32;
        let period = 40 + random.next(5000) as u32;
        let share = compare_with_irq(&rom, start, period, stops(step, 60));
        shares += if is_calm { share } else { 0.0 };
    }
    let share = shares / f64::from(programs * 2 / 3);
    assert!(share > 0.5, "{share}");
}
