//! Finds the code reachable from an address and describes it in a small intermediate form.
//!
//! A region holds many blocks and becomes one native function, so that loops and calls inside it never leave native
//! code.
//!
//! Nothing here decides what is code and what is data for a whole cartridge. The search starts only from an address
//! that the program has really reached, and follows only what certainly comes next. An address computed by the game,
//! such as a jump through a pointer, is found when the program goes there.
//!
//! A branch can jump into the middle of an instruction already read. Both readings then exist, each in its own block.

use std::collections::{BTreeMap, BTreeSet};

use cartshard_cpu65::{Instruction, Mode, Op, decode};

/// Limits keep the time of one compilation short. What is beyond becomes another region when the program reaches it.
const MAX_BLOCKS: usize = 256;
/// In instructions. A block runs only when all of it fits before the next event. The longer it is, the more often the
/// slower exact code has to take its place.
const MAX_BLOCK_SIZE: usize = 32;

/// Code that stays the same while the region is in use.
pub trait Code {
    /// The byte at an address, or `None` where the region cannot follow the program.
    fn byte(&self, addr: u16) -> Option<u8>;
}

/// One instruction that native code can execute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub pc: u16,
    pub op: Op,
    pub mode: Mode,
    /// The bytes after the opcode, lowest first. 0 without them.
    pub operand: u16,
    /// Without the cycle of a page crossing, which only the running program knows.
    pub cycles: u32,
}

/// The flag that a branch looks at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Condition {
    Negative,
    Overflow,
    Carry,
    Zero,
}

/// How a block ends. Its own cost is in `Block::end_cycles`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Goes on at an address without any instruction: the next block starts there.
    Continue(u16),
    /// `JMP` to a fixed address.
    Jump(u16),
    /// `extra` cycles are added when the branch is taken.
    Branch {
        condition: Condition,
        wanted: bool,
        taken: u16,
        next: u16,
        extra: u32,
    },
    /// `JSR`. `back` is the instruction after it, where the routine usually returns.
    Call { target: u16, back: u16 },
    /// `RTS`. The address comes from the stack, so it is only known when the program runs.
    Return,
    /// `JMP (pointer)`.
    Indirect { pointer: u16 },
    /// An instruction that touches the interrupt mask. Native code stops after it, because a waiting interrupt can
    /// follow.
    Mask { op: Op, next: u16 },
    /// The interpreter must execute the instruction at this address.
    Interpret(u16),
}

/// Instructions that always run one after the other, then a decision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub pc: u16,
    pub steps: Vec<Step>,
    pub end: End,
    pub end_cycles: u32,
    /// The longest time the block can take.
    pub max_cycles: u32,
}

/// What becomes one native function.
#[derive(Debug)]
pub struct Region {
    /// The first block is the entry.
    pub blocks: Vec<Block>,
    /// Addresses where each `Return` may go, in the order of the blocks.
    pub returns: Vec<Vec<u16>>,
}

/// The instruction at an address and its operand. `None` for an unofficial opcode, or when the end of the code cuts it.
fn read(code: &impl Code, pc: u16) -> Option<(Instruction, u16)> {
    let instruction = decode(code.byte(pc)?)?;
    let mut operand = [0; 2];
    for (byte, offset) in operand.iter_mut().zip(1..instruction.mode.size()) {
        *byte = code.byte(pc.wrapping_add(offset))?;
    }
    Some((instruction, u16::from_le_bytes(operand)))
}

/// What native code does with one instruction.
enum Kind {
    Step(Step),
    End(End, u32),
}

fn classify(code: &impl Code, pc: u16) -> Kind {
    let Some((instruction, operand)) = read(code, pc) else {
        return Kind::End(End::Interpret(pc), 0);
    };
    let Instruction {
        op, mode, cycles, ..
    } = instruction;
    let cycles = u32::from(cycles);
    let next = pc.wrapping_add(mode.size());
    let branch = |condition, wanted| {
        let taken = next.wrapping_add_signed(i16::from(operand as u8 as i8));
        let extra = if taken & 0xFF00 == next & 0xFF00 {
            1
        } else {
            2
        };
        Kind::End(
            End::Branch {
                condition,
                wanted,
                taken,
                next,
                extra,
            },
            cycles,
        )
    };
    match op {
        Op::Bpl => branch(Condition::Negative, false),
        Op::Bmi => branch(Condition::Negative, true),
        Op::Bvc => branch(Condition::Overflow, false),
        Op::Bvs => branch(Condition::Overflow, true),
        Op::Bcc => branch(Condition::Carry, false),
        Op::Bcs => branch(Condition::Carry, true),
        Op::Bne => branch(Condition::Zero, false),
        Op::Beq => branch(Condition::Zero, true),
        Op::Jmp if mode == Mode::Absolute => Kind::End(End::Jump(operand), cycles),
        Op::Jmp => Kind::End(End::Indirect { pointer: operand }, cycles),
        Op::Jsr => Kind::End(
            End::Call {
                target: operand,
                back: next,
            },
            cycles,
        ),
        Op::Rts => Kind::End(End::Return, cycles),
        Op::Cli | Op::Sei | Op::Plp | Op::Rti | Op::Brk => {
            Kind::End(End::Mask { op, next }, cycles)
        }
        _ => Kind::Step(Step {
            pc,
            op,
            mode,
            operand,
            cycles,
        }),
    }
}

