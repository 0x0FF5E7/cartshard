//! The open BIOS, with the cartridge built from `asm/boot_test.s` and with small programs that call one routine.

use cartshard_core::{Buttons, Console, FrameOutput, Media, StateWriter};
use cartshard_gamate::{Gamate, OPEN_BIOS};

const BOOT_TEST: &[u8] = include_bytes!("../asm/built/boot_test.bin");

// Addresses used by the test cartridge.
const STARTED: u16 = 0x20;
const IRQS: u16 = 0x21;
const RECEIVED: u16 = 0x22;
const DAMAGED: u16 = 0x23;

fn booted() -> (Gamate, FrameOutput) {
    let mut gamate = Gamate::new();
    gamate
        .load(&Media {
            cartridge: BOOT_TEST,
            bios: OPEN_BIOS,
        })
        .unwrap();
    let mut out = FrameOutput::default();
    // The start-up screen lasts about one second.
    for _ in 0..90 {
        gamate.run_frame(Buttons(0), &mut out);
        if gamate.debug().peek(STARTED) == 1 {
            break;
        }
    }
    (gamate, out)
}

#[test]
fn the_cartridge_starts_and_receives_its_interrupts() {
    let (mut gamate, mut out) = booted();
    assert_eq!(gamate.debug().peek(STARTED), 1);
    let before = gamate.debug().peek(IRQS);
    // 45 frames last 100 timer periods, give or take one.
    for _ in 0..45 {
        gamate.run_frame(Buttons(0), &mut out);
        assert_eq!(out.fault, None);
    }
    let irqs = gamate.debug().peek(IRQS).wrapping_sub(before);
    assert!((99..=101).contains(&irqs), "{irqs}");

    for byte in [0x42, 0x00, 0xFF] {
        gamate.link_receive(byte);
        gamate.run_frame(Buttons(0), &mut out);
        assert_eq!(gamate.debug().peek(RECEIVED), byte);
    }
    assert_eq!(
        gamate.debug().peek(DAMAGED),
        0,
        "an interrupt changed A, X or Y in the main program"
    );
}

#[test]
fn the_bios_counters_run_even_when_the_cartridge_disables_its_routines() {
    let (mut gamate, mut out) = booted();
    // Holding A makes the test cartridge clear 0C.
    gamate.run_frame(Buttons(1 << 4), &mut out);
    let read = |gamate: &mut Gamate| {
        let debug = gamate.debug();
        let long = [0x0E, 0x0F, 0x10, 0x11].map(|addr| debug.peek(addr));
        (debug.peek(IRQS), debug.peek(0x0B), u32::from_be_bytes(long))
    };
    let before = read(&mut gamate);
    for _ in 0..200 {
        gamate.run_frame(Buttons(1 << 4), &mut out);
    }
    let after = read(&mut gamate);
    assert_eq!(after.0, before.0);
    // 200 frames last 445 timer periods.
    let long = after.2 - before.2;
    assert!((444..=446).contains(&long), "{long}");
    assert_eq!(after.1.wrapping_sub(before.1), long as u8);
}

/// The machine after one call.
struct Called {
    gamate: Gamate,
    planes: [Vec<u8>; 2],
    /// A, X and Y.
    registers: [u8; 3],
    /// Screen mode.
    mode: u8,
    /// Without the call itself.
    cycles: u32,
}

impl Called {
    fn ram(&mut self, addr: u16) -> u8 {
        self.gamate.debug().peek(addr)
    }

    /// Eight rows of one column.
    fn cell(&self, plane: usize, column: usize, y: usize) -> [u8; 8] {
        std::array::from_fn(|row| self.planes[plane][(y + row) % 256 * 32 + column])
    }

    /// Cells of video memory that are not empty, as column and row.
    fn cells(&self, plane: usize) -> Vec<(usize, usize)> {
        (0..32 * 25)
            .map(|cell| (cell % 32, cell / 32))
            .filter(|&(column, row)| self.cell(plane, column, row * 8) != [0; 8])
            .collect()
    }
}

const TILES_0: u16 = 0x7000;
const TILES_1: u16 = 0x7800;
const DATA: u16 = 0x6400;

/// A different byte for each row of each tile, never 0.
fn tile_row(plane: usize, tile: usize, row: usize) -> u8 {
    ((tile * 8 + row) * (37 + 74 * plane) % 255) as u8 + 1
}

