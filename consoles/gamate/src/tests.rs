use cartshard_core::{
    Buttons, Console, FrameOutput, LoadError, Media, StateError, StateReader, StateWriter,
};
use cartshard_cpu65::Bus;

use crate::{FRAME_CYCLES, Gamate, HEIGHT, WIDTH};

/// A BIOS that jumps to 6020 and gives both interrupts to the cartridge. NMI goes to 6023 and IRQ to 6026.
fn bios() -> Vec<u8> {
    let mut bios = vec![0xEA; 0x1000];
    bios[..3].copy_from_slice(&[0x4C, 0x20, 0x60]);
    bios[0xFFA..].copy_from_slice(&[0x23, 0x60, 0x00, 0xF0, 0x26, 0x60]);
    bios
}

/// A cartridge with `code` at 6040, called from 6020, and interrupt routines that do nothing.
fn cartridge(size: usize, code: &[u8]) -> Vec<u8> {
    let mut rom = vec![0; size];
    rom[0x20..0x23].copy_from_slice(&[0x4C, 0x40, 0x60]);
    rom[0x23] = 0x40;
    rom[0x26] = 0x40;
    rom[0x40..0x40 + code.len()].copy_from_slice(code);
    rom
}

fn machine(rom: &[u8]) -> Gamate {
    let mut gamate = Gamate::new();
    gamate
        .load(&Media {
            cartridge: rom,
            bios: &bios(),
        })
        .unwrap();
    gamate
}

fn looping() -> Gamate {
    machine(&cartridge(0x8000, &[0x4C, 0x40, 0x60]))
}

fn random(state: &mut u32) -> u8 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    (*state >> 24) as u8
}

fn saved(gamate: &Gamate) -> Vec<u8> {
    let mut writer = StateWriter::default();
    gamate.save(&mut writer);
    writer.0
}

#[test]
fn ram_is_repeated_eight_times() {
    let mut gamate = looping();
    gamate.board.write(0x0123, 0x5A);
    gamate.board.write(0x1FFF, 0xA5);
    for copy in 0..8 {
        assert_eq!(gamate.board.read(copy * 0x400 + 0x123), 0x5A);
        assert_eq!(gamate.board.read(copy * 0x400 + 0x3FF), 0xA5);
    }
}

#[test]
fn an_unused_address_reads_as_its_upper_byte() {
    let mut gamate = looping();
    for addr in [
        0x2000, 0x3FFF, 0x5000, 0x5007, 0x53F8, 0x5400, 0x57FF, 0x5800, 0x59FF, 0x5B00, 0x5FFF,
    ] {
        gamate.board.write(addr, 0x99);
        assert_eq!(gamate.board.read(addr), (addr >> 8) as u8, "{addr:04X}");
    }
}

#[test]
fn the_detection_area_reads_with_its_two_low_bits_set() {
    let mut gamate = looping();
    for addr in [0x5A00, 0x5A7F, 0x5AFF] {
        assert_eq!(gamate.board.read(addr), 0x5B, "{addr:04X}");
    }
}

#[test]
fn sound_registers_are_stored() {
    let mut gamate = looping();
    for register in 0..16 {
        gamate.board.write(0x4000 + register, register as u8 * 3);
    }
    assert_eq!(
        gamate.board.registers.sound,
        std::array::from_fn(|i| i as u8 * 3)
    );
}

#[test]
fn sound_writes_are_given_with_their_time_in_both_modes() {
    // LDX #0, then: INX, STX 4008, JMP to INX. Nine cycles, or 18 clocks.
    let rom = cartridge(
        0x8000,
        &[0xA2, 0x00, 0xE8, 0x8E, 0x08, 0x40, 0x4C, 0x42, 0x60],
    );
    for native in [false, true] {
        let mut gamate = Gamate::new();
        gamate.set_native(native);
        gamate
            .load(&Media {
                cartridge: &rom,
                bios: &bios(),
            })
            .unwrap();
        let mut out = FrameOutput::default();
        gamate.run_frame(Buttons(0), &mut out);
        // 7 cycles of reset, two jumps, LDX and INX: the first STX starts at cycle 17, or clock 34.
        assert_eq!(out.sound[0].clock, 34);
        for (count, write) in out.sound.iter().take(1000).enumerate() {
            let expected = (34 + 18 * count as u32, 8, (count + 1) as u8);
            assert_eq!((write.clock, write.register, write.value), expected);
        }
        let last = out.sound.last().unwrap().clock;
        assert!((72_900 - 200..72_900).contains(&last));
        assert_eq!(gamate.sound_registers()[8], out.sound.last().unwrap().value);
        // The next frame has its own writes only.
        gamate.run_frame(Buttons(0), &mut out);
        assert!(out.sound[0].clock < 200);
    }
}