/// Native code may add one cycle to these when an index leaves the page.
fn may_cross(step: &Step) -> bool {
    matches!(
        step.mode,
        Mode::AbsoluteX | Mode::AbsoluteY | Mode::IndirectY
    )
}

/// Reads one block. It stops before the next known start of a block.
fn block(code: &impl Code, pc: u16, starts: &BTreeSet<u16>) -> Block {
    let mut steps = Vec::new();
    let mut at = pc;
    let (end, end_cycles) = loop {
        if steps.len() == MAX_BLOCK_SIZE || (at != pc && starts.contains(&at)) {
            break (End::Continue(at), 0);
        }
        match classify(code, at) {
            Kind::Step(step) => {
                steps.push(step);
                at = at.wrapping_add(step.mode.size());
            }
            Kind::End(end, cycles) => break (end, cycles),
        }
    };
    let extra = if let End::Branch { extra, .. } = end {
        extra
    } else {
        0
    };
    let steps_cycles: u32 = steps
        .iter()
        .map(|step| step.cycles + u32::from(may_cross(step)))
        .sum();
    Block {
        pc,
        steps,
        end,
        end_cycles,
        max_cycles: steps_cycles + end_cycles + extra,
    }
}

impl Region {
    /// Blocks that do not know each other.
    pub fn of(blocks: Vec<Block>) -> Self {
        Self {
            returns: vec![Vec::new(); blocks.len()],
            blocks,
        }
    }
}

impl Block {
    /// The same instructions, each in a block of its own.
    pub fn instructions(&self) -> impl Iterator<Item = Block> {
        let mut at = self.pc;
        let mut single = move |steps: Vec<Step>, end, end_cycles| {
            let pc = at;
            at = steps
                .first()
                .map_or(at, |step| step.pc.wrapping_add(step.mode.size()));
            Block {
                pc,
                steps,
                end,
                end_cycles,
                max_cycles: 0,
            }
        };
        let mut list: Vec<Block> = Vec::with_capacity(self.steps.len() + 1);
        for &step in &self.steps {
            let next = step.pc.wrapping_add(step.mode.size());
            list.push(single(vec![step], End::Continue(next), 0));
        }
        if self.end_cycles > 0 {
            list.push(single(Vec::new(), self.end, self.end_cycles));
        }
        list.into_iter()
    }

    /// Size of the instructions in bytes.
    pub fn size(&self) -> u16 {
        let end = match self.end {
            _ if self.end_cycles == 0 => 0,
            End::Branch { .. } => 2,
            End::Jump(_) | End::Call { .. } | End::Indirect { .. } => 3,
            _ => 1,
        };
        self.steps.iter().map(|step| step.mode.size()).sum::<u16>() + end
    }
}

impl End {
    /// Addresses where a block certainly starts after this end.
    fn followers(self, code: &impl Code) -> impl Iterator<Item = u16> {
        let list = match self {
            Self::Continue(next) | Self::Jump(next) => [Some(next), None],
            Self::Branch { taken, next, .. } => [Some(next), Some(taken)],
            Self::Call { target, back } => [Some(target), Some(back)],
            Self::Mask {
                op: Op::Cli | Op::Sei | Op::Plp,
                next,
            } => [Some(next), None],
            // The program usually goes on after an instruction left to the interpreter.
            Self::Interpret(pc) => [
                read(code, pc).map(|(i, _)| pc.wrapping_add(i.mode.size())),
                None,
            ],
            Self::Return | Self::Indirect { .. } | Self::Mask { .. } => [None, None],
        };
        list.into_iter().flatten()
    }
}

/// Only the block at `entry`, for code that can change: all its bytes belong to instructions that run together.
pub fn one_block(code: &impl Code, entry: u16) -> Option<Region> {
    let block = block(code, entry, &BTreeSet::from([entry]));
    let is_empty = block.steps.is_empty() && matches!(block.end, End::Interpret(_));
    (!is_empty).then(|| Region::of(vec![block]))
}