fn tile(plane: usize, tile: usize) -> [u8; 8] {
    std::array::from_fn(|row| tile_row(plane, tile, row))
}

/// Stores `memory`, clears the screen, writes `video` as plane, column, row and value, then calls a routine.
fn call(
    routine: u16,
    [a, x, y]: [u8; 3],
    memory: &[(u16, u8)],
    video: &[(u8, u8, u8, u8)],
    data: &[u8],
) -> Called {
    let mut code = vec![0x20, 0x0C, 0xF0]; // JSR F00C
    let mut store = |addr: u16, value: u8| {
        let [low, high] = addr.to_le_bytes();
        code.extend([0xA9, value, 0x8D, low, high]); // LDA #, STA
    };
    for &(plane, column, row, value) in video {
        store(0x5004, plane << 7 | column);
        store(0x5005, row);
        store(0x5007, value);
    }
    // Pointers to the tiles.
    for (addr, base) in [(6, TILES_0), (8, TILES_1)] {
        store(addr, base as u8);
        store(addr + 1, (base >> 8) as u8);
    }
    for &(addr, value) in memory {
        store(addr, value);
    }
    let [low, high] = routine.to_le_bytes();
    if routine > 0xF009 {
        code.push(0x78); // SEI: an interrupt would be counted in the duration. The waits need them.
    }
    // The writes to 400F are only marks: their time is known.
    code.extend([0xA9, a, 0xA2, x, 0xA0, y, 0x8D, 0x0F, 0x40]);
    code.extend([0x20, low, high, 0x8D, 0x0F, 0x40]);
    // STA F0, STX F1, STY F2, INC F3, then wait.
    code.extend([0x85, 0xF0, 0x86, 0xF1, 0x84, 0xF2, 0xE6, 0xF3]);
    let end = 0x6800 + code.len() as u16;
    code.extend([0x4C, end as u8, (end >> 8) as u8]);
    assert!(code.len() <= 0x800);

    let mut rom = vec![0; 0x8000];
    rom[0x20..0x23].copy_from_slice(&[0x4C, 0x00, 0x68]);
    rom[0x23] = 0x60;
    rom[0x26] = 0x60;
    // The font: glyph n has the rows of tile n.
    for glyph in 0..69 {
        rom[0x29 + glyph * 8..][..8].copy_from_slice(&tile(0, glyph));
    }
    rom[usize::from(DATA) - 0x6000..][..data.len()].copy_from_slice(data);
    rom[0x800..][..code.len()].copy_from_slice(&code);
    for (plane, base) in [TILES_0, TILES_1].into_iter().enumerate() {
        for number in 0..256 {
            let at = usize::from(base) - 0x6000 + number * 8;
            rom[at..at + 8].copy_from_slice(&tile(plane, number));
        }
    }

    let mut gamate = Gamate::new();
    gamate
        .load(&Media {
            cartridge: &rom,
            bios: OPEN_BIOS,
        })
        .unwrap();
    let mut out = FrameOutput::default();
    let mut marks = Vec::new();
    for frame in 0..300 {
        gamate.run_frame(Buttons(0), &mut out);
        assert_eq!(out.fault, None);
        marks.extend(
            out.sound
                .iter()
                .map(|write| (frame * 72_900 + write.clock) / 2),
        );
        if gamate.debug().peek(0xF3) != 0 {
            break;
        }
    }
    assert_eq!(gamate.debug().peek(0xF3), 1, "the routine did not return");
    let registers = [0xF0, 0xF1, 0xF2].map(|addr| gamate.debug().peek(addr));
    let mut state = StateWriter::default();
    gamate.save(&mut state);
    let video = &state.0[state.0.len() - 0x4000..];
    Called {
        planes: [video[..0x2000].to_vec(), video[0x2000..].to_vec()],
        gamate,
        registers,
        // Before the video memory: 1 KB of RAM, the write address, the plane and both scroll values.
        mode: state.0[state.0.len() - 0x4000 - 0x400 - 2 - 4],
        // Without STA and JSR.
        cycles: marks[1] - marks[0] - 10,
    }
}

/// `00/01` points to the data.
const FROM_DATA: [(u16, u8); 2] = [(0, DATA as u8), (1, (DATA >> 8) as u8)];

