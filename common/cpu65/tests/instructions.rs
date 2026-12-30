//! Runs the external per-instruction tests of `SingleStepTests/65x02`, folder `6502/v1`.
//!
//! They are too large for the repository. Download them, then:
//! `CARTSHARD_CPU_TESTS=<folder> cargo test --release -p cartshard-cpu65 -- --ignored`

use std::path::Path;

use cartshard_cpu65::{Bus, Cpu, decode};

/// Reads the numbers and strings of a test file, in order. The structure of the files never changes, so this is enough.
struct Reader<'a> {
    text: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn seek(&mut self, wanted: &[u8]) -> bool {
        while self.at < self.text.len() {
            if self.text[self.at..].starts_with(wanted) {
                self.at += wanted.len();
                return true;
            }
            self.at += 1;
        }
        false
    }

    fn number(&mut self) -> u16 {
        while !self.text[self.at].is_ascii_digit() {
            self.at += 1;
        }
        let mut value = 0;
        while self.text[self.at].is_ascii_digit() {
            value = value * 10 + u16::from(self.text[self.at] - b'0');
            self.at += 1;
        }
        value
    }

    /// Moves past the next `[` and returns true, or past the closing `]` of the list and returns false.
    fn next_item(&mut self) -> bool {
        loop {
            self.at += 1;
            match self.text[self.at - 1] {
                b'[' => return true,
                b']' => return false,
                _ => {}
            }
        }
    }

    fn state(&mut self, ram: &mut Vec<(u16, u8)>) -> Cpu {
        assert!(self.seek(b"\"pc\""));
        let pc = self.number();
        let mut byte = || self.number() as u8;
        let (s, a, x, y, p) = (byte(), byte(), byte(), byte(), byte());
        assert!(self.seek(b"\"ram\": ["));
        ram.clear();
        while self.next_item() {
            ram.push((self.number(), self.number() as u8));
            self.next_item();
        }
        Cpu { a, x, y, s, p, pc }
    }

    fn cycles(&mut self, list: &mut Vec<(u16, u8, bool)>) {
        assert!(self.seek(b"\"cycles\": ["));
        list.clear();
        while self.next_item() {
            let (addr, value) = (self.number(), self.number() as u8);
            let start = self.at;
            self.next_item();
            let write = self.text[start..self.at].windows(5).any(|w| w == b"write");
            list.push((addr, value, write));
        }
    }
}

struct Flat {
    memory: Vec<u8>,
    seen: Vec<(u16, u8, bool)>,
}

impl Bus for Flat {
    fn read(&mut self, addr: u16) -> u8 {
        let value = self.memory[usize::from(addr)];
        self.seen.push((addr, value, false));
        value
    }

    fn write(&mut self, addr: u16, value: u8) {
        self.memory[usize::from(addr)] = value;
        self.seen.push((addr, value, true));
    }
}

fn run_file(path: &Path) -> usize {
    let text = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut reader = Reader { text: &text, at: 0 };
    let mut bus = Flat {
        memory: vec![0; 0x10000],
        seen: Vec::new(),
    };
    let (mut ram, mut expected_ram, mut cycles) = (Vec::new(), Vec::new(), Vec::new());
    let mut count = 0;
    while reader.seek(b"\"initial\"") {
        let mut cpu = reader.state(&mut ram);
        let expected = reader.state(&mut expected_ram);
        reader.cycles(&mut cycles);
        for &(addr, value) in &ram {
            bus.memory[usize::from(addr)] = value;
        }
        bus.seen.clear();
        let start = cpu;
        let used = cpu.step(&mut bus).expect("official instruction").cycles;
        let context = || format!("{} test {count}, from {start:?}", path.display());
        assert_eq!(cpu, expected, "{}", context());
        assert_eq!(used as usize, cycles.len(), "cycle count, {}", context());
        for &(addr, value) in &expected_ram {
            assert_eq!(
                bus.memory[usize::from(addr)],
                value,
                "memory {addr:04X}, {}",
                context()
            );
        }
        // Useless reads of the program, the stack and page zero have no effect and are left out. Every access that is
        // made must exist on the real bus, in the same order, and no write may be missing.
        let mut real = cycles.iter();
        for access in &bus.seen {
            assert!(
                real.any(|c| c == access),
                "access {access:X?} not on the bus, {}",
                context()
            );
        }
        let writes = |list: &[(u16, u8, bool)]| list.iter().filter(|c| c.2).count();
        assert_eq!(writes(&bus.seen), writes(&cycles), "writes, {}", context());
        for &(addr, _) in ram.iter().chain(&expected_ram) {
            bus.memory[usize::from(addr)] = 0;
        }
        count += 1;
    }
    count
}

#[test]
#[ignore = "needs the external test files, see the top of this file"]
fn every_official_opcode_matches_the_external_tests() {
    let folder = std::env::var("CARTSHARD_CPU_TESTS")
        .expect("CARTSHARD_CPU_TESTS must name the folder of the tests");
    let (mut opcodes, mut cases) = (0, 0);
    for opcode in 0..=255u8 {
        if decode(opcode).is_some() {
            let count = run_file(&Path::new(&folder).join(format!("{opcode:02x}.json")));
            assert!(
                count >= 1000,
                "opcode {opcode:02X}: only {count} tests found"
            );
            opcodes += 1;
            cases += count;
        }
    }
    assert_eq!(opcodes, 151);
    println!("{cases} cases");
}
