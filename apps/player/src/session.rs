//! One game being played, with everything that goes back in time.
//!
//! Rewind, saves, undo, recordings and frames ahead all rest on one property of the machine: the same state and the same buttons
//! always give the same frame. A load, a restart or a replay clears the rewind, because the past before it is another one.

use std::error::Error;
use std::path::Path;

use cartshard_core::{
    Buttons, Console, FrameOutput, LoadError, Media, Replay, Rewind, SavedState, StateError,
    StateReader, StateWriter, sha256,
};

use crate::saves::{Saves, Slot};

/// Enough for ten minutes of most games.
const REWIND_BYTES: usize = 64 << 20;

/// A machine with its past.
pub struct Session {
    console: Box<dyn Console>,
    /// Hashes of the cartridge and of the BIOS, for the files.
    game: [u8; 32],
    bios: [u8; 32],
    pub saves: Saves,
    skip_start_up: bool,
    rewind: Rewind,
    undo: Option<Undo>,
    /// Bytes of memory that the cheats keep, with their address.
    pub kept: Vec<(u16, u8)>,
    /// The last frame. Its picture stays on screen during a pause.
    pub out: FrameOutput,
    /// Frames computed after each one, to show them sooner than the game does.
    pub ahead: u32,
    /// The last of them. `None` when the picture is the one of the machine.
    early: Option<FrameOutput>,
    film: Film,
}

/// A recording of the session, or one that is shown again.
enum Film {
    None,
    Recording(Replay),
    Playing {
        replay: Replay,
        /// The next one to show.
        frame: usize,
        /// The moment of the game before the replay.
        before: SavedState,
    },
}

/// The film at work, with its frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilmState {
    Recording(usize),
    /// Those already shown, and all of them.
    Playing(usize, usize),
}

enum Undo {
    /// The moment before a load.
    Load(SavedState),
    /// What a slot held before.
    Save(Slot, SavedState),
}

impl Session {
    /// Loads a game. `data` is the folder that receives the saves.
    pub fn new(
        mut console: Box<dyn Console>,
        media: &Media,
        data: &Path,
        skip_start_up: bool,
    ) -> Result<Self, LoadError> {
        console.load(media)?;
        if skip_start_up {
            console.skip_start_up();
        }
        let game = sha256(media.cartridge);
        let mut session = Self {
            console,
            game,
            bios: sha256(media.bios),
            saves: Saves::new(data, &game),
            skip_start_up,
            rewind: Rewind::new(0, 0),
            undo: None,
            kept: Vec::new(),
            out: FrameOutput::default(),
            ahead: 0,
            early: None,
            film: Film::None,
        };
        session.set_rewind(60);
        Ok(session)
    }

    pub fn console(&self) -> &dyn Console {
        &*self.console
    }

    /// How far back the game can go. Forgets the past.
    pub fn set_rewind(&mut self, seconds: u32) {
        let info = self.console.info();
        let frames =
            u64::from(seconds) * u64::from(info.clock_hz) / u64::from(info.clocks_per_frame);
        self.rewind = Rewind::new(frames as usize, REWIND_BYTES);
    }

    /// The memory of the console, to look for a number.
    pub fn ram(&mut self) -> &[u8] {
        self.console.ram()
    }

    /// The frame to show.
    pub fn shown(&self) -> &FrameOutput {
        self.early.as_ref().unwrap_or(&self.out)
    }

    /// Runs one frame. A replay gives its own buttons and its own kept bytes, and ignores those of the player.
    pub fn run_frame(&mut self, input: Buttons) {
        let (input, kept) = match &self.film {
            Film::Playing { replay, frame, .. } => match replay.inputs.get(*frame) {
                Some(&input) => (Buttons(input), replay.kept(*frame)),
                None => return,
            },
            _ => (input, &*self.kept),
        };
        cartshard_core::keep(&mut *self.console, kept);
        self.rewind
            .run_frame(&mut *self.console, input, &mut self.out);
        let early = self.early.take().unwrap_or_default();
        match &mut self.film {
            // The next buttons are known, but they are not those of the player.
            Film::Playing { frame, .. } => {
                *frame += 1;
                return;
            }
            Film::Recording(replay) => {
                replay.keep(&self.kept);
                replay.push(input, &self.out);
            }
            Film::None => {}
        }
        if self.ahead > 0 && self.out.fault.is_none() {
            self.early = self.look_ahead(input, early);
        }
    }