#[test]
fn a_wait_ends_when_the_counter_is_high_enough_and_clears_it() {
    for (routine, ticks) in [(0xF003, 8), (0xF006, 5), (0xF009, 24)] {
        // Long enough already.
        let mut called = call(routine, [9, 8, 7], &[(0x0B, ticks)], &[], &[]);
        assert!(called.ram(0x0B) < ticks);
        assert_eq!(called.registers, [0, 8, 7]);
        // From zero, the long counter shows the time.
        let mut called = call(routine, [9, 8, 7], &[(0x0B, 0), (0x11, 0)], &[], &[]);
        let waited = called.ram(0x11);
        assert!((ticks..=ticks + 3).contains(&waited), "{waited}");
    }
}

#[test]
fn the_screen_is_cleared_but_not_the_rows_below() {
    let video = [
        (0, 0, 0, 1),
        (1, 31, 0xC7, 2),
        (0, 3, 0xC8, 3),
        (1, 4, 0xFF, 4),
    ];
    let called = call(0xF00C, [0; 3], &[], &video, &[]);
    let left: Vec<u8> = called
        .planes
        .concat()
        .into_iter()
        .filter(|&b| b != 0)
        .collect();
    assert_eq!(left, [3, 4]);
}

#[test]
fn the_work_area_is_cleared_and_nothing_else() {
    let video = [
        (0, 0, 0xE5, 1),
        (0, 0, 0xE6, 2),
        (0, 30, 0xFE, 3),
        (0, 0, 0xFF, 4),
        (1, 0, 0xE6, 5),
    ];
    let called = call(0xF00F, [0; 3], &[], &video, &[]);
    let left: Vec<u8> = called
        .planes
        .concat()
        .into_iter()
        .filter(|&b| b != 0)
        .collect();
    assert_eq!(left, [1, 4, 5]);
}

#[test]
fn text_uses_the_font_of_the_cartridge() {
    let called = call(0xF012, [0, 21, 19], &FROM_DATA, &[], b"\x070 9AZaz");
    // Zero, space, nine, A, Z, a and z. X is rounded down to a multiple of 8.
    for (place, glyph) in [1, 0, 10, 11, 36, 37, 62].into_iter().enumerate() {
        assert_eq!(called.cell(1, 2 + place, 19), tile(0, glyph), "{place}");
    }
    assert_eq!(called.cells(1).iter().map(|cell| cell.0).max(), Some(8));
    assert_eq!(called.cells(0), []);
}

#[test]
fn an_image_is_drawn_column_by_column_in_both_planes() {
    let data: Vec<u8> = (1..=60).collect();
    let memory = [
        FROM_DATA[0],
        FROM_DATA[1],
        (2, DATA as u8 + 30),
        (3, FROM_DATA[1].1),
        (0x1C, 24),
        (0x1D, 10),
    ];
    let called = call(0xF015, [0, 0x10, 5], &memory, &[], &data);
    for plane in 0..2 {
        for (column, bytes) in data[30 * plane..][..30].chunks(10).enumerate() {
            let drawn: Vec<u8> = (5..15)
                .map(|y| called.planes[plane][y * 32 + 2 + column])
                .collect();
            assert_eq!(drawn, bytes);
        }
        let drawn = called.planes[plane].iter().filter(|&&byte| byte != 0);
        assert_eq!(drawn.count(), 30);
    }
    assert_eq!(called.registers[1], 0x10);
}

/// Row 2: tile 5 three times, two empty places, tile 200. Row 18: tile 9.
const PAIRS: [u8; 14] = [2, 5, 3, 0, 2, 200, 1, 0xFF, 18, 9, 1, 0xFF, 0xFE, 77];
const PLAIN: [u8; 14] = [2, 5, 5, 5, 0, 0, 200, 0xFF, 18, 9, 0xFF, 0xFE, 77, 77];
const PLACES: [(usize, usize, usize); 5] =
    [(0, 2, 5), (1, 2, 5), (2, 2, 5), (5, 2, 200), (0, 18, 9)];

