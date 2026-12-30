//! Speed of native code against the interpreter, by the method of the wiki page Performance.

use std::error::Error;
use std::path::Path;
use std::time::{Duration, Instant};

use cartshard_core::{FrameOutput, Replay, percent};
use cartshard_gamate::Gamate;

const RUNS: usize = 10;
/// A run repeats a short recording until it lasts this long.
const SHORTEST: Duration = Duration::from_millis(100);

pub fn run(cartridge: &Path, bios: Option<&Path>, replay: &Path) -> Result<(), Box<dyn Error>> {
    let replay = Replay::from_bytes(&crate::read(replay)?)?;
    if replay.inputs.is_empty() {
        return Err("the recording is empty".into());
    }
    let mut native = crate::load(cartridge, bios, true)?;
    let mut interpreter = crate::load(cartridge, bios, false)?;
    // The first pass compiles everything and shows that the recording belongs to this game.
    let start = Instant::now();
    let frames = replay.check(&mut native)?;
    let first = start.elapsed();
    replay.check(&mut interpreter)?;

    println!(
        "{frames} frames, {RUNS} runs in turn, median (fastest - slowest), microseconds per frame"
    );
    for (name, drawing) in [("CPU only", false), ("whole machine", true)] {
        let mut measures = [Vec::new(), Vec::new()];
        for _ in 0..RUNS {
            for (machine, list) in [&mut interpreter, &mut native]
                .into_iter()
                .zip(&mut measures)
            {
                list.push(per_frame(machine, &replay, drawing)?);
            }
        }
        println!("\n{name}, drawing {}", if drawing { "on" } else { "off" });
        let medians = measures.map(|mut list| {
            list.sort_by(f64::total_cmp);
            let median = (list[(RUNS - 1) / 2] + list[RUNS / 2]) / 2.0;
            (median, list[0], list[RUNS - 1])
        });
        for (mode, (median, fastest, slowest)) in ["interpreter", "native"].iter().zip(medians) {
            println!("  {mode:<12} {median:8.2}  ({fastest:.2} - {slowest:.2})");
        }
        println!(
            "  native code is {:.2} times faster",
            medians[0].0 / medians[1].0
        );
        if drawing {
            let extra = first.as_secs_f64() * 1000.0 - medians[1].0 * frames as f64 / 1000.0;
            println!(
                "\ncompilation, not counted above: about {:.0} ms",
                extra.max(0.0)
            );
        }
    }
    let share = percent(native.instructions().native_share());
    println!("instructions in native code: {share} %");
    Ok(())
}

/// Microseconds for one frame.
fn per_frame(machine: &mut Gamate, replay: &Replay, drawing: bool) -> Result<f64, Box<dyn Error>> {
    machine.set_drawing(drawing);
    let mut out = FrameOutput::default();
    let (start, mut frames) = (Instant::now(), 0);
    while start.elapsed() < SHORTEST {
        replay.play(machine, &mut out)?;
        frames += replay.inputs.len();
    }
    Ok(start.elapsed().as_secs_f64() * 1e6 / frames as f64)
}