#[test]
fn a_pressed_button_reads_as_zero_and_each_button_has_its_bit() {
    let names = ["Up", "Down", "Left", "Right", "A", "B", "Start", "Select"];
    assert_eq!(looping().info().buttons, names);
    let mut gamate = looping();
    let mut out = FrameOutput::default();
    for bit in 0..8 {
        gamate.run_frame(Buttons(1 << bit), &mut out);
        for addr in [0x4400, 0x47FF] {
            assert_eq!(gamate.board.read(addr), !(1 << bit));
        }
    }
}

#[test]
fn the_link_cable_receives_a_byte_and_counts_the_bits_sent() {
    let mut gamate = looping();
    gamate.link_receive(0x42);
    assert_eq!(
        (gamate.board.read(0x4800), gamate.board.read(0x4BFF)),
        (0x42, 0x42)
    );
    let before = gamate.board.registers.link_bits_sent;
    gamate.board.read(0x4C00);
    gamate.board.write(0x4FFF, 0);
    assert_eq!(gamate.board.registers.link_bits_sent, before + 2);
}

#[test]
fn video_memory_is_reached_through_its_registers_and_their_copies() {
    let mut gamate = looping();
    let board = &mut gamate.board;
    // Plane 1, column 31, row 255, one byte at a time: the address then wraps to 0.
    board.write(0x5004, 0x80 | 31);
    board.write(0x5005, 255);
    board.write(0x5007, 0x11);
    board.write(0x53FF, 0x22);
    assert_eq!(
        (
            board.registers.screen.planes[1][0x1FFF],
            board.registers.screen.planes[1][0]
        ),
        (0x11, 0x22)
    );
    // One row at a time.
    board.write(0x5001, 0x40);
    board.write(0x5004, 0x80 | 31);
    board.write(0x5005, 254);
    board.write(0x5007, 0x33);
    assert_eq!(board.read(0x5006), 0x11);
    assert_eq!(board.read(0x5006), 0x00, "row 256 is row 0");
    assert_eq!(board.registers.screen.planes[1][0x1FDF], 0x33);
    board.write(0x5004, 0);
    board.write(0x5005, 0);
    assert_eq!(board.read(0x5006), 0, "plane 0 was not touched");
}

#[test]
fn a_plain_cartridge_and_the_repeated_bios_are_mapped_directly() {
    let mut rom = cartridge(0x8000, &[0x4C, 0x40, 0x60]);
    (rom[0x3FFF], rom[0x4000], rom[0x7FFF]) = (1, 2, 3);
    let mut gamate = machine(&rom);
    for (addr, value) in [
        (0x9FFF, 1),
        (0xA000, 2),
        (0xDFFF, 3),
        (0xE000, 0x4C),
        (0xF000, 0x4C),
        (0xFFFB, 0x60),
    ] {
        assert_eq!(gamate.board.read(addr), value, "{addr:04X}");
        gamate.board.write(addr, 0xEE);
        assert_eq!(gamate.board.read(addr), value, "{addr:04X} is read-only");
    }
    let mut small = machine(&cartridge(0x4000, &[0x4C, 0x40, 0x60]));
    assert_eq!(small.board.read(0x6040), 0x4C);
    assert_eq!(
        small.board.read(0xB123),
        0xB1,
        "nothing answers above a small cartridge"
    );
}

#[test]
fn only_c000_selects_the_upper_bank() {
    let mut rom = cartridge(0x80000, &[0x4C, 0x40, 0x60]);
    for bank in 0..32 {
        rom[bank * 0x4000 + 0x3FFF] = bank as u8;
        rom[bank * 0x4000 + 0x1000] = bank as u8;
    }
    let mut gamate = machine(&rom);
    for bank in (0..32).rev() {
        gamate.board.write(0xC000, bank);
        assert_eq!(
            (gamate.board.read(0xB000), gamate.board.read(0xDFFF)),
            (bank, bank)
        );
        assert_eq!(gamate.board.read(0x9FFF), 0, "the lower bank is fixed");
    }
    gamate.board.write(0xC000, 5);
    assert_eq!(gamate.unknown_bank_write(), None);
    gamate.board.write(0xC001, 7);
    assert_eq!(gamate.board.read(0xDFFF), 5);
    assert_eq!(gamate.unknown_bank_write(), Some(0xC001));
}

