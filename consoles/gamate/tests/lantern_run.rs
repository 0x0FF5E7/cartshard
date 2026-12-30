//! Plays *Lantern Run*, built from `asm/lantern_run.s`, by looking only at its picture.

use cartshard_core::{Buttons, Console, FrameOutput, Media, Replay};
use cartshard_gamate::{Gamate, HEIGHT, LANTERN_RUN, OPEN_BIOS, WIDTH};

const A: Buttons = Buttons(1 << 4);
const START: Buttons = Buttons(1 << 6);
const NOTHING: Buttons = Buttons(0);

struct Game {
    gamate: Gamate,
    out: FrameOutput,
}

impl Game {
    /// Waits for the title screen.
    fn new() -> Self {
        let mut gamate = Gamate::new();
        gamate
            .load(&Media {
                cartridge: LANTERN_RUN,
                bios: OPEN_BIOS,
            })
            .unwrap();
        gamate.skip_start_up();
        let mut game = Self {
            gamate,
            out: FrameOutput::default(),
        };
        game.frames(30, NOTHING);
        game
    }

    fn started() -> Self {
        let mut game = Self::new();
        game.frames(4, START);
        game
    }

    fn frames(&mut self, count: usize, input: Buttons) {
        for _ in 0..count {
            self.gamate.run_frame(input, &mut self.out);
            assert_eq!(self.out.fault, None);
        }
    }

    fn area(&self, left: usize, top: usize, right: usize, bottom: usize) -> Vec<u8> {
        self.out
            .pixels
            .chunks(WIDTH)
            .take(bottom)
            .skip(top)
            .flat_map(|line| &line[left..right])
            .copied()
            .collect()
    }

    /// The strip at the top, which holds the messages and the score.
    fn message(&self) -> Vec<u8> {
        self.area(0, 0, 100, 16)
    }

    fn score(&self) -> Vec<u8> {
        self.area(112, 0, WIDTH, 16)
    }

    fn ground(&self) -> Vec<u8> {
        self.area(0, 122, WIDTH, HEIGHT)
    }

    /// First line of the character, the only thing drawn in shade 2 above the ground.
    fn character_top(&self) -> usize {
        16 + self
            .area(16, 16, 56, 120)
            .chunks(40)
            .position(|line| line.contains(&2))
            .expect("the character is visible")
    }

    /// Distance from the character to the next obstacle, drawn in shade 1 just above the ground.
    fn obstacle_ahead(&self) -> Option<usize> {
        self.area(40, 112, WIDTH, 116)
            .chunks(WIDTH - 40)
            .filter_map(|line| line.iter().position(|&s| s == 1))
            .min()
    }

    fn play_well(&mut self, frames: usize) {
        for _ in 0..frames {
            let near = self.obstacle_ahead().is_some_and(|distance| distance < 26);
            self.frames(1, if near { A } else { NOTHING });
        }
    }
}

#[test]
fn the_game_waits_for_start_then_scrolls() {
    let mut game = Game::new();
    let (ground, message) = (game.ground(), game.message());
    game.frames(60, NOTHING);
    assert_eq!(game.ground(), ground, "nothing moves before Start");
    game.frames(4, START);
    game.frames(1, NOTHING);
    assert_ne!(game.message(), message);
    let mut changes = 0;
    for _ in 0..60 {
        let before = game.ground();
        game.frames(1, NOTHING);
        changes += usize::from(game.ground() != before);
    }
    assert!(changes > 30, "the ground moved in {changes} frames of 60");
}

#[test]
fn a_jump_goes_up_and_comes_back_and_the_character_never_disappears() {
    let mut game = Game::started();
    game.frames(10, NOTHING);
    let floor = game.character_top();
    let mut highest = floor;
    game.frames(3, A);
    for _ in 0..50 {
        game.frames(1, NOTHING);
        highest = highest.min(game.character_top());
    }
    assert!(floor - highest >= 32, "from line {floor} to line {highest}");
    assert_eq!(game.character_top(), floor);
}

#[test]
fn without_a_jump_an_obstacle_ends_the_run_and_start_begins_a_new_one() {
    let mut game = Game::started();
    game.frames(30, NOTHING);
    let playing = game.message();
    game.frames(400, NOTHING);
    assert_ne!(game.message(), playing);
    let (ground, score) = (game.ground(), game.score());
    game.frames(60, NOTHING);
    assert_eq!(
        (game.ground(), game.score()),
        (ground, score.clone()),
        "everything stops"
    );
    game.frames(4, START);
    game.frames(20, NOTHING);
    assert_eq!(game.message(), playing);
    assert_ne!(game.score(), score, "the score starts again");
}

#[test]
fn a_player_who_jumps_in_time_survives_and_scores() {
    let mut game = Game::started();
    game.play_well(30);
    let (playing, mut score, mut points) = (game.message(), game.score(), 0);
    for second in 0..90 {
        game.play_well(61);
        assert_eq!(game.message(), playing, "lost after {second} seconds");
        points += usize::from(game.score() != score);
        score = game.score();
    }
    assert_eq!(points, 90, "the score grows every second");
}

const RUN: &[u8] = include_bytes!("../asm/built/lantern_run.csreplay");
const START_UP: &[u8] = include_bytes!("../asm/built/lantern_run_start.csreplay");

#[test]
fn the_recorded_runs_give_the_same_pictures() {
    for (file, frames) in [(RUN, 3649), (START_UP, 8)] {
        let mut gamate = Game::new().gamate;
        assert_eq!(
            Replay::from_bytes(file).unwrap().check(&mut gamate),
            Ok(frames)
        );
    }
}

/// One minute of play, and the start, where the game draws everything and never waits.
#[test]
#[ignore = "records asm/built/*.csreplay again, needed after a change of the game or the BIOS"]
fn record_the_runs() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/asm/built/");
    let mut game = Game::started();
    let mut run = Replay::start(&game.gamate);
    for _ in 0..3649 {
        let near = game.obstacle_ahead().is_some_and(|distance| distance < 26);
        let input = if near { A } else { NOTHING };
        game.frames(1, input);
        run.push(input, &game.out);
    }
    std::fs::write(format!("{folder}lantern_run.csreplay"), run.to_bytes()).unwrap();

    let mut game = Game::new();
    game.gamate.reset();
    game.gamate.skip_start_up();
    let mut start = Replay::start(&game.gamate);
    for _ in 0..8 {
        game.frames(1, NOTHING);
        start.push(NOTHING, &game.out);
    }
    std::fs::write(
        format!("{folder}lantern_run_start.csreplay"),
        start.to_bytes(),
    )
    .unwrap();
}
