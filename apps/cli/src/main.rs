//! `cartshard`: tools that need no window.

mod bench;
mod header;

use std::error::Error;
use std::path::Path;
use std::process::ExitCode;

use cartshard_core::{Console, Media, Replay, percent};
use cartshard_gamate::{Gamate, OPEN_BIOS};

const HELP: &str = "\
Usage: cartshard <command> [--bios <file>]

  test <cartridge> <replay>      Play a recording again and compare every picture
  bench <cartridge> <replay>     Measure native code against the interpreter
  header <program> <cartridge>   Add the header and checksum to a program built for 6000-DFFF

Without --bios, games start on the open BIOS of Cartshard.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (args, bios) = match args[..] {
        [ref args @ .., "--bios", bios] => (args, Some(Path::new(bios))),
        ref args => (args, None),
    };
    let result = match *args {
        ["header", input, output] => header(Path::new(input), Path::new(output)),
        ["test", cartridge, replay] => test(Path::new(cartridge), bios, Path::new(replay)),
        ["bench", cartridge, replay] => bench::run(Path::new(cartridge), bios, Path::new(replay)),
        [] | ["help" | "--help"] => {
            println!("{HELP}");
            Ok(())
        }
        _ => Err(format!("unknown command or missing file\n\n{HELP}").into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("cartshard: {error}");
            ExitCode::FAILURE
        }
    }
}

fn header(input: &Path, output: &Path) -> Result<(), Box<dyn Error>> {
    let mut program = read(input)?;
    header::add(&mut program)?;
    Ok(cartshard_files::write(output, &program)?)
}

fn test(cartridge: &Path, bios: Option<&Path>, replay: &Path) -> Result<(), Box<dyn Error>> {
    let mut gamate = load(cartridge, bios, true)?;
    let frames = Replay::from_bytes(&read(replay)?)?.check(&mut gamate)?;
    let native = percent(gamate.instructions().native_share());
    println!("{frames} frames, all as recorded, {native} % of the instructions in native code");
    Ok(())
}

fn load(cartridge: &Path, bios: Option<&Path>, native: bool) -> Result<Gamate, Box<dyn Error>> {
    let bios = bios.map(read).transpose()?;
    let mut gamate = Gamate::new();
    gamate.set_native(native);
    gamate.load(&Media {
        cartridge: &read(cartridge)?,
        bios: bios.as_deref().unwrap_or(OPEN_BIOS),
    })?;
    Ok(gamate)
}

/// 32 MiB hold a replay of fifteen hours.
fn read(path: &Path) -> std::io::Result<Vec<u8>> {
    cartshard_files::read(path, 32 << 20)
}
