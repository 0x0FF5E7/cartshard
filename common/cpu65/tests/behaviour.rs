use cartshard_cpu65::{Bus, Cpu, UnofficialOpcode, disassemble};

struct Ram(Vec<u8>);

impl Bus for Ram {
    fn read(&mut self, addr: u16) -> u8 {
        self.0[usize::from(addr)]
    }
    fn write(&mut self, addr: u16, value: u8) {
        self.0[usize::from(addr)] = value;
    }
}

fn ram(parts: &[(u16, &[u8])]) -> Ram {
    let mut memory = vec![0; 0x10000];
    for (addr, bytes) in parts {
        memory[usize::from(*addr)..][..bytes.len()].copy_from_slice(bytes);
    }
    Ram(memory)
}

#[test]
fn reset_reads_its_vector_and_masks_interrupts() {
    let mut bus = ram(&[(0xFFFC, &[0x34, 0x12])]);
    let mut cpu = Cpu::default();
    assert_eq!(cpu.reset(&mut bus), 7);
    assert_eq!(cpu.pc, 0x1234);
    assert_eq!(cpu.s, 0xFD);
    assert!(cpu.irq_masked());
}

#[test]
fn irq_and_nmi_save_the_state_and_rti_restores_it() {
    let mut bus = ram(&[
        (0xFFFA, &[0x00, 0x90]),
        (0xFFFE, &[0x00, 0x80]),
        (0x8000, &[0x40]),
        (0x9000, &[0x40]),
    ]);
    for nmi in [false, true] {
        let start = Cpu {
            a: 1,
            x: 2,
            y: 3,
            s: 0x01,
            p: 0b1110_1011,
            pc: 0x7FFE,
        };
        let mut cpu = start;
        assert_eq!(
            if nmi {
                cpu.nmi(&mut bus)
            } else {
                cpu.irq(&mut bus)
            },
            7
        );
        assert_eq!(cpu.pc, if nmi { 0x9000 } else { 0x8000 });
        assert!(cpu.irq_masked());
        // The stack wraps inside its page, and the saved flags have the break bit clear.
        assert_eq!(cpu.s, 0xFE);
        assert_eq!(
            (bus.0[0x101], bus.0[0x100], bus.0[0x1FF]),
            (0x7F, 0xFE, 0b1110_1011)
        );
        assert_eq!(cpu.step(&mut bus).map(|step| step.cycles), Ok(6));
        assert_eq!(cpu, start);
    }
}

#[test]
fn an_unofficial_opcode_is_reported_and_changes_nothing() {
    let mut bus = ram(&[(0x0200, &[0x02])]);
    let mut cpu = Cpu {
        pc: 0x0200,
        ..Cpu::default()
    };
    let before = cpu;
    assert_eq!(
        cpu.step(&mut bus),
        Err(UnofficialOpcode {
            pc: 0x0200,
            opcode: 0x02
        })
    );
    assert_eq!(cpu, before);
}

#[test]
fn a_change_of_the_interrupt_mask_counts_one_instruction_late_except_for_rti() {
    // Instruction, status before, byte on the stack, expected status after, IRQ held back after this instruction.
    let cases = [
        (0x58, true, 0x00, false, true),  // CLI
        (0x78, false, 0x00, true, false), // SEI
        (0x28, true, 0x00, false, true),  // PLP
        (0x28, false, 0x04, true, false),
        (0x40, true, 0x00, false, false), // RTI
        (0x40, false, 0x04, true, true),
        (0xEA, true, 0x00, true, true), // NOP
        (0xEA, false, 0x00, false, false),
    ];
    for (opcode, before, stacked, after, held) in cases {
        let mut bus = ram(&[(0x0200, &[opcode]), (0x01F1, &[stacked])]);
        let mut cpu = Cpu {
            pc: 0x0200,
            s: 0xF0,
            p: if before { 0x24 } else { 0x20 },
            ..Cpu::default()
        };
        let step = cpu.step(&mut bus).unwrap();
        assert_eq!(
            (cpu.irq_masked(), step.irq_held),
            (after, held),
            "opcode {opcode:02X}, mask {before}"
        );
    }
}

#[test]
fn indirect_jump_keeps_the_nmos_page_bug() {
    let mut bus = ram(&[
        (0x0200, &[0x6C, 0xFF, 0x03]),
        (0x03FF, &[0x34]),
        (0x0300, &[0x12]),
        (0x0400, &[0x56]),
    ]);
    let mut cpu = Cpu {
        pc: 0x0200,
        ..Cpu::default()
    };
    assert_eq!(cpu.step(&mut bus).map(|step| step.cycles), Ok(5));
    assert_eq!(cpu.pc, 0x1234);
}

#[test]
fn disassembly_is_readable() {
    let text = |bytes: [u8; 3]| disassemble(0x6000, bytes);
    assert_eq!(text([0xA9, 0x10, 0]), "LDA #$10");
    assert_eq!(text([0x91, 0x20, 0]), "STA ($20),Y");
    assert_eq!(text([0x6C, 0xFF, 0x12]), "JMP ($12FF)");
    assert_eq!(text([0xD0, 0xFE, 0]), "BNE $6000");
    assert_eq!(text([0x0A, 0, 0]), "ASL A");
    assert_eq!(text([0x02, 0, 0]), ".byte $02");
}