    /// `None` without a recording and without a replay.
    pub fn film(&self) -> Option<FilmState> {
        match &self.film {
            Film::None => None,
            Film::Recording(replay) => Some(FilmState::Recording(replay.inputs.len())),
            Film::Playing { replay, frame, .. } => {
                Some(FilmState::Playing(*frame, replay.inputs.len()))
            }
        }
    }

    /// `false` when the last frame of a replay is not the recorded one.
    pub fn is_exact(&self) -> bool {
        match &self.film {
            Film::Playing { replay, frame, .. } => frame
                .checked_sub(1)
                .is_none_or(|last| replay.matches(last, &self.out)),
            _ => true,
        }
    }

    /// Records from this moment on.
    pub fn record(&mut self) {
        self.film = Film::Recording(Replay::start(&*self.console));
    }

    /// Shows a recording from its start.
    pub fn play_film(&mut self, replay: Replay) -> Result<(), StateError> {
        let before = self.now(0);
        replay.rewind(&mut *self.console)?;
        self.rewind.clear();
        self.early = None;
        self.out.fault = None;
        self.film = Film::Playing {
            replay,
            frame: 0,
            before,
        };
        Ok(())
    }

    /// Ends a recording, and gives it when it holds something. After a replay, the game is where it was before.
    pub fn end_film(&mut self) -> Result<Option<Replay>, Box<dyn Error>> {
        match std::mem::replace(&mut self.film, Film::None) {
            Film::Recording(replay) if !replay.inputs.is_empty() => Ok(Some(replay)),
            Film::Playing { before, .. } => self.restore(before).map(|()| None),
            Film::None | Film::Recording(_) => Ok(None),
        }
    }

    /// Runs the next frames as if the buttons did not change, then goes back.
    fn look_ahead(&mut self, input: Buttons, mut early: FrameOutput) -> Option<FrameOutput> {
        let mut now = StateWriter::default();
        self.console.save(&mut now);
        for _ in 0..self.ahead {
            cartshard_core::keep(&mut *self.console, &self.kept);
            self.console.run_frame(input, &mut early);
        }
        let back = self.console.restore(&mut StateReader::new(&now.0));
        debug_assert!(back.is_ok(), "a machine reads its own state: {back:?}");
        // The game will stop at this frame by itself.
        early.fault.is_none().then_some(early)
    }

    /// One frame back in time. `false` when nothing older is known.
    pub fn back(&mut self) -> bool {
        self.early = None;
        if !self.rewind.back(&mut *self.console, &mut self.out) {
            return false;
        }
        match &mut self.film {
            Film::None => {}
            Film::Playing { frame, .. } => *frame = frame.saturating_sub(1),
            Film::Recording(replay) => match replay.inputs.len().checked_sub(1) {
                Some(last) => replay.cut(last),
                // Before its start: the recording starts here instead.
                None => *replay = Replay::start(&*self.console),
            },
        }
        true
    }

    /// Starts the game again. This can be undone.
    pub fn restart(&mut self) {
        self.undo = Some(Undo::Load(self.now(0)));
        self.rewind.clear();
        self.early = None;
        self.console.reset();
        if self.skip_start_up {
            self.console.skip_start_up();
        }
        self.out.fault = None;
    }

    /// `time` is in seconds since 1970.
    pub fn save(&mut self, slot: Slot, time: u64) -> Result<(), Box<dyn Error>> {
        // A damaged file has nothing left to protect.
        let previous = self.saves.read(slot).ok().flatten();
        if previous.as_ref().is_some_and(|saved| saved.locked) {
            return Err("this slot is locked".into());
        }
        self.saves.write(slot, &self.now(time))?;
        if let (Slot::User(_), Some(previous)) = (slot, previous) {
            self.undo = Some(Undo::Save(slot, previous));
        }
        Ok(())
    }

    /// Goes to a saved moment. This can be undone.
    pub fn load(&mut self, slot: Slot) -> Result<(), Box<dyn Error>> {
        let saved = self.saves.read(slot)?.ok_or("this slot is empty")?;
        let now = self.now(0);
        self.restore(saved)?;
        self.undo = Some(Undo::Load(now));
        Ok(())
    }