#[test]
fn a_bank_change_takes_effect_on_the_next_instruction() {
    let mut rom = cartridge(0x10000, &[0xA9, 0x01, 0x4C, 0x00, 0xA0]);
    // Both banks: STA C000. Bank 0 then stores 0A, bank 1 stores 0B.
    for (bank, value) in [(0, 0x0A), (1, 0x0B)] {
        let code = [0x8D, 0x00, 0xC0, 0xA9, value, 0x85, 0x10, 0x4C, 0x07, 0xA0];
        if bank == 0 {
            // Bank 0 is also at 6000, so its header must stay.
            rom[..3].copy_from_slice(&code[..3]);
            rom[3..10].copy_from_slice(&code[3..]);
        } else {
            rom[0x4000..0x400A].copy_from_slice(&code);
        }
    }
    let mut gamate = machine(&rom);
    gamate.run_frame(Buttons(0), &mut FrameOutput::default());
    assert_eq!(gamate.board.read(0x10), 0x0B);
}

#[test]
fn a_cartridge_with_several_games_also_selects_its_lower_bank() {
    let mut rom = cartridge(0x20000, &[0x4C, 0x40, 0x60]);
    for bank in 0..8 {
        rom[bank * 0x4000 + 0x3FFF] = bank as u8;
    }
    // Each game has its own header.
    for game in 0..4 {
        rom[game * 0x8000 + 5..][..25].copy_from_slice(b"COPYRIGHT BIT CORPORATION");
    }
    let mut gamate = machine(&rom);
    gamate.board.write(0x8000, 6);
    gamate.board.write(0xC000, 3);
    assert_eq!(
        (gamate.board.read(0x9FFF), gamate.board.read(0xDFFF)),
        (6, 3)
    );
    assert_eq!(gamate.unknown_bank_write(), None);
    let state = saved(&gamate);
    gamate.reset();
    assert_eq!(gamate.board.read(0x9FFF), 0);
    gamate.restore(&mut StateReader::new(&state)).unwrap();
    assert_eq!(gamate.board.read(0x9FFF), 6);
}

/// Sends the message at 6000, bit 2, then collects bit 1 of eight reads at 10, and reads 6000 once more into 11.
const CHECK: &[u8] = &[
    0xA2, 0x00, // LDX #0
    0xBD, 0x00, 0x70, // LDA 7000,X
    0xA0, 0x09, // LDY #9
    0x85, 0x12, // STA 12
    0xA9, 0x00, // LDA #0
    0x06, 0x12, // ASL 12
    0x90, 0x02, // BCC +2
    0xA9, 0x04, // LDA #4
    0x8D, 0x00, 0x60, // STA 6000
    0x88, // DEY
    0xD0, 0xF2, // BNE to LDA #0
    0xE8, // INX
    0xE0, 0x0F, // CPX #15
    0xD0, 0xE6, // BNE to LDA 7000,X
    0xA0, 0x08, // LDY #8
    0xAD, 0x00, 0x60, // LDA 6000
    0x4A, // LSR
    0x4A, // LSR
    0x26, 0x10, // ROL 10
    0x88, // DEY
    0xD0, 0xF6, // BNE to LDA 6000
    0xAD, 0x00, 0x60, // LDA 6000
];

#[test]
fn the_cartridge_chip_answers_the_message_of_the_bios_in_both_modes() {
    for (message, answer) in [(b"BIT CORPORATION", 0x47), (b"BIT CORPORATIOM", 0x00)] {
        // STA 11, then the same again and again.
        let mut code = CHECK.to_vec();
        code.extend([0x85, 0x11, 0x4C, 0x40, 0x60]);
        let mut rom = cartridge(0x8000, &code);
        rom[0x1000..0x100F].copy_from_slice(message);
        rom[0] = 0xF1;
        for native in [false, true] {
            let mut gamate = Gamate::new();
            gamate.set_native(native);
            gamate
                .load(&Media {
                    cartridge: &rom,
                    bios: &bios(),
                })
                .unwrap();
            for frame in 0..20 {
                gamate.run_frame(Buttons(0), &mut FrameOutput::default());
                // Stop between two rounds: 11 is stored, and 10 is complete.
                while gamate.cpu.pc != 0x6040 {
                    gamate.interpret(0).unwrap();
                }
                assert_eq!(gamate.board.ram[0x10], answer, "{native} {frame}");
                assert_eq!(gamate.board.ram[0x11], 0xF1);
            }
        }
    }
}