#[test]
fn both_kinds_of_tile_map_draw_the_same_picture() {
    for (routine, map) in [(0xF018, PAIRS), (0xF01E, PLAIN)] {
        let called = call(routine, [0; 3], &FROM_DATA, &[(0, 3, 20, 0x99)], &map);
        for plane in 0..2 {
            for (column, row, number) in PLACES {
                assert_eq!(called.cell(plane, column, row * 8), tile(plane, number));
            }
        }
        // Tile 0 leaves what was there.
        assert_eq!(called.planes[0][20 * 32 + 3], 0x99);
        assert_eq!(called.cells(1).len(), 5);
    }
}

#[test]
fn a_map_longer_than_a_page_is_read_to_its_end() {
    let mut map = Vec::new();
    for row in 0..18 {
        map.push(row);
        map.extend((0..20).map(|column| row * 7 + column + 1));
        map.push(0xFF);
    }
    map.push(0xFE);
    let called = call(0xF01E, [0; 3], &FROM_DATA, &[], &map);
    for row in 0..18 {
        for column in 0..20 {
            let expected = tile(1, row * 7 + column + 1);
            assert_eq!(called.cell(1, column, row * 8), expected);
        }
    }
}

#[test]
fn both_kinds_of_tile_map_fill_the_work_area() {
    for (routine, map) in [(0xF01B, PAIRS), (0xF021, PLAIN)] {
        let called = call(routine, [0; 3], &FROM_DATA, &[(0, 7, 0xE6, 0x99)], &map);
        let mut expected = vec![0; 25 * 32];
        for (column, row, number) in PLACES {
            expected[row * 32 + column] = number as u8;
        }
        assert_eq!(called.planes[0][0xE6 * 32..0xFF * 32], expected);
    }
}

/// All sprites off, then the bytes of some of them.
fn sprites(list: &[(u16, [u8; 3], [u8; 3])]) -> Vec<(u16, u8)> {
    let mut memory: Vec<(u16, u8)> = (0..16)
        .flat_map(|sprite| [(0x23 + 8 * sprite, 0xFF), (0x28 + 8 * sprite, 0xFF)])
        .collect();
    for (sprite, now, before) in list {
        let at = 0x21 + 8 * sprite;
        memory.extend((at..).zip(*now));
        memory.extend((at + 5..).zip(*before));
    }
    memory
}

const OFF: [u8; 3] = [0, 0, 0xFF];

#[test]
fn the_sprite_table_is_cleared() {
    let mut called = call(
        0xF024,
        [0; 3],
        &[(0x21, 1), (0x23, 2), (0x28, 3), (0xA0, 4)],
        &[],
        &[],
    );
    for sprite in 0..16 {
        assert_eq!(called.ram(0x23 + 8 * sprite), 0xFF);
        assert_eq!(called.ram(0x28 + 8 * sprite), 0xFF);
    }
    assert_eq!(called.ram(0x21), 1, "the positions stay");
}

/// Two planes of a picture, sixteen pixels wide for each sprite column.
fn blend(
    called: &Called,
    background: [u8; 2],
    x: usize,
    y: usize,
    tiles: &[(usize, usize, usize)],
) {
    let bit = |byte: u8, pixel: usize| byte >> (7 - pixel % 8) & 1;
    for py in 0..200 {
        for px in 0..256 {
            let mut expected = background.map(|byte| bit(byte, px));
            for &(left, top, number) in tiles {
                let (left, top) = (x + left, y + top);
                if (left..left + 8).contains(&px) && (top..top + 8).contains(&py) {
                    let shade =
                        [0, 1].map(|plane| bit(tile_row(plane, number, py - top), px - left));
                    if shade != [0, 0] {
                        expected = shade;
                    }
                }
            }
            let seen = [0, 1].map(|plane| bit(called.planes[plane][py * 32 + px / 8], px));
            assert_eq!(seen, expected, "x {px} y {py}");
        }
    }
}

#[test]
fn a_new_sprite_is_drawn_at_any_pixel_and_colour_0_is_transparent() {
    for (x, y) in [(16, 24), (19, 29), (23, 1), (153, 140)] {
        let called = call(
            0xF027,
            [1, 2, 3],
            &sprites(&[(8, [x, y, 5], OFF)]),
            &[],
            &[],
        );
        blend(&called, [0, 0], x.into(), y.into(), &[(0, 0, 5)]);
        assert_eq!(called.registers, [1, 2, 3]);
        let called = call(
            0xF027,
            [1, 2, 3],
            &sprites(&[(7, [x, y, 5], OFF)]),
            &[],
            &[],
        );
        let large = [(0, 0, 5), (8, 0, 6), (0, 8, 7), (8, 8, 8)];
        blend(&called, [0, 0], x.into(), y.into(), &large);
    }
}