    /// Cancels the last load or the last overwritten save. `false` when there is none.
    pub fn undo(&mut self) -> Result<bool, Box<dyn Error>> {
        match self.undo.take() {
            None => return Ok(false),
            Some(Undo::Load(before)) => self.restore(before)?,
            Some(Undo::Save(slot, previous)) => self.saves.write(slot, &previous)?,
        }
        Ok(true)
    }

    pub fn set_locked(&mut self, slot: Slot, locked: bool) -> Result<(), Box<dyn Error>> {
        let mut saved = self.saves.read(slot)?.ok_or("this slot is empty")?;
        saved.locked = locked;
        Ok(self.saves.write(slot, &saved)?)
    }

    fn now(&self, time: u64) -> SavedState {
        let mut state = StateWriter::default();
        self.console.save(&mut state);
        SavedState {
            console: self.console.info().name.into(),
            game: self.game,
            bios: self.bios,
            time,
            locked: false,
            pixels: self.out.pixels.clone(),
            state: state.0,
        }
    }

    fn restore(&mut self, saved: SavedState) -> Result<(), Box<dyn Error>> {
        self.console.restore(&mut StateReader::new(&saved.state))?;
        self.rewind.clear();
        self.early = None;
        self.out.fault = None;
        self.out.sound.clear();
        let info = self.console.info();
        if saved.pixels.len() == info.width * info.height {
            self.out.pixels = saved.pixels;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cartshard_gamate::{Gamate, LANTERN_RUN, OPEN_BIOS};

    use crate::testing::folder;

    /// Lantern Run on its title screen.
    fn session(folder: &Path) -> Session {
        let mut session = Session::new(
            Box::new(Gamate::new()),
            &Media {
                cartridge: LANTERN_RUN,
                bios: OPEN_BIOS,
            },
            folder,
            true,
        )
        .unwrap();
        play(&mut session, Buttons(0), 30);
        session
    }

    const START: Buttons = Buttons(1 << 6);
    /// The runner goes on alone, until it meets an obstacle.
    const RUN: Buttons = Buttons(0);

    fn play(session: &mut Session, input: Buttons, frames: usize) -> Vec<u8> {
        for _ in 0..frames {
            session.run_frame(input);
        }
        session.out.pixels.clone()
    }

    #[test]
    fn frames_ahead_show_the_future_and_leave_the_game_alone() {
        let folder = folder("ahead");
        let (mut usual, mut ahead) = (session(&folder), session(&folder));
        play(&mut usual, START, 4);
        play(&mut ahead, START, 4);
        ahead.ahead = 3;
        let (mut shown, mut early) = (Vec::new(), Vec::new());
        for frame in 0..60 {
            usual.run_frame(RUN);
            ahead.run_frame(RUN);
            shown.push(usual.shown().pixels.clone());
            early.push(ahead.shown().pixels.clone());
            assert_eq!(ahead.out.sound, usual.out.sound, "frame {frame}");
            assert!(ahead.now(0).state == usual.now(0).state, "frame {frame}");
        }
        assert!(
            early[..57] == shown[3..],
            "each picture comes three frames sooner"
        );
        assert!(early[..57] != shown[..57]);
        // A save keeps the picture of its own moment.
        assert!(ahead.now(0).pixels == shown[59]);
        ahead.ahead = 0;
        ahead.run_frame(RUN);
        usual.run_frame(RUN);
        assert!(ahead.shown().pixels == usual.shown().pixels);
    }

    #[test]
    fn a_kept_value_is_also_kept_in_the_frames_ahead() {
        let folder = folder("ahead-kept");
        let (mut usual, mut ahead) = (session(&folder), session(&folder));
        ahead.ahead = 2;
        for game in [&mut usual, &mut ahead] {
            play(game, START, 4);
            game.kept = (0x10..0x40).map(|address| (address, 0)).collect();
        }
        let (mut shown, mut early) = (Vec::new(), Vec::new());
        for _ in 0..40 {
            shown.push(play(&mut usual, RUN, 1));
            ahead.run_frame(RUN);
            early.push(ahead.shown().pixels.clone());
        }
        assert!(early[..38] == shown[2..]);
    }

    #[test]
    fn a_saved_moment_comes_back_with_its_picture() {
        let folder = folder("slots");
        let mut game = session(&folder);
        play(&mut game, START, 4);
        let moment = play(&mut game, RUN, 40);
        game.save(Slot::User(3), 1000).unwrap();
        let next = play(&mut game, RUN, 30);
        assert!(moment != next);

        // Another launch of the program.
        let mut game = session(&folder);
        game.load(Slot::User(3)).unwrap();
        assert!(game.out.pixels == moment);
        assert!(play(&mut game, RUN, 30) == next);
        let saved = game.saves.read(Slot::User(3)).unwrap().unwrap();
        assert!((saved.time, saved.pixels) == (1000, moment));
    }

    #[test]
    fn an_empty_slot_and_a_damaged_file_change_nothing() {
        let folder = folder("empty");
        let mut game = session(&folder);
        let before = play(&mut game, START, 4);
        assert!(game.load(Slot::User(0)).is_err());
        game.save(Slot::User(0), 1).unwrap();
        let file = std::fs::read_dir(folder.join("states"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path()
            .join("slot-0.csstate");
        let mut bytes = std::fs::read(&file).unwrap();
        bytes[500] ^= 1;
        std::fs::write(&file, bytes).unwrap();
        assert!(game.load(Slot::User(0)).is_err());
        assert!(game.out.pixels == before);
    }

    #[test]
    fn a_load_can_be_undone() {
        let mut game = session(&folder("undo-load"));
        play(&mut game, START, 4);
        game.save(Slot::User(0), 1).unwrap();
        let later = play(&mut game, RUN, 40);
        game.load(Slot::User(0)).unwrap();
        assert!(game.undo().unwrap());
        assert!(game.out.pixels == later);
        assert!(!game.undo().unwrap(), "nothing is left to undo");
    }

    #[test]
    fn an_overwritten_save_can_be_undone() {
        let mut game = session(&folder("undo-save"));
        let first = play(&mut game, START, 4);
        game.save(Slot::User(0), 1).unwrap();
        play(&mut game, RUN, 40);
        game.save(Slot::User(0), 2).unwrap();
        assert!(game.undo().unwrap());
        let saved = game.saves.read(Slot::User(0)).unwrap().unwrap();
        assert!((saved.time, saved.pixels) == (1, first));
    }

    #[test]
    fn a_locked_slot_is_not_overwritten() {
        let mut game = session(&folder("lock"));
        play(&mut game, START, 4);
        game.save(Slot::User(0), 1).unwrap();
        game.set_locked(Slot::User(0), true).unwrap();
        assert!(game.save(Slot::User(0), 2).is_err());
        assert_eq!(game.saves.read(Slot::User(0)).unwrap().unwrap().time, 1);
        game.set_locked(Slot::User(0), false).unwrap();
        game.save(Slot::User(0), 2).unwrap();
    }

    #[test]
    fn automatic_saves_replace_the_oldest_one() {
        let mut game = session(&folder("auto"));
        play(&mut game, START, 10);
        for time in 1..=5 {
            game.save(game.saves.next_auto(), time).unwrap();
        }
        let mut times: Vec<_> = (0..crate::saves::AUTO_SLOTS)
            .map(|n| game.saves.read(Slot::Auto(n)).unwrap().unwrap().time)
            .collect();
        times.sort();
        assert_eq!(times, [3, 4, 5]);
    }

    #[test]
    fn rewind_works_in_a_session_and_stops_at_a_loaded_moment() {
        let mut game = session(&folder("rewind"));
        play(&mut game, START, 4);
        let moment = play(&mut game, RUN, 50);
        play(&mut game, RUN, 10);
        for _ in 0..10 {
            assert!(game.back());
        }
        assert!(game.out.pixels == moment);
        game.save(Slot::User(0), 1).unwrap();
        game.load(Slot::User(0)).unwrap();
        assert!(!game.back());
    }

    #[test]
    fn restart_begins_again_without_the_start_up_screen() {
        let mut game = session(&folder("restart"));
        let title = game.out.pixels.clone();
        assert!(play(&mut game, START, 100) != title);
        game.restart();
        assert!(play(&mut game, Buttons(0), 30) == title);
    }
}
