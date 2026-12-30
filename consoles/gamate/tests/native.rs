//! Native code and the interpreter side by side: the whole state must be the same after every frame.

use cartshard_core::{Buttons, Console, FrameOutput, Media, StateWriter};
use cartshard_gamate::{Gamate, LANTERN_RUN, OPEN_BIOS};

struct Pair {
    machines: [Gamate; 2],
    outs: [FrameOutput; 2],
    states: [StateWriter; 2],
    frame: usize,
}

impl Pair {
    fn new(cartridge: &[u8]) -> Self {
        let machine = |native| {
            let mut gamate = Gamate::new();
            gamate.set_native(native);
            gamate
                .load(&Media {
                    cartridge,
                    bios: OPEN_BIOS,
                })
                .unwrap();
            gamate
        };
        Self {
            machines: [machine(false), machine(true)],
            outs: Default::default(),
            states: Default::default(),
            frame: 0,
        }
    }

    fn frame(&mut self, input: Buttons) {
        for ((machine, out), state) in self
            .machines
            .iter_mut()
            .zip(&mut self.outs)
            .zip(&mut self.states)
        {
            machine.run_frame(input, out);
            state.0.clear();
            machine.save(state);
        }
        assert!(
            self.outs[0] == self.outs[1],
            "the pictures differ at frame {}",
            self.frame
        );
        assert!(
            self.states[0] == self.states[1],
            "the states differ at frame {}",
            self.frame
        );
        self.frame += 1;
    }

    fn native_share(&self) -> f64 {
        assert_eq!(self.machines[0].instructions().native, 0);
        assert_eq!(
            self.machines[0].instructions().total,
            self.machines[1].instructions().total
        );
        self.machines[1].instructions().native_share()
    }
}

/// Presses random buttons, each time for some frames.
struct Hands(u32, u8, u32);

impl Hands {
    fn next(&mut self) -> Buttons {
        if self.2 == 0 {
            self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            // Mostly A and Start, which this game uses.
            self.1 =
                [0, 0, 1 << 4, 1 << 4, 1 << 6, (self.0 >> 8) as u8][(self.0 >> 24) as usize % 6];
            self.2 = 2 + (self.0 >> 16) % 24;
        }
        self.2 -= 1;
        Buttons(self.1)
    }
}

fn play(frames: usize) -> f64 {
    let mut pair = Pair::new(LANTERN_RUN);
    let mut hands = Hands(7, 0, 0);
    for _ in 0..frames {
        let input = hands.next();
        pair.frame(input);
    }
    pair.native_share()
}

#[test]
fn lantern_run_is_native_and_identical() {
    assert_eq!(play(3000), 1.0);
}

#[test]
#[ignore = "takes long without --release: cargo test --release -p cartshard-gamate -- --ignored"]
fn both_modes_are_identical_over_100_000_frames() {
    println!("{:.3} % native", play(100_000) * 100.0);
}

#[test]
fn a_machine_that_does_not_draw_has_the_same_state() {
    let mut pair = Pair::new(LANTERN_RUN);
    for machine in &mut pair.machines {
        for frame in 0..200 {
            machine.set_drawing(frame % 2 == 0);
            machine.run_frame(
                Buttons(if frame == 40 { 1 << 6 } else { 0 }),
                &mut pair.outs[0],
            );
        }
        machine.set_drawing(true);
    }
    let mut hands = Hands(3, 0, 0);
    for _ in 0..200 {
        pair.frame(hands.next());
    }
}

#[test]
fn received_bytes_reach_both_modes_at_the_same_instruction() {
    let mut pair = Pair::new(include_bytes!("../asm/built/boot_test.bin"));
    for frame in 0..600u32 {
        if frame % 3 == 0 {
            for machine in &mut pair.machines {
                machine.link_receive(frame as u8);
            }
        }
        pair.frame(Buttons(if frame % 100 < 20 { 1 << 4 } else { 0 }));
    }
    assert_eq!(pair.native_share(), 1.0);
}