#[test]
fn impossible_file_sizes_are_refused() {
    let good_bios = bios();
    let mut gamate = Gamate::new();
    for size in [
        0, 1, 0x3FFF, 0x4001, 0x6000, 0x8001, 0xC000, 0x10001, 0x84000, 0x100000,
    ] {
        let media = Media {
            cartridge: &vec![0; size],
            bios: &good_bios,
        };
        assert_eq!(gamate.load(&media), Err(LoadError::CartridgeSize(size)));
    }
    for size in [0, 0xFFF, 0x2000] {
        let media = Media {
            cartridge: &[0; 0x8000],
            bios: &vec![0; size],
        };
        assert_eq!(gamate.load(&media), Err(LoadError::BiosSize(size)));
    }
}

/// The rules of the reference, written for one pixel. The machine uses a faster method.
fn expected_shade(planes: &[[u8; 0x2000]; 2], mode: u8, h: u8, v: u8, x: usize, y: usize) -> u8 {
    if mode & 0x80 != 0 {
        return 0;
    }
    let n = usize::from(v % 8);
    let special = matches!(v, 0xD0..=0xD7 | 0xE0..=0xE7 | 0xF0..=0xF7);
    let (row, column) = if mode & 0x20 != 0 && y < 16 {
        (0xD0 + y, x)
    } else if special && y < 8 - n {
        (0xF8 + n + y, x)
    } else {
        let scroll = if v <= 0xC7 { usize::from(v) } else { 0 };
        ((y + scroll) % 200, (x + usize::from(h)) % 256)
    };
    let bit = |plane: usize| planes[plane][row * 32 + column / 8] >> (7 - column % 8) & 1;
    if mode & 0x10 != 0 {
        bit(1) + 2 * bit(0)
    } else {
        bit(0) + 2 * bit(1)
    }
}

#[test]
fn every_scroll_value_and_display_mode_shows_the_right_pixels() {
    let mut gamate = looping();
    let mut seed = 0x1234_5678;
    for byte in gamate.board.registers.screen.planes.iter_mut().flatten() {
        *byte = random(&mut seed);
    }
    let planes = gamate.board.registers.screen.planes;
    let mut out = FrameOutput::default();
    let mut check = |mode, h, v| {
        gamate.board.registers.frame_cycle = 0;
        gamate.board.write(0x5001, mode);
        gamate.board.write(0x5002, h);
        gamate.board.write(0x5003, v);
        gamate.run_frame(Buttons(0), &mut out);
        assert_eq!(out.pixels.len(), WIDTH * HEIGHT);
        for (i, &shade) in out.pixels.iter().enumerate() {
            let (x, y) = (i % WIDTH, i / WIDTH);
            assert_eq!(
                shade,
                expected_shade(&planes, mode, h, v, x, y),
                "mode {mode:02X} h {h} v {v:02X} at {x},{y}"
            );
        }
    };
    for v in 0..=255 {
        check(0x00, 0, v);
        check(0x20, 3, v);
    }
    for h in 0..=255 {
        check(0x00, h, 0);
    }
    for mode in [0x10, 0x30, 0x80, 0xA0, 0x40] {
        check(mode, 77, 123);
    }
}

#[test]
fn the_output_says_how_many_lines_the_fixed_window_has() {
    let mut gamate = looping();
    let mut out = FrameOutput::default();
    for (mode, bar) in [(0x00, 0), (0x20, 16), (0x00, 0), (0xA0, 0), (0x60, 16)] {
        gamate.board.registers.frame_cycle = 0;
        gamate.board.write(0x5001, mode);
        gamate.run_frame(Buttons(0), &mut out);
        assert_eq!(out.bar, bar, "mode {mode:02X}");
    }
}

#[test]
fn a_register_change_during_the_frame_shows_from_the_right_line() {
    // LDY #14 / LDX #0 / DEX / BNE / DEY / BNE: 18,005 cycles. LDA #80 / STA 5001 then blanks the picture.
    let code = [
        0xA0, 14, 0xA2, 0, 0xCA, 0xD0, 0xFD, 0x88, 0xD0, 0xF8, 0xA9, 0x80, 0x8D, 0x01, 0x50, 0x4C,
        0x4F, 0x60,
    ];
    let mut gamate = machine(&cartridge(0x8000, &code));
    gamate.board.registers.screen.planes[0].fill(0xFF);
    let mut out = FrameOutput::default();
    gamate.run_frame(Buttons(0), &mut out);
    // The write starts at cycle 7 + 6 + 18,005 + 2 = 18,020, during line 74.
    assert!(out.pixels[..75 * WIDTH].iter().all(|&shade| shade == 1));
    assert!(out.pixels[75 * WIDTH..].iter().all(|&shade| shade == 0));
}

