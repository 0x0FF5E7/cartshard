//! Native code of memory that can change: RAM, and an instruction cut by the end of its bank.
//!
//! Each version remembers its bytes, and starts only while they are in memory. One version is one block, so that every
//! byte belongs to instructions that run. A program that writes new code again and again gets a new version each time,
//! so their number and the work that waits are limited.

use std::collections::BTreeMap;

use crate::compiler::{Compiler, Entry, Job};
use crate::emit::Own;
use crate::region::{self, Code, Region};
use crate::{Compile, Found, Memory, RAM};

/// Beyond this, all versions are forgotten and their memory is given back.
const MOST: usize = 256;
/// Answers to come, beyond which nothing more is asked.
const BUSY: usize = 16;

/// Native code and the bytes it was made from.
struct Version {
    start: u16,
    bytes: Vec<u8>,
    entries: Vec<Entry>,
}

/// All the code that can change. The code of the cartridge never comes here, so it pays nothing for these comparisons.
pub struct Versions {
    when: Compile,
    chip: bool,
    list: Vec<Version>,
    /// The versions that hold an instruction at each address.
    at: BTreeMap<u16, Vec<usize>>,
    /// Exists from the first code of this kind.
    compiler: Option<Compiler>,
}

/// The code at `entry`, as it is now.
struct Present<'a, 'm> {
    memory: &'a Memory<'m>,
    entry: u16,
    chip: bool,
}

impl Code for Present<'_, '_> {
    fn byte(&self, addr: u16) -> Option<u8> {
        // Code in RAM ends with the RAM. Elsewhere, only the instruction that the bank cuts matters.
        let is_near = if self.entry < 0x2000 {
            addr < 0x2000
        } else {
            addr.wrapping_sub(self.entry) < 3
        };
        is_near.then(|| self.memory.byte(addr, self.chip)).flatten()
    }
}

impl Version {
    fn is_present(&self, memory: &Memory, chip: bool) -> bool {
        let mut addr = self.start;
        self.bytes.iter().all(|&byte| {
            let present = memory.byte(addr, chip);
            addr = addr.wrapping_add(1);
            present == Some(byte)
        })
    }
}

impl Versions {
    pub fn new(chip: bool, when: Compile) -> Self {
        Self {
            when,
            chip,
            list: Vec::new(),
            at: BTreeMap::new(),
            compiler: None,
        }
    }

    /// The native code whose bytes are in memory now. The newest version is tried first.
    pub fn find(&mut self, pc: u16, memory: &Memory, fixed: [Option<u32>; 8]) -> Found {
        self.receive();
        if self.present(pc, memory).is_none() {
            if self.compiler.as_ref().is_some_and(|c| c.waiting() >= BUSY) {
                return Found::Making;
            }
            if !self.compile(pc, memory, fixed) {
                return Found::Nothing;
            }
            self.receive();
        }
        let version = self.present(pc, memory).map(|index| &self.list[index]);
        let entry = version.and_then(|version| version.entries.iter().find(|e| e.pc == pc));
        match entry {
            Some(entry) => Found::Ready(*entry),
            None => Found::Making,
        }
    }

    /// Answers to come.
    pub fn waiting(&self) -> usize {
        self.compiler.as_ref().map_or(0, Compiler::waiting)
    }

    fn present(&self, pc: u16, memory: &Memory) -> Option<usize> {
        let known = self.at.get(&pc)?;
        let is_present = |&&index: &&usize| self.list[index].is_present(memory, self.chip);
        known.iter().rev().find(is_present).copied()
    }

    /// False when there is no instruction at this address.
    fn compile(&mut self, pc: u16, memory: &Memory, fixed: [Option<u32>; 8]) -> bool {
        let code = Present {
            memory,
            entry: pc,
            chip: self.chip,
        };
        let Some(mut region) = region::one_block(&code, pc) else {
            return false;
        };
        let mut exact: Vec<_> = region.blocks[0].instructions().collect();
        let mut size = region.blocks[0].size();
        let is_ram = pc < 0x2000;
        if !is_ram {
            exact.truncate(1);
            size = exact[0].size();
            region.blocks.clear();
        }
        if self.list.len() == MOST {
            // The entries go before the native code that they start.
            self.list.clear();
            self.at.clear();
            self.compiler = None;
        }
        let index = self.list.len();
        for block in &exact {
            self.at.entry(block.pc).or_default().push(index);
        }
        let bytes = (0..size).map_while(|i| memory.byte(pc.wrapping_add(i), self.chip));
        self.list.push(Version {
            start: pc,
            bytes: bytes.collect(),
            entries: Vec::new(),
        });
        let job = Job {
            places: vec![index; region.blocks.len()],
            region,
            can_move: false,
            own: is_ram.then_some(Own {
                start: pc % RAM as u16,
                size,
            }),
            fixed,
            exact_places: vec![index; exact.len()],
            exact: Region::of(exact),
        };
        self.compiler
            .get_or_insert_with(|| Compiler::new(self.when))
            .add(job);
        true
    }

    fn receive(&mut self) {
        while let Some(done) = self.compiler.as_mut().and_then(Compiler::receive) {
            for (index, new) in done {
                let entries = &mut self.list[index].entries;
                match entries.iter_mut().find(|entry| entry.pc == new.pc) {
                    Some(entry) => entry.add(new),
                    None => entries.push(new),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_never_stops_writing_code_cannot_fill_the_memory() {
        let mut versions = Versions::new(false, Compile::Now);
        let mut ram = [0xEA; RAM];
        for number in 0..3 * MOST {
            // LDA #low / LDX #high / RTS
            ram[..5].copy_from_slice(&[0xA9, number as u8, 0xA2, (number >> 8) as u8, 0x60]);
            let memory = Memory {
                ram: &mut ram,
                rom: &[],
                windows: [0; 8],
            };
            let found = versions.find(0, &memory, [None; 8]);
            assert!(matches!(found, Found::Ready(_)), "{number}");
            assert!(versions.list.len() <= MOST && versions.at[&0].len() <= MOST);
        }
    }

    #[test]
    fn the_work_that_waits_is_limited() {
        let mut versions = Versions::new(false, Compile::Behind);
        let mut ram = [0xEA; RAM];
        for number in 0..=255 {
            ram[..3].copy_from_slice(&[0xA9, number, 0x60]);
            let memory = Memory {
                ram: &mut ram,
                rom: &[],
                windows: [0; 8],
            };
            versions.find(0, &memory, [None; 8]);
            assert!(versions.waiting() <= BUSY + 2);
        }
    }

    #[test]
    fn hardware_registers_and_unofficial_opcodes_are_never_compiled() {
        let mut versions = Versions::new(false, Compile::Now);
        let memory = Memory {
            ram: &mut [0x02; RAM],
            rom: &[],
            windows: [0; 8],
        };
        for pc in [0x0000, 0x1FFF, 0x2000, 0x5000, 0x5FFF] {
            let found = versions.find(pc, &memory, [None; 8]);
            assert!(matches!(found, Found::Nothing), "{pc:04X}");
        }
    }
}
