//! Going back in time: the state before each frame, within a memory limit.
//!
//! Only the newest state is complete. Each older one is kept as its difference from the next, so forgetting the oldest
//! costs nothing. The other direction, a complete old state followed by differences, would need a new complete state
//! each time the oldest one goes.
//!
//! A step back does not show a stored picture. It restores the state before the frame, then runs the frame again with
//! the same buttons. The picture and the sound are therefore the ones that were played, and a machine that is not
//! deterministic would be noticed here first.

use std::collections::VecDeque;

use crate::{Buttons, Console, FrameOutput, StateReader, StateWriter};

/// Equal bytes between two changes that cost less to keep than to skip.
const SHORT: usize = 8;

/// The past of one machine.
pub struct Rewind {
    most_frames: usize,
    most_bytes: usize,
    newest: Option<(Vec<u8>, Buttons)>,
    /// From the oldest to the one just before the newest.
    older: VecDeque<(Difference, Buttons)>,
    older_bytes: usize,
    /// Kept to reuse its memory.
    spare: Vec<u8>,
}

impl Rewind {
    /// Both limits hold at the same time. The newest state is always kept, even when it is larger than `most_bytes`.
    pub fn new(most_frames: usize, most_bytes: usize) -> Self {
        Self {
            most_frames,
            most_bytes,
            newest: None,
            older: VecDeque::new(),
            older_bytes: 0,
            spare: Vec::new(),
        }
    }

    /// Runs a frame and remembers how to come back to it.
    pub fn run_frame(&mut self, console: &mut dyn Console, input: Buttons, out: &mut FrameOutput) {
        let mut writer = StateWriter(std::mem::take(&mut self.spare));
        writer.0.clear();
        console.save(&mut writer);
        if let Some((state, input)) = self.newest.take() {
            let difference = Difference::new(&state, &writer.0);
            self.older_bytes += difference.bytes();
            self.older.push_back((difference, input));
            self.spare = state;
        }
        self.newest = Some((writer.0, input));
        while self.older.len() + 1 > self.most_frames || self.bytes() > self.most_bytes {
            let Some((oldest, _)) = self.older.pop_front() else {
                break;
            };
            self.older_bytes -= oldest.bytes();
        }
        console.run_frame(input, out);
    }

    /// Shows the frame before the last one, exactly as it was played. `false` at the oldest one.
    pub fn back(&mut self, console: &mut dyn Console, out: &mut FrameOutput) -> bool {
        let (Some((state, input)), Some((difference, before))) =
            (&mut self.newest, self.older.pop_back())
        else {
            return false;
        };
        self.older_bytes -= difference.bytes();
        difference.apply(state);
        *input = before;
        if console.restore(&mut StateReader::new(state)).is_err() {
            // Another game was loaded: this past is not its own.
            self.clear();
            return false;
        }
        console.run_frame(before, out);
        true
    }

    /// Forgets everything, for example when another state is loaded.
    pub fn clear(&mut self) {
        self.newest = None;
        self.older.clear();
        self.older_bytes = 0;
    }

    /// Memory used by the states.
    pub fn bytes(&self) -> usize {
        self.older_bytes + self.newest.as_ref().map_or(0, |(state, _)| state.len())
    }
}

/// How to find a state again from the next one.
struct Difference {
    length: usize,
    /// Where each change starts, and its size.
    places: Vec<(u32, u32)>,
    /// The old bytes, one change after the other.
    old: Vec<u8>,
}

impl Difference {
    fn new(old: &[u8], new: &[u8]) -> Self {
        let mut difference = Self {
            length: old.len(),
            places: Vec::new(),
            old: Vec::new(),
        };
        let differs = |at: usize| old.get(at) != new.get(at);
        let mut at = 0;
        while at < old.len() {
            // Most of a state does not change: skip it by blocks.
            if let (Some(a), Some(b)) = (old.get(at..at + 64), new.get(at..at + 64))
                && a == b
            {
                at += 64;
                continue;
            }
            if !differs(at) {
                at += 1;
                continue;
            }
            let start = at;
            let mut end = at + 1;
            while at < old.len() && at < end + SHORT {
                if differs(at) {
                    end = at + 1;
                }
                at += 1;
            }
            difference.places.push((start as u32, (end - start) as u32));
            difference.old.extend_from_slice(&old[start..end]);
        }
        difference.places.shrink_to_fit();
        difference.old.shrink_to_fit();
        difference
    }

    fn apply(&self, state: &mut Vec<u8>) {
        state.resize(self.length, 0);
        let mut old = self.old.as_slice();
        for &(start, size) in &self.places {
            let (bytes, rest) = old.split_at(size as usize);
            state[start as usize..][..size as usize].copy_from_slice(bytes);
            old = rest;
        }
    }

    fn bytes(&self) -> usize {
        size_of::<(Self, Buttons)>() + self.places.len() * size_of::<(u32, u32)>() + self.old.len()
    }
}

#[cfg(test)]
mod tests {
    use super::Difference;

    #[test]
    fn a_state_is_found_again_from_the_next_one() {
        let base: Vec<u8> = (0..1000).map(|i| (i % 251) as u8).collect();
        let changed = |places: &[usize]| {
            let mut state = base.clone();
            for &place in places {
                state[place] ^= 0x55;
            }
            state
        };
        for old in [
            base.clone(),
            changed(&[0]),
            changed(&[999]),
            changed(&[63, 64, 65, 70, 90, 500]),
            changed(&(0..1000).collect::<Vec<_>>()),
            base[..700].to_vec(),
            [base.clone(), vec![0; 40]].concat(),
            Vec::new(),
        ] {
            let mut state = base.clone();
            Difference::new(&old, &base).apply(&mut state);
            assert_eq!(state, old);
        }
    }

    #[test]
    fn only_the_changes_are_kept() {
        let old = vec![7; 20_000];
        let mut new = old.clone();
        new[5000] = 1;
        new[5003] = 1;
        new[9000] = 1;
        let difference = Difference::new(&old, &new);
        assert_eq!(difference.places, [(5000, 4), (9000, 1)]);
    }
}