#[test]
fn the_timer_interrupts_every_16384_cycles_and_a_masked_request_waits() {
    // CLI, then count in X with INC 10 in the IRQ routine at 6030.
    let mut rom = cartridge(0x8000, &[0x58, 0x4C, 0x41, 0x60]);
    rom[0x26..0x29].copy_from_slice(&[0x4C, 0x30, 0x60]);
    rom[0x30..0x33].copy_from_slice(&[0xE6, 0x10, 0x40]);
    let mut gamate = machine(&rom);
    let mut out = FrameOutput::default();
    let frames = 200;
    for _ in 0..frames {
        gamate.run_frame(Buttons(0), &mut out);
    }
    let expected = frames * FRAME_CYCLES / 16_384;
    assert_eq!(u32::from(gamate.board.read(0x10)), expected % 256);

    // SEI first: several periods pass, but only one request waits. A long wait loop ends with CLI.
    rom[0x40..0x4C].copy_from_slice(&[
        0x78, 0xCA, 0xD0, 0xFD, 0x88, 0xD0, 0xFA, 0x58, 0xEA, 0x78, 0x4C, 0x4A,
    ]);
    rom[0x4C] = 0x60;
    let mut gamate = machine(&rom);
    for _ in 0..12 {
        gamate.run_frame(Buttons(0), &mut out);
    }
    assert_eq!(gamate.board.read(0x10), 1);
}

#[test]
fn a_received_byte_raises_one_nmi_even_when_irq_is_masked() {
    let mut rom = cartridge(0x8000, &[0x78, 0x4C, 0x41, 0x60]);
    rom[0x23..0x26].copy_from_slice(&[0x4C, 0x30, 0x60]);
    rom[0x30..0x33].copy_from_slice(&[0xE6, 0x11, 0x40]);
    let mut gamate = machine(&rom);
    let mut out = FrameOutput::default();
    gamate.run_frame(Buttons(0), &mut out);
    gamate.link_receive(1);
    gamate.run_frame(Buttons(0), &mut out);
    gamate.run_frame(Buttons(0), &mut out);
    assert_eq!(gamate.board.read(0x11), 1);
}

#[test]
fn a_frame_lasts_36450_cycles_on_average() {
    let mut gamate = looping();
    let mut out = FrameOutput::default();
    for _ in 0..100 {
        gamate.run_frame(Buttons(0), &mut out);
        assert!(gamate.board.registers.frame_cycle < 7);
    }
    assert_eq!(FRAME_CYCLES, 36_450);
    let info = gamate.info();
    assert_eq!((info.clock_hz, info.clocks_per_frame), (4_433_000, 72_900));
}

#[test]
fn an_unofficial_opcode_stops_the_machine_with_its_address() {
    let mut gamate = machine(&cartridge(0x8000, &[0xEA, 0x02]));
    let mut out = FrameOutput::default();
    gamate.run_frame(Buttons(0), &mut out);
    let fault = out.fault.unwrap();
    assert_eq!((fault.pc, fault.opcode), (0x6041, 0x02));
    gamate.reset();
    gamate.board.registers.screen.planes[0].fill(0);
    gamate.run_frame(Buttons(0), &mut out);
    assert!(out.fault.is_some(), "the program is still the same");
    let mut healthy = looping();
    healthy.run_frame(Buttons(0), &mut out);
    assert_eq!(out.fault, None, "the output is reused");
}

#[test]
fn the_debugger_changes_nothing() {
    let mut gamate = looping();
    gamate.board.write(0x5004, 3);
    gamate.board.write(0x5007, 9);
    let before = saved(&gamate);
    for addr in 0..=0xFFFF {
        gamate.debug().peek(addr);
    }
    assert_eq!(saved(&gamate), before);
    assert_eq!(gamate.debug().peek(0x6040), 0x4C);
    let registers = gamate.debug().registers();
    assert_eq!(
        registers.iter().map(|r| r.0).collect::<Vec<_>>(),
        ["PC", "A", "X", "Y", "S", "P"]
    );
}