/// Follows the program from `entry`. Returns `None` when its first instruction is for the interpreter.
pub fn discover(code: &impl Code, entry: u16) -> Option<Region> {
    let mut starts = BTreeSet::from([entry]);
    let mut waiting = vec![entry];
    while let Some(pc) = waiting.pop() {
        for next in block(code, pc, &starts).end.followers(code) {
            let useful = !matches!(classify(code, next), Kind::End(End::Interpret(_), _));
            if useful && starts.len() < MAX_BLOCKS && starts.insert(next) {
                waiting.push(next);
            }
        }
    }
    // Blocks are read again: a start found late can lie inside a block read early.
    let mut blocks = vec![block(code, entry, &starts)];
    if blocks[0].steps.is_empty() && matches!(blocks[0].end, End::Interpret(_)) {
        return None;
    }
    blocks.extend(
        starts
            .iter()
            .filter(|&&pc| pc != entry)
            .map(|&pc| block(code, pc, &starts)),
    );
    let returns = returns(&blocks);
    Some(Region { blocks, returns })
}

/// For each block that returns, finds the calls inside the region that can lead to it.
fn returns(blocks: &[Block]) -> Vec<Vec<u16>> {
    let index: BTreeMap<u16, usize> = blocks
        .iter()
        .enumerate()
        .map(|(i, block)| (block.pc, i))
        .collect();
    let mut calls: BTreeMap<u16, BTreeSet<u16>> = BTreeMap::new();
    for block in blocks {
        if let End::Call { target, back } = block.end
            && index.contains_key(&target)
            && index.contains_key(&back)
        {
            calls.entry(target).or_default().insert(back);
        }
    }
    let mut found = vec![BTreeSet::new(); blocks.len()];
    for (target, backs) in calls {
        let mut seen = vec![false; blocks.len()];
        let mut waiting = vec![target];
        while let Some(pc) = waiting.pop() {
            let Some(&i) = index.get(&pc) else { continue };
            if std::mem::replace(&mut seen[i], true) {
                continue;
            }
            match blocks[i].end {
                End::Continue(next) | End::Jump(next) => waiting.push(next),
                End::Branch { taken, next, .. } => waiting.extend([taken, next]),
                // Another routine is called, then this one goes on.
                End::Call { back, .. } => waiting.push(back),
                End::Mask {
                    op: Op::Cli | Op::Sei | Op::Plp,
                    next,
                } => waiting.push(next),
                End::Return => found[i].extend(&backs),
                End::Indirect { .. } | End::Mask { .. } | End::Interpret(_) => {}
            }
        }
    }
    found
        .into_iter()
        .map(|backs| backs.into_iter().collect())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct At6000<'a>(&'a [u8]);

    impl Code for At6000<'_> {
        fn byte(&self, addr: u16) -> Option<u8> {
            self.0.get(usize::from(addr.checked_sub(0x6000)?)).copied()
        }
    }

    fn starts(region: &Region) -> Vec<u16> {
        region.blocks.iter().map(|block| block.pc).collect()
    }

    #[test]
    fn calls_branches_and_returns_are_followed() {
        // JSR 6009 / INX / JSR 6009 / NOP / RTS; 6009: BEQ +1 / DEX / RTS
        let code = At6000(&[
            0x20, 0x09, 0x60, 0xE8, 0x20, 0x09, 0x60, 0xEA, 0x60, 0xF0, 0x01, 0xCA, 0x60,
        ]);
        let region = discover(&code, 0x6000).unwrap();
        assert_eq!(
            starts(&region),
            [0x6000, 0x6003, 0x6007, 0x6009, 0x600B, 0x600C]
        );
        assert_eq!(
            region.returns[5],
            [0x6003, 0x6007],
            "the routine returns to both calls"
        );
        assert_eq!(
            region.returns[2], [0u16; 0],
            "nobody in the region calls the first routine"
        );
        let End::Branch { taken, extra, .. } = region.blocks[3].end else {
            panic!()
        };
        assert_eq!((taken, extra, region.blocks[3].max_cycles), (0x600C, 1, 3));
    }

    #[test]
    fn a_block_ends_before_what_the_interpreter_must_do() {
        // INX / unofficial 02
        let region = discover(&At6000(&[0xE8, 0x02]), 0x6000).unwrap();
        assert_eq!(starts(&region), [0x6000]);
        assert_eq!(region.blocks[0].end, End::Interpret(0x6001));
        assert!(discover(&At6000(&[0x02, 0xEA]), 0x6000).is_none());
    }

    #[test]
    fn an_instruction_cut_by_the_end_of_the_code_is_not_decoded() {
        let region = discover(&At6000(&[0xEA, 0xAD, 0x00]), 0x6000).unwrap();
        assert_eq!(region.blocks[0].end, End::Interpret(0x6001));
        assert!(discover(&At6000(&[]), 0x6000).is_none());
    }

    #[test]
    fn a_very_long_program_is_cut_into_limited_pieces() {
        let code = vec![0xEA; 0x8000];
        let region = discover(&At6000(&code), 0x6000).unwrap();
        assert_eq!(region.blocks.len(), MAX_BLOCKS);
        assert!(
            region
                .blocks
                .iter()
                .all(|block| block.steps.len() <= MAX_BLOCK_SIZE)
        );
    }
}
