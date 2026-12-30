//! Makes native code, at once or on another thread.
//!
//! *At once* is for tests and measures: the same run always uses the same code. *Behind* is for playing: a new part of
//! a game would otherwise stop the picture for the time of a compilation. Both give the same game, because the
//! interpreter executes what is not ready.

use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use crate::Compile;
use crate::emit::{Emitter, Own, Start};
use crate::region::Region;

/// The native code of an instruction.
#[derive(Clone, Copy)]
pub struct Entry {
    pub pc: u16,
    /// Where a block starts: its longest time, and its fast code.
    fast: Option<(u32, Start)>,
    exact: Option<Start>,
}

impl Entry {
    /// Where to start when this much time is left. `None` when the right code is not ready.
    pub fn start(&self, left: u32) -> Option<Start> {
        let fast = self.fast.filter(|&(longest, _)| longest < left);
        fast.map(|(_, start)| start).or(self.exact)
    }

    /// Completes this entry with the other form of the same code. When a form exists already, it stays: both do the
    /// same.
    pub fn add(&mut self, new: Entry) {
        self.fast = self.fast.or(new.fast);
        self.exact = self.exact.or(new.exact);
    }
}

/// A region to compile, with everything the emitter needs to know about the memory.
pub struct Job {
    pub region: Region,
    /// Whether a bank change can replace this code.
    pub can_move: bool,
    /// Where the code is in RAM.
    pub own: Option<Own>,
    /// Start of the windows that never change.
    pub fixed: [Option<u32>; 8],
    /// Where the owner keeps the entry of each block.
    pub places: Vec<usize>,
    /// Each instruction that has no exact code yet, as a block of its own, and its place.
    pub exact: Region,
    pub exact_places: Vec<usize>,
}

/// Part of the code of a region, with the place of each entry.
pub type Done = Vec<(usize, Entry)>;

/// The code that checks the time once per block. A block without any instruction needs none.
fn fast(emitter: &mut Emitter, job: &Job) -> Done {
    let blocks = job.region.blocks.iter().zip(&job.places);
    blocks
        .zip(make(emitter, job, false))
        .filter(|((block, _), _)| block.max_cycles > 0)
        .map(|((block, &place), start)| {
            let entry = Entry {
                pc: block.pc,
                fast: Some((block.max_cycles, start)),
                exact: None,
            };
            (place, entry)
        })
        .collect()
}

/// The code that can start and stop at any instruction.
fn exact(emitter: &mut Emitter, job: &Job) -> Done {
    let blocks = job.exact.blocks.iter().zip(&job.exact_places);
    blocks
        .zip(make(emitter, job, true))
        .map(|((block, &place), start)| {
            let entry = Entry {
                pc: block.pc,
                fast: None,
                exact: Some(start),
            };
            (place, entry)
        })
        .collect()
}

fn make(emitter: &mut Emitter, job: &Job, exact: bool) -> Vec<Start> {
    let region = if exact { &job.exact } else { &job.region };
    if region.blocks.is_empty() {
        return Vec::new();
    }
    emitter.compile(region, exact, job.can_move, job.own, &|window| {
        job.fixed[window]
    })
}

/// The owner of an emitter, or the way to the thread that owns it.
pub enum Compiler {
    /// The caller waits.
    Now {
        emitter: Box<Emitter>,
        done: Vec<Done>,
    },
    /// The caller goes on, and takes the answers later.
    Behind {
        jobs: Sender<Job>,
        done: Receiver<Done>,
        /// Answers to come, two for each job.
        waiting: usize,
    },
}

impl Compiler {
    pub fn new(when: Compile) -> Self {
        if when == Compile::Now {
            return Self::Now {
                emitter: Box::new(Emitter::new()),
                done: Vec::new(),
            };
        }
        let (jobs, work) = channel::<Job>();
        let (send, done) = channel();
        // The thread owns the emitter, and so the memory of the native code. It ends after the owner of this compiler
        // has dropped it, with all its entries.
        std::thread::spawn(move || {
            let mut emitter = Emitter::new();
            for job in work {
                // The fast code goes first: it is what the game needs most.
                if send.send(fast(&mut emitter, &job)).is_err()
                    || send.send(exact(&mut emitter, &job)).is_err()
                {
                    break;
                }
            }
        });
        Self::Behind {
            jobs,
            done,
            waiting: 0,
        }
    }

    /// Asks for the two forms of a region.
    pub fn add(&mut self, job: Job) {
        match self {
            Self::Now { emitter, done } => {
                done.extend([fast(emitter, &job), exact(emitter, &job)]);
            }
            // Without its thread, the interpreter does everything.
            Self::Behind { jobs, waiting, .. } => {
                *waiting += 2 * usize::from(jobs.send(job).is_ok());
            }
        }
    }

    /// Takes the next part that is ready.
    pub fn receive(&mut self) -> Option<Done> {
        match self {
            Self::Now { done, .. } => done.pop(),
            Self::Behind { waiting: 0, .. } => None,
            Self::Behind { done, waiting, .. } => match done.try_recv() {
                Ok(done) => {
                    *waiting -= 1;
                    Some(done)
                }
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    *waiting = 0;
                    None
                }
            },
        }
    }

    /// Answers to come.
    pub fn waiting(&self) -> usize {
        match self {
            Self::Now { .. } => 0,
            Self::Behind { waiting, .. } => *waiting,
        }
    }
}
