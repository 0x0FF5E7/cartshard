//! Replays: a starting state, the buttons of each frame and a hash of each picture.
//!
//! A replay is a recording for the player, and a test for the developer: a deterministic machine gives the same
//! pictures again, whatever the PC, the mode (native or interpreted) or the version of the program. The hash of each
//! picture tells the first frame where this is no longer true.
//!
//! The values that cheats keep are part of the recording, because they change the game like a button does.
//!
//! Wiki: *States-and-Replays*, *File-Formats*.

use crate::{Buttons, Console, FrameOutput, StateError, StateReader, StateWriter, hash};

const MAGIC: [u8; 8] = *b"CSREPLAY";
/// The second version added the values that cheats keep.
const VERSION: u8 = 2;
/// Bytes of one frame in a file: the buttons and the hash.
const FRAME: usize = 1 + 8;

/// A recorded session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replay {
    state: Vec<u8>,
    /// The frames where the values kept by the cheats change, in order.
    kept: Vec<(usize, Vec<(u16, u8)>)>,
    /// Buttons of each frame.
    pub inputs: Vec<u8>,
    hashes: Vec<u64>,
}

/// Why a replay cannot be read or is not the same any more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplayError {
    /// This is not a replay, or it is damaged.
    Format,
    /// Its starting state is refused, most often because it belongs to another game.
    State(StateError),
    /// The picture of this frame, counted from 0, is not the recorded one.
    Different {
        /// Number of the frame.
        frame: usize,
    },
}

impl std::fmt::Display for ReplayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Format => f.write_str("this is not a replay, or it is damaged"),
            Self::State(error) => write!(f, "{error}"),
            Self::Different { frame } => write!(f, "frame {frame} is different from the recording"),
        }
    }
}

impl std::error::Error for ReplayError {}

impl From<StateError> for ReplayError {
    fn from(error: StateError) -> Self {
        Self::State(error)
    }
}

impl Replay {
    /// Starts a recording from the present condition of a machine.
    pub fn start(console: &dyn Console) -> Self {
        let mut state = StateWriter::default();
        console.save(&mut state);
        Self {
            state: state.0,
            kept: Vec::new(),
            inputs: Vec::new(),
            hashes: Vec::new(),
        }
    }

    /// Adds a frame that was just played.
    pub fn push(&mut self, input: Buttons, out: &FrameOutput) {
        self.inputs.push(input.0);
        self.hashes.push(hash(&out.pixels));
    }

    /// Plays everything again and compares each picture. Returns the number of frames.
    pub fn check(&self, console: &mut dyn Console) -> Result<usize, ReplayError> {
        self.rewind(console)?;
        let mut out = FrameOutput::default();
        for (frame, &input) in self.inputs.iter().enumerate() {
            crate::keep(console, self.kept(frame));
            console.run_frame(Buttons(input), &mut out);
            if !self.matches(frame, &out) {
                return Err(ReplayError::Different { frame });
            }
        }
        Ok(self.inputs.len())
    }

    /// Plays everything again without comparing, for measures.
    pub fn play(&self, console: &mut dyn Console, out: &mut FrameOutput) -> Result<(), StateError> {
        self.rewind(console)?;
        for (frame, &input) in self.inputs.iter().enumerate() {
            crate::keep(console, self.kept(frame));
            console.run_frame(Buttons(input), out);
        }
        Ok(())
    }

    /// Puts a machine back at the start of the recording.
    pub fn rewind(&self, console: &mut dyn Console) -> Result<(), StateError> {
        console.restore(&mut StateReader::new(&self.state))
    }

    /// The values that cheats keep from the next frame on.
    pub fn keep(&mut self, values: &[(u16, u8)]) {
        if self.kept(self.inputs.len()) != values {
            self.kept.push((self.inputs.len(), values.to_vec()));
        }
    }

    /// The values written before this frame.
    pub fn kept(&self, frame: usize) -> &[(u16, u8)] {
        let changes = self.kept.partition_point(|&(from, _)| from <= frame);
        let last = changes.checked_sub(1).and_then(|last| self.kept.get(last));
        last.map_or(&[], |(_, values)| values)
    }

    /// `true` when a cheat helped during a part of the recording.
    pub fn has_kept(&self) -> bool {
        self.kept.iter().any(|(_, values)| !values.is_empty())
    }

    /// Forgets everything after this number of frames.
    pub fn cut(&mut self, frames: usize) {
        self.inputs.truncate(frames);
        self.hashes.truncate(frames);
        self.kept.retain(|&(from, _)| from < frames);
    }

    /// `true` when this picture is the recorded one.
    pub fn matches(&self, frame: usize, out: &FrameOutput) -> bool {
        self.hashes.get(frame) == Some(&hash(&out.pixels))
    }

    /// The whole file, always in the newest version.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = StateWriter::default();
        w.bytes(&MAGIC);
        w.u8(VERSION);
        w.u64(self.state.len() as u64);
        w.bytes(&self.state);
        w.u32(self.kept.len() as u32);
        for (from, values) in &self.kept {
            w.u32(*from as u32);
            w.u32(values.len() as u32);
            for &(address, value) in values {
                w.bytes(&address.to_le_bytes());
                w.u8(value);
            }
        }
        for (&input, &hash) in self.inputs.iter().zip(&self.hashes) {
            w.u8(input);
            w.u64(hash);
        }
        let check = hash(&w.0);
        w.u64(check);
        w.0
    }

    /// Reads a file of any known version. Nobody trusts it: sizes are checked before anything is allocated.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ReplayError> {
        let (body, check) = bytes.split_last_chunk().ok_or(ReplayError::Format)?;
        if hash(body) != u64::from_le_bytes(*check) {
            return Err(ReplayError::Format);
        }
        Self::read(&mut StateReader::new(body)).map_err(|_| ReplayError::Format)
    }

    fn read(r: &mut StateReader<'_>) -> Result<Self, StateError> {
        let (mark, version) = (r.array()?, r.u8()?);
        if mark != MAGIC || !(1..=VERSION).contains(&version) {
            return Err(StateError::Impossible);
        }
        let size = usize::try_from(r.u64()?).map_err(|_| StateError::Length)?;
        let state = r.bytes(size)?.to_vec();
        let mut kept: Vec<(usize, Vec<(u16, u8)>)> = Vec::new();
        // The first version did not know about cheats.
        let changes = if version == 1 { 0 } else { r.u32()? };
        for _ in 0..changes {
            let (from, count) = (r.u32()? as usize, r.u32()? as usize);
            if kept.last().is_some_and(|&(last, _)| last >= from) {
                return Err(StateError::Impossible);
            }
            let values = r.bytes(count.checked_mul(3).ok_or(StateError::Length)?)?;
            let values = values.as_chunks().0.iter();
            let values = values.map(|&[low, high, value]| (u16::from_le_bytes([low, high]), value));
            kept.push((from, values.collect()));
        }
        let (frames, []) = r.rest().as_chunks::<FRAME>() else {
            return Err(StateError::Length);
        };
        Ok(Self {
            state,
            kept,
            inputs: frames.iter().map(|frame| frame[0]).collect(),
            hashes: frames
                .iter()
                .map(|&[_, a, b, c, d, e, f, g, h]| u64::from_le_bytes([a, b, c, d, e, f, g, h]))
                .collect(),
        })
    }
}