#[test]
fn a_sprite_keeps_the_background_under_its_empty_pixels() {
    let video: Vec<_> = (24..40)
        .flat_map(|row| [(0, 2, row, 0xA5), (1, 2, row, 0x3C), (0, 3, row, 0x5A)])
        .collect();
    let called = call(
        0xF027,
        [0; 3],
        &sprites(&[(9, [18, 28, 5], OFF)]),
        &video,
        &[],
    );
    for row in 0..8 {
        let sprite = [0, 1].map(|plane| u16::from(tile_row(plane, 5, row)) << 6);
        let hidden = sprite[0] | sprite[1];
        for (plane, background) in [0xA55A, 0x3C00].into_iter().enumerate() {
            let at = (28 + row) * 32 + 2;
            let seen = u16::from_be_bytes([called.planes[plane][at], called.planes[plane][at + 1]]);
            assert_eq!(
                seen,
                background & !hidden | sprite[plane],
                "plane {plane} row {row}"
            );
        }
    }
}

#[test]
fn an_old_sprite_is_replaced_by_the_tiles_of_the_work_area() {
    // Tile numbers around column 2, row 3.
    let video: Vec<_> = (0..4)
        .flat_map(|row| {
            (0..4).map(move |column| (0, 1 + column, 0xE6 + 2 + row, 40 + 4 * row + column))
        })
        .collect();
    for (sprite, size) in [(8, 2), (0, 3)] {
        let called = call(
            0xF027,
            [0; 3],
            &sprites(&[(sprite, OFF, [21, 30, 1])]),
            &video,
            &[],
        );
        for plane in 0..2 {
            for row in 0..size {
                for column in 0..size {
                    let number = 40 + 4 * (row + 1) + column + 1;
                    assert_eq!(
                        called.cell(plane, 2 + column, (3 + row) * 8),
                        tile(plane, number)
                    );
                }
            }
            assert_eq!(called.cells(plane).len(), size * size);
        }
    }
}

#[test]
fn all_old_sprites_go_before_the_new_ones_are_drawn_in_order() {
    let list = [
        (8, [16, 24, 5], OFF),
        (9, [16, 24, 6], OFF),
        (10, OFF, [16, 24, 1]),
    ];
    let called = call(0xF027, [0; 3], &sprites(&list), &[], &[]);
    // Sprite 9 is above 8, and the tile 0 under both comes from the work area.
    for plane in 0..2 {
        let expected = std::array::from_fn(|row| {
            [5, 6]
                .iter()
                .fold(tile_row(plane, 0, row), |under, &number| {
                    let hidden = tile_row(0, number, row) | tile_row(1, number, row);
                    under & !hidden | tile_row(plane, number, row)
                })
        });
        assert_eq!(called.cell(plane, 2, 24), expected);
    }
}

#[test]
fn a_rectangle_is_filled_in_one_plane() {
    for (routine, plane) in [(0xF02A, 0), (0xF02D, 1)] {
        let called = call(
            routine,
            [0x6D, 10, 0xC6],
            &[(0x1C, 25), (0x1D, 3)],
            &[],
            &[],
        );
        let filled: Vec<usize> = (0..0x2000)
            .filter(|&at| called.planes[plane][at] == 0x6D)
            .collect();
        let expected: Vec<usize> = (0xC6..0xC9)
            .flat_map(|row| (1..4).map(move |column| row * 32 + column))
            .collect();
        assert_eq!(filled, expected);
        assert_eq!(called.cells(1 - plane), []);
    }
}

#[test]
fn random_numbers_go_through_every_state() {
    // The next bit is bit 4 with bit 10. Zero acts like FFFF.
    for start in [0, 0xFFFF, 0x358A, 0x0010, 0x0400] {
        let mut called = call(
            0xF030,
            [0; 3],
            &[(0x12, start as u8), (0x13, (start >> 8) as u8)],
            &[],
            &[],
        );
        let state: u16 = if start == 0 { 0xFFFF } else { start };
        let state = state << 1 | (state >> 4 ^ state >> 10) & 1;
        assert_eq!([called.ram(0x12), called.ram(0x13)], state.to_le_bytes());
        assert_eq!(called.registers[0], state as u8);
    }
}