#[test]
fn a_banked_cartridge_is_identical() {
    // Bank 0 is fixed. Each other bank counts in its own address, writes to the screen and selects the next one.
    let mut rom = vec![0xEA; 0x20000];
    rom[0x20..0x29].copy_from_slice(&[0x4C, 0x40, 0x60, 0x60, 0, 0, 0x4C, 0x60, 0x60]);
    rom[0x40..0x4A].copy_from_slice(&[0xA9, 0x01, 0x85, 0x0C, 0x8D, 0x00, 0xC0, 0x4C, 0x00, 0xA0]);
    rom[0x60..0x63].copy_from_slice(&[0xE6, 0x7F, 0x60]);
    for bank in 1..8u8 {
        let next = if bank == 7 { 1 } else { bank + 1 };
        let code = [
            0xA2,
            bank * 3,
            0xF6,
            0x80,
            0xB5,
            0x80,
            0x8D,
            0x07,
            0x50,
            0xCA,
            0xD0,
            0xF6,
            0x20,
            0x70,
            0x60,
            0xA9,
            next,
            0x8D,
            0x00,
            0xC0,
        ];
        let at = usize::from(bank) * 0x4000;
        rom[at..at + code.len()].copy_from_slice(&code);
        // The next instruction comes from the next bank.
        rom[at + code.len()..at + code.len() + 3].copy_from_slice(&[0x4C, 0x00, 0xA0]);
    }
    rom[0x70..0x74].copy_from_slice(&[0xEE, 0x02, 0x50, 0x60]);
    let mut pair = Pair::new(&rom);
    for frame in 0..600u32 {
        pair.frame(Buttons(frame as u8));
    }
    assert_eq!(pair.native_share(), 1.0);
}

#[test]
fn code_compiled_behind_the_game_changes_nothing() {
    let media = Media {
        cartridge: LANTERN_RUN,
        bios: OPEN_BIOS,
    };
    let mut machines = [true, false].map(|native| {
        let mut gamate = Gamate::new();
        gamate.set_native(native);
        gamate.set_background(true);
        gamate.load(&media).unwrap();
        gamate
    });
    let mut out = [FrameOutput::default(), FrameOutput::default()];
    for frame in 0..3_000u32 {
        // Without a pause, the test would end before the first native code is ready.
        if frame % 100 == 0 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let input = Buttons(if frame % 90 < 4 {
            1 << 6
        } else {
            u8::from(frame % 50 < 8) << 4
        });
        let states = [0, 1].map(|i| {
            machines[i].run_frame(input, &mut out[i]);
            let mut state = StateWriter::default();
            machines[i].save(&mut state);
            state.0
        });
        assert!(states[0] == states[1], "state after frame {frame}");
        assert!(out[0] == out[1], "output of frame {frame}");
    }
    let instructions = machines[0].instructions();
    let share = instructions.native_share();
    assert!(share > 0.5, "{share}");
    assert!(
        instructions.first > 0,
        "the first instructions cannot be native yet"
    );
    assert_eq!(instructions.interpreted_otherwise(), 0);
    assert_eq!(machines[1].instructions().native_share(), 0.0);
}

#[test]
fn code_in_ram_compiled_behind_the_game_changes_nothing() {
    // 6040: copies 10 bytes from 6080 to 0300 / loop: JSR 0300 / INC 80 / BNE loop / INC 0301, a new version / JMP loop.
    // 6080: LDA #0 / ADC 81 / STA 81 / STA 4000 / RTS
    let mut rom = vec![0xEA; 0x8000];
    rom[0x20..0x29].copy_from_slice(&[0x4C, 0x40, 0x60, 0x60, 0, 0, 0x60, 0, 0]);
    let code = [
        0xA2, 0x09, 0xBD, 0x80, 0x60, 0x9D, 0x00, 0x03, 0xCA, 0x10, 0xF7, 0x20, 0x00, 0x03, 0xE6,
        0x80, 0xD0, 0xF9, 0xEE, 0x01, 0x03, 0x4C, 0x4B, 0x60,
    ];
    rom[0x40..0x40 + code.len()].copy_from_slice(&code);
    rom[0x80..0x8A].copy_from_slice(&[0xA9, 0x00, 0x65, 0x81, 0x85, 0x81, 0x8D, 0x00, 0x40, 0x60]);
    let mut pair = Pair::new(&rom);
    pair.machines[1].set_background(true);
    let media = Media {
        cartridge: &rom,
        bios: OPEN_BIOS,
    };
    pair.machines[1].load(&media).unwrap();
    for frame in 0..600 {
        if frame % 20 == 0 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        pair.frame(Buttons(0));
    }
    let instructions = pair.machines[1].instructions();
    assert!(instructions.rewritten > 0 && instructions.first > 0);
    assert_eq!(instructions.interpreted_otherwise(), 0);
    assert!(pair.native_share() > 0.5, "{}", pair.native_share());
}