/// Fills video memory and RAM with changing values, uses the scroll registers and reads the buttons.
fn busy() -> Gamate {
    machine(&cartridge(
        0x8000,
        &[
            0x58, 0xE8, 0x8E, 0x07, 0x50, 0xAD, 0x00, 0x44, 0x95, 0x20, 0xEE, 0x02, 0x50, 0x86,
            0x05, 0xA5, 0x05, 0x8D, 0x02, 0x50, 0x4C, 0x41, 0x60,
        ],
    ))
}

#[test]
fn a_restored_state_gives_the_same_frames() {
    let (mut first, mut second) = (busy(), busy());
    let (mut out1, mut out2) = (FrameOutput::default(), FrameOutput::default());
    for frame in 0..5 {
        first.run_frame(Buttons(frame), &mut out1);
    }
    let state = saved(&first);
    second.restore(&mut StateReader::new(&state)).unwrap();
    for frame in 0..5 {
        first.run_frame(Buttons(frame * 7), &mut out1);
        second.run_frame(Buttons(frame * 7), &mut out2);
        assert_eq!(out1, out2);
    }
    assert_eq!(saved(&first), saved(&second));
}

#[test]
fn a_foreign_or_damaged_state_is_refused_or_harmless() {
    let mut gamate = busy();
    let mut out = FrameOutput::default();
    gamate.run_frame(Buttons(0), &mut out);
    let state = saved(&gamate);
    assert_eq!(
        looping().restore(&mut StateReader::new(&state)),
        Err(StateError::OtherMachine)
    );
    for length in [0, 1, 40, state.len() - 1] {
        assert_eq!(
            gamate.restore(&mut StateReader::new(&state[..length])),
            Err(StateError::Length)
        );
        assert_eq!(saved(&gamate), state, "an error changes nothing");
    }
    let mut long = state.clone();
    long.push(0);
    assert_eq!(
        gamate.restore(&mut StateReader::new(&long)),
        Err(StateError::Length)
    );

    let mut seed = 0xC0FF_EE01;
    for _ in 0..3000 {
        let mut damaged = state.clone();
        for _ in 0..=random(&mut seed) % 4 {
            // Half of the changes hit the small values, the rest any byte.
            let wide = usize::from(random(&mut seed)) * 256 + usize::from(random(&mut seed));
            let at = if random(&mut seed) & 1 == 0 {
                wide % 80
            } else {
                wide % state.len()
            };
            damaged[at] = random(&mut seed);
        }
        if gamate.restore(&mut StateReader::new(&damaged)).is_ok() {
            gamate.run_frame(Buttons(0), &mut out);
            assert_eq!(out.pixels.len(), WIDTH * HEIGHT);
        }
    }
}

#[test]
fn the_start_up_screen_can_be_skipped() {
    // The BIOS waits for 40,000 cycles, or more than one frame, before it starts the cartridge.
    let mut slow = bios();
    // LDX #20, then: LDY #0, DEY, BNE, DEX, BNE. JMP 6020.
    slow[..13].copy_from_slice(&[
        0xA2, 0x20, 0xA0, 0x00, 0x88, 0xD0, 0xFD, 0xCA, 0xD0, 0xF8, 0x4C, 0x20, 0x60,
    ]);
    let mut never = bios();
    never[..3].copy_from_slice(&[0x4C, 0x00, 0xF0]);
    for (bios, starts) in [(slow, true), (never, false)] {
        let mut gamate = Gamate::new();
        gamate
            .load(&Media {
                cartridge: &cartridge(0x8000, &[0x4C, 0x40, 0x60]),
                bios: &bios,
            })
            .unwrap();
        assert!(gamate.cpu.pc >= 0xF000);
        gamate.skip_start_up();
        assert_eq!((0x6000..0xE000).contains(&gamate.cpu.pc), starts);
    }
}

#[test]
fn a_cartridge_is_recognised_by_its_content() {
    let recognises = crate::CONSOLE.recognises;
    assert!(recognises(crate::LANTERN_RUN));
    let mut commercial = vec![0; 0x4000];
    assert!(!recognises(&commercial));
    commercial[5..30].copy_from_slice(b"COPYRIGHT BIT CORPORATION");
    assert!(recognises(&commercial));
    commercial.push(0);
    assert!(!recognises(&commercial), "a wrong size");
    assert!(!recognises(&[]));
}