#[test]
fn a_number_becomes_text_without_its_first_zeros() {
    for (number, text) in [
        ([0x12, 0x34, 0x56], b"123456"),
        ([0, 0, 0], b"     0"),
        ([0, 0x09, 0], b"   900"),
        ([0x05, 0, 0x01], b" 50001"),
    ] {
        let mut called = call(0xF033, number, &[], &[], &[]);
        let written: Vec<u8> = (0xA1..=0xA7).map(|addr| called.ram(addr)).collect();
        assert_eq!(written[0], 6, "the length comes first, as for a text");
        assert_eq!(written[1..], *text);
    }
}

#[test]
fn routines_keep_the_screen_mode_that_the_game_asks_for() {
    // 20 keeps the fixed window on.
    for (extra, drawing, storing) in [(0, 0x40, 0x00), (0x20, 0x60, 0x20)] {
        for (routine, mode) in [
            (0xF000, drawing),
            (0xF00C, drawing),
            (0xF00F, drawing),
            (0xF012, drawing),
            (0xF015, drawing),
            (0xF018, drawing),
            (0xF01E, drawing),
            (0xF027, drawing),
            (0xF02A, drawing),
            (0xF02D, drawing),
            (0xF01B, storing),
            (0xF021, storing),
        ] {
            let mut memory = sprites(&[]);
            memory.extend(FROM_DATA);
            memory.extend([(0x15, extra), (0x1C, 8), (0x1D, 8)]);
            let called = call(routine, [0; 3], &memory, &[], &[0xFE]);
            assert_eq!(called.mode, mode, "{routine:04X}");
        }
    }
}

#[test]
fn a_routine_lasts_as_long_as_the_original() {
    let long = |routine: u16, registers: [u8; 3], memory: &[(u16, u8)], data: &[u8]| {
        call(routine, registers, memory, &[], data).cycles
    };
    let mut size = FROM_DATA.to_vec();
    size.extend([(2, 0), (3, 0x71), (0x1C, 32), (0x1D, 32)]);
    // Measured from outside on an original BIOS, with the same calls.
    for (routine, cycles, original) in [
        (0xF00C, long(0xF00C, [0; 3], &[], &[]), 123_663),
        (
            0xF012,
            long(0xF012, [0; 3], &FROM_DATA, b"\x05AAAAA"),
            1_134,
        ),
        (0xF015, long(0xF015, [0; 3], &size, &[]), 5_245),
        (
            0xF018,
            long(0xF018, [0; 3], &FROM_DATA, &[0, 1, 2, 0xFF, 0xFE]),
            1_098,
        ),
        (
            0xF01E,
            long(0xF01E, [0; 3], &FROM_DATA, &[0, 1, 1, 0xFF, 0xFE]),
            1_254,
        ),
        (
            0xF01B,
            long(0xF01B, [0; 3], &FROM_DATA, &[0, 1, 2, 0xFF, 0xFE]),
            7_827,
        ),
        (0xF027, long(0xF027, [0; 3], &sprites(&[]), &[]), 3_163),
        (
            0xF027,
            long(0xF027, [0; 3], &sprites(&[(8, [19, 24, 1], OFF)]), &[]),
            7_751,
        ),
        (
            0xF027,
            long(0xF027, [0; 3], &sprites(&[(0, [19, 24, 1], OFF)]), &[]),
            17_100,
        ),
        (
            0xF027,
            long(0xF027, [0; 3], &sprites(&[(0, OFF, [16, 24, 1])]), &[]),
            7_705,
        ),
        (0xF02A, long(0xF02A, [0; 3], &size, &[]), 1_331),
        (0xF030, long(0xF030, [0; 3], &[], &[]), 87),
        (0xF033, long(0xF033, [0; 3], &[], &[]), 211),
    ] {
        let ratio = f64::from(cycles) / f64::from(original);
        assert!(
            (0.95..1.05).contains(&ratio),
            "{routine:04X}: {cycles} for {original}"
        );
    }
}
