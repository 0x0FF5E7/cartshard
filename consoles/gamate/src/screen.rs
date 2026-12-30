//! The screen: two bitplanes, eight registers, and a picture drawn line by line.
//!
//! The console has no sprites, no tiles and no pause between two pictures. A game draws everything byte after byte
//! through one register, while the screen reads the same memory. A line is drawn here as late as possible: before a
//! register changes, or at the end of the frame. A change in the middle of a picture therefore shows from the right
//! line.
//!
//! One line of the panel is refreshed three times: once with plane 0 and twice with plane 1. This is where the four
//! shades come from. Only their result is reproduced here.
//!
//! Wiki: *Gamate-Graphics*.

/// Pixels in a line.
pub const WIDTH: usize = 160;
/// Lines in a picture. cc65 counts 152, but Kevtris measured 150.
pub const HEIGHT: usize = 150;
/// CPU cycles in a line: 486 clocks of the crystal.
pub const LINE_CYCLES: u32 = 243;

/// Bytes in a bitplane, and in one of its rows.
const PLANE: usize = 0x2000;
const ROW: usize = 32;

// Bits of register `5001`.
const BLANK: u8 = 0x80;
const STEP_ROW: u8 = 0x40;
const FIXED_WINDOW: u8 = 0x20;
const WINDOW_LINES: usize = 16;
const SWAP_PLANES: u8 = 0x10;

/// Spreads eight pixels into eight bytes of value 0 or 1, the leftmost pixel in the lowest byte.
const SPREAD: [u64; 256] = {
    let mut table = [0; 256];
    let mut byte = 0;
    while byte < 256 {
        let mut pixel = 0;
        while pixel < 8 {
            table[byte] |= ((byte as u64 >> (7 - pixel)) & 1) << (8 * pixel);
            pixel += 1;
        }
        byte += 1;
    }
    table
};

/// The video memory, its registers, and the picture being drawn.
pub struct Screen {
    pub planes: [[u8; PLANE]; 2],
    /// Register `5001`. Bit 0 stops the refresh on real hardware and must never be used: it has no effect here.
    pub mode: u8,
    pub scroll_x: u8,
    pub scroll_y: u8,
    /// Position of the next access, below `PLANE`.
    pub address: u16,
    pub plane: u8,
    /// Drawing can be turned off to measure the rest. The machine cannot see the difference.
    pub drawing: bool,
    /// Lines already drawn in this frame.
    drawn: usize,
    /// The first line of this frame came from the fixed window.
    fixed: bool,
    /// When the next line starts, or never once all are drawn.
    next_line: u32,
    pixels: Vec<u8>,
}

impl Screen {
    pub fn new() -> Self {
        Self {
            planes: [[0; PLANE]; 2],
            mode: 0,
            scroll_x: 0,
            scroll_y: 0,
            address: 0,
            plane: 0,
            drawing: true,
            drawn: 0,
            fixed: false,
            next_line: 0,
            pixels: vec![0; WIDTH * HEIGHT],
        }
    }

    /// Writes to one of the eight registers at this time of the frame.
    pub fn write(&mut self, register: u16, value: u8, frame_cycle: u32) {
        // Only lines that started before this write keep the old values. The real screen reads its memory while it
        // draws, so a change may show inside a line there. This is not reproduced.
        while self.next_line < frame_cycle {
            self.draw_line();
        }
        match register {
            1 => self.mode = value,
            2 => self.scroll_x = value,
            3 => self.scroll_y = value,
            4 => {
                self.plane = value >> 7;
                self.address = self.address & !0x1F | u16::from(value & 0x1F);
            }
            5 => self.address = self.address & 0x1F | u16::from(value) << 5,
            7 => {
                self.planes[usize::from(self.plane & 1)][usize::from(self.address) % PLANE] = value;
                self.advance();
            }
            _ => {}
        }
    }

    /// Reads register `5006`, which moves to the next byte.
    pub fn read_data(&mut self) -> u8 {
        let value = self.peek_data();
        self.advance();
        value
    }

    /// The same byte, without moving.
    pub fn peek_data(&self) -> u8 {
        self.planes[usize::from(self.plane & 1)][usize::from(self.address) % PLANE]
    }

    fn advance(&mut self) {
        let step = if self.mode & STEP_ROW != 0 {
            ROW as u16
        } else {
            1
        };
        self.address = (self.address + step) % PLANE as u16;
    }

    /// Draws the lines that are left and starts the next frame. Returns how many lines the fixed window shows.
    pub fn end_frame(&mut self, out: &mut Vec<u8>) -> usize {
        while self.drawn < HEIGHT {
            self.draw_line();
        }
        self.drawn = 0;
        self.next_line = 0;
        out.clear();
        out.extend_from_slice(&self.pixels);
        if self.fixed { WINDOW_LINES } else { 0 }
    }

    /// Row of video memory and first column shown on a screen line.
    ///
    /// Two points are not certain. For the scroll values `D0-D7`, `E0-E7` and `F0-F7`, this follows the text of
    /// Kevtris: `F0` fixes eight lines and `F7` one, and MAME does the opposite. When such a value meets the fixed
    /// window, no source says which one wins: the window does here.
    fn source(&self, line: usize) -> (usize, usize) {
        let in_block = usize::from(self.scroll_y % 8);
        if self.mode & FIXED_WINDOW != 0 && line < WINDOW_LINES {
            return (0xD0 + line, 0);
        }
        match self.scroll_y {
            0xD0..=0xD7 | 0xE0..=0xE7 | 0xF0..=0xF7 if line < 8 - in_block => {
                (0xF8 + in_block + line, 0)
            }
            0..=0xC7 => (
                (line + usize::from(self.scroll_y)) % 200,
                usize::from(self.scroll_x),
            ),
            _ => (line, usize::from(self.scroll_x)),
        }
    }

    fn draw_line(&mut self) {
        if self.drawn == 0 {
            self.fixed = self.mode & (FIXED_WINDOW | BLANK) == FIXED_WINDOW;
        }
        let (row, column) = self.source(self.drawn);
        let line = &mut self.pixels[self.drawn * WIDTH..][..WIDTH];
        self.drawn += 1;
        self.next_line = if self.drawn < HEIGHT {
            self.next_line + LINE_CYCLES
        } else {
            u32::MAX
        };
        if !self.drawing {
            return;
        }
        if self.mode & BLANK != 0 {
            line.fill(0);
            return;
        }
        let [low, high] = if self.mode & SWAP_PLANES != 0 {
            [1, 0]
        } else {
            [0, 1]
        };
        let eight = |plane: usize, block: usize| {
            let row = &self.planes[plane][row * ROW..][..ROW];
            let first = column / 8 + block;
            let pair = u16::from_be_bytes([row[first % ROW], row[(first + 1) % ROW]]);
            SPREAD[usize::from((pair << (column % 8)) >> 8)]
        };
        for (block, pixels) in line.as_chunks_mut::<8>().0.iter_mut().enumerate() {
            *pixels = (eight(low, block) | eight(high, block) << 1).to_le_bytes();
        }
    }
}
